//! Stereo width (TASK-400, FR-175): a strip's side turned down to mono or up past the original,
//! and its low end made mono.
//!
//! **The algorithm.** The mid and side of the stereo pair, `m = (l + r) / 2` and
//! `s = (l − r) / 2`; the side scaled by the width, `l' = m + w·s`, `r' = m − w·s`. With *bass
//! mono* on, the side first loses what lies below `bass_hz`: a fourth-order Linkwitz–Riley
//! high-pass (two Butterworth sections, the high band of the crossover whose two bands sum
//! flat) on the side alone. The mid is never touched, so the mono sum `(l' + r') / 2 = m` is
//! the input's own at every setting; the side keeps its level above the corner (−0.03 dB at
//! four times it) and loses 38 dB a corner's third below it.
//!
//! **Settings.** `width` 0 … 4 (0 mono, 1 the input's own, 2 the side doubled, 4 four times it),
//! `bass_mono` on or off, `bass_hz` 20 Hz … 22 kHz (Handscore's card offered 40 … 300; Wavelyne's
//! TASK-411 made this the core of `Wavelyne Utility`, whose *Mono Below* reached 20 … 400, and
//! M12's TASK-633 took both to a mastering imager's: 400 % and a fold anywhere in the band). ⚠ A
//! corner at or above 0.45 of the rate is designed at 0.45 of it — the fold then takes all but the
//! last sliver of the side, as a corner at the top of the band means. The width and the corner
//! glide; turning bass mono on or off cross-fades the filtered side in over the same glide, so
//! nothing clicks.
//!
//! **Bypass:** a width of exactly 1 with bass mono off passes the input bit for bit (the
//! arithmetic is skipped). A width of 0 gives two identical channels.
//!
//! **Reading:** [`Width::correlation`], the output's correlation over about 300 ms for the card's
//! meter. **Latency:** none.

use std::f32::consts::FRAC_1_SQRT_2;

use crate::biquad::{Design, Shape, State};
use crate::util::{held, time_coefficient, Glide};
use crate::Processor;

/// How often the bass corner's filter is redesigned while its frequency glides, in samples.
const SUB_BLOCK: usize = 32;

/// The correlation meter's averaging time, ms.
const METER_MS: f32 = 300.0;

/// Below this mean power (both channels together, about −100 dBFS) the meter reads silence.
const METER_SILENCE: f64 = 1e-10;

/// The widest the width goes: the side four times over (400 %).
pub const WIDEST: f32 = 4.0;
/// The mono corner's lowest, Hz.
pub const LOWEST_CORNER: f32 = 20.0;
/// The mono corner's highest, Hz (the top of the band).
pub const HIGHEST_CORNER: f32 = 22_000.0;
/// ⛔ The highest a corner is DESIGNED at, as a share of the rate: above it a corner is designed
/// here, so a fold set at the top of the band never asks for a filter past Nyquist.
const DESIGN_CEILING: f32 = 0.45;

/// A strip's stereo width.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase", default))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub struct WidthSettings {
    /// The side's level, 0 … 4: 0 mono, 1 the input's own (100 %), 2 twice the side (200 %), 4
    /// four times it (400 %).
    pub width: f32,
    /// Whether the side below `bass_hz` is taken away (the low end mono).
    pub bass_mono: bool,
    /// Where the low end turns mono, 20 Hz … 22 kHz.
    pub bass_hz: f32,
}

impl Default for WidthSettings {
    fn default() -> Self {
        Self {
            width: 1.0,
            bass_mono: false,
            bass_hz: 120.0,
        }
    }
}

impl WidthSettings {
    /// Every field held to its range; what is not a finite number is its default.
    pub fn clamped(self) -> Self {
        let d = Self::default();
        Self {
            width: held(self.width, 0.0, WIDEST, d.width),
            bass_mono: self.bass_mono,
            bass_hz: held(self.bass_hz, LOWEST_CORNER, HIGHEST_CORNER, d.bass_hz),
        }
    }
}

/// The stereo width processor.
#[derive(Clone, Debug)]
pub struct Width {
    sample_rate: f32,
    width: Glide,
    /// How much of the side's low end is taken away: 0 (bass mono off) … 1 (on).
    bass: Glide,
    bass_hz: Glide,
    /// The corner the high-pass was last designed at.
    designed_hz: f32,
    high_pass: Design,
    sections: [State; 2],
    /// The meter's running means of `l·r`, `l²` and `r²`, and its step (`1 − coefficient`).
    lr: f64,
    ll: f64,
    rr: f64,
    meter_step: f64,
}

