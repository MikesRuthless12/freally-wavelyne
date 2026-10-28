//! The voices (the `sung-scale` and `syllables` fixtures and
//! [`crate::voice`]): a source-filter voice, as the throat makes one.
//!
//! - **The glottis:** Rosenberg's pulse — the vocal folds opening over 40 %
//!   of each period and closing over 16 %, shut for the rest — its
//!   derivative (the lips' radiation) driving the tract. Each period is a
//!   touch longer or shorter (jitter) and louder or softer (shimmer) than
//!   the last, from the seeded generator.
//! - **Breath:** aspiration noise, louder while the folds are open.
//! - **The tract:** a cascade of four or five formant resonances (the
//!   vowel's), each with its bandwidth.
//! - **Sung** ([`sing`]): vibrato (about 5.5 Hz, ±30 cents, easing in after
//!   the phrase starts), portamento — a smooth glide into each legato note,
//!   ending on its start — and a soft attack and release per phrase.
//! - **Spoken** ([`speak`]): one syllable — its consonant (a stop's burst
//!   and aspiration, a fricative's hiss or a nasal's murmur) and then its
//!   vowel, the pitch falling a little across it — and the breaths between
//!   lines ([`breathe`]), unvoiced and never a syllable.

use core::f64::consts::PI;

use serde::Deserialize;

use crate::dsp::{cascade, gain, midi_hz, peak, rise, tap, tract, Biquad, Clock, Phasor};
use crate::rng::Rng;

/// The folds' opening and closing, fractions of a period.
const OPEN: f64 = 0.40;
const CLOSE: f64 = 0.16;

/// Rosenberg's glottal pulse at `phase` (0 to 1): the air through the folds.
fn rosenberg(phase: f64) -> f64 {
    if phase < OPEN {
        0.5 - 0.5 * libm::cos(PI * phase / OPEN)
    } else if phase < OPEN + CLOSE {
        libm::cos(0.5 * PI * (phase - OPEN) / CLOSE)
    } else {
        0.0
    }
}

/// The vocal folds: the pulse's phase, this period's jitter and shimmer.
struct Glottis {
    phase: f64,
    prev: f64,
    stretch: f64,
    amp: f64,
    jitter: f64,
    shimmer: f64,
}

impl Glottis {
    fn new(jitter: f64, shimmer: f64) -> Self {
        Self::at(0.0, jitter, shimmer)
    }

    /// The folds `phase` (0 to 1) into a period.
    fn at(phase: f64, jitter: f64, shimmer: f64) -> Self {
        Self {
            phase,
            prev: 0.0,
            stretch: 1.0,
            amp: 1.0,
            jitter,
            shimmer,
        }
    }

    /// One sample at `hz`: the flow's derivative (what drives the tract) and
    /// the flow itself (what the breath noise follows). A new period draws
    /// its jitter and shimmer — while the folds are shut, so neither clicks.
    fn tick(&mut self, hz: f64, rate: f64, rng: &mut Rng) -> (f64, f64) {
        self.phase += hz * self.stretch / rate;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.stretch = 1.0 + self.jitter * rng.bipolar();
            self.amp = 1.0 + self.shimmer * rng.bipolar();
        }
        let flow = self.amp * rosenberg(self.phase);
        let d = (flow - self.prev) * rate / 1_000.0;
        self.prev = flow;
        (d, flow)
    }
}

/// A singer (`[take.voice]` in `sung-scale.toml`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Singer {
    /// The vowel's formants, `[hz, bandwidth]`.
    pub(crate) formants: Vec<[f64; 2]>,
    /// The vibrato: its rate (Hz), its depth (± cents) and how long after a
    /// phrase starts it eases in (seconds).
    pub(crate) vibrato: [f64; 3],
    /// Each period's length, ± this fraction.
    pub(crate) jitter: f64,
    /// Each period's loudness, ± this fraction.
    pub(crate) shimmer: f64,
    /// The breath noise, dB against the voice.
    pub(crate) breath: f64,
    /// The portamento into a legato note: seconds, ending on its start.
    pub(crate) glide: f64,
    /// A phrase's attack and release, seconds.
    pub(crate) attack: f64,
    pub(crate) release: f64,
}

