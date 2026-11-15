//! ⛔⛔ **The noise shaper's noises — every one made here, in code** (TASK-649): no recording,
//! sample or impulse from anywhere (the producer's own file excepted, in its slot).
//!
//! Sixty-one noises in five families — **synthetic** (white, pink, brown, blue, violet, velvet,
//! the bands, sample-and-hold, ticks …), **organic** (air, breath, rain, surf, wind, a stream,
//! leaves, a crowd's murmur, applause …), **hardware** (hiss, crackle, static, tape, the mains'
//! hum and buzz, a fan, a radio …), **cymbal bodies** (metal, sizzle, hats, ride, crash …) and
//! **percussion bodies** (a snare's body and wires, a shaker, a kick's, a tom's, a tambourine …):
//! twenty-five made by hand, thirty-six as [`RECIPES`] — then the producer's own file, looped.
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
    /// ⛔ One of the [`RECIPES`], by its place there.
    Recipe(u8),
    /// The producer's own file.
    File,
}

/// Where the recipe noises start in the selector.
const FIRST_RECIPE: usize = 25;

impl NoiseKind {
    /// The noise a selector's position names.
    pub(crate) const fn from_index(index: usize) -> Self {
        if index >= FIRST_RECIPE && index < FIRST_RECIPE + RECIPES.len() {
            #[allow(clippy::cast_possible_truncation)]
            return Self::Recipe((index - FIRST_RECIPE) as u8);
        }
        if index == FIRST_RECIPE + RECIPES.len() {
            return Self::File;
        }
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
            _ => Self::Pink,
        }
    }
}

/// The metal body's resonances, Hz — inharmonic, so no pitch is heard.
const METAL_MODES: [f64; 6] = [2_130.0, 3_410.0, 4_730.0, 6_290.0, 8_120.0, 10_660.0];

// ─────────────────────────────────────────────────────────────────────────────
// The recipe noises
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ What a recipe noise starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    /// White noise.
    White,
    /// Pink noise.
    Pink,
    /// Brown noise.
    Brown,
    /// White noise held for a new value so many times a second, in so many levels (0: any).
    Held(u16, u8),
    /// A mains hum at so many Hz, with so many harmonics, a breath of white under it.
    Hum(u8, u8),
}

/// ⛔ **A noise as a recipe** — a source, up to four resonances (each normalised to its peak), the
/// source kept beside them, a high- and a low-pass, bursts it is gated by, a random level it
/// steps through and a slow swell. Thirty-six of them fill the five families out past sixty.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Recipe {
    /// What it starts from.
    source: Source,
    /// The resonances: Hz, Q and gain; a zero Hz is none.
    modes: [(f32, f32, f32); 4],
    /// The source kept beside the resonances, 0 → 1.
    direct: f32,
    /// A high-pass after it all, Hz (0: none).
    high_pass: f32,
    /// A low-pass after it all, Hz (0: none).
    low_pass: f32,
    /// Bursts a second gating the source (0: none) …
    burst_rate: f32,
    /// … each dying away over so many seconds.
    burst_decay: f32,
    /// A new random level so many times a second (0: steady) …
    grain_rate: f32,
    /// … falling as far as this, 0 → 1 …
    grain_depth: f32,
    /// … on or off rather than anywhere between.
    grain_gate: bool,
    /// A slow swell, Hz (0: none) …
    swell_rate: f32,
    /// … and how deep, 0 → 1.
    swell_depth: f32,
}

/// No resonance.
const NO_MODES: [(f32, f32, f32); 4] = [(0.0, 1.0, 0.0); 4];

impl Recipe {
    /// A recipe of `source` alone, to build on.
    const fn of(source: Source) -> Self {
        Self {
            source,
            modes: NO_MODES,
            direct: 1.0,
            high_pass: 0.0,
            low_pass: 0.0,
            burst_rate: 0.0,
            burst_decay: 0.0,
            grain_rate: 0.0,
            grain_depth: 0.0,
            grain_gate: false,
            swell_rate: 0.0,
            swell_depth: 0.0,
        }
    }

    /// Through these resonances, the source itself kept at `direct`.
    const fn modes(mut self, modes: [(f32, f32, f32); 4], direct: f32) -> Self {
        self.modes = modes;
        self.direct = direct;
        self
    }

