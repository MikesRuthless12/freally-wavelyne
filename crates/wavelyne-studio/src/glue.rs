//! The glue compressor (TASK-399, FR-174): a bus compressor in the manner of the classic
//! console's — stereo-linked, feed-forward, a VCA's clean gain — that holds a mix together
//! rather than squashing it.
//!
//! **The algorithm**, per sample:
//!
//! 1. **The detector**: the louder of the two channels, `max(|l|, |r|)`, after the optional side
//!    high-pass (second order, Q 0.707; at 20 Hz it is off), so a mix's lows need not drive the
//!    compression. One detector for both channels: the stereo image never moves.
//! 2. **The gain computer** ([`curve_db`]), in dB: under the threshold nothing; above it, the
//!    overshoot divided by the ratio; between, a 2 dB soft knee (the quadratic that joins the two
//!    with no corner, from 1 dB under the threshold to 1 dB over it).
//! 3. **The ballistics**, on the gain reduction in dB: it rises at the attack's rate and falls
//!    at the release's ([`crate::util::Ballistics`]: each time closes `1 − 1/e` of the gap).
//! 4. **The gain**: the makeup less the reduction, applied to both channels, and blended with
//!    the dry sound as `dry + (wet − dry) · mix`.
//!
//! **Auto release** is program-dependent, a dual release. The reduction is the larger of two
//! envelopes: the fast one (the chosen attack, released over 0.1 s) and a slow one that follows
//! the fast one, charging over 0.5 s and letting go over 1.2 s. A transient — a hit far shorter
//! than half a second — barely charges the slow envelope, so the gain recovers in about a tenth
//! of a second; compression held for a second or more charges it fully, and the gain then comes
//! back over 1.2 s, so a held passage never pumps.
//!
//! **Settings** ([`GlueSettings`]): threshold −40…0 dB (−10); ratio 1.5, 2, 4 or 10 to 1 (2);
//! attack 0.1, 0.3, 1, 3, 10 or 30 ms (10); release 0.1, 0.3, 0.6 or 1.2 s, or Auto (Auto);
//! makeup 0…24 dB (0); mix 0…1 (1); side high-pass 20…500 Hz (20, off). The threshold, the
//! makeup and the mix glide per sample; the side high-pass glides and is retaken every 32
//! samples; the ratio, the attack and the release are taken at the next block.
//!
//! **Bypass is exact.** Under the knee (1 dB below the threshold) with no makeup, the gain is
//! exactly 1 and the sound passes bit for bit; at mix 0 it passes bit for bit however hard the
//! detector works. A sample that is not a finite number stays one (that sample only): the
//! detector takes it as silence, so nothing in the compressor is poisoned.
//!
//! **Latency:** none (no look-ahead).

use crate::biquad::{Design, Shape, Stereo};
use crate::util::{db_to_gain, gain_to_db, held, Ballistics, Glide};
use crate::Processor;

/// The soft knee's width, dB, centred on the threshold.
pub const KNEE_DB: f32 = 2.0;
/// The side high-pass is retaken every this many samples, counted from the last reset whatever
/// the blocks.
const SUB: usize = 32;
/// [`SUB`] as a rate's divisor: the side high-pass glides at the rate it is retaken.
#[allow(clippy::cast_precision_loss)]
const SUB_RATE: f32 = SUB as f32;
/// At or under this the side high-pass is off.
const SIDE_OFF_HZ: f32 = 20.0;
/// The side high-pass's Q.
const SIDE_Q: f32 = std::f32::consts::FRAC_1_SQRT_2;
/// Auto release: the fast envelope's release, and the slow envelope's charge and release, ms.
const AUTO_FAST_MS: f32 = 100.0;
const AUTO_SLOW_ATTACK_MS: f32 = 500.0;
const AUTO_SLOW_RELEASE_MS: f32 = 1_200.0;

/// The ratio, in the classic bus compressor's four steps.
///
/// ⚠ A variant with an underscore names itself (`serde(rename)`): serde's camelCase keeps the
/// underscore (`r1_5`), ts-rs's drops it (`r15`), and the page must send what serde reads. The
/// same holds for [`GlueAttack`] and [`GlueRelease`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub enum GlueRatio {
    /// 1.5 : 1.
    #[cfg_attr(feature = "model", serde(rename = "r1_5"))]
    R1_5,
    /// 2 : 1.
    #[default]
    R2,
    /// 4 : 1.
    R4,
    /// 10 : 1.
    R10,
}