/// A sung note: its pitch reached on `start`, held to `end` (samples). A note
/// starting where the one before ends (or sooner) is sung legato, gliding
/// into it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sung {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) midi: u8,
}

/// The portamento in samples at `clock`'s rate, on the 48 kHz grid as the
/// truth is.
pub(crate) fn glide_samples(singer: &Singer, clock: Clock) -> usize {
    clock.idx(singer.glide).max(1)
}

/// Where each note's steady pitch ends: where the glide into the next
/// legato note begins, or the note's own end.
pub(crate) fn steady_ends(notes: &[Sung], glide: usize) -> Vec<usize> {
    notes
        .iter()
        .enumerate()
        .map(|(i, n)| match notes.get(i + 1) {
            Some(next) if next.start <= n.end => next.start.saturating_sub(glide),
            _ => n.end,
        })
        .collect()
}

/// `notes` sung into `out` at `rate`, phrase by phrase (a phrase: notes
/// joined legato), each phrase's chance from `seed`.
pub(crate) fn sing(out: &mut [f64], notes: &[Sung], singer: &Singer, rate: f64, seed: u64) {
    let clock = Clock::new(rate);
    let glide = glide_samples(singer, clock);
    let mut first = 0;
    for i in 1..=notes.len() {
        if i == notes.len() || notes[i].start > notes[i - 1].end {
            let rng = Rng::of(&["phrase"], &[seed, first as u64]);
            phrase(out, &notes[first..i], singer, glide, clock, rng);
            first = i;
        }
    }
}

fn phrase(
    out: &mut [f64],
    notes: &[Sung],
    singer: &Singer,
    glide: usize,
    clock: Clock,
    mut rng: Rng,
) {
    let rate = clock.rate;
    let begin = notes[0].start;
    let last = notes[notes.len() - 1].end;
    let attack = clock.span(singer.attack).max(1);
    let release = clock.span(singer.release).max(1);
    let stop = (last + release + clock.span(0.05)).min(out.len());
    let mut filters = tract(&singer.formants, rate);
    let mut glottis = Glottis::new(singer.jitter, singer.shimmer);
    let [vib_hz, vib_cents, vib_delay] = singer.vibrato;
    let mut vibrato = Phasor::new(vib_hz, 0.0, rate);
    let mut hiss = Biquad::high(1_000.0, 0.7, rate);
    let breath = gain(singer.breath);
    let mut j = 0;
    for (i, y) in out[begin.min(stop)..stop].iter_mut().enumerate() {
        let n = begin + i;
        while j + 1 < notes.len() && n + glide >= notes[j + 1].start {
            j += 1;
        }
        let target = if j > 0 && n < notes[j].start {
            let u = 1.0 - (notes[j].start - n) as f64 / glide as f64;
            let (a, b) = (f64::from(notes[j - 1].midi), f64::from(notes[j].midi));
            a + (b - a) * rise(u)
        } else {
            f64::from(notes[j].midi)
        };
        let t = (n - begin) as f64 / rate;
        let depth = vib_cents * rise((t - vib_delay) / 0.25);
        let hz = midi_hz(target + depth * vibrato.tick() / 100.0);
        let (d, flow) = glottis.tick(hz, rate, &mut rng);
        let aspiration = hiss.tick(rng.bipolar()) * (0.2 + flow) * breath * hz / 100.0;
        let env = if n < begin + attack {
            rise((n - begin + 1) as f64 / attack as f64)
        } else if n >= last {
            1.0 - rise((n - last) as f64 / release as f64)
        } else {
            1.0
        };
        *y += cascade(&mut filters, (d + aspiration) * env);
    }
}

/// A consonant before a spoken vowel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Consonant {
    T,
    K,
    P,
    D,
    S,
    Sh,
    M,
}

/// How a consonant sounds.
enum Shape {
    /// A stop: a burst of noise around `hz` (`q` wide) dying with time
    /// constant `tau`, `gain` against the vowel, then aspiration to the vowel.
    Stop {
        hz: f64,
        q: f64,
        tau: f64,
        gain: f64,
    },
    /// A fricative: hiss around `hz` for the consonant's whole length.
    Fricative { hz: f64, q: f64, gain: f64 },
    /// A nasal: a voiced murmur, low and dull.
    Nasal,
}

