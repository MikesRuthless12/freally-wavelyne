//! ⛔⛔ **The noise shaper's noises — every one made here, in code** (TASK-649): no recording,
//! sample or impulse from anywhere (the producer's own file excepted, in its slot).
//!
//! Five families: **synthetic** (white, pink, brown, blue, violet, velvet), **organic** (air,
//! breath, rain), **hardware** (hiss, crackle, static, digital), **cymbal bodies** (metal,
//! sizzle) and **percussion bodies** (a snare's body and wires, a shaker) — then the producer's
//! own file, looped.
//!
//! ⚠ **Seeded**: each channel's generator draws from its own stream of the project's seed (and the
//! device's Seed), so a render is the same render every time, and re-rolling a seed moves this
//! device's noise and nothing else's.
//!
//! ⚠ **Pitch** is a resampling of the generator: drawn up, the noise is read faster and brighter;
//! down, slower and darker — for every noise alike, a file included.

use std::sync::Arc;

use crate::filter::{Band, Svf};
use crate::rng;
use crate::sample::SampleData;

/// ⛔ The noises, in the selector's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum NoiseKind {
    /// Every frequency at one level.
    White,
    /// −3 dB an octave.
    #[default]
    Pink,
    /// −6 dB an octave.
    Brown,
    /// +3 dB an octave.
    Blue,
    /// +6 dB an octave.
    Violet,
    /// Sparse signed impulses.
    Velvet,
    /// Moving air: a band of noise whose centre wanders.
    Air,
    /// A breath: a soft band in the upper mids.
    Breath,
    /// Drops: short pitched bursts at random.
    Rain,
    /// Tape's hiss: the top of a pink noise.
    Hiss,
    /// A record's clicks.
    Crackle,
    /// A radio between stations: noise switching on and off.
    Static,
    /// Held, coarsely stepped noise: a converter's grit.
    Digital,
    /// A struck metal body: noise through inharmonic resonances.
    Metal,
    /// A cymbal's wash: the very top, shimmering.
    Sizzle,
    /// A snare: a low body and the wires above it.
    SnareBody,
    /// A shaker: a bright band, grainy.
    Shaker,
    /// Surf: a dark noise swelling in and out.
    Ocean,
    /// Steam: a hiss in bursts.
    Steam,
    /// A fire: a low roar and pops.
    Fire,
    /// A record's surface: a soft hiss and its clicks.
    Vinyl,
    /// A low rumble.
    Rumble,
    /// A closed hat's body: high, tight, metallic.
    Hats,
    /// A clap's body: a mid band of noise.
    ClapBody,
    /// A brush on a skin: a soft upper band, grainy.
    Brush,
    /// The producer's own file.
    File,
}

impl NoiseKind {
    /// The noise a selector's position names.
    pub(crate) const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::White,
            2 => Self::Brown,
            3 => Self::Blue,
            4 => Self::Violet,
            5 => Self::Velvet,
            6 => Self::Air,
            7 => Self::Breath,
            8 => Self::Rain,
            9 => Self::Hiss,
            10 => Self::Crackle,
            11 => Self::Static,
            12 => Self::Digital,
            13 => Self::Metal,
            14 => Self::Sizzle,
            15 => Self::SnareBody,
            16 => Self::Shaker,
            17 => Self::Ocean,
            18 => Self::Steam,
            19 => Self::Fire,
            20 => Self::Vinyl,
            21 => Self::Rumble,
            22 => Self::Hats,
            23 => Self::ClapBody,
            24 => Self::Brush,
            25 => Self::File,
            _ => Self::Pink,
        }
    }
}

/// The metal body's resonances, Hz — inharmonic, so no pitch is heard.
const METAL_MODES: [f64; 6] = [2_130.0, 3_410.0, 4_730.0, 6_290.0, 8_120.0, 10_660.0];

