//! ⛔⛔ **`Wavelyne Transient Shaper`** (TASK-630) — attack and sustain, over one to four bands,
//! or spectrally, frequency by frequency.
//!
//! ## The envelope mode — the shaper as it was, grown
//!
//! ▶ **Transients are found by how fast the level rises, never by an absolute level.** A fast
//! and a slow envelope of one detector, and their RATIO: a quiet hit and a loud one are the same
//! ratio, so they get the same treatment (`a_transient_shaper_is_level_independent`).
//!
//! - **Attack** and **Sustain** (dB either way), **Fast Time** and **Slow Time** (the shortest rise
//!   heard and the longest that still counts as one), **Detect** (peak or RMS) and the sidechain
//!   high-pass — the device as it was, to the bit at its old controls (`legacy_*`).
//! - **Attack Sensitivity** and **Sustain Sensitivity**: how sharp a rise must be to count as an
//!   attack, and how deep a fall as sustain — 100 % every one (the old device), 0 % only rises of
//!   12 dB over the slow envelope and more.
//! - **Attack Shape**: *Follow* (the old law: the gain follows the envelopes' ratio, so a boosted
//!   attack also shortens the tail), *Sharp* (an instant spike falling over a fifth of the Attack
//!   Time), *Ramp* (an instant rise and a straight fall over the Attack Time), *Soft* (a slower rise,
//!   an eighth of the Attack Time, and a fall over half of it, for sources that are not drums).
//! - ⛔ **Sustain Shape** and **Sustain Time** are retired (2026-12-05): their *Linear*, *Curve* and
//!   *Soft* fired an onset where the envelopes' ratio passed the sensitivity and ran the sustain gain
//!   from it — an auditory event marked in the input and the gain moved on it, which a live patent
//!   family claims (Dolby's of 2006, `docs/legal-review.md`). The sustain is the old law, *Follow*.
//! - **Bands** 1 (the old wideband shaper) to 4, split by Linkwitz-Riley crossovers corrected to sum
//!   flat (`the_bands_sum_flat`); each band its own detector, an **attack offset**, a
//!   **sensitivity** and an **on/off** that leaves its audio playing; the lower bands' times run
//!   longer (×1.5 at the bottom to ×⅔ at the top).
//! - **The guard** (Clip Guard on): *Before Output* — the old one, the shaped signal held at full
//!   scale before the mix and the output; *Clip* — after the mix and the output, held at −0.1 dBFS;
//!   *Limit* — after them, a zero-latency limiter to −0.1 dBFS. Off, the over reading says how far
//!   over full scale it went. **Auto Pad** turns the output down as the attack boost grows.
//! - **Channels** (left/right or mid/side), **Stereo Link** (dual mono to linked), **Stereo Lean**
//!   (one channel shaped more than the other), **Mix**, **Output**, **Delta** (only the change).
//!
//! ## ⛔ No spectral mode (retired 2026-12-05)
//!
//! It found a transient *frame* where its STFT's broadband rise passed a threshold over its own
//! average and gave each bin its own gain on that frame: near word for word what Dolby's
//! US 12,218,642 B2 claims (an analysis filter bank, a smoothed power measure, an event boundary at a
//! threshold, a gain vector from it, a synthesis filter bank), live to 2027-03-30, and within the
//! family's broader members to 2029. **Mode** and its seven controls (Precision, Recovery Tilt,
//! Window Size, Update Rate, Detect Low Cut, Detect High Cut, Detector Tilt) keep their places and
//! do nothing; the device has no latency. Back only after the family lapses and a new search.