impl Consonant {
    /// Every consonant, by its recipe name.
    pub(crate) const ALL: [(&'static str, Consonant); 7] = [
        ("t", Consonant::T),
        ("k", Consonant::K),
        ("p", Consonant::P),
        ("d", Consonant::D),
        ("s", Consonant::S),
        ("sh", Consonant::Sh),
        ("m", Consonant::M),
    ];

    pub(crate) fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
    }

    /// Seconds from the consonant's start to its vowel's onset.
    pub(crate) fn lead(self) -> f64 {
        match self {
            Self::T => 0.030,
            Self::K => 0.040,
            Self::P => 0.025,
            Self::D => 0.012,
            Self::S | Self::Sh => 0.070,
            Self::M => 0.060,
        }
    }

    fn shape(self) -> Shape {
        match self {
            Self::T => Shape::Stop {
                hz: 4_000.0,
                q: 1.2,
                tau: 0.0025,
                gain: 0.5,
            },
            Self::K => Shape::Stop {
                hz: 1_900.0,
                q: 1.5,
                tau: 0.003,
                gain: 0.45,
            },
            Self::P => Shape::Stop {
                hz: 900.0,
                q: 1.0,
                tau: 0.002,
                gain: 0.35,
            },
            Self::D => Shape::Stop {
                hz: 3_500.0,
                q: 1.2,
                tau: 0.002,
                gain: 0.25,
            },
            Self::S => Shape::Fricative {
                hz: 6_500.0,
                q: 1.0,
                gain: 0.35,
            },
            Self::Sh => Shape::Fricative {
                hz: 3_200.0,
                q: 1.4,
                gain: 0.4,
            },
            Self::M => Shape::Nasal,
        }
    }
}

/// A spoken syllable: its vowel's onset on `vowel_at` — its 10 ms attack
/// halfway up there, its first glottal pulse closing (the pulse's strongest
/// kick to the tract) on that sample, its voicing begun 5 ms before — and
/// lasting `vowel_len` samples on from it (the last 30 % fading); its
/// consonant ending at the onset.
pub(crate) struct Spoken<'a> {
    pub(crate) vowel_at: usize,
    pub(crate) vowel_len: usize,
    pub(crate) consonant: Consonant,
    pub(crate) formants: &'a [[f64; 2]],
    /// The vowel's starting pitch, Hz; it falls `fall` semitones across it.
    pub(crate) pitch: f64,
    pub(crate) fall: f64,
    pub(crate) jitter: f64,
}

/// `len` samples of noise through `filter`, enveloped by `env(i)` and scaled
/// so its peak is `level`.
fn noise_part(
    len: usize,
    mut filter: impl FnMut(f64) -> f64,
    env: impl Fn(usize) -> f64,
    level: f64,
    rng: &mut Rng,
) -> Vec<f64> {
    let mut x: Vec<f64> = (0..len).map(|i| filter(rng.bipolar()) * env(i)).collect();
    let p = peak(&x);
    if p > 0.0 {
        for s in &mut x {
            *s *= level / p;
        }
    }
    x
}