/// ⛔ **One channel's noise generator.**
#[derive(Clone, Debug)]
pub(crate) struct NoiseVoice {
    /// Its stream.
    draw: rng::Stream,
    /// Pink's seven poles.
    pink: [f64; 7],
    /// Brown's integrator.
    brown: f64,
    /// The previous pink and white, for blue and violet.
    previous: [f64; 2],
    /// Filters a noise is coloured with.
    filters: [Svf; 6],
    /// What each filter is set to, so a coloured noise sets them once.
    tuned: Option<NoiseKind>,
    /// A slow wander (air), a gate (static), a held value (digital, shaker).
    slow: f64,
    /// Frames until the slow value moves again.
    countdown: u32,
    /// A burst's envelope (rain, crackle).
    burst: f64,
    /// A slow swell's phase, in turns (ocean).
    swell: f64,
    /// The resampler: how far between the two generated samples it is.
    phase: f64,
    /// The two generated samples it reads between.
    pair: [f64; 2],
    /// Where in the file it is.
    file_at: f64,
    /// Which of a file's lanes it reads.
    lane: usize,
    /// The rate.
    rate: f64,
}

impl NoiseVoice {
    /// A voice at `rate`, drawing from `seed` under `domain`, reading a file's lane `lane`.
    pub(crate) fn new(seed: u64, domain: &str, rate: f64, lane: usize) -> Self {
        Self {
            draw: rng::stream(seed, domain),
            pink: [0.0; 7],
            brown: 0.0,
            previous: [0.0; 2],
            filters: [Svf::default(); 6],
            tuned: None,
            slow: 0.0,
            countdown: 0,
            burst: 0.0,
            swell: 0.0,
            phase: 0.0,
            pair: [0.0; 2],
            file_at: 0.0,
            lane,
            rate,
        }
    }

    /// ⛔ Back to the start of its stream, every state empty.
    pub(crate) fn reseed(&mut self, seed: u64, domain: &str) {
        *self = Self::new(seed, domain, self.rate, self.lane);
    }

    /// The filters a coloured noise needs, set on its first sample.
    fn tune(&mut self, kind: NoiseKind) {
        if self.tuned == Some(kind) {
            return;
        }
        self.tuned = Some(kind);
        let rate = self.rate;
        let set = |filter: &mut Svf, band: Band| filter.set(band, rate);
        match kind {
            NoiseKind::Air => set(&mut self.filters[0], Band::band_pass(800.0, 0.7)),
            NoiseKind::Breath => {
                set(&mut self.filters[0], Band::band_pass(1_500.0, 0.8));
                set(&mut self.filters[1], Band::high_pass(300.0, 0.707));
            }
            NoiseKind::Rain => set(&mut self.filters[0], Band::band_pass(3_000.0, 2.0)),
            NoiseKind::Hiss => set(&mut self.filters[0], Band::high_pass(3_000.0, 0.707)),
            NoiseKind::Metal => {
                for (filter, mode) in self.filters.iter_mut().zip(METAL_MODES) {
                    set(filter, Band::band_pass(mode, 25.0));
                }
            }
            NoiseKind::Sizzle => set(&mut self.filters[0], Band::high_pass(8_000.0, 0.707)),
            NoiseKind::SnareBody => {
                set(&mut self.filters[0], Band::band_pass(190.0, 3.0));
                set(&mut self.filters[1], Band::high_pass(4_500.0, 0.707));
            }
            NoiseKind::Shaker => set(&mut self.filters[0], Band::band_pass(6_500.0, 1.2)),
            NoiseKind::Ocean => set(&mut self.filters[0], Band::low_pass(700.0, 0.707)),
            NoiseKind::Steam => set(&mut self.filters[0], Band::high_pass(2_500.0, 0.707)),
            NoiseKind::Fire | NoiseKind::Rumble => {
                set(&mut self.filters[0], Band::low_pass(160.0, 0.707));
            }
            NoiseKind::Hats => {
                for (filter, mode) in self.filters.iter_mut().zip(METAL_MODES) {
                    set(filter, Band::band_pass(mode * 1.7, 12.0));
                }
            }
            NoiseKind::ClapBody => set(&mut self.filters[0], Band::band_pass(1_100.0, 1.5)),
            NoiseKind::Brush => set(&mut self.filters[0], Band::band_pass(3_500.0, 0.8)),
            _ => {}
        }
    }