impl GlueRatio {
    /// The ratio as a number (`n` for `n : 1`).
    pub fn ratio(self) -> f32 {
        match self {
            Self::R1_5 => 1.5,
            Self::R2 => 2.0,
            Self::R4 => 4.0,
            Self::R10 => 10.0,
        }
    }
}

/// The attack, in the classic bus compressor's six steps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub enum GlueAttack {
    /// 0.1 ms.
    #[cfg_attr(feature = "model", serde(rename = "ms0_1"))]
    Ms0_1,
    /// 0.3 ms.
    #[cfg_attr(feature = "model", serde(rename = "ms0_3"))]
    Ms0_3,
    /// 1 ms.
    Ms1,
    /// 3 ms.
    Ms3,
    /// 10 ms.
    #[default]
    Ms10,
    /// 30 ms.
    Ms30,
}

impl GlueAttack {
    /// The attack time, ms.
    pub fn ms(self) -> f32 {
        match self {
            Self::Ms0_1 => 0.1,
            Self::Ms0_3 => 0.3,
            Self::Ms1 => 1.0,
            Self::Ms3 => 3.0,
            Self::Ms10 => 10.0,
            Self::Ms30 => 30.0,
        }
    }
}

/// The release, in the classic bus compressor's five steps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub enum GlueRelease {
    /// 0.1 s.
    #[cfg_attr(feature = "model", serde(rename = "s0_1"))]
    S0_1,
    /// 0.3 s.
    #[cfg_attr(feature = "model", serde(rename = "s0_3"))]
    S0_3,
    /// 0.6 s.
    #[cfg_attr(feature = "model", serde(rename = "s0_6"))]
    S0_6,
    /// 1.2 s.
    #[cfg_attr(feature = "model", serde(rename = "s1_2"))]
    S1_2,
    /// Program-dependent: 0.1 s after a transient, 1.2 s after held compression.
    #[default]
    Auto,
}

impl GlueRelease {
    /// The release time, ms; `None` for Auto.
    pub fn ms(self) -> Option<f32> {
        match self {
            Self::S0_1 => Some(100.0),
            Self::S0_3 => Some(300.0),
            Self::S0_6 => Some(600.0),
            Self::S1_2 => Some(1_200.0),
            Self::Auto => None,
        }
    }
}

/// A glue compressor card's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase", default))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub struct GlueSettings {
    /// Where the compression starts, −40…0 dBFS (−10).
    pub threshold_db: f32,
    /// (2 : 1.)
    pub ratio: GlueRatio,
    /// (10 ms.)
    pub attack: GlueAttack,
    /// (Auto.)
    pub release: GlueRelease,
    /// The gain after the compression, 0…24 dB (0).
    pub makeup_db: f32,
    /// The compressed sound against the dry one, 0 (dry) … 1 (all compressed) (1).
    pub mix: f32,
    /// The detector's high-pass, 20…500 Hz (20: off).
    pub side_hp_hz: f32,
}

impl Default for GlueSettings {
    fn default() -> Self {
        Self {
            threshold_db: -10.0,
            ratio: GlueRatio::R2,
            attack: GlueAttack::Ms10,
            release: GlueRelease::Auto,
            makeup_db: 0.0,
            mix: 1.0,
            side_hp_hz: SIDE_OFF_HZ,
        }
    }
}

impl GlueSettings {
    /// Every field held to its range; what is not a finite number, its default.
    pub fn clamped(self) -> Self {
        let d = Self::default();
        Self {
            threshold_db: held(self.threshold_db, -40.0, 0.0, d.threshold_db),
            makeup_db: held(self.makeup_db, 0.0, 24.0, d.makeup_db),
            mix: held(self.mix, 0.0, 1.0, d.mix),
            side_hp_hz: held(self.side_hp_hz, SIDE_OFF_HZ, 500.0, d.side_hp_hz),
            ..self
        }
    }
}