/// `s` spoken into `out` at `rate`, its chance from `rng`.
pub(crate) fn speak(out: &mut [f64], s: &Spoken, rate: f64, rng: &mut Rng) {
    let clock = Clock::new(rate);
    let lead = clock.span(s.consonant.lead());
    let begin = s.vowel_at.saturating_sub(lead);
    let attack = clock.span(0.010).max(2);
    let half = attack / 2;
    let voiced = half + s.vowel_len.max(1);
    let fade_from = half + s.vowel_len * 7 / 10;

    // The vowel, its voicing from `half` before the onset; the folds started
    // so the first period closes on the onset.
    let mut filters = tract(s.formants, rate);
    let first = OPEN + CLOSE - (half + 1) as f64 * s.pitch / rate;
    let mut glottis = Glottis::at(first - libm::floor(first), s.jitter, 0.03);
    let vowel: Vec<f64> = (0..voiced + clock.span(0.03))
        .map(|i| {
            let u = (i as f64 / voiced as f64).min(1.0);
            let (d, _) = glottis.tick(s.pitch * libm::exp2(-s.fall * u / 12.0), rate, rng);
            let env = if i >= voiced {
                0.0
            } else if i < attack {
                rise((i + 1) as f64 / attack as f64)
            } else if i >= fade_from {
                1.0 - rise((i - fade_from) as f64 / (voiced - fade_from) as f64)
            } else {
                1.0
            };
            cascade(&mut filters, d * env)
        })
        .collect();
    let level = peak(&vowel);
    tap(out, &vowel, s.vowel_at.saturating_sub(half), 1.0);

    // The consonant before it.
    let ramp = |i: usize, n: usize, edge: usize| {
        let edge = edge.max(1);
        rise((i + 1) as f64 / edge as f64) * rise((n - i) as f64 / edge as f64)
    };
    match s.consonant.shape() {
        Shape::Stop { hz, q, tau, gain } => {
            let burst_len = clock.span(5.0 * tau).max(1);
            let mut bp = Biquad::band(hz, q, rate);
            let k = libm::exp(-1.0 / (tau * rate));
            let burst = noise_part(
                burst_len,
                |x| bp.tick(x),
                |i| libm::pow(k, i as f64),
                gain * level,
                rng,
            );
            tap(out, &burst, begin, 1.0);
            let from = begin + burst_len / 2;
            if from < s.vowel_at {
                let n = s.vowel_at - from + clock.span(0.004);
                let mut breath = tract(s.formants, rate);
                let edge = clock.span(0.002);
                let aspiration = noise_part(
                    n,
                    |x| cascade(&mut breath, x),
                    |i| ramp(i, n, edge),
                    0.12 * level,
                    rng,
                );
                tap(out, &aspiration, from, 1.0);
            }
        }
        Shape::Fricative { hz, q, gain } => {
            let n = lead + clock.span(0.005);
            let mut bp = Biquad::band(hz, q, rate);
            let edge = clock.span(0.015);
            let hiss = noise_part(n, |x| bp.tick(x), |i| ramp(i, n, edge), gain * level, rng);
            tap(out, &hiss, begin, 1.0);
        }
        Shape::Nasal => {
            let n = lead + clock.span(0.01);
            let mut nose = tract(&[[260.0, 80.0], [1_100.0, 300.0], [2_300.0, 300.0]], rate);
            let mut folds = Glottis::new(s.jitter, 0.03);
            let edge = clock.span(0.01);
            let mut murmur: Vec<f64> = (0..n)
                .map(|i| {
                    let (d, _) = folds.tick(s.pitch, rate, rng);
                    cascade(&mut nose, d * ramp(i, n, edge))
                })
                .collect();
            let p = peak(&murmur);
            if p > 0.0 {
                for x in &mut murmur {
                    *x *= 0.3 * level / p;
                }
            }
            tap(out, &murmur, begin, 1.0);
        }
    }
}

/// A breath in, from `at` for `len` samples, peaking at `level`: unvoiced
/// noise shaped by an open throat (around 600 and 1 600 Hz), rising over
/// its first 40 % and dying over the rest. Never a syllable.
pub(crate) fn breathe(
    out: &mut [f64],
    at: usize,
    len: usize,
    level: f64,
    rate: f64,
    rng: &mut Rng,
) {
    let mut low = Biquad::band(600.0, 0.8, rate);
    let mut high = Biquad::band(1_600.0, 1.0, rate);
    let mut hp = Biquad::high(300.0, 0.7, rate);
    let up = (len * 2 / 5).max(1);
    let breath = noise_part(
        len,
        |x| hp.tick(low.tick(x) + 0.7 * high.tick(x)),
        |i| {
            if i < up {
                rise((i + 1) as f64 / up as f64)
            } else {
                1.0 - rise((i - up) as f64 / (len - up).max(1) as f64)
            }
        },
        level,
        rng,
    );
    tap(out, &breath, at, 1.0);
}
