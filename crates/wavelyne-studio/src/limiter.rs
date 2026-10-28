//! The master's true-peak limiter (TASK-404, PRD FR-179): the last stage before the output, so
//! that no sample — and no point between samples, as BS.1770's 4× true-peak meter reads it —
//! goes over the ceiling.
//!
//! **The algorithm**, a stereo-linked look-ahead brickwall:
//!
//! 1. The input gain (`input_db`, glided) drives the sound into it.
//! 2. Each channel's true peak is read by the loudness meter's own 4× interpolator
//!    ([`TruePeak`]); the louder channel's gives the gain needed, `min(1, ceiling / peak)`, and
//!    both channels take it, so the image never moves.
//! 3. A sliding minimum holds that gain over the look-ahead, and over the interpolator's span on
//!    either side, so every sample a between-sample point is made of is turned down with it.
//! 4. The release lets the held gain back up (it falls at once).
//! 5. A moving average as long as the look-ahead less the interpolator's span smooths it: the
//!    gain falls in a straight line, and is down before the first sample around the peak comes
//!    out, never after.
//! 6. The sound, delayed by the look-ahead, is multiplied by that gain. A hard clamp at the
//!    ceiling ends the chain: a last resort the gain never needs (the tests hold it).
//!
//! The gain aims [`MARGIN_DB`] (0.02 dB) under the ceiling, for what a gain changing under the
//! interpolator's twelve taps adds between samples.
//!
//! **Auto release** (on by default): the release's coefficient is blended between those of a
//! quarter of `release_ms` (after a short peak) and twice it (when limiting is sustained) by how
//! much of the last half second the limiter spent limiting — quick to recover from a lone
//! transient, slow and smooth under a dense, loud passage.
//!
//! **Settings:** `input_db` 0…24 (0), `ceiling_db` −3…−0.1 dBTP (−1), `release_ms` 1…1000 (100),
//! `auto_release` (on). The input gain glides; the ceiling and the release are taken at the
//! block's edge (the gain they move is smoothed by the ramp and the release anyway).
//!
//! **Exact:** with `input_db` 0 and a signal whose true peak stays under the ceiling less the
//! margin, the output is the input delayed by its latency ([`Processor::latency`]), bit for bit.
//!
//! **Latency:** the look-ahead, 1.5 ms in whole samples (72 at 48 kHz, 66 at 44.1 kHz; never
//! under 11, the interpolator's span).

use crate::loudness::TruePeak;
use crate::util::{db_to_gain, flush, gain_to_db, held, time_coefficient, DelayLine, Glide};
use crate::Processor;

/// The look-ahead, ms.
const LOOK_AHEAD_MS: f32 = 1.5;
/// How far under the ceiling the gain aims, dB.
pub const MARGIN_DB: f32 = 0.02;
/// How many samples longer the look-ahead is than the ramp (10): the detector reads a stretch
/// [`TruePeak::DELAY`] samples late, a point between samples is made of the `DELAY − 1` samples
/// before the stretch too, and the ramp's last sample is the one it lands on (one less).
const SPAN: usize = 2 * TruePeak::DELAY - 2;
/// The deepest gain it applies (100 dB of reduction): the ramp's sum then stays exact.
const MIN_GAIN: f32 = 1e-5;
/// Auto release: the release's ends, as multiples of `release_ms`, and how long it remembers
/// limiting, ms.
const AUTO_FAST: f32 = 0.25;
const AUTO_SLOW: f32 = 2.0;
const SUSTAIN_MS: f32 = 500.0;

/// The limiter card's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase", default))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub struct LimiterSettings {
    /// The gain into it, 0…24 dB (0): how hard a master drives it.
    pub input_db: f32,
    /// The ceiling no sample or true peak goes over, −3…−0.1 dBTP (−1).
    pub ceiling_db: f32,
    /// The release, 1…1000 ms (100).
    pub release_ms: f32,
    /// The release follows the program (on).
    pub auto_release: bool,
}

impl Default for LimiterSettings {
    fn default() -> Self {
        Self {
            input_db: 0.0,
            ceiling_db: -1.0,
            release_ms: 100.0,
            auto_release: true,
        }
    }
}

impl LimiterSettings {
    /// Every field held to its range; one that is not a finite number is its default.
    pub fn clamped(self) -> Self {
        let d = Self::default();
        Self {
            input_db: held(self.input_db, 0.0, 24.0, d.input_db),
            ceiling_db: held(self.ceiling_db, -3.0, -0.1, d.ceiling_db),
            release_ms: held(self.release_ms, 1.0, 1000.0, d.release_ms),
            auto_release: self.auto_release,
        }
    }
}