    /// Between a high-pass and a low-pass (0: none).
    const fn band(mut self, high_pass: f32, low_pass: f32) -> Self {
        self.high_pass = high_pass;
        self.low_pass = low_pass;
        self
    }

    /// Gated by bursts.
    const fn bursts(mut self, rate: f32, decay: f32) -> Self {
        self.burst_rate = rate;
        self.burst_decay = decay;
        self
    }

    /// Stepping through random levels.
    const fn grain(mut self, rate: f32, depth: f32, gate: bool) -> Self {
        self.grain_rate = rate;
        self.grain_depth = depth;
        self.grain_gate = gate;
        self
    }

    /// Swelling slowly.
    const fn swell(mut self, rate: f32, depth: f32) -> Self {
        self.swell_rate = rate;
        self.swell_depth = depth;
        self
    }

    /// Whether its level moves slowly — a swell, a few random levels a second, a few bursts — so
    /// a couple of seconds of it sit anywhere about its mean.
    #[cfg(test)]
    pub(crate) fn moves_slowly(&self) -> bool {
        self.swell_rate > 0.0
            || (self.grain_rate > 0.0 && self.grain_rate < 10.0)
            || (self.burst_rate > 0.0 && self.burst_rate < 20.0)
    }
}

/// One resonance, the rest none.
const fn one(hz: f32, q: f32) -> [(f32, f32, f32); 4] {
    [
        (hz, q, 1.0),
        (0.0, 1.0, 0.0),
        (0.0, 1.0, 0.0),
        (0.0, 1.0, 0.0),
    ]
}

/// Two resonances.
const fn two(a: (f32, f32, f32), b: (f32, f32, f32)) -> [(f32, f32, f32); 4] {
    [a, b, (0.0, 1.0, 0.0), (0.0, 1.0, 0.0)]
}