/// The gain computer: the reduction (dB, 0 or more) for a detector level of `input_db`.
#[inline]
fn reduction(threshold_db: f32, ratio: f32, input_db: f32) -> f32 {
    let over = input_db - threshold_db;
    let slope = 1.0 - 1.0 / ratio;
    if 2.0 * over <= -KNEE_DB {
        0.0
    } else if 2.0 * over < KNEE_DB {
        let into = over + KNEE_DB / 2.0;
        slope * into * into / (2.0 * KNEE_DB)
    } else {
        slope * over
    }
}

/// The static curve the card draws: the output level (dBFS) of a steady sound whose detector
/// reads `input_db`, after the compression, the makeup and the mix — the processor's own gain
/// computer, settled.
pub fn curve_db(settings: &GlueSettings, input_db: f32) -> f32 {
    let s = settings.clamped();
    let gain_db = s.makeup_db - reduction(s.threshold_db, s.ratio.ratio(), input_db);
    if s.mix >= 1.0 {
        input_db + gain_db
    } else {
        input_db + gain_to_db(1.0 + (db_to_gain(gain_db) - 1.0) * s.mix)
    }
}

/// The glue compressor: see the module's doc.
#[derive(Clone, Debug)]
pub struct Glue {
    sample_rate: f32,
    settings: GlueSettings,
    threshold: Glide,
    makeup: Glide,
    mix: Glide,
    /// The side high-pass's corner, gliding at the rate it is retaken.
    side_hz: Glide,
    side: Stereo,
    side_on: bool,
    ratio: f32,
    /// The fast envelope's attack and release (the release Auto's 0.1 s or the one chosen).
    fast: Ballistics,
    /// Auto's slow envelope.
    slow: Ballistics,
    auto: bool,
    /// The fast envelope and the slow one: gain reduction, dB.
    envelope: f32,
    sustained: f32,
    /// The reduction applied at the last sample, dB.
    reduction: f32,
    /// The last block's detector peak, linear.
    detector: f32,
    /// Where in its 32 samples the current stretch is.
    phase: usize,
}

impl Glue {
    /// Built at `sample_rate` with the default settings. It keeps no buffer, so `max_block`
    /// needs nothing.
    pub fn new(sample_rate: f32, _max_block: usize) -> Self {
        let s = GlueSettings::default();
        let rate = sample_rate.max(1.0);
        let mut glue = Self {
            sample_rate: rate,
            settings: s,
            threshold: Glide::new(s.threshold_db, rate),
            makeup: Glide::new(s.makeup_db, rate),
            mix: Glide::new(s.mix, rate),
            side_hz: Glide::new(s.side_hp_hz, rate / SUB_RATE),
            side: Stereo::default(),
            side_on: false,
            ratio: s.ratio.ratio(),
            fast: Ballistics::new(0.0, 0.0, rate),
            slow: Ballistics::new(0.0, 0.0, rate),
            auto: true,
            envelope: 0.0,
            sustained: 0.0,
            reduction: 0.0,
            detector: 0.0,
            phase: 0,
        };
        glue.take_steps();
        glue
    }

    /// New settings: the threshold, the makeup, the mix and the side high-pass glide there; the
    /// ratio, the attack and the release are taken at once (between blocks).
    pub fn set(&mut self, settings: &GlueSettings) {
        let s = settings.clamped();
        self.settings = s;
        self.threshold.set(s.threshold_db);
        self.makeup.set(s.makeup_db);
        self.mix.set(s.mix);
        self.side_hz.set(s.side_hp_hz);
        self.take_steps();
    }

    /// The gain reduction applied at the end of the last block, dB (0 or more).
    pub fn reduction_db(&self) -> f32 {
        self.reduction
    }

    /// The detector's peak over the last block, dBFS (where the card's dot sits on
    /// [`curve_db`]).
    pub fn detector_db(&self) -> f32 {
        gain_to_db(self.detector)
    }