    /// ⛔ **One sample of `kind` at its own rate**, about −10 dBFS RMS for every noise.
    fn generate(&mut self, kind: NoiseKind) -> f64 {
        self.tune(kind);
        let white = self.draw.bipolar();
        match kind {
            NoiseKind::White => white * 0.55,
            NoiseKind::Pink | NoiseKind::Blue | NoiseKind::Hiss => {
                let pink = self.pink_step(white);
                match kind {
                    NoiseKind::Pink => pink,
                    NoiseKind::Blue => {
                        let blue = pink - self.previous[0];
                        self.previous[0] = pink;
                        blue * 1.4
                    }
                    _ => self.filters[0].process(pink) * 3.0,
                }
            }
            NoiseKind::Brown => {
                self.brown = (self.brown + 0.02 * white) / 1.02;
                self.brown * 4.0
            }
            NoiseKind::Violet => {
                let violet = white - self.previous[1];
                self.previous[1] = white;
                violet * 0.3
            }
            NoiseKind::Velvet => {
                // ⚠ About two thousand impulses a second.
                if self.draw.unit() < 2_000.0 / self.rate {
                    white.signum() * 0.9
                } else {
                    0.0
                }
            }
            NoiseKind::Air => {
                if self.countdown == 0 {
                    self.countdown = (self.rate * 0.05) as u32 + 1;
                    self.slow = self.draw.unit();
                    let centre = 400.0 * (5.0f64).powf(self.slow);
                    self.filters[0].set(Band::band_pass(centre, 0.7), self.rate);
                }
                self.countdown -= 1;
                self.filters[0].process(white) * 1.4
            }
            NoiseKind::Breath => {
                let band = self.filters[0].process(white);
                self.filters[1].process(band) * 1.6
            }
            NoiseKind::Rain => {
                // ⚠ About three hundred drops a second, each a 2 ms decaying burst.
                if self.draw.unit() < 300.0 / self.rate {
                    self.burst = self.draw.unit().mul_add(0.7, 0.3);
                }
                self.burst *= (-1.0 / (0.002 * self.rate)).exp();
                self.filters[0].process(white * self.burst) * 6.0
            }
            NoiseKind::Crackle => {
                if self.draw.unit() < 40.0 / self.rate {
                    self.burst = self.draw.bipolar();
                }
                let click = self.burst;
                self.burst *= 0.6;
                crate::filter::flush_denormal(click) * 0.9
            }
            NoiseKind::Static => {
                if self.countdown == 0 {
                    self.countdown = (self.rate * self.draw.range(0.004, 0.03)) as u32 + 1;
                    self.slow = if self.draw.unit() < 0.6 { 1.0 } else { 0.15 };
                }
                self.countdown -= 1;
                white * self.slow * 0.55
            }
            NoiseKind::Digital => {
                if self.countdown == 0 {
                    self.countdown = (self.rate / 3_000.0) as u32 + 1;
                    self.slow = (white * 8.0).round() / 8.0;
                }
                self.countdown -= 1;
                self.slow * 0.5
            }
            NoiseKind::Metal => {
                // ⚠ A band-pass's peak is its Q (25) — each resonance brought back to unity.
                let mut ring = 0.0;
                for filter in &mut self.filters {
                    ring += filter.process(white);
                }
                ring * 0.9 / 25.0
            }
            NoiseKind::Sizzle => {
                if self.countdown == 0 {
                    self.countdown = (self.rate * 0.003) as u32 + 1;
                    self.slow = self.draw.unit().mul_add(0.6, 0.4);
                }
                self.countdown -= 1;
                self.filters[0].process(white) * self.slow * 1.8
            }
            NoiseKind::SnareBody => {
                let body = self.filters[0].process(white) * 2.0;
                let wires = self.filters[1].process(white);
                body + wires * 0.8
            }
            NoiseKind::Shaker => {
                if self.countdown == 0 {
                    self.countdown = (self.rate / 40.0) as u32 + 1;
                    let grain = self.draw.unit();
                    self.slow = grain * grain;
                }
                self.countdown -= 1;
                self.filters[0].process(white) * self.slow * 3.0
            }
            NoiseKind::Ocean => {
                // ⚠ A swell every fourteen seconds or so, from a dark brown noise.
                self.swell = (self.swell + 0.07 / self.rate).fract();
                let swell = 0.45f64.mul_add((core::f64::consts::TAU * self.swell).sin(), 0.55);
                self.brown = 0.02f64.mul_add(white, self.brown) / 1.02;
                self.filters[0].process(self.brown * 6.0) * swell
            }
            NoiseKind::Steam => {
                if self.countdown == 0 {
                    self.countdown = (self.rate * self.draw.range(0.03, 0.3)) as u32 + 1;
                    self.slow = if self.draw.unit() < 0.55 { 1.0 } else { 0.1 };
                }
                self.countdown -= 1;
                self.filters[0].process(white) * self.slow * 0.8
            }
            NoiseKind::Fire | NoiseKind::Rumble => {
                self.brown = 0.02f64.mul_add(white, self.brown) / 1.02;
                let roar = self.filters[0].process(self.brown) * 9.0;
                if kind == NoiseKind::Rumble {
                    return roar;
                }
                if self.draw.unit() < 25.0 / self.rate {
                    self.burst = self.draw.bipolar();
                }
                let pop = self.burst;
                self.burst *= 0.8;
                roar * 0.6 + crate::filter::flush_denormal(pop) * 0.7
            }
            NoiseKind::Vinyl => {
                let surface = self.pink_step(white) * 0.4;
                if self.draw.unit() < 60.0 / self.rate {
                    self.burst = self.draw.bipolar();
                }
                let click = self.burst;
                self.burst *= 0.5;
                surface + crate::filter::flush_denormal(click) * 0.6
            }
            NoiseKind::Hats => {
                // ⚠ A band-pass's peak is its Q (12): each resonance brought back to unity.
                let mut ring = 0.0;
                for filter in &mut self.filters {
                    ring += filter.process(white);
                }
                ring * 0.9 / 12.0
            }
            NoiseKind::ClapBody => self.filters[0].process(white) * 1.2,
            NoiseKind::Brush => {
                if self.countdown == 0 {
                    self.countdown = (self.rate / 25.0) as u32 + 1;
                    let grain = self.draw.unit();
                    self.slow = grain * grain;
                }
                self.countdown -= 1;
                self.filters[0].process(white) * self.slow * 2.5
            }
            NoiseKind::File => 0.0,
        }
    }

