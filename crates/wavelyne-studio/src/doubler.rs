//! The doubler (TASK-400, FR-175): a part sung or played again by up to four voices just
//! behind it, each a little off in time and pitch, spread across the stereo field.
//!
//! **The algorithm.** The input's mono sum goes into one delay line; each voice reads it
//! through its own tap, a fractional delay (four-point cubic interpolation) that drifts
//! slowly: `D(t) = delay + depth · sin(2π·f·t + φ)`, its rate `f` seeded between 0.1 and
//! 0.6 Hz and its starting point `φ` seeded too, so the voices wander apart and a print is the
//! same every time for the same seed. A tap read `D(t)` late, `y(t) = x(t − D(t))`, plays the
//! input at `1 − dD/dt` times its frequency:
//!
//! ```text
//! cents ≈ 1200 · log2(1 − dD/dt)
//! ```
//!
//! so a voice's depth is set to `depth · 2π·f = 1 − 2^(−detune/1200)`: at the drift's fastest
//! lengthening the voice is exactly `detune_cents` flat, at its fastest shortening a hair less
//! than that sharp (29.5 cents at 30). The drift never takes a tap shorter than
//! [`MIN_DELAY_MS`]; where a short delay leaves too little room for the depth at the seeded
//! rate, the depth is what room there is and the rate rises to keep the detune (0.68 Hz at the
//! worst, 5 ms and 30 cents). The voices are panned evenly across ±`spread` with a
//! constant-power law (`√((1 ∓ pan) / 2)`), each at `1/√voices` so the voices together (each
//! drifting its own way) come to about one voice's power, and added to the dry sound:
//! `out = dry + mix · voices`. Folded to mono they cost the dry sound little: with the defaults
//! a harmonic tone's mono sum is never more than about 1.5 dB under the dry tone's.
//!
//! **Settings.** `voices` 1 … 4, `detune_cents` 0 … 30, `delay_ms` 5 … 40, `spread` 0 … 1,
//! `mix` 0 … 1. Everything glides: the delay, depth, rate, each voice's place and level (a
//! voice added or taken away fades in or out), and the mix.
//!
//! **Bypass:** a mix of exactly 0 passes the input bit for bit (the voices are still read, so
//! they are ready when the mix comes up).
//!
//! **Readings:** [`Doubler::voice_states`], each voice's place, pitch and delay now, for the
//! card. **Latency:** none (the dry sound is not delayed).
//!
//! ⛔ **In Wavelyne it is the stock device *Wavelyne Doubler*** (Wavelyne's TASK-415,
//! FR-123): `wavelyne_dsp`'s `devices::doubler` carries the graph's lanes across to this
//! code and seeds it from the project's seed ([`Doubler::reseed`]), so a print is the same
//! bytes every time.

use std::f64::consts::TAU;

use crate::util::{held, Glide, Rng};
use crate::Processor;

/// The most voices a doubler sings with.
pub const MAX_VOICES: usize = 4;

/// The shortest delay a voice ever drifts to, ms.
pub const MIN_DELAY_MS: f32 = 1.0;

/// The longest: the longest delay plus the deepest drift (that delay less [`MIN_DELAY_MS`]).
const MAX_DELAY_MS: f32 = 2.0 * 40.0 - MIN_DELAY_MS;

/// The range a voice's drift rate is seeded in, Hz.
const RATE_LOW_HZ: f64 = 0.1;
const RATE_HIGH_HZ: f64 = 0.6;

/// A doubler's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase", default))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub struct DoublerSettings {
    /// How many voices double the part, 1 … 4.
    pub voices: u8,
    /// How far each voice's pitch drifts, ± 0 … 30 cents.
    pub detune_cents: f32,
    /// How far behind the part the voices sit, 5 … 40 ms (each drifts around it).
    pub delay_ms: f32,
    /// How wide the voices are spread, 0 (all in the middle) … 1 (hard left to hard right).
    pub spread: f32,
    /// How much of the voices is added to the dry sound, 0 … 1.
    pub mix: f32,
}