use super::gate::linked;
use super::{coefficient, hold_finite, transient_shaper, Sidechain};
use crate::crossover::{Slope, Tree, MAX_BANDS as SPLIT_BANDS};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::{Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::level;

// `Wavelyne Transient Shaper`'s control indices, in panel order.
/// Attack shaping, in decibels either way.
pub(super) const ATTACK: usize = 0;
/// Sustain shaping.
pub(super) const SUSTAIN: usize = 1;
/// The fast envelope's time.
pub(super) const FAST_TIME: usize = 2;
/// The slow envelope's time.
pub(super) const SLOW_TIME: usize = 3;
/// Peak or RMS.
pub(super) const DETECT: usize = 4;
/// Sidechain high-pass.
pub(super) const SIDECHAIN_HPF: usize = 5;
/// Whether to guard against clipping.
pub(super) const CLIP_GUARD: usize = 6;
/// Dry/wet.
pub(super) const MIX: usize = 7;
/// Output.
pub(super) const OUTPUT: usize = 8;
// ⛔⛔ TASK-630 from here, APPENDED: the nine above keep their places, ids and ranges.
/// Envelope or spectral.
/// ⛔ Retired 2026-12-05 (the owner: no live patent): it marked auditory events in the device's own input (Dolby's 2006 family, US 8,428,270 B2 and its members, `docs/legal-review.md`).
#[cfg_attr(not(test), allow(dead_code))]
pub(super) const MODE: usize = 9;
/// The attack's shape.
pub(super) const ATTACK_SHAPE: usize = 10;
/// How long the attack gain takes to come back.
pub(super) const ATTACK_TIME: usize = 11;
/// The sustain's shape.
/// ⛔ Retired 2026-12-05 (the owner: no live patent): it marked auditory events in the device's own input (Dolby's 2006 family, US 8,428,270 B2 and its members, `docs/legal-review.md`).
#[cfg_attr(not(test), allow(dead_code))]
pub(super) const SUSTAIN_SHAPE: usize = 12;
/// How long the sustain gain takes to come back.
/// ⛔ Retired 2026-12-05 (the owner: no live patent): it marked auditory events in the device's own input (Dolby's 2006 family, US 8,428,270 B2 and its members, `docs/legal-review.md`).
#[cfg_attr(not(test), allow(dead_code))]
pub(super) const SUSTAIN_TIME: usize = 13;
/// How sharp a rise must be to count as an attack.
pub(super) const ATTACK_SENSITIVITY: usize = 14;
/// How deep a fall must be to count as sustain.
pub(super) const SUSTAIN_SENSITIVITY: usize = 15;
/// Where the guard sits and what it does.
pub(super) const GUARD_MODE: usize = 16;
/// Pad the output as the attack boost grows.
pub(super) const AUTO_PAD: usize = 17;
/// One to four bands.
pub(super) const BANDS: usize = 18;
/// The first crossover; the next two follow it.
pub(super) const CROSSOVER_1: usize = 19;
/// Each band's attack offset, from here.
pub(super) const BAND_ATTACK: usize = 22;
/// Each band's sensitivity, from here.
pub(super) const BAND_SENSITIVITY: usize = 26;
/// Each band's shaping on or off, from here.
pub(super) const BAND_ACTIVE: usize = 30;
/// How narrow each spectral cut or boost is.
/// ⛔ Retired 2026-12-05 (the owner: no live patent): it marked auditory events in the device's own input (Dolby's 2006 family, US 8,428,270 B2 and its members, `docs/legal-review.md`).
#[cfg_attr(not(test), allow(dead_code))]
pub(super) const PRECISION: usize = 34;
/// Which end of the spectrum recovers more slowly.
/// ⛔ Retired 2026-12-05 (the owner: no live patent): it marked auditory events in the device's own input (Dolby's 2006 family, US 8,428,270 B2 and its members, `docs/legal-review.md`).
#[cfg_attr(not(test), allow(dead_code))]
pub(super) const RECOVERY_TILT: usize = 35;
/// The spectral analysis window.
/// ⛔ Retired 2026-12-05 (the owner: no live patent): it marked auditory events in the device's own input (Dolby's 2006 family, US 8,428,270 B2 and its members, `docs/legal-review.md`).
#[cfg_attr(not(test), allow(dead_code))]
pub(super) const WINDOW_SIZE: usize = 36;
/// How often the spectral gains update.
/// ⛔ Retired 2026-12-05 (the owner: no live patent): it marked auditory events in the device's own input (Dolby's 2006 family, US 8,428,270 B2 and its members, `docs/legal-review.md`).
#[cfg_attr(not(test), allow(dead_code))]
pub(super) const UPDATE_RATE: usize = 37;
/// The spectral detector's low cut.
/// ⛔ Retired 2026-12-05 (the owner: no live patent): it marked auditory events in the device's own input (Dolby's 2006 family, US 8,428,270 B2 and its members, `docs/legal-review.md`).
#[cfg_attr(not(test), allow(dead_code))]
pub(super) const DETECT_LOW_CUT: usize = 38;
/// The spectral detector's high cut.
/// ⛔ Retired 2026-12-05 (the owner: no live patent): it marked auditory events in the device's own input (Dolby's 2006 family, US 8,428,270 B2 and its members, `docs/legal-review.md`).
#[cfg_attr(not(test), allow(dead_code))]
pub(super) const DETECT_HIGH_CUT: usize = 39;
/// The spectral detector's tilt.
/// ⛔ Retired 2026-12-05 (the owner: no live patent): it marked auditory events in the device's own input (Dolby's 2006 family, US 8,428,270 B2 and its members, `docs/legal-review.md`).
#[cfg_attr(not(test), allow(dead_code))]
pub(super) const DETECTOR_TILT: usize = 40;
/// Left/right or mid/side.
pub(super) const CHANNEL_MODE: usize = 41;
/// The stereo link.
pub(super) const STEREO_LINK: usize = 42;
/// How much more one channel is shaped than the other.
pub(super) const STEREO_LEAN: usize = 43;
/// Hear only the change.
pub(super) const DELTA: usize = 44;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = DELTA + 1;

/// ⛔ The attack shapes, in panel order (names ours).
pub(crate) const ATTACK_SHAPES: [&str; 4] = ["Follow", "Sharp", "Ramp", "Soft"];
/// ⛔ The sustain shapes, in panel order — the retired control's list, held by the index test.
#[cfg(test)]
pub(crate) const SUSTAIN_SHAPES: [&str; 4] = ["Follow", "Linear", "Curve", "Soft"];
/// ⛔ The guard's modes, in panel order.
pub(crate) const GUARD_MODES: [&str; 3] = ["Before Output", "Clip", "Limit"];
/// The most bands.
const MAX_BANDS: usize = 4;
/// The crossovers that takes.
const CROSSOVERS: usize = MAX_BANDS - 1;
/// ⛔ Each crossover is LR4, on the crate's one crossover tree (`crate::crossover`).
const SLOPE: Slope = Slope::TwentyFour;
/// ⛔ The smallest ratio between two crossovers — clamped, so dragging one past the next stops.
const MIN_SPREAD: f64 = 1.05;
/// ⛔ How far over the slow envelope a rise must go to count at 0 % sensitivity, in dB.
const SENSITIVITY_RANGE_DB: f64 = 12.0;
/// ⛔ The guard's ceiling, in dBFS.
const GUARD_CEILING_DB: f64 = -0.1;
/// The guard limiter's release, in seconds.
const GUARD_RELEASE_S: f64 = 0.05;
/// ⚠ How much longer the lowest band's times run than the wideband's (and shorter the highest's).
const BAND_TIME_SPREAD: f64 = 1.5;

/// ⛔ `Wavelyne Transient Shaper`'s readings for its face ([`StockDevice::readings`]).
pub(crate) mod reading {
    /// The shaper's gain at the end of the block, in dB (the wideband one, or band 1's).
    pub(crate) const GAIN_DB: usize = 0;
    /// The guard's deepest reduction this block, in dB (≤ 0).
    pub(crate) const GUARD_DB: usize = 1;
    /// With the guard off, how far over full scale the output went this block, in dB (≥ 0).
    pub(crate) const OVER_DB: usize = 2;
    /// The output's peak since the last reset, in dBFS — what the trim to full scale reads.
    pub(crate) const HELD_PEAK_DB: usize = 3;
    /// The input's peak this block, in dBFS.
    pub(crate) const IN_PEAK_DB: usize = 4;
    /// The automatic pad, in dB (≤ 0).
    pub(crate) const PAD_DB: usize = 5;
    /// ⛔ The spectral onset function's slot: retired with the spectral mode (2026-12-05), always 0.
    #[allow(dead_code)]
    pub(crate) const ONSET_DB: usize = 6;
}

/// ⛔ **How far over the slow envelope a rise must be to count**, as a ratio, at `percent`
/// sensitivity — exactly 1 at 100 %, which is the old device.
pub(crate) fn sensitivity_ratio(percent: f64) -> f64 {
    level::from_db((1.0 - percent.clamp(0.0, 100.0) / 100.0) * SENSITIVITY_RANGE_DB)
}

/// ⛔ **The trim to full scale**: the Output that puts a held peak of `peak_dbfs` at 0 dBFS, from
/// `output_db` — what the face's one-click trim applies. ⚠ Test-only until the face (TASK-635)
/// calls it; the held peak it reads is [`reading::HELD_PEAK_DB`].
#[cfg(test)]
pub(crate) fn trim_to_full_scale(output_db: f64, peak_dbfs: f64) -> f64 {
    (output_db - peak_dbfs).clamp(-24.0, 12.0)
}

/// ⛔ **One band's law, as one block reads it.**
#[derive(Clone, Copy, Debug)]
struct ShapeLaw {
    /// The attack gain, in dB.
    attack_db: f64,
    /// The sustain gain, in dB.
    sustain_db: f64,
    /// How far over the slow envelope an attack must rise ([`sensitivity_ratio`]).
    attack_ratio: f64,
    /// And how deep sustain must fall.
    sustain_ratio: f64,
    /// An index of [`ATTACK_SHAPES`].
    attack_shape: usize,
    /// *Sharp*'s per-sample fall.
    sharp_fall: f64,
    /// *Ramp*'s per-sample step down.
    ramp_step: f64,
    /// *Soft*'s rise coefficient.
    soft_rise: f64,
    /// *Soft*'s fall coefficient.
    soft_fall: f64,
    /// Whether this band is shaped at all.
    active: bool,
    /// The detector's law.
    detection: Detection,
    /// The fast envelope, in seconds.
    fast_s: f64,
    /// The slow envelope, in seconds.
    slow_s: f64,
}

/// ⛔ **One step of the attack envelope** of `shape`: `rise` is the attack measure now (≥ 0).
fn attack_step(shape: usize, envelope: f64, rise: f64, law: &ShapeLaw) -> f64 {
    match shape {
        1 => rise.max(envelope * law.sharp_fall),
        2 => rise.max(envelope - law.ramp_step),
        _ => {
            let coefficient = if rise > envelope {
                law.soft_rise
            } else {
                law.soft_fall
            };
            coefficient.mul_add(envelope - rise, rise)
        }
    }
}

/// ⛔⛔ **One detector and its envelopes** — a band on one channel, or on a linked pair.
#[derive(Clone, Copy, Debug)]
struct ShaperLane {
    /// The fast envelope.
    fast: Follower,
    /// The slow envelope.
    slow: Follower,
    /// The attack envelope, `0 ..= 1` (the shapes other than *Follow*).
    attack: f64,
    /// The gain it last gave, in dB.
    gain_db: f64,
}

impl ShaperLane {
    /// A lane at `sample_rate` — the old device's two followers.
    fn new(sample_rate: f64) -> Self {
        Self {
            fast: Follower::new(Detection::Peak, 0.003, 0.003, sample_rate),
            slow: Follower::new(Detection::Peak, 0.12, 0.12, sample_rate),
            attack: 0.0,
            gain_db: 0.0,
        }
    }

    /// Empty it.
    fn reset(&mut self) {
        self.fast.reset();
        self.slow.reset();
        self.attack = 0.0;
        self.gain_db = 0.0;
    }

    /// Point the followers at `law`'s, once a block — the old device's arithmetic.
    fn hear_through(&mut self, law: &ShapeLaw, sample_rate: f64) {
        self.fast.set_detection(law.detection);
        self.slow.set_detection(law.detection);
        self.fast.set_times(law.fast_s, law.fast_s, sample_rate);
        self.slow.set_times(law.slow_s, law.slow_s, sample_rate);
    }

    /// ⛔⛔ **One sample**: the gain, in dB, for what `sensed` says.
    fn tick(&mut self, sensed: f64, law: &ShapeLaw) -> f64 {
        let fast = self.fast.process(sensed);
        let slow = self.slow.process(sensed);
        // ⛔ **Threshold-free and level-independent**, which is the row's claim and the reason
        // this is not a compressor with the knobs renamed. The difference between two envelopes
        // is a *ratio*, so a quiet transient and a loud one get the same treatment.
        let ratio = if slow > 1e-9 { fast / slow } else { 1.0 };
        let transient = if ratio >= law.attack_ratio {
            (ratio / law.attack_ratio - 1.0).clamp(-1.0, 1.0)
        } else if ratio >= 1.0 {
            0.0
        } else {
            (ratio - 1.0).clamp(-1.0, 1.0)
        };
        let body = if ratio > 1.0 {
            (1.0 - ratio).clamp(-1.0, 1.0)
        } else {
            (1.0 - ratio * law.sustain_ratio).clamp(0.0, 1.0)
        };
        if law.attack_shape == 0 {
            // ⚠ The old device's expression, to the bit.
            self.gain_db = law.attack_db.mul_add(transient, law.sustain_db * body);
            return self.gain_db;
        }
        let attack = if law.attack_shape == 0 {
            law.attack_db * transient
        } else {
            self.attack = attack_step(law.attack_shape, self.attack, transient.max(0.0), law);
            law.attack_db * self.attack
        };
        // ⛔ The sustain is the old law only: no onset is marked (2026-12-05, `SUSTAIN_SHAPE`).
        let sustain = law.sustain_db * body;
        self.gain_db = attack + sustain;
        self.gain_db
    }
}

/// ⛔ **The crossover tree for one channel** — the crate's one (`crate::crossover::Tree`,
/// `Wavelyne Multiband`'s and `Wavelyne Limiter`'s): cascaded LR4 splits, the lower bands put
/// through the all-passes of the corners they skipped, so the bands sum flat. ⚠ One band is no
/// split at all: the input itself, to the bit (the old wideband shaper).
#[derive(Clone, Debug, Default)]
struct Split {
    /// The tree.
    tree: Tree,
}

impl Split {
    /// ⛔ Lay `bands` bands in at `corners` — the state kept when only a corner moved; a different
    /// band count starts the tree from silence (the tree's own rule).
    fn design(&mut self, corners: [f64; CROSSOVERS], bands: usize, sample_rate: f64) {
        let used = bands.clamp(1, MAX_BANDS) - 1;
        self.tree.design(&corners[..used], SLOPE, sample_rate);
    }

    /// Empty it.
    fn reset(&mut self) {
        self.tree.reset();
    }

    /// ⛔ One sample into the bands it was laid in with, which sum back to it (in magnitude).
    fn split(&mut self, input: f64) -> [f64; MAX_BANDS] {
        let mut out = [0.0; SPLIT_BANDS];
        self.tree.split(input, &mut out);
        core::array::from_fn(|band| out[band])
    }
}

/// Left and right to mid and side.
fn encode([left, right]: [f64; CHANNELS]) -> [f64; CHANNELS] {
    [(left + right) * 0.5, (left - right) * 0.5]
}

/// Mid and side back to left and right.
fn decode([mid, side]: [f64; CHANNELS]) -> [f64; CHANNELS] {
    [mid + side, mid - side]
}

/// ⛔ How a block lands: the guard and delta.
#[derive(Clone, Copy, Debug)]
struct Landing {
    /// Clip Guard on.
    guard: bool,
    /// An index of [`GUARD_MODES`].
    mode: usize,
    /// Delta on.
    delta: bool,
    /// The ceiling, linear.
    ceiling: f64,
    /// The limiter's release coefficient.
    release: f64,
}

/// What the guard did over a block.
#[derive(Clone, Copy, Debug, Default)]
struct Guarded {
    /// Its deepest reduction, dB.
    reduction_db: f64,
    /// The loudest output, linear.
    peak: f64,
}

/// `Wavelyne Transient Shaper` — the transient shaper.
pub(crate) struct TransientShaper {
    /// Its controls.
    params: Params,
    /// The sidechain high-pass (the wideband detector's).
    sidechain: Sidechain,
    /// ⛔ One detector per band per channel; linked, a band's first serves both.
    lanes: [[ShaperLane; CHANNELS]; MAX_BANDS],
    /// The crossover tree, per channel.
    split: [Split; CHANNELS],
    /// What the tree was tuned for.
    corners: Option<([f64; CROSSOVERS], f64)>,
    /// How many bands ran last.
    last_bands: usize,
    /// Output, smoothed.
    output: Smoothed,
    /// Dry/wet, smoothed. ⚠ At rest it is the control exactly.
    mix: Smoothed,
    /// The guard limiter's gain.
    guard_gain: f64,
    /// The readings of the last block.
    shown: [f32; READINGS],
    /// The output's peak since the last reset.
    held_peak: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl TransientShaper {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            sidechain: Sidechain::default(),
            lanes: [[ShaperLane::new(48_000.0); CHANNELS]; MAX_BANDS],
            split: core::array::from_fn(|_| Split::default()),
            corners: None,
            last_bands: 1,
            output: Smoothed::glide(1.0),
            mix: Smoothed::glide(1.0),
            guard_gain: 1.0,
            shown: [0.0; READINGS],
            held_peak: 0.0,
            sample_rate: 48_000.0,
        }
    }

    /// The crossovers, kept in order.
    fn corners(&self) -> [f64; CROSSOVERS] {
        let first = self.params.get(CROSSOVER_1);
        let second = self.params.get(CROSSOVER_1 + 1).max(first * MIN_SPREAD);
        let third = self.params.get(CROSSOVER_1 + 2).max(second * MIN_SPREAD);
        [first, second, third]
    }

    /// How many bands.
    fn bands(&self) -> usize {
        self.params.index_at(BANDS).clamp(1, MAX_BANDS)
    }

    /// ⛔ Band `band` of `bands`'s law. ⚠ One band is the old device's, exactly.
    fn law(&self, band: usize, bands: usize, sample_rate: f64) -> ShapeLaw {
        let split = bands > 1;
        // ⚠ The lower bands' times run longer, the higher shorter.
        #[allow(clippy::cast_precision_loss)]
        let scale = if split {
            BAND_TIME_SPREAD.powf(1.0 - 2.0 * band as f64 / (bands - 1) as f64)
        } else {
            1.0
        };
        let times = |index: usize| {
            let seconds = self.params.get(index) / 1_000.0;
            if split {
                seconds * scale
            } else {
                seconds
            }
        };
        let attack_offset = if split {
            self.params.get(BAND_ATTACK + band)
        } else {
            0.0
        };
        let sensitivity = if split {
            self.params.get(ATTACK_SENSITIVITY) * self.params.get(BAND_SENSITIVITY + band) / 100.0
        } else {
            self.params.get(ATTACK_SENSITIVITY)
        };
        let attack_time = times(ATTACK_TIME);
        ShapeLaw {
            attack_db: if split {
                self.params.get(ATTACK) + attack_offset
            } else {
                self.params.get(ATTACK)
            },
            sustain_db: self.params.get(SUSTAIN),
            attack_ratio: sensitivity_ratio(sensitivity),
            sustain_ratio: sensitivity_ratio(self.params.get(SUSTAIN_SENSITIVITY)),
            attack_shape: self
                .params
                .index_at(ATTACK_SHAPE)
                .min(ATTACK_SHAPES.len() - 1),
            sharp_fall: coefficient(attack_time / 5.0, sample_rate),
            ramp_step: 1.0 / (attack_time * sample_rate).max(1.0),
            soft_rise: coefficient(attack_time / 8.0, sample_rate),
            soft_fall: coefficient(attack_time / 2.0, sample_rate),
            active: !split || self.params.on(BAND_ACTIVE + band),
            detection: if self.params.index_at(DETECT) == 0 {
                Detection::Peak
            } else {
                Detection::Rms
            },
            fast_s: times(FAST_TIME),
            slow_s: times(SLOW_TIME),
        }
    }

    /// ⛔ How much of the gain each channel takes, from the Stereo Lean.
    fn lean(&self) -> [f64; CHANNELS] {
        let lean = self.params.get(STEREO_LEAN) / 100.0;
        [(1.0 - lean).min(1.0), (1.0 + lean).min(1.0)]
    }

    /// ⛔ The automatic pad, in dB: the largest attack boost taken back off (0 when off).
    fn pad_db(&self) -> f64 {
        if !self.params.on(AUTO_PAD) {
            return 0.0;
        }
        let bands = self.bands();
        let mut most = 0.0_f64;
        for band in 0..bands {
            let law = self.law(band, bands, self.sample_rate);
            if law.active {
                most = most.max(law.attack_db);
            }
        }
        -most
    }

    /// ⛔ **One sample landed**: the old guard on the shaped signal, the mix and the output, delta,
    /// then the new guard after them — the reference's order: mix, output, guard.
    #[allow(clippy::too_many_arguments)]
    fn land(
        &mut self,
        dry: [f64; CHANNELS],
        wet: [f64; CHANNELS],
        mix: f64,
        output: f64,
        landing: &Landing,
        guarded: &mut Guarded,
    ) -> [f64; CHANNELS] {
        let before = landing.guard && landing.mode == 0;
        let mut out = [0.0_f64; CHANNELS];
        for channel in 0..CHANNELS {
            let mut shaped = wet[channel];
            if before {
                // ⚠ Not a limiter, a guard: it stops the shaper from making a sample bigger
                // than full scale — the old device's, where it was.
                shaped = shaped.clamp(-1.0, 1.0);
            }
            let input = dry[channel];
            let mixed = mix.mul_add(shaped - input, input) * output;
            out[channel] = if landing.delta {
                mixed - input * output
            } else {
                mixed
            };
        }
        if landing.guard && !landing.delta {
            match landing.mode {
                1 => {
                    for sample in &mut out {
                        if sample.abs() > landing.ceiling {
                            guarded.reduction_db = guarded
                                .reduction_db
                                .min(level::to_db(landing.ceiling / sample.abs()));
                            *sample = sample.clamp(-landing.ceiling, landing.ceiling);
                        }
                    }
                }
                2 => {
                    let peak = out[0].abs().max(out[1].abs());
                    let needed = if peak > landing.ceiling {
                        landing.ceiling / peak
                    } else {
                        1.0
                    };
                    self.guard_gain = landing
                        .release
                        .mul_add(self.guard_gain - 1.0, 1.0)
                        .min(needed);
                    if self.guard_gain < 1.0 {
                        for sample in &mut out {
                            *sample *= self.guard_gain;
                        }
                        guarded.reduction_db =
                            guarded.reduction_db.min(level::to_db(self.guard_gain));
                    }
                }
                _ => {}
            }
        }
        guarded.peak = guarded.peak.max(out[0].abs()).max(out[1].abs());
        out
    }

    /// ⛔ The envelope mode over one band — the old device's path.
    fn wideband(&mut self, block: &mut Block<'_>, landing: &Landing, guarded: &mut Guarded) {
        let rate = block.context.sample_rate;
        let law = self.law(0, 1, rate);
        for lane in &mut self.lanes[0] {
            lane.hear_through(&law, rate);
        }
        self.sidechain
            .set(self.params.get(SIDECHAIN_HPF), None, rate);
        let link = self.params.get(STEREO_LINK) / 100.0;
        let mid_side = self.params.index_at(CHANNEL_MODE) == 1;
        let lean = self.lean();
        let pad_db = self.pad_db();
        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let output = self.output.advance();
            let mix = self.mix.advance();
            let inputs = [left[index], right[index]];
            let shaped_in = if mid_side { encode(inputs) } else { inputs };
            // ⛔ Linked, like every detector in this module: a transient shaper that moved one
            // side more than the other would smear the image on every hit. ⛔ Filtered per
            // channel, then rectified (CRD9).
            let gains_db = if link >= 1.0 {
                let sensed = self.sidechain.sense(shaped_in);
                let gain_db = self.lanes[0][0].tick(sensed, &law);
                [gain_db * lean[0], gain_db * lean[1]]
            } else {
                let band = self.sidechain.filter(shaped_in);
                let (first, second) = (band[0].abs(), band[1].abs());
                [
                    self.lanes[0][0].tick(linked(first, second, link), &law) * lean[0],
                    self.lanes[0][1].tick(linked(second, first, link), &law) * lean[1],
                ]
            };
            let mut wet = [0.0_f64; CHANNELS];
            for channel in 0..CHANNELS {
                let gain_db = if pad_db == 0.0 {
                    gains_db[channel]
                } else {
                    gains_db[channel] + pad_db
                };
                wet[channel] = shaped_in[channel] * level::from_db(gain_db);
            }
            let wet = if mid_side { decode(wet) } else { wet };
            let out = self.land(inputs, wet, mix, output, landing, guarded);
            left[index] = out[0];
            right[index] = out[1];
        }
        if link >= 1.0 {
            self.lanes[0][1] = self.lanes[0][0];
        }
    }

    /// ⛔ The envelope mode over two to four bands.
    fn multiband(
        &mut self,
        block: &mut Block<'_>,
        bands: usize,
        landing: &Landing,
        guarded: &mut Guarded,
    ) {
        let rate = block.context.sample_rate;
        let corners = self.corners();
        if self.corners != Some((corners, rate)) || bands != self.last_bands {
            // ⚠ A different band count starts the tree empty rather than with another's state;
            // a corner moved keeps it, so a drag does not click.
            for split in &mut self.split {
                split.design(corners, bands, rate);
            }
            self.corners = Some((corners, rate));
            self.last_bands = bands;
        }
        let laws: [ShapeLaw; MAX_BANDS] = core::array::from_fn(|band| self.law(band, bands, rate));
        for (band, law) in laws.iter().enumerate().take(bands) {
            for lane in &mut self.lanes[band] {
                lane.hear_through(law, rate);
            }
        }
        let link = self.params.get(STEREO_LINK) / 100.0;
        let mid_side = self.params.index_at(CHANNEL_MODE) == 1;
        let lean = self.lean();
        let pad = level::from_db(self.pad_db());
        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let output = self.output.advance();
            let mix = self.mix.advance();
            let inputs = [left[index], right[index]];
            let shaped_in = if mid_side { encode(inputs) } else { inputs };
            let parts = [
                self.split[0].split(shaped_in[0]),
                self.split[1].split(shaped_in[1]),
            ];
            let mut wet = [0.0_f64; CHANNELS];
            let mut dry = [0.0_f64; CHANNELS];
            for (band, law) in laws.iter().enumerate().take(bands) {
                let part = [parts[0][band], parts[1][band]];
                dry[0] += part[0];
                dry[1] += part[1];
                let gains_db = if !law.active {
                    // ⚠ Off, the band plays on, unshaped.
                    [0.0, 0.0]
                } else if link >= 1.0 {
                    let gain_db = self.lanes[band][0].tick(part[0].abs().max(part[1].abs()), law);
                    [gain_db * lean[0], gain_db * lean[1]]
                } else {
                    let (first, second) = (part[0].abs(), part[1].abs());
                    [
                        self.lanes[band][0].tick(linked(first, second, link), law) * lean[0],
                        self.lanes[band][1].tick(linked(second, first, link), law) * lean[1],
                    ]
                };
                for channel in 0..CHANNELS {
                    wet[channel] += part[channel] * level::from_db(gains_db[channel]) * pad;
                }
            }
            // ⚠ The dry the mix and delta weigh against is the bands summed unshaped — the
            // tree's own all-pass — so a partial mix does not comb at the crossovers.
            let (dry, wet) = if mid_side {
                (decode(dry), decode(wet))
            } else {
                (dry, wet)
            };
            let out = self.land(dry, wet, mix, output, landing, guarded);
            left[index] = out[0];
            right[index] = out[1];
        }
        if link >= 1.0 {
            for pair in &mut self.lanes {
                pair[1] = pair[0];
            }
        }
    }

    /// The block's readings.
    #[allow(clippy::cast_possible_truncation)]
    fn read_out(&mut self, in_peak: f64, guarded: &Guarded, pad_db: f64) {
        self.held_peak = self.held_peak.max(guarded.peak);
        self.shown[reading::GAIN_DB] = self.lanes[0][0].gain_db as f32;
        self.shown[reading::GUARD_DB] = guarded.reduction_db as f32;
        self.shown[reading::OVER_DB] = if self.params.on(CLIP_GUARD) {
            0.0
        } else {
            level::to_db(guarded.peak).max(0.0) as f32
        };
        self.shown[reading::HELD_PEAK_DB] = level::to_db(self.held_peak) as f32;
        self.shown[reading::IN_PEAK_DB] = level::to_db(in_peak) as f32;
        self.shown[reading::PAD_DB] = pad_db as f32;
    }
}