    /// One step of a pink filter (a sum of seven poles spread over the band).
    fn pink_step(&mut self, white: f64) -> f64 {
        let p = &mut self.pink;
        p[0] = 0.998_86f64.mul_add(p[0], white * 0.055_517_9);
        p[1] = 0.993_32f64.mul_add(p[1], white * 0.075_075_9);
        p[2] = 0.969_00f64.mul_add(p[2], white * 0.153_852_0);
        p[3] = 0.866_50f64.mul_add(p[3], white * 0.310_485_6);
        p[4] = 0.550_00f64.mul_add(p[4], white * 0.532_952_2);
        p[5] = (-0.761_6f64).mul_add(p[5], -white * 0.016_898_0);
        let pink = p[0] + p[1] + p[2] + p[3] + p[4] + p[5] + p[6] + white * 0.536_2;
        p[6] = white * 0.115_926;
        for pole in p.iter_mut() {
            *pole = crate::filter::flush_denormal(*pole);
        }
        pink * 0.11
    }

    /// ⛔⛔ **One sample of `kind` pitched by `ratio`** (¼ → 4) — the generator read faster or
    /// slower — or of `file`, looped at its own rate times `ratio`.
    pub(crate) fn next(
        &mut self,
        kind: NoiseKind,
        ratio: f64,
        file: Option<&Arc<SampleData>>,
    ) -> f64 {
        let ratio = ratio.clamp(0.25, 4.0);
        if kind == NoiseKind::File {
            let Some(sample) = file.filter(|sample| !sample.is_empty()) else {
                return 0.0;
            };
            #[allow(clippy::cast_precision_loss)]
            let length = sample.frames() as f64;
            let lane = sample.lane(self.lane.min(1));
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let whole = self.file_at as usize;
            let fraction = self.file_at - self.file_at.floor();
            let a = f64::from(lane[whole % lane.len()]);
            let b = f64::from(lane[(whole + 1) % lane.len()]);
            self.file_at = ratio
                .mul_add(sample.native_ratio(self.rate), self.file_at)
                .rem_euclid(length);
            return (b - a).mul_add(fraction, a);
        }
        self.phase += ratio;
        while self.phase >= 1.0 {
            self.phase -= 1.0;
            self.pair = [self.pair[1], self.generate(kind)];
        }
        (self.pair[1] - self.pair[0]).mul_add(self.phase, self.pair[0])
    }
}