/// ⛔⛔ **The recipe noises, in the selector's order** (after Brush, before the producer's file):
/// eight synthetic, nine organic, eight hardware, five cymbal bodies and six percussion bodies.
/// ⛔ Every one a few numbers of ours: no recording, sample or measurement of anything.
pub(crate) const RECIPES: [Recipe; 36] = [
    // ── Synthetic ──
    // Low Band, Mid Band, High Band: white through one broad resonance.
    Recipe::of(Source::White).modes(one(250.0, 1.5), 0.0),
    Recipe::of(Source::White).modes(one(1_000.0, 1.5), 0.0),
    Recipe::of(Source::White).modes(one(5_000.0, 1.5), 0.0),
    // Narrow: a whistling band.
    Recipe::of(Source::White).modes(one(1_500.0, 12.0), 0.0),
    // Sample Hold: a new value 800 times a second.
    Recipe::of(Source::Held(800, 0)),
    // Ticks: sparse clicks, the lows taken off.
    Recipe::of(Source::White)
        .bursts(40.0, 0.000_8)
        .band(1_000.0, 0.0),
    // Chopped: white switched on and off sixteen times a second.
    Recipe::of(Source::White).grain(16.0, 1.0, true),
    // Dark: brown under 400 Hz.
    Recipe::of(Source::Brown).band(0.0, 400.0),
    // ── Organic ──
    // Wind: a pink band swelling every seven seconds.
    Recipe::of(Source::Pink)
        .modes(one(600.0, 1.2), 0.0)
        .swell(0.15, 0.7),
    // Gusts: a darker band, swelling fast and deep.
    Recipe::of(Source::Brown)
        .modes(one(400.0, 0.8), 0.0)
        .swell(0.45, 0.9),
    // Stream: hundreds of tiny bright bursts — water over stones.
    Recipe::of(Source::White)
        .modes(one(2_500.0, 3.0), 0.0)
        .bursts(600.0, 0.003),
    // Waterfall: a wide pink wall, trembling.
    Recipe::of(Source::Pink)
        .band(200.0, 9_000.0)
        .grain(30.0, 0.3, false),
    // Leaves: bright rustles.
    Recipe::of(Source::White)
        .modes(one(4_500.0, 1.0), 0.0)
        .bursts(120.0, 0.006),
    // Gravel: short dry crunches.
    Recipe::of(Source::White)
        .modes(one(2_000.0, 0.7), 0.0)
        .bursts(200.0, 0.001_5),
    // Murmur: a crowd's vowels, rising and falling.
    Recipe::of(Source::Pink)
        .modes(
            [
                (500.0, 4.0, 1.0),
                (1_500.0, 4.0, 0.8),
                (2_500.0, 4.0, 0.6),
                (3_500.0, 4.0, 0.4),
            ],
            0.0,
        )
        .grain(8.0, 0.4, false),
    // Applause: a thousand hands.
    Recipe::of(Source::White)
        .modes(one(1_800.0, 1.2), 0.0)
        .bursts(900.0, 0.004),
    // Bubbles: ringing pops.
    Recipe::of(Source::White)
        .modes(two((900.0, 20.0, 1.0), (1_300.0, 20.0, 0.8)), 0.0)
        .bursts(50.0, 0.015),
    // ── Hardware ──
    // Tape: hiss, fluttering.
    Recipe::of(Source::Pink)
        .band(1_500.0, 12_000.0)
        .grain(50.0, 0.15, false),
    // Hum 50, Hum 60: the mains, and a buzz.
    Recipe::of(Source::Hum(50, 8)),
    Recipe::of(Source::Hum(60, 8)),
    Recipe::of(Source::Hum(60, 24)).band(150.0, 0.0),
    // Fan: a dark rush and its blade's drone, wavering.
    Recipe::of(Source::Pink)
        .modes(one(120.0, 8.0), 1.0)
        .band(0.0, 1_200.0)
        .swell(7.0, 0.1),
    // Radio: tuning between stations.
    Recipe::of(Source::White)
        .modes(one(2_500.0, 0.8), 0.0)
        .grain(25.0, 0.6, false),
    // Dropouts: a signal coming and going.
    Recipe::of(Source::Pink).grain(4.0, 1.0, true),
    // Crunch: a coarse converter, four levels.
    Recipe::of(Source::Held(400, 4)).band(0.0, 6_000.0),
    // ── Cymbal bodies ──
    // Ride Body: narrow ringing partials.
    Recipe::of(Source::White)
        .modes(
            [
                (3_200.0, 30.0, 1.0),
                (5_100.0, 30.0, 0.9),
                (6_900.0, 30.0, 0.7),
                (8_800.0, 30.0, 0.5),
            ],
            0.0,
        )
        .band(2_000.0, 0.0),
    // Crash Body: broad bright partials over a wash.
    Recipe::of(Source::White)
        .modes(
            [
                (4_200.0, 6.0, 1.0),
                (6_100.0, 6.0, 1.0),
                (7_700.0, 6.0, 0.8),
                (9_300.0, 6.0, 0.6),
            ],
            0.3,
        )
        .band(3_000.0, 0.0),
    // Swish Body: lower, rougher partials.
    Recipe::of(Source::White)
        .modes(
            [
                (1_800.0, 10.0, 1.0),
                (2_900.0, 10.0, 1.0),
                (4_400.0, 10.0, 0.8),
                (5_900.0, 10.0, 0.7),
            ],
            0.0,
        )
        .band(1_200.0, 0.0)
        .grain(200.0, 0.3, false),
    // Splash Body: the very top.
    Recipe::of(Source::White)
        .modes(two((7_000.0, 4.0, 1.0), (9_000.0, 4.0, 0.8)), 0.0)
        .band(6_000.0, 0.0),
    // Bell Body: three clear partials.
    Recipe::of(Source::White).modes(
        [
            (2_800.0, 60.0, 1.0),
            (5_600.0, 60.0, 0.6),
            (8_400.0, 60.0, 0.4),
            (0.0, 1.0, 0.0),
        ],
        0.0,
    ),
    // ── Percussion bodies ──
    // Kick Body: a low thump's resonance.
    Recipe::of(Source::Brown)
        .modes(one(55.0, 4.0), 0.0)
        .band(0.0, 120.0),
    // Tom Body.
    Recipe::of(Source::Pink).modes(two((140.0, 6.0, 1.0), (230.0, 5.0, 0.7)), 0.0),
    // Rim Body.
    Recipe::of(Source::White).modes(two((900.0, 15.0, 1.0), (1_700.0, 15.0, 0.8)), 0.0),
    // Hand Drum Body.
    Recipe::of(Source::Pink).modes(two((330.0, 10.0, 1.0), (560.0, 10.0, 0.7)), 0.0),
    // Tambourine: jingles, shaken.
    Recipe::of(Source::White)
        .modes(two((7_000.0, 8.0, 1.0), (9_500.0, 8.0, 0.8)), 0.0)
        .bursts(30.0, 0.02),
    // Cabasa: beads, scraped.
    Recipe::of(Source::White)
        .band(5_000.0, 0.0)
        .grain(30.0, 0.8, false),
];