    /// The ratio, the attack and the release, and the ballistics they make.
    fn take_steps(&mut self) {
        let s = self.settings;
        self.ratio = s.ratio.ratio();
        self.auto = s.release == GlueRelease::Auto;
        let release = s.release.ms().unwrap_or(AUTO_FAST_MS);
        self.fast = Ballistics::new(s.attack.ms(), release, self.sample_rate);
        self.slow = Ballistics::new(AUTO_SLOW_ATTACK_MS, AUTO_SLOW_RELEASE_MS, self.sample_rate);
    }

    /// The side high-pass from where its corner has glided to.
    fn take_side(&mut self) {
        let hz = self.side_hz.next();
        if hz > SIDE_OFF_HZ {
            self.side.design = Design::new(Shape::HighPass, hz, SIDE_Q, 0.0, self.sample_rate);
            self.side_on = true;
        } else if self.side_on {
            self.side.reset();
            self.side_on = false;
        }
    }

    /// At most the rest of one 32-sample stretch, both channels.
    fn run(&mut self, left: &mut [f32], right: &mut [f32]) {
        if self.phase == 0 {
            self.take_side();
        }
        let finite = |x: f32| if x.is_finite() { x } else { 0.0 };
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (dl, dr) = (finite(*l), finite(*r));
            let (dl, dr) = if self.side_on {
                self.side.run(dl, dr)
            } else {
                (dl, dr)
            };
            let level = dl.abs().max(dr.abs());
            self.detector = self.detector.max(level);
            let target = reduction(self.threshold.next(), self.ratio, gain_to_db(level));
            self.envelope = self.fast.follow(self.envelope, target);
            self.sustained = self.slow.follow(self.sustained, self.envelope);
            self.reduction = if self.auto {
                self.envelope.max(self.sustained)
            } else {
                self.envelope
            };
            let gain_db = self.makeup.next() - self.reduction;
            let mix = self.mix.next();
            // A gain of exactly 1 (no reduction, no makeup) leaves the sound untouched.
            if gain_db != 0.0 {
                let gain = db_to_gain(gain_db);
                *l += (*l * gain - *l) * mix;
                *r += (*r * gain - *r) * mix;
            }
        }
        self.phase = (self.phase + left.len()) % SUB;
    }
}

impl Processor for Glue {
    fn set_sample_rate(&mut self, sample_rate: f32) {
        let rate = sample_rate.max(1.0);
        self.sample_rate = rate;
        self.threshold.set_sample_rate(rate);
        self.makeup.set_sample_rate(rate);
        self.mix.set_sample_rate(rate);
        self.side_hz.set_sample_rate(rate / SUB_RATE);
        self.take_steps();
        self.reset();
    }

    /// Every sound forgotten, the envelopes at rest, and every glide landed where it was set.
    fn reset(&mut self) {
        for glide in [
            &mut self.threshold,
            &mut self.makeup,
            &mut self.mix,
            &mut self.side_hz,
        ] {
            glide.jump(glide.target());
        }
        self.side.reset();
        self.side_on = false;
        self.envelope = 0.0;
        self.sustained = 0.0;
        self.reduction = 0.0;
        self.detector = 0.0;
        self.phase = 0;
    }

    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.detector = 0.0;
        let n = left.len().min(right.len());
        let mut start = 0;
        while start < n {
            let len = (SUB - self.phase).min(n - start);
            self.run(
                &mut left[start..start + len],
                &mut right[start..start + len],
            );
            start += len;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::Rng;

    const RATIOS: [GlueRatio; 4] = [
        GlueRatio::R1_5,
        GlueRatio::R2,
        GlueRatio::R4,
        GlueRatio::R10,
    ];

    /// `amplitude · sin(2π · hz · n / rate)`, its phase reduced first so long runs stay exact.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn sine(hz: u32, rate: u32, amplitude: f64, len: usize) -> Vec<f32> {
        (0..len)
            .map(|n| {
                let cycle = (u64::from(hz) * n as u64) % u64::from(rate);
                let phase = cycle as f64 / f64::from(rate);
                (amplitude * (2.0 * std::f64::consts::PI * phase).sin()) as f32
            })
            .collect()
    }

    /// A glue compressor at 48 kHz with `settings`, every glide landed.
    fn built(settings: GlueSettings) -> Glue {
        let mut glue = Glue::new(48_000.0, 512);
        glue.set(&settings);
        glue.reset();
        glue
    }