impl Default for DoublerSettings {
    fn default() -> Self {
        Self {
            voices: 2,
            detune_cents: 8.0,
            delay_ms: 15.0,
            spread: 0.8,
            mix: 0.5,
        }
    }
}

impl DoublerSettings {
    /// Every field held to its range; what is not a finite number is its default.
    pub fn clamped(self) -> Self {
        let d = Self::default();
        Self {
            voices: self.voices.clamp(1, 4),
            detune_cents: held(self.detune_cents, 0.0, 30.0, d.detune_cents),
            delay_ms: held(self.delay_ms, 5.0, 40.0, d.delay_ms),
            spread: held(self.spread, 0.0, 1.0, d.spread),
            mix: held(self.mix, 0.0, 1.0, d.mix),
        }
    }
}

/// A voice's drift at `delay_ms` and `detune_cents` from its seeded rate: its depth (ms) and its
/// rate (Hz), the depth's steepest slope making exactly `detune_cents` flat.
fn drift(seeded_hz: f64, delay_ms: f32, detune_cents: f32) -> (f32, f32) {
    let slope = 1.0 - (-f64::from(detune_cents) / 1200.0).exp2();
    let room = f64::from(delay_ms - MIN_DELAY_MS) * 0.001;
    let depth = slope / (TAU * seeded_hz);
    let (depth, hz) = if depth <= room {
        (depth, seeded_hz)
    } else {
        (room, slope / (TAU * room))
    };
    #[allow(clippy::cast_possible_truncation)]
    let drift = ((depth * 1000.0) as f32, hz as f32);
    drift
}

/// `seed` stirred (SplitMix64's finaliser) before it seeds the xorshift: a small seed's first
/// draws would otherwise have empty top bits, and every seed's first voice the same rate.
fn mixed(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// One voice's seeded drift, drawn from `rng`: its rate (Hz) and where it starts (radians).
fn drawn(rng: &mut Rng) -> (f64, f64) {
    let unit = 0.5 * (f64::from(rng.next_bipolar()) + 1.0);
    let start = std::f64::consts::PI * (f64::from(rng.next_bipolar()) + 1.0);
    (RATE_LOW_HZ + (RATE_HIGH_HZ - RATE_LOW_HZ) * unit, start)
}

/// Voice `slot`'s place of `voices` across ±`spread`, −1 (left) … 1 (right).
fn place(slot: u8, voices: u8, spread: f32) -> f32 {
    if voices < 2 {
        0.0
    } else {
        spread * (2.0 * f32::from(slot) / f32::from(voices - 1) - 1.0)
    }
}

/// One voice: its seeded drift and where it is now.
#[derive(Clone, Copy, Debug)]
struct Voice {
    /// The drift's own rate, Hz, and where it starts, radians: both seeded.
    seeded_hz: f64,
    start: f64,
    phase: f64,
    rate_hz: Glide,
    delay_ms: Glide,
    depth_ms: Glide,
    pan: Glide,
    level: Glide,
    /// The tap's delay now and a sample before, in samples.
    delay: f64,
    last_delay: f64,
}

/// The delay line every voice reads, a power of two long.
#[derive(Clone, Debug)]
struct Line {
    buffer: Vec<f32>,
    mask: usize,
    /// Where the newest sample is.
    at: usize,
}

impl Line {
    fn new(samples: usize) -> Self {
        let len = (samples + 4).next_power_of_two().max(8);
        Self {
            buffer: vec![0.0; len],
            mask: len - 1,
            at: 0,
        }
    }

    /// The longest delay it can be read at, in samples.
    #[allow(clippy::cast_precision_loss)]
    fn longest(&self) -> f64 {
        (self.buffer.len() - 4) as f64
    }

    fn push(&mut self, x: f32) {
        self.at = (self.at + 1) & self.mask;
        self.buffer[self.at] = x;
    }

    /// The input `delay` samples before the newest (held to 1 … [`Line::longest`]), between
    /// samples by a Catmull–Rom cubic.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    fn read(&self, delay: f64) -> f32 {
        let len = self.buffer.len();
        let whole = (delay.floor() as usize).clamp(1, len - 4);
        let t = (delay - whole as f64).clamp(0.0, 1.0) as f32;
        let at = |back: usize| self.buffer[(self.at + len - back) & self.mask];
        // p1 is `whole` samples back, p2 one further; the read lies `t` of the way to p2.
        let (p0, p1, p2, p3) = (at(whole - 1), at(whole), at(whole + 1), at(whole + 2));
        p1 + 0.5
            * t
            * (p2 - p0
                + t * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3 + t * (3.0 * (p1 - p2) + p3 - p0)))
    }

    fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.at = 0;
    }
}