/// ⛔ The level every recipe noise is brought to, RMS: −10 dBFS, as the made noises aim at.
const RECIPE_RMS: f64 = 0.316;

/// Every recipe at unity, for measuring them.
static UNITY: [f32; RECIPES.len()] = [1.0; RECIPES.len()];

/// ⛔⛔ **Each recipe's gain to [`RECIPE_RMS`]** — measured once for the whole process, two seconds
/// of each at 48 kHz from a fixed seed, its swell left out (a swell only moves the level about
/// its mean). ⚠ Measured where a device is first built, never on the audio thread.
pub(crate) fn recipe_gains() -> &'static [f32; RECIPES.len()] {
    static GAINS: std::sync::OnceLock<[f32; RECIPES.len()]> = std::sync::OnceLock::new();
    GAINS.get_or_init(|| {
        let rate = 48_000.0;
        let mut gains = [1.0_f32; RECIPES.len()];
        for (index, gain) in gains.iter_mut().enumerate() {
            let mut voice =
                NoiseVoice::with_gains(0x5EED, "fx/shaper/noise/measure", rate, 0, &UNITY);
            voice.measuring = true;
            #[allow(clippy::cast_possible_truncation)]
            let kind = NoiseKind::Recipe(index as u8);
            let frames = 2 * 48_000;
            let mut energy = 0.0;
            for _ in 0..frames {
                let sample = voice.generate(kind);
                energy += sample * sample;
            }
            #[allow(clippy::cast_precision_loss)]
            let rms = (energy / f64::from(frames)).sqrt();
            #[allow(clippy::cast_possible_truncation)]
            {
                *gain = if rms > 1e-9 {
                    (RECIPE_RMS / rms) as f32
                } else {
                    1.0
                };
            }
        }
        gains
    })
}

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
    /// A slow swell's phase, in turns (ocean, the recipes' swell).
    swell: f64,
    /// A hum's phase, in turns.
    tone: f64,
    /// What a recipe's burst keeps of itself each frame (its decay, worked out when tuned).
    burst_keep: f64,
    /// A held source's value, and frames until it moves.
    held: (f64, u32),
    /// A recipe's random level, and frames until it steps.
    grain: (f64, u32),
    /// The resampler: how far between the two generated samples it is.
    phase: f64,
    /// The two generated samples it reads between.
    pair: [f64; 2],
    /// Where in the file it is.
    file_at: f64,
    /// Which of a file's lanes it reads.
    lane: usize,
    /// Each recipe's gain to its level.
    gains: &'static [f32; RECIPES.len()],
    /// ⚠ Measuring a recipe: its swell left out.
    measuring: bool,
    /// The rate.
    rate: f64,
}

impl NoiseVoice {
    /// A voice at `rate`, drawing from `seed` under `domain`, reading a file's lane `lane`. ⚠ The
    /// first one built in a process measures the recipes ([`recipe_gains`]) — off the audio
    /// thread, where a device is built.
    pub(crate) fn new(seed: u64, domain: &str, rate: f64, lane: usize) -> Self {
        Self::with_gains(seed, domain, rate, lane, recipe_gains())
    }