/// The card's transfer line: a level in (dB) comes out raised by the input gain and held to the
/// ceiling.
pub fn curve_db(settings: &LimiterSettings, input_db: f32) -> f32 {
    let s = settings.clamped();
    (input_db + s.input_db).min(s.ceiling_db)
}

/// The look-ahead at `sample_rate`, in whole samples.
fn look_ahead(sample_rate: f32) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let samples = (LOOK_AHEAD_MS * 0.001 * sample_rate).round() as usize;
    samples.max(SPAN + 1)
}

/// The smallest of the last `span` values pushed: a monotonic queue in a ring sized at `new`.
#[derive(Clone, Debug)]
struct SlidingMin {
    /// (when pushed, value), the values rising from `head` (the smallest).
    slots: Vec<(usize, f32)>,
    head: usize,
    len: usize,
    now: usize,
}

impl SlidingMin {
    fn new(span: usize) -> Self {
        Self {
            slots: vec![(0, 1.0); span.max(1)],
            head: 0,
            len: 0,
            now: 0,
        }
    }

    fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
        self.now = 0;
    }

    /// `value` in; out, the smallest of the last `span` values (this one included).
    #[inline]
    fn push(&mut self, value: f32) -> f32 {
        let span = self.slots.len();
        // The oldest, if it has left the window (one a push at most).
        if self.len > 0 && self.now.wrapping_sub(self.slots[self.head].0) >= span {
            self.head = (self.head + 1) % span;
            self.len -= 1;
        }
        // Those no smaller than the newcomer can never be the smallest again.
        while self.len > 0 {
            let back = (self.head + self.len - 1) % span;
            if self.slots[back].1 < value {
                break;
            }
            self.len -= 1;
        }
        self.slots[(self.head + self.len) % span] = (self.now, value);
        self.len += 1;
        self.now = self.now.wrapping_add(1);
        self.slots[self.head].1
    }
}

/// The true-peak limiter: see the module's documentation.
#[derive(Clone, Debug)]
pub struct Limiter {
    sample_rate: f32,
    settings: LimiterSettings,
    /// The input gain, glided.
    input: Glide,
    /// The ceiling the clamp holds, and the level the gain aims at (the margin under it), linear.
    ceiling: f32,
    target: f32,
    /// The release's coefficient, and auto release's two ends.
    release: f32,
    fast: f32,
    slow: f32,
    /// How much of the last half second it spent limiting (0–1), and that memory's coefficient.
    sustain: f32,
    sustain_coefficient: f32,
    detectors: [TruePeak; 2],
    hold: SlidingMin,
    /// The held gain after the release.
    released: f32,
    /// The moving average: the last released gains, the newest's slot, their sum (exact: every
    /// gain is an `f32` at least [`MIN_GAIN`], so the `f64` sum never rounds).
    ramp: Vec<f32>,
    ramp_at: usize,
    ramp_sum: f64,
    delays: [DelayLine; 2],
    /// The last block's deepest reduction (dB, positive) and highest output sample (linear).
    reduction_db: f32,
    output_peak: f32,
}

impl Limiter {
    /// A limiter at `sample_rate` with the default settings. ⚠ Allocates: never on the audio
    /// thread. Nothing it holds depends on the block length, so `_max_block` is not needed.
    pub fn new(sample_rate: f32, _max_block: usize) -> Self {
        let rate = sample_rate.max(1.0);
        let latency = look_ahead(rate);
        let ramp = latency - SPAN;
        let mut limiter = Self {
            sample_rate: rate,
            settings: LimiterSettings::default(),
            input: Glide::new(1.0, rate),
            ceiling: 1.0,
            target: 1.0,
            release: 0.0,
            fast: 0.0,
            slow: 0.0,
            sustain: 0.0,
            sustain_coefficient: time_coefficient(SUSTAIN_MS, rate),
            detectors: [TruePeak::new(), TruePeak::new()],
            // A needed gain held from the first sample around its peak to the last.
            hold: SlidingMin::new(latency + 1),
            released: 1.0,
            ramp: vec![1.0; ramp],
            ramp_at: 0,
            #[allow(clippy::cast_precision_loss)]
            ramp_sum: ramp as f64,
            delays: [DelayLine::new(latency), DelayLine::new(latency)],
            reduction_db: 0.0,
            output_peak: 0.0,
        };
        limiter.set(&LimiterSettings::default());
        limiter
    }