/// The doubler.
#[derive(Clone, Debug)]
pub struct Doubler {
    sample_rate: f32,
    /// Samples per millisecond, the drift's phase step per hertz, and the shortest tap.
    per_ms: f64,
    step: f64,
    shortest: f64,
    settings: DoublerSettings,
    line: Line,
    voices: [Voice; MAX_VOICES],
    mix: Glide,
}

impl Doubler {
    /// At `sample_rate`, at the default settings, its voices' drifts seeded by `seed` (the same
    /// seed, the same print). Allocates its delay line; any block length is taken as it comes.
    pub fn new(sample_rate: f32, _max_block: usize, seed: u64) -> Self {
        let settings = DoublerSettings::default();
        let mut rng = Rng::new(mixed(seed));
        let voices = [(); MAX_VOICES].map(|()| {
            let (seeded_hz, start) = drawn(&mut rng);
            Voice {
                seeded_hz,
                start,
                phase: start,
                rate_hz: Glide::new(0.0, sample_rate),
                delay_ms: Glide::new(0.0, sample_rate),
                depth_ms: Glide::new(0.0, sample_rate),
                pan: Glide::new(0.0, sample_rate),
                level: Glide::new(0.0, sample_rate),
                delay: 0.0,
                last_delay: 0.0,
            }
        });
        let mut doubler = Self {
            sample_rate,
            per_ms: 0.0,
            step: 0.0,
            shortest: 1.0,
            settings,
            line: Line::new(0),
            voices,
            mix: Glide::new(settings.mix, sample_rate),
        };
        doubler.set(&settings);
        doubler.set_sample_rate(sample_rate);
        doubler
    }

    /// Takes `settings` (clamped): everything glides there.
    pub fn set(&mut self, settings: &DoublerSettings) {
        let s = settings.clamped();
        self.settings = s;
        self.mix.set(s.mix);
        let level = 1.0 / f32::from(s.voices).sqrt();
        for (slot, v) in (0u8..).zip(&mut self.voices) {
            let (depth_ms, rate_hz) = drift(v.seeded_hz, s.delay_ms, s.detune_cents);
            v.delay_ms.set(s.delay_ms);
            v.depth_ms.set(depth_ms);
            v.rate_hz.set(rate_hz);
            if slot < s.voices {
                v.pan.set(place(slot, s.voices, s.spread));
                v.level.set(level);
            } else {
                // Fades out where it stands.
                v.level.set(0.0);
            }
        }
    }

    /// ⛔ **Its voices' drifts seeded again, by `seed`** — Wavelyne's own addition (its
    /// TASK-415), for a device whose seed arrives with the project after it was built. The
    /// same seed as [`Self::new`]'s draws the same voices. ⚠ **Never allocates**: each
    /// voice's rate and starting point are drawn again and its glides retargeted
    /// ([`Self::set`]); where each drift has got to is left alone, so nothing jumps.
    /// [`Processor::reset`] then starts each drift at its new place.
    pub fn reseed(&mut self, seed: u64) {
        let mut rng = Rng::new(mixed(seed));
        for v in &mut self.voices {
            (v.seeded_hz, v.start) = drawn(&mut rng);
        }
        let settings = self.settings;
        self.set(&settings);
    }