    /// `left` and `right` through `glue` in blocks of `block`.
    fn run(glue: &mut Glue, left: &mut [f32], right: &mut [f32], block: usize) {
        for (l, r) in left.chunks_mut(block).zip(right.chunks_mut(block)) {
            glue.process(l, r);
        }
    }

    #[test]
    fn a_steady_sine_settles_on_the_drawn_curve_at_every_ratio() {
        // 1 kHz at −0.2 dBFS, 10 dB over the threshold. A fast attack and a long release, so the
        // reduction sits at the sine's peak (within about 0.1 dB) rather than riding its cycle.
        for ratio in RATIOS {
            let s = GlueSettings {
                ratio,
                attack: GlueAttack::Ms1,
                release: GlueRelease::S1_2,
                ..GlueSettings::default()
            };
            let mut glue = built(s);
            let mut left = sine(1_000, 48_000, 0.98, 48_000);
            let mut right = left.clone();
            // One cycle a block: every reading at the same point of the cycle.
            run(&mut glue, &mut left, &mut right, 48);
            let peak_db = glue.detector_db();
            assert!((peak_db - gain_to_db(0.98)).abs() < 0.01, "{peak_db}");
            let drawn = peak_db - curve_db(&s, peak_db);
            let settled = glue.reduction_db();
            assert!(
                (settled - drawn).abs() < 0.5,
                "{ratio:?}: settled at {settled:.2} dB, drawn {drawn:.2} dB"
            );
        }
    }

    /// How long after a passage of `loud_samples` the reduction takes to fall 3 dB.
    fn recovery_seconds(loud_samples: usize) -> f32 {
        let s = GlueSettings {
            threshold_db: -20.0,
            ratio: GlueRatio::R4,
            ..GlueSettings::default()
        };
        let mut glue = built(s);
        let mut loud = sine(1_000, 48_000, 1.0, loud_samples);
        let mut loud_right = loud.clone();
        run(&mut glue, &mut loud, &mut loud_right, 16);
        let end = glue.reduction_db();
        assert!(end > 8.0, "only {end} dB of reduction");
        let mut blocks = 0;
        while glue.reduction_db() > end - 3.0 {
            assert!(blocks < 48_000 / 16 * 5, "never recovered from {end} dB");
            glue.process(&mut [0.0; 16], &mut [0.0; 16]);
            blocks += 1;
        }
        #[allow(clippy::cast_precision_loss)]
        let seconds = (blocks * 16) as f32 / 48_000.0;
        seconds
    }

    #[test]
    fn auto_release_lets_go_slower_after_a_held_passage_than_after_a_burst() {
        // About 35 ms after a 20 ms burst (the fast envelope's 0.1 s); about 375 ms after two
        // held seconds (the slow envelope's 1.2 s).
        let burst = recovery_seconds(960);
        let held = recovery_seconds(96_000);
        assert!(burst < 0.1, "after a burst: {burst} s");
        assert!(
            held > 0.2 && held > 3.0 * burst,
            "held {held} s, burst {burst} s"
        );
    }

    #[test]
    fn below_the_threshold_it_is_bit_exact() {
        let mut rng = Rng::new(11);
        // Peaks at most −12 dBFS: under the knee, which starts 1 dB under the −10 dB threshold.
        let left: Vec<f32> = (0..20_000).map(|_| 0.25 * rng.next_bipolar()).collect();
        let right: Vec<f32> = (0..20_000).map(|_| 0.25 * rng.next_bipolar()).collect();
        for ratio in RATIOS {
            let mut glue = built(GlueSettings {
                ratio,
                attack: GlueAttack::Ms0_1,
                ..GlueSettings::default()
            });
            let (mut l, mut r) = (left.clone(), right.clone());
            run(&mut glue, &mut l, &mut r, 100);
            assert_eq!(glue.reduction_db(), 0.0);
            assert!(l.iter().zip(&left).all(|(a, b)| a.to_bits() == b.to_bits()));
            assert!(r
                .iter()
                .zip(&right)
                .all(|(a, b)| a.to_bits() == b.to_bits()));
        }
    }