    /// The same, with the recipes at `gains`.
    fn with_gains(
        seed: u64,
        domain: &str,
        rate: f64,
        lane: usize,
        gains: &'static [f32; RECIPES.len()],
    ) -> Self {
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
            tone: 0.0,
            burst_keep: 0.0,
            held: (0.0, 0),
            grain: (1.0, 0),
            phase: 0.0,
            pair: [0.0; 2],
            file_at: 0.0,
            lane,
            gains,
            measuring: false,
            rate,
        }
    }

    /// ⛔ Back to the start of its stream, every state empty.
    pub(crate) fn reseed(&mut self, seed: u64, domain: &str) {
        *self = Self::with_gains(seed, domain, self.rate, self.lane, self.gains);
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
            NoiseKind::Recipe(index) => {
                let recipe = &RECIPES[usize::from(index).min(RECIPES.len() - 1)];
                let top = rate * 0.45;
                for (filter, (hz, q, _)) in self.filters.iter_mut().zip(recipe.modes) {
                    if hz > 0.0 {
                        set(
                            filter,
                            Band::band_pass(f64::from(hz).min(top), f64::from(q)),
                        );
                    }
                }
                if recipe.high_pass > 0.0 {
                    let hz = f64::from(recipe.high_pass).min(top);
                    set(&mut self.filters[4], Band::high_pass(hz, 0.707));
                }
                if recipe.low_pass > 0.0 {
                    let hz = f64::from(recipe.low_pass).min(top);
                    set(&mut self.filters[5], Band::low_pass(hz, 0.707));
                }
                self.burst_keep = (-1.0 / (f64::from(recipe.burst_decay) * rate).max(1.0)).exp();
            }
            _ => {}
        }
    }

    /// ⛔ **One sample of `recipe`**, before its gain.
    fn recipe(&mut self, recipe: &Recipe, white: f64) -> f64 {
        let rate = self.rate;
        let source = match recipe.source {
            Source::White => white * 0.55,
            Source::Pink => self.pink_step(white),
            Source::Brown => {
                self.brown = 0.02f64.mul_add(white, self.brown) / 1.02;
                self.brown * 4.0
            }
            Source::Held(hz, levels) => {
                if self.held.1 == 0 {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let frames = (rate / f64::from(hz.max(1))) as u32 + 1;
                    let value = if levels > 0 {
                        let steps = f64::from(levels);
                        (white * steps).round() / steps
                    } else {
                        white
                    };
                    self.held = (value * 0.55, frames);
                }
                self.held.1 -= 1;
                self.held.0
            }
            Source::Hum(hz, harmonics) => {
                self.tone = (self.tone + f64::from(hz) / rate).fract();
                // ⚠ Each harmonic from the two below it, sin(kθ) = 2 cos θ · sin((k−1)θ) −
                // sin((k−2)θ): one sine and one cosine a sample however many harmonics.
                let (first, cosine) = (core::f64::consts::TAU * self.tone).sin_cos();
                let (mut below, mut harmonic) = (0.0, first);
                let mut hum = first;
                for k in 2..=harmonics {
                    let next = (2.0 * cosine).mul_add(harmonic, -below);
                    below = harmonic;
                    harmonic = next;
                    hum += harmonic / f64::from(k);
                }
                0.3f64.mul_add(hum, white * 0.01)
            }
        };
        let excited = if recipe.burst_rate > 0.0 {
            if self.draw.unit() < f64::from(recipe.burst_rate) / rate {
                self.burst = self.draw.unit().mul_add(0.7, 0.3);
            }
            let excited = source * self.burst;
            self.burst = crate::filter::flush_denormal(self.burst * self.burst_keep);
            excited
        } else {
            source
        };
        let mut out = excited * f64::from(recipe.direct);
        for (filter, (hz, q, gain)) in self.filters.iter_mut().zip(recipe.modes) {
            if hz > 0.0 {
                // ⚠ A band-pass's peak is its Q: each resonance brought back to its gain.
                out += filter.process(excited) * f64::from(gain) / f64::from(q);
            }
        }
        if recipe.high_pass > 0.0 {
            out = self.filters[4].process(out);
        }
        if recipe.low_pass > 0.0 {
            out = self.filters[5].process(out);
        }
        if recipe.grain_rate > 0.0 {
            if self.grain.1 == 0 {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let frames = (rate / f64::from(recipe.grain_rate)) as u32 + 1;
                let draw = self.draw.unit();
                let depth = f64::from(recipe.grain_depth);
                let level = if recipe.grain_gate {
                    if draw < 0.5 {
                        1.0
                    } else {
                        1.0 - depth
                    }
                } else {
                    depth.mul_add(-draw * draw, 1.0)
                };
                self.grain = (level, frames);
            }
            self.grain.1 -= 1;
            out *= self.grain.0;
        }
        if recipe.swell_rate > 0.0 && !self.measuring {
            self.swell = (self.swell + f64::from(recipe.swell_rate) / rate).fract();
            let dip = 0.5f64.mul_add(-(core::f64::consts::TAU * self.swell).cos(), 0.5);
            out *= f64::from(recipe.swell_depth).mul_add(-dip, 1.0);
        }
        out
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
            NoiseKind::Recipe(index) => {
                let at = usize::from(index).min(RECIPES.len() - 1);
                self.recipe(&RECIPES[at], white) * f64::from(self.gains[at])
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