    /// Each voice now, for the card: its place (−1 left … 1 right), its pitch (cents off the
    /// part's, from its tap's movement over the last sample) and its delay (ms). The voices
    /// beyond the setting's count are all zeros.
    pub fn voice_states(&self) -> [(f32, f32, f32); MAX_VOICES] {
        let mut states = [(0.0, 0.0, 0.0); MAX_VOICES];
        for ((slot, v), state) in (0u8..).zip(&self.voices).zip(&mut states) {
            if slot < self.settings.voices {
                // How fast the tap lengthens, samples per sample, makes the pitch.
                let ratio = (1.0 - (v.delay - v.last_delay)).max(1.0 / 16.0);
                #[allow(clippy::cast_possible_truncation)]
                let reading = (
                    v.pan.value(),
                    (1200.0 * ratio.log2()) as f32,
                    (v.delay / self.per_ms) as f32,
                );
                *state = reading;
            }
        }
        states
    }

    /// One sample: the dry sound in place, the voices added.
    #[inline]
    fn tick(&mut self, l: &mut f32, r: &mut f32) {
        self.line.push(0.5 * (*l + *r));
        let longest = self.line.longest();
        let (mut wet_l, mut wet_r) = (0.0f32, 0.0f32);
        for v in &mut self.voices {
            v.phase += self.step * f64::from(v.rate_hz.next());
            if v.phase >= TAU {
                v.phase -= TAU;
            }
            let ms = f64::from(v.delay_ms.next()) + f64::from(v.depth_ms.next()) * v.phase.sin();
            v.last_delay = v.delay;
            v.delay = (ms * self.per_ms).clamp(self.shortest, longest);
            let pan = v.pan.next();
            let level = v.level.next();
            if level != 0.0 {
                let y = self.line.read(v.delay) * level;
                wet_l += y * (0.5 * (1.0 - pan)).sqrt();
                wet_r += y * (0.5 * (1.0 + pan)).sqrt();
            }
        }
        let mix = self.mix.next();
        if mix != 0.0 {
            *l += mix * wet_l;
            *r += mix * wet_r;
        }
    }

    /// Each tap where its drift now puts it, unmoving.
    fn place_taps(&mut self) {
        let longest = self.line.longest();
        for v in &mut self.voices {
            let ms = f64::from(v.delay_ms.value()) + f64::from(v.depth_ms.value()) * v.phase.sin();
            v.delay = (ms * self.per_ms).clamp(self.shortest, longest);
            v.last_delay = v.delay;
        }
    }
}