    /// New settings: the input gain glides there; the ceiling and the release are taken now (at
    /// the block's edge).
    pub fn set(&mut self, settings: &LimiterSettings) {
        let s = settings.clamped();
        self.settings = s;
        self.input.set(db_to_gain(s.input_db));
        self.ceiling = db_to_gain(s.ceiling_db);
        self.target = db_to_gain(s.ceiling_db - MARGIN_DB);
        self.release = time_coefficient(s.release_ms, self.sample_rate);
        self.fast = time_coefficient(s.release_ms * AUTO_FAST, self.sample_rate);
        self.slow = time_coefficient(s.release_ms * AUTO_SLOW, self.sample_rate);
    }

    /// The deepest gain reduction of the last block, dB (positive; 0 when it did nothing).
    pub fn reduction_db(&self) -> f32 {
        self.reduction_db
    }

    /// The highest output sample of the last block, dBFS.
    pub fn output_peak_db(&self) -> f32 {
        gain_to_db(self.output_peak)
    }

    /// The gain for the sample the look-ahead lets out now, given the true peak just read.
    #[inline]
    fn gain(&mut self, peak: f32) -> f32 {
        let needed = if peak > self.target {
            self.target / peak
        } else {
            1.0
        };
        let held = self.hold.push(needed);
        let coefficient = if self.settings.auto_release {
            let limiting = if held < 1.0 { 1.0 } else { 0.0 };
            self.sustain = flush(limiting + (self.sustain - limiting) * self.sustain_coefficient);
            self.fast + (self.slow - self.fast) * self.sustain
        } else {
            self.release
        };
        let released = if held <= self.released {
            held
        } else {
            // Rising toward the held gain, landing on it once within a millionth.
            let risen = held + (self.released - held) * coefficient;
            if held - risen < 1e-6 {
                held
            } else {
                risen
            }
        };
        self.released = released.max(MIN_GAIN);
        let oldest = std::mem::replace(&mut self.ramp[self.ramp_at], self.released);
        self.ramp_sum += f64::from(self.released) - f64::from(oldest);
        self.ramp_at = (self.ramp_at + 1) % self.ramp.len();
        #[allow(clippy::cast_precision_loss)]
        let len = self.ramp.len() as f64;
        #[allow(clippy::cast_possible_truncation)]
        let gain = (self.ramp_sum / len) as f32;
        gain.min(1.0)
    }
}

impl Processor for Limiter {
    fn set_sample_rate(&mut self, sample_rate: f32) {
        let settings = self.settings;
        *self = Self::new(sample_rate, 0);
        self.set(&settings);
        self.input.jump(self.input.target());
    }

    fn reset(&mut self) {
        self.input.jump(self.input.target());
        self.sustain = 0.0;
        for d in &mut self.detectors {
            d.reset();
        }
        self.hold.clear();
        self.released = 1.0;
        self.ramp.fill(1.0);
        self.ramp_at = 0;
        #[allow(clippy::cast_precision_loss)]
        let sum = self.ramp.len() as f64;
        self.ramp_sum = sum;
        for d in &mut self.delays {
            d.clear();
        }
        self.reduction_db = 0.0;
        self.output_peak = 0.0;
    }