impl Width {
    /// At `sample_rate`, at the default settings (bypass). Allocates nothing: any block length
    /// is taken as it comes.
    pub fn new(sample_rate: f32, _max_block: usize) -> Self {
        let d = WidthSettings::default();
        let mut width = Self {
            sample_rate,
            width: Glide::new(d.width, sample_rate),
            bass: Glide::new(0.0, sample_rate),
            bass_hz: Glide::new(d.bass_hz, sample_rate),
            designed_hz: f32::NAN,
            high_pass: Design::IDENTITY,
            sections: [State::default(); 2],
            lr: 0.0,
            ll: 0.0,
            rr: 0.0,
            meter_step: 0.0,
        };
        width.set_sample_rate(sample_rate);
        width
    }

    /// Takes `settings` (clamped): the width and the corner glide, bass mono cross-fades.
    pub fn set(&mut self, settings: &WidthSettings) {
        let s = settings.clamped();
        self.width.set(s.width);
        self.bass.set(if s.bass_mono { 1.0 } else { 0.0 });
        self.bass_hz.set(s.bass_hz);
    }

    /// The output's correlation over about the last 300 ms, −1 … 1: Pearson's coefficient of
    /// the two channels (without a mean taken away: audio has none), `⟨l·r⟩ / √(⟨l²⟩·⟨r²⟩)`.
    /// 1 for mono and for silence (under about −100 dBFS), 0 for a sound on one side alone or
    /// two unrelated ones, −1 for one channel the other upside down.
    pub fn correlation(&self) -> f32 {
        if self.ll + self.rr < METER_SILENCE {
            return 1.0;
        }
        let r = self.lr / (self.ll * self.rr).sqrt().max(f64::MIN_POSITIVE);
        #[allow(clippy::cast_possible_truncation)]
        let r = r.clamp(-1.0, 1.0) as f32;
        r
    }

    /// Bypassed: the width landed on exactly 1 and the bass mono off and landed — so
    /// [`Processor::process`] hands the block back bit for bit (`Wavelyne Utility` skips the
    /// stage altogether then, so its `f64` lanes are never narrowed).
    pub fn bypassed(&self) -> bool {
        !self.width.moving()
            && self.width.value() == 1.0
            && !self.bass.moving()
            && self.bass.value() == 0.0
    }

    /// One sub-block (at most [`SUB_BLOCK`] samples).
    fn run(&mut self, left: &mut [f32], right: &mut [f32]) {
        if !self.bass.moving() && self.bass.value() == 0.0 {
            // The low end's filter is not heard: it starts afresh, at its corner, when next on.
            self.bass_hz.jump(self.bass_hz.target());
            self.sections = [State::default(); 2];
        }
        if self.bypassed() {
            return;
        }
        if self.bass_hz.value() != self.designed_hz {
            self.designed_hz = self.bass_hz.value();
            self.high_pass = Design::new(
                Shape::HighPass,
                self.designed_hz.min(DESIGN_CEILING * self.sample_rate),
                FRAC_1_SQRT_2,
                0.0,
                self.sample_rate,
            );
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let width = self.width.next();
            let bass = self.bass.next();
            self.bass_hz.next();
            let mid = 0.5 * (*l + *r);
            let mut side = 0.5 * (*l - *r);
            if bass > 0.0 {
                let d = &self.high_pass;
                let [first, second] = &mut self.sections;
                let high = second.run(d, first.run(d, side));
                side += bass * (high - side);
            }
            side *= width;
            *l = mid + side;
            *r = mid - side;
        }
    }

    /// The correlation meter follows the output.
    fn meter(&mut self, left: &[f32], right: &[f32]) {
        let k = self.meter_step;
        for (&l, &r) in left.iter().zip(right) {
            let (l, r) = (f64::from(l), f64::from(r));
            self.lr += (l * r - self.lr) * k;
            self.ll += (l * l - self.ll) * k;
            self.rr += (r * r - self.rr) * k;
        }
        // Long silence must not decay the means into the subnormal numbers.
        for mean in [&mut self.lr, &mut self.ll, &mut self.rr] {
            if mean.abs() < 1e-30 {
                *mean = 0.0;
            }
        }
    }
}