    #[test]
    fn mix_zero_is_bit_exact_however_hard_it_compresses() {
        let mut rng = Rng::new(5);
        let left: Vec<f32> = (0..20_000).map(|_| 0.9 * rng.next_bipolar()).collect();
        let right: Vec<f32> = (0..20_000).map(|_| 0.9 * rng.next_bipolar()).collect();
        let mut glue = built(GlueSettings {
            threshold_db: -40.0,
            ratio: GlueRatio::R10,
            makeup_db: 12.0,
            mix: 0.0,
            ..GlueSettings::default()
        });
        let (mut l, mut r) = (left.clone(), right.clone());
        run(&mut glue, &mut l, &mut r, 128);
        assert!(glue.reduction_db() > 20.0, "{}", glue.reduction_db());
        assert!(l.iter().zip(&left).all(|(a, b)| a.to_bits() == b.to_bits()));
        assert!(r
            .iter()
            .zip(&right)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
    }

    #[test]
    fn the_side_high_pass_keeps_the_lows_from_driving_it() {
        // 40 Hz at full scale: about 4 dB of reduction at 2 : 1 with the detector open (5 dB at
        // its peaks); a 500 Hz side high-pass takes 40 Hz down about 44 dB, under the threshold.
        let reduction_with = |side_hp_hz: f32| {
            let mut glue = built(GlueSettings {
                side_hp_hz,
                ..GlueSettings::default()
            });
            let mut left = sine(40, 48_000, 0.99, 48_000);
            let mut right = left.clone();
            run(&mut glue, &mut left, &mut right, 480);
            glue.reduction_db()
        };
        let open = reduction_with(20.0);
        let filtered = reduction_with(500.0);
        assert!(open > 3.0, "open: {open} dB");
        assert!(filtered < 0.5, "filtered: {filtered} dB");
    }

    #[test]
    fn the_drawn_curve_is_the_gain_computer() {
        let s = GlueSettings {
            threshold_db: -20.0,
            ratio: GlueRatio::R4,
            ..GlueSettings::default()
        };
        // Under the knee: untouched. Over it: the overshoot divided by the ratio.
        assert_eq!(curve_db(&s, -30.0), -30.0);
        assert!((curve_db(&s, -8.0) - (-20.0 + 12.0 / 4.0)).abs() < 1e-4);
        // The knee joins them with no step.
        for edge in [-21.0f32, -19.0] {
            let below = curve_db(&s, edge - 1e-3);
            let above = curve_db(&s, edge + 1e-3);
            assert!((above - below).abs() < 3e-3, "{edge}");
        }
        // The makeup lifts it all; half the mix sits between dry and compressed.
        let lifted = GlueSettings {
            makeup_db: 6.0,
            ..s
        };
        assert!((curve_db(&lifted, -8.0) - (-17.0 + 6.0)).abs() < 1e-4);
        let half = GlueSettings { mix: 0.5, ..s };
        let blend = curve_db(&half, -8.0);
        assert!(blend > -17.0 && blend < -8.0, "{blend}");
    }

    #[test]
    fn settings_are_held_to_their_ranges_and_nothing_poisons_the_detector() {
        let wild = GlueSettings {
            threshold_db: -90.0,
            makeup_db: f32::NAN,
            mix: 2.0,
            side_hp_hz: 5.0,
            ..GlueSettings::default()
        }
        .clamped();
        assert_eq!(wild.threshold_db, -40.0);
        assert_eq!(wild.makeup_db, 0.0);
        assert_eq!(wild.mix, 1.0);
        assert_eq!(wild.side_hp_hz, SIDE_OFF_HZ);

        let mut glue = built(GlueSettings {
            side_hp_hz: 100.0,
            ..GlueSettings::default()
        });
        let mut left = sine(1_000, 48_000, 0.9, 4_800);
        let mut right = left.clone();
        left[100] = f32::NAN;
        right[200] = f32::INFINITY;
        run(&mut glue, &mut left, &mut right, 64);
        assert!(glue.reduction_db().is_finite() && glue.reduction_db() > 1.0);
        assert!(left[1_000..]
            .iter()
            .chain(&right[1_000..])
            .all(|v| v.is_finite()));
    }
}