impl Processor for Doubler {
    /// Rebuilds the delay line (allocates) and resets.
    fn set_sample_rate(&mut self, sample_rate: f32) {
        let sample_rate = sample_rate.max(1.0);
        self.sample_rate = sample_rate;
        self.per_ms = f64::from(sample_rate) * 0.001;
        self.step = TAU / f64::from(sample_rate);
        // At least a sample: the cubic reads one sample newer than its tap.
        self.shortest = (f64::from(MIN_DELAY_MS) * self.per_ms).max(1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let longest = (MAX_DELAY_MS * 0.001 * sample_rate).ceil() as usize;
        self.line = Line::new(longest + 2);
        self.mix.set_sample_rate(sample_rate);
        for v in &mut self.voices {
            for glide in [
                &mut v.rate_hz,
                &mut v.delay_ms,
                &mut v.depth_ms,
                &mut v.pan,
                &mut v.level,
            ] {
                glide.set_sample_rate(sample_rate);
            }
        }
        self.reset();
    }

    /// Silence, as new: the line cleared, each drift back at its seeded start, every glide
    /// landed where it was set.
    fn reset(&mut self) {
        self.line.clear();
        self.mix.jump(self.mix.target());
        for v in &mut self.voices {
            v.phase = v.start;
            for glide in [
                &mut v.rate_hz,
                &mut v.delay_ms,
                &mut v.depth_ms,
                &mut v.pan,
                &mut v.level,
            ] {
                glide.jump(glide.target());
            }
        }
        self.place_taps();
    }

    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            self.tick(l, r);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    fn doubler_at(settings: DoublerSettings, seed: u64) -> Doubler {
        let mut d = Doubler::new(RATE, 512, seed);
        d.set(&settings);
        d.reset();
        d
    }

    /// In blocks of `block` samples.
    fn run(d: &mut Doubler, left: &mut [f32], right: &mut [f32], block: usize) {
        for (l, r) in left.chunks_mut(block).zip(right.chunks_mut(block)) {
            d.process(l, r);
        }
    }

    /// A 300 Hz tone with its first eight harmonics, falling as a sawtooth's (1/k), and a
    /// little seeded noise.
    #[allow(clippy::cast_possible_truncation)]
    fn tone(n: usize) -> Vec<f32> {
        let mut rng = Rng::new(5);
        (0..n)
            .map(|i| {
                let t = f64::from(i as u32) / f64::from(RATE);
                let saw: f64 = (1..=8)
                    .map(|k| (TAU * 300.0 * f64::from(k) * t).sin() / f64::from(k))
                    .sum();
                (0.25 * saw) as f32 + 0.001 * rng.next_bipolar()
            })
            .collect()
    }

    #[allow(clippy::cast_precision_loss)]
    fn rms(x: &[f32]) -> f64 {
        (x.iter().map(|&v| f64::from(v) * f64::from(v)).sum::<f64>() / x.len() as f64).sqrt()
    }

    #[test]
    fn a_mix_of_zero_is_bit_exact() {
        let mut d = doubler_at(
            DoublerSettings {
                mix: 0.0,
                ..DoublerSettings::default()
            },
            1,
        );
        let mut x = tone(9_600);
        x[11] = -0.0;
        let (mut l, mut r) = (x.clone(), x.clone());
        run(&mut d, &mut l, &mut r, 256);
        assert!(l.iter().zip(&x).all(|(a, b)| a.to_bits() == b.to_bits()));
        assert!(r.iter().zip(&x).all(|(a, b)| a.to_bits() == b.to_bits()));
    }

    #[test]
    fn the_same_seed_doubles_the_same_bits_whatever_the_blocks() {
        let s = DoublerSettings {
            voices: 4,
            detune_cents: 20.0,
            ..DoublerSettings::default()
        };
        let x = tone(48_000);
        let (mut a_l, mut a_r) = (x.clone(), x.clone());
        let (mut b_l, mut b_r) = (x.clone(), x.clone());
        run(&mut doubler_at(s, 7), &mut a_l, &mut a_r, 64);
        run(&mut doubler_at(s, 7), &mut b_l, &mut b_r, 1_000);
        assert!(a_l
            .iter()
            .zip(&b_l)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        assert!(a_r
            .iter()
            .zip(&b_r)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        // Another seed drifts otherwise.
        let (mut c_l, mut c_r) = (x.clone(), x);
        run(&mut doubler_at(s, 8), &mut c_l, &mut c_r, 64);
        assert_ne!(a_l, c_l);
    }

    /// ⛔ Wavelyne's TASK-415: a doubler built under one seed and reseeded is, once reset,
    /// the doubler built under the new seed — bit for bit.
    #[test]
    fn a_reseeded_doubler_is_the_one_that_seed_builds() {
        let s = DoublerSettings {
            voices: 4,
            detune_cents: 20.0,
            ..DoublerSettings::default()
        };
        let x = tone(24_000);
        let (mut a_l, mut a_r) = (x.clone(), x.clone());
        run(&mut doubler_at(s, 7), &mut a_l, &mut a_r, 128);

        let mut reseeded = doubler_at(s, 99);
        reseeded.reseed(7);
        assert_eq!(reseeded.settings, s.clamped());
        reseeded.reset();
        let (mut b_l, mut b_r) = (x.clone(), x.clone());
        run(&mut reseeded, &mut b_l, &mut b_r, 128);
        assert!(a_l
            .iter()
            .zip(&b_l)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        assert!(a_r
            .iter()
            .zip(&b_r)
            .all(|(a, b)| a.to_bits() == b.to_bits()));

        // ⚠ The presence half: the seed it was built under drifts otherwise.
        let (mut c_l, mut c_r) = (x.clone(), x);
        run(&mut doubler_at(s, 99), &mut c_l, &mut c_r, 128);
        assert_ne!(a_l, c_l);
    }

    #[test]
    fn folded_to_mono_it_loses_no_more_than_three_db() {
        let n = 48_000 * 5;
        let x = tone(n);
        let (mut l, mut r) = (x.clone(), x.clone());
        run(
            &mut doubler_at(DoublerSettings::default(), 3),
            &mut l,
            &mut r,
            512,
        );
        let tail = 24_000..n;
        let mono: Vec<f32> = l[tail.clone()]
            .iter()
            .zip(&r[tail.clone()])
            .map(|(a, b)| 0.5 * (a + b))
            .collect();
        let change_db = 20.0 * (rms(&mono) / rms(&x[tail])).log10();
        assert!(change_db >= -3.0, "{change_db} dB");
        // And it did double: the two sides differ.
        assert_ne!(l, r);
    }

    /// Each voice's pitch, measured from its delay's movement over each millisecond, stays
    /// within the detune (+1 cent) and reaches it.
    #[test]
    fn the_pitch_drift_stays_within_the_detune() {
        for (detune, delay) in [(8.0, 15.0), (30.0, 15.0), (30.0, 5.0)] {
            let s = DoublerSettings {
                detune_cents: detune,
                delay_ms: delay,
                ..DoublerSettings::default()
            };
            let mut d = doubler_at(s, 11);
            let ms = 48;
            let (mut l, mut r) = (vec![0.0; ms], vec![0.0; ms]);
            let mut last = d.voice_states();
            let mut widest = [0.0f32; 2];
            // Eleven seconds: past a whole cycle of the slowest drift (0.1 Hz).
            for _ in 0..11_000 {
                d.process(&mut l, &mut r);
                let now = d.voice_states();
                for ((voice, before), w) in now.iter().zip(&last).zip(&mut widest) {
                    // The delay in ms over 1 ms: its slope.
                    let slope = f64::from(voice.2 - before.2);
                    #[allow(clippy::cast_possible_truncation)]
                    let cents = (1200.0 * (1.0 - slope).log2()) as f32;
                    assert!(cents.abs() <= detune + 1.0, "{detune} cents: {cents}");
                    assert!(voice.1.abs() <= detune + 1.0);
                    assert!(voice.2 >= MIN_DELAY_MS && voice.2 <= 2.0 * delay);
                    *w = w.max(cents.abs());
                }
                assert_eq!(now[2], (0.0, 0.0, 0.0));
                assert_eq!(now[3], (0.0, 0.0, 0.0));
                last = now;
            }
            for w in widest {
                assert!(w >= detune - 1.0, "{detune} cents: reached only {w}");
            }
        }
    }

    #[test]
    fn the_voices_are_spread_evenly() {
        let d = doubler_at(
            DoublerSettings {
                voices: 3,
                spread: 0.6,
                ..DoublerSettings::default()
            },
            2,
        );
        let pans: Vec<f32> = d.voice_states().iter().map(|v| v.0).collect();
        assert_eq!(pans, vec![-0.6, 0.0, 0.6, 0.0]);
        let s = DoublerSettings {
            voices: 9,
            mix: f32::NAN,
            ..DoublerSettings::default()
        }
        .clamped();
        assert_eq!((s.voices, s.mix), (4, 0.5));
    }
}