impl StockDevice for TransientShaper {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.lanes = [[ShaperLane::new(sample_rate); CHANNELS]; MAX_BANDS];
        self.sidechain.set(20.0, None, sample_rate);
        let corners = self.corners();
        let bands = self.bands();
        for split in &mut self.split {
            split.design(corners, bands, sample_rate);
            split.reset();
        }
        self.corners = Some((corners, sample_rate));
        self.last_bands = bands;
        self.output.prepare(sample_rate);
        self.mix.prepare(sample_rate);
        self.guard_gain = 1.0;
        self.held_peak = 0.0;
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(transient_shaper::OUTPUT)));
        self.mix.jump(self.params.get(MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ No spectral mode (2026-12-05), so no window to wait for.
        0
    }

    fn reset(&mut self) {
        for pair in &mut self.lanes {
            for lane in pair.iter_mut() {
                lane.reset();
            }
        }
        self.sidechain.reset();
        for split in &mut self.split {
            split.reset();
        }
        self.guard_gain = 1.0;
        self.held_peak = 0.0;
        self.shown = [0.0; READINGS];
    }

    fn process(&mut self, block: &mut Block<'_>) {
        hold_finite(&mut block.lanes);
        self.output
            .set(level::from_db(self.params.get(transient_shaper::OUTPUT)));
        self.mix.set(self.params.get(MIX) / 100.0);
        let landing = Landing {
            guard: self.params.on(CLIP_GUARD),
            mode: self.params.index_at(GUARD_MODE).min(GUARD_MODES.len() - 1),
            delta: self.params.on(DELTA),
            ceiling: level::from_db(GUARD_CEILING_DB),
            release: coefficient(GUARD_RELEASE_S, self.sample_rate.max(1.0)),
        };
        let in_peak = block
            .lanes
            .iter()
            .flat_map(|lane| lane.iter())
            .fold(0.0_f64, |most, sample| most.max(sample.abs()));
        let mut guarded = Guarded::default();
        let bands = self.bands();
        if bands == 1 {
            self.wideband(block, &landing, &mut guarded);
        } else {
            self.multiband(block, bands, &landing, &mut guarded);
        }
        let pad_db = self.pad_db();
        self.read_out(in_peak, &guarded, pad_db);
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(self.lanes[0][0].gain_db)
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        *out = self.shown;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Context;
    use crate::registry;
    use crate::testing::{magnitude_at, render, render_stereo, sine, GATE_RATE};

    #[test]
    fn a_transient_shaper_is_level_independent() {
        // ⛔ `Wavelyne Transient Shaper`'s realism gate: gain response varies under 0.3 dB across a
        // ±20 dB input sweep. A compressor with the knobs renamed would fail.
        let spec = registry::find("transient_shaper").expect("in the roster");
        let shaped = |amplitude: f64| {
            let mut device = TransientShaper::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(transient_shaper::ATTACK, 6.0);
            // A burst with a hard onset is what a transient shaper acts on.
            let mut input = vec![0.0; 4_000];
            input.extend(sine(400.0, amplitude, 8_000, GATE_RATE));
            let output = render(&mut device, &input, 128);
            let onset = crate::testing::magnitude_at(&output[4_000..4_400], 400.0, GATE_RATE);
            level::to_db(onset / amplitude)
        };
        let quiet = shaped(level::from_db(-30.0));
        let loud = shaped(level::from_db(-10.0));
        assert!(
            (quiet - loud).abs() < 0.3,
            "the shaping moved {:.3} dB with the level (quiet {quiet:.3}, loud {loud:.3})",
            (quiet - loud).abs()
        );
    }

    fn shaper(settings: &[(usize, f64)]) -> TransientShaper {
        let spec = registry::find("transient_shaper").expect("in the roster");
        let mut device = TransientShaper::new(spec);
        device.prepare(GATE_RATE, 512);
        for (index, value) in settings {
            device.set_param(*index, *value);
        }
        device.settle();
        device
    }

    /// ⛔ **The planted transient**: silence, then a 2.5 kHz hit that decays over 60 ms.
    fn hit(amplitude: f64) -> Vec<f64> {
        hit_at(2_500.0, amplitude)
    }

    /// The same hit at `freq_hz`.
    fn hit_at(freq_hz: f64, amplitude: f64) -> Vec<f64> {
        let mut signal = vec![0.0; 9_600];
        signal.extend((0..24_000).map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let t = n as f64 / GATE_RATE;
            amplitude * (-t / 0.06).exp() * (core::f64::consts::TAU * freq_hz * t).sin()
        }));
        signal
    }

    /// Silence, then a tone that starts hard and holds.
    fn held(freq_hz: f64, amplitude: f64, frames: usize) -> Vec<f64> {
        let mut signal = vec![0.0; 9_600];
        signal.extend(sine(freq_hz, amplitude, frames, GATE_RATE));
        signal
    }

    /// The peak over `range` of `signal`, in dB.
    fn peak_db(signal: &[f64], range: core::ops::Range<usize>) -> f64 {
        level::to_db(signal[range].iter().fold(0.0_f64, |w, s| w.max(s.abs())))
    }

    #[test]
    fn the_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("transient_shaper").expect("in the roster");
        assert_eq!(spec.params.len(), COUNT);
        for (index, id) in [
            (MODE, "mode"),
            (ATTACK_SHAPE, "attack_shape"),
            (ATTACK_TIME, "attack_time"),
            (SUSTAIN_SHAPE, "sustain_shape"),
            (SUSTAIN_TIME, "sustain_time"),
            (ATTACK_SENSITIVITY, "attack_sensitivity"),
            (SUSTAIN_SENSITIVITY, "sustain_sensitivity"),
            (GUARD_MODE, "guard_mode"),
            (AUTO_PAD, "auto_pad"),
            (BANDS, "bands"),
            (CROSSOVER_1, "crossover_1"),
            (CROSSOVER_1 + 2, "crossover_3"),
            (BAND_ATTACK, "band1_attack"),
            (BAND_ATTACK + 3, "band4_attack"),
            (BAND_SENSITIVITY, "band1_sensitivity"),
            (BAND_SENSITIVITY + 3, "band4_sensitivity"),
            (BAND_ACTIVE, "band1_active"),
            (BAND_ACTIVE + 3, "band4_active"),
            (PRECISION, "precision"),
            (RECOVERY_TILT, "recovery_tilt"),
            (WINDOW_SIZE, "window_size"),
            (UPDATE_RATE, "update_rate"),
            (DETECT_LOW_CUT, "detect_low_cut"),
            (DETECT_HIGH_CUT, "detect_high_cut"),
            (DETECTOR_TILT, "detector_tilt"),
            (CHANNEL_MODE, "channel_mode"),
            (STEREO_LINK, "stereo_link"),
            (STEREO_LEAN, "stereo_lean"),
            (DELTA, "delta"),
        ] {
            assert_eq!(spec.params[index].id, id, "at {index}");
        }
        assert_eq!(spec.params[ATTACK_SHAPE].choices, ATTACK_SHAPES);
        assert_eq!(spec.params[SUSTAIN_SHAPE].choices, SUSTAIN_SHAPES);
        assert_eq!(spec.params[GUARD_MODE].choices, GUARD_MODES);
        // ⚠ Every two-state control is Off then On.
        for index in [AUTO_PAD, DELTA, BAND_ACTIVE, BAND_ACTIVE + 3] {
            assert_eq!(spec.params[index].choices, ["Off", "On"]);
        }
    }

    // ── The old device, kept to the bit ─────────────────────────────────────

    /// ⛔ **The old `Wavelyne Transient Shaper`, exactly as it was** (b52fb990).
    fn legacy(p: &[f64; 9], signal_left: &[f64], signal_right: &[f64]) -> (Vec<f64>, Vec<f64>) {
        let rate = GATE_RATE;
        let mut fast = Follower::new(Detection::Peak, 0.003, 0.003, rate);
        let mut slow = Follower::new(Detection::Peak, 0.12, 0.12, rate);
        let mut sidechain = Sidechain::default();
        sidechain.set(20.0, None, rate);
        let mut output = Smoothed::glide(1.0);
        output.prepare(rate);
        output.jump(level::from_db(p[8]));
        let (mut out_left, mut out_right) = (signal_left.to_vec(), signal_right.to_vec());
        for (left, right) in out_left.chunks_mut(441).zip(out_right.chunks_mut(441)) {
            let (attack, sustain) = (p[0], p[1]);
            let mix = p[7] / 100.0;
            let guard = p[6] >= 1.0;
            let detection = if p[4] < 0.5 {
                Detection::Peak
            } else {
                Detection::Rms
            };
            let (fast_s, slow_s) = (p[2] / 1_000.0, p[3] / 1_000.0);
            fast.set_detection(detection);
            slow.set_detection(detection);
            fast.set_times(fast_s, fast_s, rate);
            slow.set_times(slow_s, slow_s, rate);
            sidechain.set(p[5], None, rate);
            output.set(level::from_db(p[8]));
            for index in 0..left.len() {
                let gain_out = output.advance();
                let inputs = [left[index], right[index]];
                let sensed = sidechain.sense(inputs);
                let f = fast.process(sensed);
                let s = slow.process(sensed);
                let ratio = if s > 1e-9 { f / s } else { 1.0 };
                let transient = (ratio - 1.0).clamp(-1.0, 1.0);
                let body = (1.0 - ratio).clamp(-1.0, 1.0);
                let gain = level::from_db(attack.mul_add(transient, sustain * body));
                for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                    let input = inputs[channel];
                    let mut wet = input * gain;
                    if guard {
                        wet = wet.clamp(-1.0, 1.0);
                    }
                    lane[index] = mix.mul_add(wet - input, input) * gain_out;
                }
            }
        }
        (out_left, out_right)
    }

    #[test]
    fn legacy_settings_render_bit_for_bit_what_the_old_shaper_rendered() {
        // ⛔⛔ **An old project must not change sound on load**: the nine old controls moved, the
        // thirty-six new at their defaults, a stereo programme in host-sized blocks — the old
        // device's samples to the bit.
        let spec = registry::find("transient_shaper").expect("in the roster");
        let defaults: Vec<f64> = spec.params.iter().map(|p| p.default).collect();
        let (left, right) = crate::testing::host_signal(24_000);
        let loud: Vec<f64> = left.iter().map(|s| s * 3.0).collect();
        let cases: [&[(usize, f64)]; 4] = [
            &[],
            &[
                (ATTACK, 9.0),
                (SUSTAIN, -6.0),
                (FAST_TIME, 1.0),
                (SLOW_TIME, 300.0),
            ],
            &[
                (ATTACK, -12.0),
                (SUSTAIN, 12.0),
                (DETECT, 1.0),
                (SIDECHAIN_HPF, 400.0),
            ],
            &[
                (ATTACK, 18.0),
                (CLIP_GUARD, 1.0),
                (MIX, 60.0),
                (OUTPUT, 4.0),
            ],
        ];
        for case in cases {
            for (one, two) in [(&left, &right), (&loud, &right)] {
                let mut values = defaults.clone();
                for (index, value) in case {
                    values[*index] = *value;
                }
                let mut device = shaper(&[]);
                for (index, value) in values.iter().enumerate() {
                    device.set_param(index, *value);
                }
                device.settle();
                let (new_left, new_right) = render_stereo(&mut device, one, two, 441);
                let (old_left, old_right) = legacy(&core::array::from_fn(|i| values[i]), one, two);
                let bits = |s: &[f64]| s.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
                assert_eq!(bits(&new_left), bits(&old_left), "left differs at {case:?}");
                assert_eq!(
                    bits(&new_right),
                    bits(&old_right),
                    "right differs at {case:?}"
                );
            }
        }
    }

    // ── The task's Verify ───────────────────────────────────────────────────

    #[test]
    fn a_planted_transients_peak_is_raised_by_the_set_decibels_in_every_shape_and_band_count() {
        // ⛔ TASK-630's Verify: the hit's peak, +6 dB of attack, comes out 6 dB higher within
        // 0.5 dB — in the three attack shapes that rise at once, over one to four bands. (*Soft*
        // rises over an eighth of the Attack Time by design: its own test.) ⚠ Over bands the
        // reference is the tree unshaped — its all-pass moves a hit's first peak a little, and
        // that is the crossovers, not the shaping.
        let input = hit(0.25);
        for shape in 0..3 {
            for bands in 1..=4 {
                #[allow(clippy::cast_precision_loss)]
                let unshaped = render(&mut shaper(&[(BANDS, bands as f64)]), &input, 441);
                let went_in = peak_db(&unshaped, 9_600..10_560);
                #[allow(clippy::cast_precision_loss)]
                let mut device = shaper(&[
                    (ATTACK, 6.0),
                    (ATTACK_SHAPE, shape as f64),
                    (BANDS, bands as f64),
                ]);
                let out = render(&mut device, &input, 441);
                let raised = peak_db(&out, 9_600..10_560) - went_in;
                assert!(
                    (raised - 6.0).abs() < 0.5,
                    "shape {shape} over {bands} bands raised the hit {raised:.2} dB"
                );
            }
        }
    }

    #[test]
    fn the_soft_attack_rises_over_an_eighth_of_the_attack_time() {
        // ⛔ On a hard onset that holds, *Soft*'s gain is under half way an eighth of the Attack
        // Time in — at 20 ms, 2.5 ms: 1 − e⁻¹ is 63 % — and all the way by half of it.
        let input = held(2_500.0, 0.25, 9_600);
        let mut device = shaper(&[(ATTACK, 6.0), (ATTACK_SHAPE, 3.0), (ATTACK_TIME, 20.0)]);
        let out = render(&mut device, &input, 441);
        let gain = |from: usize| peak_db(&out, from..from + 48) - level::to_db(0.25);
        let early = gain(9_600 + 24);
        let late = gain(9_600 + 480);
        assert!(early < 3.0, "0.5 ms in it was already {early:.2} dB up");
        assert!((late - 6.0).abs() < 0.5, "10 ms in it was {late:.2} dB up");
    }

    // ── Shapes and sensitivities ────────────────────────────────────────────

    fn law(attack_time_s: f64) -> ShapeLaw {
        ShapeLaw {
            attack_db: 6.0,
            sustain_db: 0.0,
            attack_ratio: 1.0,
            sustain_ratio: 1.0,
            attack_shape: 1,
            sharp_fall: coefficient(attack_time_s / 5.0, GATE_RATE),
            ramp_step: 1.0 / (attack_time_s * GATE_RATE),
            soft_rise: coefficient(attack_time_s / 8.0, GATE_RATE),
            soft_fall: coefficient(attack_time_s / 2.0, GATE_RATE),
            active: true,
            detection: Detection::Peak,
            fast_s: 0.003,
            slow_s: 0.12,
        }
    }

    #[test]
    fn each_attack_shape_falls_as_it_says() {
        // ⛔ From a full spike with nothing more coming: *Sharp* falls to e⁻¹ over a fifth of the
        // Attack Time, *Ramp* to nothing in a straight line over all of it, *Soft* to e⁻¹ over
        // half of it.
        let law = law(0.02);
        let fall = |shape: usize, samples: usize| {
            let mut envelope = 1.0;
            for _ in 0..samples {
                envelope = attack_step(shape, envelope, 0.0, &law);
            }
            envelope
        };
        let fifth = 192;
        assert!(
            (fall(1, fifth) - (-1.0_f64).exp()).abs() < 0.01,
            "sharp: {}",
            fall(1, fifth)
        );
        assert!(
            (fall(2, 480) - 0.5).abs() < 0.01,
            "ramp half way: {}",
            fall(2, 480)
        );
        assert!(
            fall(2, 960) <= 0.0 + 1e-12,
            "ramp at the end: {}",
            fall(2, 960)
        );
        assert!(
            (fall(3, 480) - (-1.0_f64).exp()).abs() < 0.01,
            "soft: {}",
            fall(3, 480)
        );
        // And each rises at once (or Soft over an eighth of the time).
        assert_eq!(attack_step(1, 0.0, 1.0, &law), 1.0);
        assert_eq!(attack_step(2, 0.0, 1.0, &law), 1.0);
        assert!(attack_step(3, 0.0, 1.0, &law) < 0.01);
    }

    #[test]
    fn the_attack_sensitivity_chooses_which_rises_count() {
        // ⛔ From a steady tone, a swell of 30 dB over 200 ms against a jump of 30 dB: at 100 %
        // both are attacks; at 0 % only the jump is — level-independent either way.
        let rise = |ramp_s: f64| -> Vec<f64> {
            (0..48_000)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let t = n as f64 / GATE_RATE;
                    let travel = if ramp_s > 0.0 {
                        ((t - 0.5) / ramp_s).clamp(0.0, 1.0)
                    } else if t >= 0.5 {
                        1.0
                    } else {
                        0.0
                    };
                    0.008
                        * 10.0_f64.powf(1.5 * travel)
                        * (core::f64::consts::TAU * 1_000.0 * t).sin()
                })
                .collect()
        };
        let most_gain = |signal: &[f64], sensitivity: f64| {
            let mut device = shaper(&[(ATTACK, 6.0), (ATTACK_SENSITIVITY, sensitivity)]);
            let out = render(&mut device, signal, 441);
            (24_000..signal.len() - 96)
                .step_by(96)
                .map(|from| peak_db(&out, from..from + 96) - peak_db(signal, from..from + 96))
                .fold(f64::MIN, f64::max)
        };
        let swell = rise(0.2);
        let jump = rise(0.0);
        assert!(most_gain(&swell, 100.0) > 4.0, "every rise counts at 100 %");
        assert!(
            most_gain(&swell, 0.0) < 1.0,
            "a swell counted at 0 %: {:.2}",
            most_gain(&swell, 0.0)
        );
        assert!(
            most_gain(&jump, 0.0) > 5.5,
            "a jump did not count at 0 %: {:.2}",
            most_gain(&jump, 0.0)
        );
        assert!((sensitivity_ratio(100.0) - 1.0).abs() < f64::EPSILON);
        assert!((level::to_db(sensitivity_ratio(0.0)) - 12.0).abs() < 1e-9);
    }

    // ── Bands ───────────────────────────────────────────────────────────────

    #[test]
    fn the_bands_sum_flat() {
        // ⛔ Unshaped, four bands sum back to the input's magnitude at every frequency.
        for freq in [60.0, 120.0, 500.0, 1_000.0, 2_500.0, 5_000.0, 12_000.0] {
            for bands in [2.0, 3.0, 4.0] {
                let tone = sine(freq, 0.5, 24_000, GATE_RATE);
                let mut device = shaper(&[(BANDS, bands)]);
                let out = render(&mut device, &tone, 441);
                let gain = level::to_db(magnitude_at(&out[12_000..], freq, GATE_RATE) / 0.5);
                assert!(
                    gain.abs() < 0.05,
                    "{bands} bands at {freq} Hz: {gain:.3} dB"
                );
            }
        }
    }

    #[test]
    fn each_band_takes_its_own_attack() {
        // ⛔ Two bands split at 1 kHz: the low band's attacks boosted 6 dB, the high band's cut
        // 6 dB — a low hit comes out louder and a high hit quieter: the transient's spectrum
        // shaped, not only its level.
        let low_hit = hit_at(150.0, 0.25);
        // ⚠ 6 kHz, well clear of the 1 kHz crossover: a hit an octave from it rings into the
        // other band as it starts.
        let high_hit = hit_at(6_000.0, 0.25);
        let settings = [
            (BANDS, 2.0),
            (CROSSOVER_1, 1_000.0),
            (BAND_ACTIVE, 1.0),
            (BAND_ATTACK, 6.0),
            (BAND_ATTACK + 1, -6.0),
        ];
        let low_gain = band_gain(&settings, &low_hit, 9_600..12_000);
        let high_gain = band_gain(&settings, &high_hit, 9_600..10_560);
        assert!(low_gain > 4.0, "the low hit moved {low_gain:.2} dB");
        assert!(high_gain < -4.0, "the high hit moved {high_gain:.2} dB");
    }

    /// ⚠ What `settings` (over bands) did to `signal`'s peak over `range`, against the same tree
    /// unshaped — the crossovers' own all-pass moves a hit's first peak, and that is not shaping.
    fn band_gain(settings: &[(usize, f64)], signal: &[f64], range: core::ops::Range<usize>) -> f64 {
        let tree: Vec<(usize, f64)> = settings
            .iter()
            .copied()
            .filter(|(index, _)| *index == BANDS || *index == CROSSOVER_1)
            .collect();
        let unshaped = render(&mut shaper(&tree), signal, 441);
        let shaped = render(&mut shaper(settings), signal, 441);
        peak_db(&shaped, range.clone()) - peak_db(&unshaped, range)
    }

    #[test]
    fn a_band_switched_off_plays_on_unshaped() {
        // ⛔ Two bands at 1 kHz, +6 dB of attack, the high band off: the high hit passes as the
        // tree left it, the low one is raised.
        let settings = [
            (ATTACK, 6.0),
            (BANDS, 2.0),
            (CROSSOVER_1, 1_000.0),
            (BAND_ACTIVE + 1, 0.0),
        ];
        let high_gain = band_gain(&settings, &hit_at(6_000.0, 0.25), 9_600..10_560);
        let low_gain = band_gain(&settings, &hit_at(150.0, 0.25), 9_600..12_000);
        assert!(
            high_gain.abs() < 0.3,
            "the switched-off band moved {high_gain:.2} dB"
        );
        assert!(low_gain > 5.0, "the band still on moved {low_gain:.2} dB");
    }

    // ── The guard and the pad ───────────────────────────────────────────────

    #[test]
    fn the_guard_holds_the_output_under_its_ceiling_after_the_output_gain() {
        // ⛔ The reference's order — mix, output, guard: a hot hit pushed +12 dB and the output
        // +6 dB never passes −0.1 dBFS, clipped or limited, and the reading says how much it took.
        let input = hit(0.9);
        for mode in [1.0, 2.0] {
            let mut device = shaper(&[(ATTACK, 12.0), (OUTPUT, 6.0), (GUARD_MODE, mode)]);
            let out = render(&mut device, &input, 441);
            let peak = out.iter().fold(0.0_f64, |w, s| w.max(s.abs()));
            assert!(
                peak <= level::from_db(-0.1) + 1e-12,
                "mode {mode}: the output reached {peak}"
            );
            assert!(
                peak > level::from_db(-1.0),
                "mode {mode}: the guard took too much ({peak})"
            );
        }
        // The reading: the held peak over the hit's onset, at the ceiling.
        let mut device = shaper(&[(ATTACK, 12.0), (OUTPUT, 6.0), (GUARD_MODE, 2.0)]);
        let _ = render(&mut device, &input[..10_000], 512);
        let mut shown = [0.0_f32; READINGS];
        assert!(device.readings(&mut shown));
        assert!(shown[reading::HELD_PEAK_DB] <= -0.099, "{shown:?}");
    }

    #[test]
    fn with_the_guard_off_the_over_reading_says_how_far_over() {
        let mut device = shaper(&[(ATTACK, 12.0), (OUTPUT, 6.0), (CLIP_GUARD, 0.0)]);
        let _ = render(&mut device, &hit(0.9)[..10_000], 512);
        let mut shown = [0.0_f32; READINGS];
        let _ = device.readings(&mut shown);
        let over = f64::from(shown[reading::HELD_PEAK_DB]);
        assert!(over > 6.0, "the held peak read {over:.2} dBFS");
        assert!((trim_to_full_scale(6.0, over) - (6.0 - over)).abs() < 1e-9);
        assert!(
            (trim_to_full_scale(0.0, -40.0) - 12.0).abs() < 1e-12,
            "held at the range"
        );
    }

    #[test]
    fn the_auto_pad_keeps_the_raised_attack_at_the_level_it_had() {
        // ⛔ +6 dB of attack padded 6 dB, on a tone that starts hard and holds: the onset's peak
        // where it was, the held tone 6 dB down once the attack has passed.
        let input = held(2_500.0, 0.25, 48_000);
        let mut device = shaper(&[(ATTACK, 6.0), (AUTO_PAD, 1.0)]);
        let out = render(&mut device, &input, 441);
        let peak = peak_db(&out, 9_600..10_560) - peak_db(&input, 9_600..10_560);
        let body = peak_db(&out, 50_000..51_000) - peak_db(&input, 50_000..51_000);
        assert!(peak.abs() < 0.5, "the padded peak moved {peak:.2} dB");
        assert!(
            (body - -6.0).abs() < 0.5,
            "the padded body moved {body:.2} dB"
        );
    }

    // ── Stereo ──────────────────────────────────────────────────────────────

    #[test]
    fn the_stereo_link_and_lean_choose_which_side_is_shaped() {
        // ⛔ A hit on the left over a tone on the right, against the same with no hit: the right
        // moves with the left's hit only when the pair is linked.
        let left = hit(0.25);
        let quiet = vec![0.0; left.len()];
        let right: Vec<f64> = sine(500.0, 0.1, left.len(), GATE_RATE);
        let run = |settings: &[(usize, f64)], left: &[f64]| {
            render_stereo(&mut shaper(settings), left, &right, 441)
        };
        let differs = |a: &[f64], b: &[f64]| {
            a.iter()
                .zip(b)
                .fold(0.0_f64, |most, (x, y)| most.max((x - y).abs()))
        };
        // Linked: the right takes the left's attack gain.
        let linked_hit = run(&[(ATTACK, 6.0)], &left);
        let linked_none = run(&[(ATTACK, 6.0)], &quiet);
        assert!(
            differs(&linked_hit.1, &linked_none.1) > 0.01,
            "linked, the right ignored the hit"
        );
        // Dual mono: the right is shaped by its own signal alone.
        let apart_hit = run(&[(ATTACK, 6.0), (STEREO_LINK, 0.0)], &left);
        let apart_none = run(&[(ATTACK, 6.0), (STEREO_LINK, 0.0)], &quiet);
        assert!(
            differs(&apart_hit.1, &apart_none.1) < 1e-12,
            "unlinked, the right heard the left"
        );
        let raised = peak_db(&apart_hit.0, 9_600..10_560) - peak_db(&left, 9_600..10_560);
        assert!(
            raised > 5.5,
            "unlinked, the left's hit moved {raised:.2} dB"
        );
        // Leaning all the way right: the left is not shaped at all.
        let leaning = run(&[(ATTACK, 6.0), (STEREO_LEAN, 100.0)], &left);
        assert!(
            differs(&leaning.0, &left) < 1e-12,
            "leaning right, the left was shaped"
        );
    }

    #[test]
    fn mid_side_shapes_the_mid_and_leaves_the_side_to_itself() {
        // ⛔ Unlinked in mid/side, the side is shaped by the side alone: a hit in the mid leaves
        // it as it was without one.
        let mid = hit(0.25);
        let side = sine(700.0, 0.05, mid.len(), GATE_RATE);
        let pair = |mid: &[f64]| -> (Vec<f64>, Vec<f64>) {
            (
                mid.iter().zip(&side).map(|(m, s)| m + s).collect(),
                mid.iter().zip(&side).map(|(m, s)| m - s).collect(),
            )
        };
        let settings = [(ATTACK, 6.0), (CHANNEL_MODE, 1.0), (STEREO_LINK, 0.0)];
        let sides = |mid: &[f64]| {
            let (left, right) = pair(mid);
            let (l, r) = render_stereo(&mut shaper(&settings), &left, &right, 441);
            let out_side: Vec<f64> = l.iter().zip(&r).map(|(a, b)| (a - b) * 0.5).collect();
            let out_mid: Vec<f64> = l.iter().zip(&r).map(|(a, b)| (a + b) * 0.5).collect();
            (out_mid, out_side)
        };
        let (with_mid, with_side) = sides(&mid);
        let (_, alone_side) = sides(&vec![0.0; mid.len()]);
        let worst = with_side
            .iter()
            .zip(&alone_side)
            .fold(0.0_f64, |most, (x, y)| most.max((x - y).abs()));
        assert!(
            worst < 1e-9,
            "the side moved {worst:e} with a hit in the mid"
        );
        let mid_gain = peak_db(&with_mid, 9_600..10_560) - peak_db(&mid, 9_600..10_560);
        assert!(mid_gain > 5.0, "the mid's hit moved {mid_gain:.2} dB");
    }

    #[test]
    fn delta_is_only_what_changed() {
        // ⛔ Delta plus the dry is the shaped signal, sample for sample, wideband and over bands
        // (where the dry is the tree's own sum).
        let input = hit(0.25);
        let shaped = render(&mut shaper(&[(ATTACK, 6.0)]), &input, 441);
        let change = render(&mut shaper(&[(ATTACK, 6.0), (DELTA, 1.0)]), &input, 441);
        let worst = (0..input.len())
            .map(|n| (change[n] + input[n] - shaped[n]).abs())
            .fold(0.0_f64, f64::max);
        assert!(worst < 1e-9, "delta and dry missed the shaped by {worst:e}");
        // Over bands, delta nulls against the unshaped tree.
        let unshaped = render(&mut shaper(&[(BANDS, 3.0)]), &input, 441);
        let shaped = render(&mut shaper(&[(ATTACK, 6.0), (BANDS, 3.0)]), &input, 441);
        let change = render(
            &mut shaper(&[(ATTACK, 6.0), (BANDS, 3.0), (DELTA, 1.0)]),
            &input,
            441,
        );
        let worst = (0..input.len())
            .map(|n| (change[n] + unshaped[n] - shaped[n]).abs())
            .fold(0.0_f64, f64::max);
        assert!(worst < 1e-9, "over bands delta missed by {worst:e}");
    }

    #[test]
    fn its_readings_follow_what_it_did() {
        let mut device = shaper(&[(ATTACK, 6.0), (AUTO_PAD, 1.0)]);
        let input = hit(0.25);
        let context = Context {
            sample_rate: GATE_RATE,
            rolling: true,
            ..Context::default()
        };
        let (mut l, mut r) = (input[..10_000].to_vec(), input[..10_000].to_vec());
        for (a, b) in l.chunks_mut(441).zip(r.chunks_mut(441)) {
            device.process(&mut Block {
                lanes: [a, b],
                notes: &[],
                context,
            });
        }
        let mut shown = [0.0_f32; READINGS];
        assert!(device.readings(&mut shown));
        assert!(
            (f64::from(shown[reading::PAD_DB]) - -6.0).abs() < 1e-6,
            "{shown:?}"
        );
        assert!(f64::from(shown[reading::GAIN_DB]) > 5.0, "{shown:?}");
        assert!(device.reduction_db().is_some_and(|db| db > 5.0));
    }
}