    fn latency(&self) -> usize {
        self.delays[0].len()
    }

    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        if left.is_empty() || right.is_empty() {
            return;
        }
        let (mut lowest, mut loudest) = (1.0f32, 0.0f32);
        let c = self.ceiling;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let drive = self.input.next();
            // A sample that is not a finite number goes in as silence.
            let a = if l.is_finite() { *l * drive } else { 0.0 };
            let b = if r.is_finite() { *r * drive } else { 0.0 };
            let peak = self.detectors[0].push(a).max(self.detectors[1].push(b));
            let g = self.gain(peak);
            let (da, db) = (self.delays[0].push(a), self.delays[1].push(b));
            let (ya, yb) = if g < 1.0 { (da * g, db * g) } else { (da, db) };
            *l = ya.clamp(-c, c);
            *r = yb.clamp(-c, c);
            lowest = lowest.min(g);
            loudest = loudest.max(l.abs()).max(r.abs());
        }
        self.reduction_db = 0.0 - gain_to_db(lowest);
        self.output_peak = loudest;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::Rng;
    use std::f64::consts::PI;

    const RATES: [f32; 2] = [44_100.0, 48_000.0];

    /// A limiter at `rate` with `settings`, standing at them (no glide in).
    fn limiter(rate: f32, settings: LimiterSettings) -> Limiter {
        let mut l = Limiter::new(rate, 512);
        l.set(&settings);
        l.reset();
        l
    }

    /// `input` (both channels) through `limiter` in blocks of `block`, followed by enough silence
    /// to let the look-ahead out.
    fn run(limiter: &mut Limiter, left: &[f32], right: &[f32], block: usize) -> [Vec<f32>; 2] {
        let pad = limiter.latency() + 16;
        let mut l: Vec<f32> = left.iter().copied().chain(vec![0.0; pad]).collect();
        let mut r: Vec<f32> = right.iter().copied().chain(vec![0.0; pad]).collect();
        for (a, b) in l.chunks_mut(block).zip(r.chunks_mut(block)) {
            limiter.process(a, b);
        }
        [l, r]
    }

    /// The highest true peak of both channels, dBTP, read to the last sample.
    fn true_peak_db(channels: &[Vec<f32>; 2]) -> f32 {
        let mut peak = 0f32;
        for c in channels {
            let mut tp = TruePeak::new();
            for &x in c.iter().chain(&[0.0; TruePeak::DELAY]) {
                peak = peak.max(tp.push(x));
            }
        }
        gain_to_db(peak)
    }

    fn sample_peak(channels: &[Vec<f32>; 2]) -> f32 {
        channels.iter().flatten().fold(0f32, |p, &x| p.max(x.abs()))
    }

    fn sine(rate: f32, hz: f64, amp: f64, phase: f64, seconds: f64) -> Vec<f32> {
        let r = f64::from(rate);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = (seconds * r) as usize;
        (0..n)
            .map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let x = amp * (2.0 * PI * hz * i as f64 / r + phase).sin();
                #[allow(clippy::cast_possible_truncation)]
                let x = x as f32;
                x
            })
            .collect()
    }

    /// Square-wave bursts at `hz`: 30 ms at each amplitude, 30 ms of silence after each.
    fn square_bursts(rate: f32, hz: f64, amps: &[f32]) -> Vec<f32> {
        let mut out = Vec::new();
        for &amp in amps {
            for x in sine(rate, hz, 1.0, 0.0, 0.03) {
                out.push(if x >= 0.0 { amp } else { -amp });
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let gap = (0.03 * rate) as usize;
            out.resize(out.len() + gap, 0.0);
        }
        out
    }

    #[test]
    fn its_latency_is_the_look_ahead_in_whole_samples() {
        assert_eq!(Limiter::new(48_000.0, 512).latency(), 72);
        assert_eq!(Limiter::new(44_100.0, 512).latency(), 66);
        assert_eq!(Limiter::new(8_000.0, 512).latency(), 12);
        assert_eq!(Limiter::new(1_000.0, 512).latency(), SPAN + 1);
    }

    #[test]
    fn a_quiet_signal_comes_out_bit_for_bit_after_the_latency() {
        for rate in RATES {
            // Its true peak is at most 0.25 times the interpolator's summed taps (under 1.9): far
            // under the −1 dB ceiling.
            let mut rng = Rng::new(11);
            let left: Vec<f32> = (0..48_000).map(|_| 0.25 * rng.next_bipolar()).collect();
            let right: Vec<f32> = (0..48_000).map(|_| 0.25 * rng.next_bipolar()).collect();
            let mut lim = limiter(rate, LimiterSettings::default());
            let d = lim.latency();
            let out = run(&mut lim, &left, &right, 37);
            for (input, output) in [(&left, &out[0]), (&right, &out[1])] {
                for (n, y) in output.iter().enumerate() {
                    let want = if n < d {
                        0.0
                    } else {
                        input.get(n - d).copied().unwrap_or(0.0)
                    };
                    assert_eq!(y.to_bits(), want.to_bits(), "{rate} Hz, sample {n}");
                }
            }
            assert_eq!(lim.reduction_db(), 0.0);
        }
    }

    #[test]
    fn square_bursts_driven_12_db_in_never_pass_the_ceiling() {
        for rate in RATES {
            for hz in [1000.0, 997.0, 100.0] {
                let s = square_bursts(rate, hz, &[0.5, 1.0, 0.25, 0.5]);
                for ceiling_db in [-0.1, -1.0, -3.0] {
                    for (release_ms, auto_release) in [(100.0, true), (1.0, false)] {
                        let settings = LimiterSettings {
                            input_db: 12.0,
                            ceiling_db,
                            release_ms,
                            auto_release,
                        };
                        let mut lim = limiter(rate, settings);
                        let out = run(&mut lim, &s, &s, 512);
                        let tp = true_peak_db(&out);
                        assert!(
                            tp <= ceiling_db + 0.05,
                            "{rate} Hz, {hz} Hz square, ceiling {ceiling_db}, release \
                             {release_ms} ({auto_release}): {tp} dBTP"
                        );
                        assert!(sample_peak(&out) <= db_to_gain(ceiling_db));
                        assert!(tp > ceiling_db - 0.5, "it limits, not mutes: {tp}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_near_quarter_rate_sine_driven_12_db_in_never_passes_the_ceiling() {
        for rate in RATES {
            // Sampled off its crests, its true peak above its sample peak.
            let s = sine(rate, 0.249 * f64::from(rate), 0.5, PI / 4.0, 0.25);
            let input = [s.clone(), s.clone()];
            assert!(true_peak_db(&input) > -6.1);
            for ceiling_db in [-0.1, -1.0, -3.0] {
                let settings = LimiterSettings {
                    input_db: 12.0,
                    ceiling_db,
                    ..LimiterSettings::default()
                };
                let mut lim = limiter(rate, settings);
                let out = run(&mut lim, &s, &s, 256);
                let tp = true_peak_db(&out);
                assert!(
                    tp <= ceiling_db + 0.05,
                    "{rate} Hz, ceiling {ceiling_db}: {tp}"
                );
                assert!(sample_peak(&out) <= db_to_gain(ceiling_db));
            }
        }
    }

    #[test]
    fn the_reduction_reading_is_the_reduction_applied() {
        for rate in RATES {
            // A 1 kHz sine at −6 dBFS driven 12 dB in: about 7 dB over a −1 dB ceiling.
            let s = sine(rate, 1000.0, 0.5, 0.0, 0.5);
            let settings = LimiterSettings {
                input_db: 12.0,
                ..LimiterSettings::default()
            };
            let mut lim = limiter(rate, settings);
            let d = lim.latency();
            let (mut l, mut r) = (s.clone(), s.clone());
            for (a, b) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
                lim.process(a, b);
            }
            let over = 20.0 * 0.5f32.log10() + 12.0 + 1.0;
            let reduction = lim.reduction_db();
            assert!(
                (reduction - over).abs() < 0.1,
                "{rate} Hz: {reduction} against {over}"
            );
            let peak = lim.output_peak_db();
            assert!(peak <= -1.0 && peak > -1.1, "{rate} Hz: {peak}");
            // The output is the input, delayed by the latency, times that gain.
            let g = db_to_gain(-reduction) * db_to_gain(12.0);
            for n in l.len() - 1000..l.len() {
                let want = s[n - d] * g;
                assert!((l[n] - want).abs() < 1e-4, "{rate} Hz, sample {n}");
            }
        }
    }

    #[test]
    fn any_block_lengths_give_the_same_bits() {
        let mut rng = Rng::new(5);
        let s: Vec<f32> = (0..30_000)
            .map(|i| {
                let burst = if (i / 3000) % 2 == 0 { 1.5 } else { 0.1 };
                burst * rng.next_bipolar()
            })
            .collect();
        let settings = LimiterSettings {
            input_db: 6.0,
            release_ms: 20.0,
            ..LimiterSettings::default()
        };
        let whole = run(&mut limiter(48_000.0, settings), &s, &s, 30_000);
        for block in [1, 63, 512] {
            assert_eq!(run(&mut limiter(48_000.0, settings), &s, &s, block), whole);
        }
        // Nothing to do changes nothing; a reset forgets everything.
        let mut lim = limiter(48_000.0, settings);
        lim.process(&mut [], &mut []);
        let _ = run(&mut lim, &s, &s, 512);
        lim.reset();
        assert_eq!(run(&mut lim, &s, &s, 512), whole);
    }

    #[test]
    fn the_curve_is_the_input_raised_and_held_to_the_ceiling() {
        let d = LimiterSettings::default();
        assert_eq!(curve_db(&d, -20.0), -20.0);
        assert_eq!(curve_db(&d, 0.0), -1.0);
        let hot = LimiterSettings {
            input_db: 6.0,
            ceiling_db: -0.3,
            ..d
        };
        assert_eq!(curve_db(&hot, -10.0), -4.0);
        assert_eq!(curve_db(&hot, -3.0), -0.3);
        assert_eq!(curve_db(&hot, 0.0), -0.3);
    }

    #[test]
    fn settings_are_held_to_their_ranges() {
        let wild = LimiterSettings {
            input_db: 40.0,
            ceiling_db: 0.0,
            release_ms: 0.0,
            auto_release: false,
        }
        .clamped();
        assert_eq!(
            wild,
            LimiterSettings {
                input_db: 24.0,
                ceiling_db: -0.1,
                release_ms: 1.0,
                auto_release: false,
            }
        );
        let nan = LimiterSettings {
            input_db: f32::NAN,
            ceiling_db: f32::INFINITY,
            release_ms: f32::NAN,
            auto_release: true,
        };
        assert_eq!(nan.clamped(), LimiterSettings::default());
    }
}