impl Processor for Width {
    fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.width.set_sample_rate(sample_rate);
        self.bass.set_sample_rate(sample_rate);
        self.bass_hz.set_sample_rate(sample_rate);
        self.meter_step = 1.0 - f64::from(time_coefficient(METER_MS, sample_rate));
        self.designed_hz = f32::NAN;
        self.reset();
    }

    /// Silence, as new; every glide lands where it was set.
    fn reset(&mut self) {
        self.width.jump(self.width.target());
        self.bass.jump(self.bass.target());
        self.bass_hz.jump(self.bass_hz.target());
        self.sections = [State::default(); 2];
        self.lr = 0.0;
        self.ll = 0.0;
        self.rr = 0.0;
    }

    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        let n = left.len().min(right.len());
        let (left, right) = (&mut left[..n], &mut right[..n]);
        for (l, r) in left.chunks_mut(SUB_BLOCK).zip(right.chunks_mut(SUB_BLOCK)) {
            self.run(l, r);
            self.meter(l, r);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::Rng;
    use std::f32::consts::TAU;

    const RATE: f32 = 48_000.0;

    fn noise(seed: u64, n: usize) -> Vec<f32> {
        let mut rng = Rng::new(seed);
        (0..n).map(|_| 0.5 * rng.next_bipolar()).collect()
    }

    #[allow(clippy::cast_precision_loss)]
    fn sine(hz: f32, phase: f32, amplitude: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| amplitude * (TAU * hz * i as f32 / RATE + phase).sin())
            .collect()
    }

    fn width_at(settings: WidthSettings) -> Width {
        let mut w = Width::new(RATE, 512);
        w.set(&settings);
        w.reset();
        w
    }

    /// In blocks of an uneven length, as a host might.
    fn run(w: &mut Width, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.chunks_mut(300).zip(right.chunks_mut(300)) {
            w.process(l, r);
        }
    }

    #[allow(clippy::cast_precision_loss)]
    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    fn side(left: &[f32], right: &[f32]) -> Vec<f32> {
        left.iter().zip(right).map(|(l, r)| 0.5 * (l - r)).collect()
    }

    #[test]
    fn a_width_of_one_without_bass_mono_is_bit_exact() {
        let mut w = width_at(WidthSettings::default());
        let (mut l0, r0) = (noise(1, 4_800), noise(2, 4_800));
        l0[7] = -0.0;
        let (mut l, mut r) = (l0.clone(), r0.clone());
        run(&mut w, &mut l, &mut r);
        assert!(l.iter().zip(&l0).all(|(a, b)| a.to_bits() == b.to_bits()));
        assert!(r.iter().zip(&r0).all(|(a, b)| a.to_bits() == b.to_bits()));
    }

    /// ⛔ **M12's TASK-633: the two new ends** — 400 % is the side four times over with the mid
    /// untouched, and a fold set high in the band (2 kHz, and 22 kHz at 44.1 kHz, designed below
    /// Nyquist) takes the side away beneath it, finite at every corner.
    #[test]
    fn four_hundred_percent_and_a_fold_anywhere_in_the_band() {
        let (l0, r0) = (noise(11, 9_600), noise(12, 9_600));
        let mut w = width_at(WidthSettings {
            width: WIDEST,
            ..WidthSettings::default()
        });
        let (mut l, mut r) = (l0.clone(), r0.clone());
        run(&mut w, &mut l, &mut r);
        for i in 0..l.len() {
            let (m, s) = (0.5 * (l0[i] + r0[i]), 0.5 * (l0[i] - r0[i]));
            assert!((l[i] - (m + 4.0 * s)).abs() < 1e-5, "left at {i}");
            assert!((r[i] - (m - 4.0 * s)).abs() < 1e-5, "right at {i}");
        }
        // A 500 Hz side under a 2 kHz fold: two octaves down, gone (LR4: 48 dB/oct).
        let tone = sine(500.0, 0.0, 0.5, 24_000);
        let flipped: Vec<f32> = tone.iter().map(|v| -v).collect();
        let mut w = width_at(WidthSettings {
            bass_mono: true,
            bass_hz: 2_000.0,
            ..WidthSettings::default()
        });
        let (mut l, mut r) = (tone.clone(), flipped);
        run(&mut w, &mut l, &mut r);
        let left = rms(&side(&l, &r)[12_000..]) / rms(&tone[12_000..]);
        assert!(left < 0.01, "the side under the fold kept {left}");
        // The top of the band at 44.1 kHz: designed at 0.45 of the rate, finite, the side gone.
        let mut w = Width::new(44_100.0, 512);
        w.set(&WidthSettings {
            bass_mono: true,
            bass_hz: HIGHEST_CORNER,
            ..WidthSettings::default()
        });
        w.reset();
        let (l0, r0) = (noise(13, 9_600), noise(14, 9_600));
        let (mut l, mut r) = (l0.clone(), r0.clone());
        run(&mut w, &mut l, &mut r);
        assert!(l.iter().chain(&r).all(|v| v.is_finite()));
        // ⚠ White noise's side keeps only what lies over 19.8 kHz: about a quarter of its RMS.
        let kept = rms(&side(&l[4_800..], &r[4_800..])) / rms(&side(&l0[4_800..], &r0[4_800..]));
        assert!(kept < 0.4, "a fold at the top kept {kept:.3} of the side");
        // And the mid, as at every setting, the input's own.
        for i in 0..l.len() {
            assert!(
                ((l[i] + r[i]) - (l0[i] + r0[i])).abs() < 1e-5,
                "the mono sum at {i}"
            );
        }
    }

    #[test]
    fn a_width_of_zero_gives_two_identical_channels() {
        let mut w = width_at(WidthSettings {
            width: 0.0,
            ..WidthSettings::default()
        });
        let (mut l, mut r) = (noise(3, 4_800), noise(4, 4_800));
        run(&mut w, &mut l, &mut r);
        assert_eq!(l, r);
        assert!(rms(&l) > 0.1);
    }

    #[test]
    fn bass_mono_takes_the_side_below_its_corner_and_keeps_it_above() {
        let settings = WidthSettings {
            bass_mono: true,
            bass_hz: 120.0,
            ..WidthSettings::default()
        };
        let n = 96_000;
        let tail = n / 2..n;

        // 40 Hz: a mono part plus a part in anti-phase a quarter-cycle off it, so the two
        // channels are uncorrelated (0) going in. The side is the Linkwitz–Riley high-pass's
        // −38 dB down; what is left is the mono part on both sides, correlating 1.
        let mono = sine(40.0, 0.0, 0.4, n);
        let anti = sine(40.0, TAU / 4.0, 0.4, n);
        let mut l: Vec<f32> = mono.iter().zip(&anti).map(|(m, a)| m + a).collect();
        let mut r: Vec<f32> = mono.iter().zip(&anti).map(|(m, a)| m - a).collect();
        let side_in = rms(&side(&l[tail.clone()], &r[tail.clone()]));
        let mut w = width_at(settings);
        run(&mut w, &mut l, &mut r);
        let side_out = rms(&side(&l[tail.clone()], &r[tail.clone()]));
        assert!(20.0 * (side_out / side_in).log10() < -30.0);
        assert!(w.correlation() > 0.99, "{}", w.correlation());

        // 2 kHz in pure anti-phase keeps its side within 0.5 dB.
        let anti = sine(2_000.0, 0.0, 0.5, n);
        let (mut l, mut r) = (anti.clone(), anti.iter().map(|a| -a).collect::<Vec<_>>());
        let side_in = rms(&side(&l[tail.clone()], &r[tail.clone()]));
        let mut w = width_at(settings);
        run(&mut w, &mut l, &mut r);
        let side_out = rms(&side(&l[tail.clone()], &r[tail]));
        assert!((20.0 * (side_out / side_in).log10()).abs() < 0.5);
    }

    #[test]
    fn the_meter_reads_one_for_identical_channels_and_minus_one_for_anti_phase() {
        let n = 48_000;
        let x = sine(1_000.0, 0.0, 0.5, n);

        let mut w = width_at(WidthSettings::default());
        let (mut l, mut r) = (x.clone(), x.clone());
        run(&mut w, &mut l, &mut r);
        assert!((w.correlation() - 1.0).abs() < 0.02);

        let mut w = width_at(WidthSettings::default());
        let (mut l, mut r) = (x.clone(), x.iter().map(|v| -v).collect::<Vec<_>>());
        run(&mut w, &mut l, &mut r);
        assert!((w.correlation() + 1.0).abs() < 0.02);

        let w = width_at(WidthSettings::default());
        assert_eq!(w.correlation(), 1.0, "silence reads 1");
    }

    #[test]
    fn settings_are_held_to_their_ranges() {
        let s = WidthSettings {
            width: 9.0,
            bass_mono: true,
            bass_hz: f32::NAN,
        }
        .clamped();
        assert_eq!(s.width, WIDEST);
        assert_eq!(s.bass_hz, 120.0);
    }
}
