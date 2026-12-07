//! `Wavelyne Multiband` — up to six bands of compression and expansion, upward and downward,
//! each band split from its neighbours or floating like an EQ bell (TASK-625).
//!
//! ## ⛔ The engine is a piece of its own
//!
//! [`Engine`] does the work and [`Config`] says what to do: the device turns its controls into a
//! `Config` once a block and hands the engine its block. ⛔ **`Wavelyne Compressor`'s three-band
//! upward-and-downward style runs on this engine, never on a second one** (never two of the same):
//! it builds [`Config::up_and_down`] from its own threshold, ratio, knee and times, holds an
//! [`Engine`], and calls [`Engine::configure`] and [`Engine::process`], its side-chain the key
//! every band hears (`compressor::run_three_band`).
//!
//! ## ⛔ The three crossover phases (`crate::crossover`)
//!
//! - **Minimum**: the Linkwitz-Riley tree with its all-pass corrections, zero latency, the phase
//!   turned at each corner. ⚠ The default, and what every project before TASK-625 had.
//! - **Linear**: the bands as zero-phase gains on a frame's bins; the bands sum to the input one
//!   frame (about 85 ms) late.
//! - **Adaptive**: no split in the audio — a shelf at each corner whose gain is the ratio of the
//!   bands either side, so a band that is not moving turns no phase and the device nulls against
//!   its input; the phase moves only where and while a band's gain does. Zero latency. (The
//!   reference's "dynamic phase", built our own way: the patents file's note.) The detectors still
//!   hear the Linkwitz-Riley bands.
//!
//! ## ⛔ One gain computer
//!
//! Every stage — downward and upward compression, downward and upward expansion — is
//! [`gain_reduction_db`], mirrored where the stage is below its threshold: the one curve and knee
//! every dynamics device in the crate uses ([`band_gain_db`]).
//!
//! ## ⛔ Linked by default — the same rule `dynamics/mod.rs` has
//!
//! A band's detector hears the louder of the two channels and its gain moves both, unless its
//! Link is turned down (each side its own, blended) or it works on the mid or the side alone.

use crate::crossover::{
    band_curve, linear_frame, normalised_band_pass, BandFrames, CurveShape, FrameWork,
    ShelfCascade, Slope, Tree, MAX_BANDS, MAX_CORNERS,
};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::dynamics::{
    expansion_above_db, expansion_below_db, gain_reduction_db, upward_gain_db,
};
use crate::devices::{DryPath, Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::filter::{Band, Coefficients, OnePole, Svf};
use crate::level;
use crate::oversample::Oversampler;

/// How many bands the panel had before TASK-625, laid out as the first blocks.
const LEGACY_BANDS: usize = 4;
/// How many of a band's controls are in its first block (the four legacy bands' and the two late
/// ones').
const PER_BAND: usize = 7;
/// How many of a band's controls TASK-625 appended, per band.
const PER_EXTRA: usize = 17;

/// ⛔ **How far below its threshold upward compression keeps working.** An upward compressor with
/// no floor is a noise amplifier: the quietest thing in the band would get the most gain.
const UPWARD_RANGE_DB: f64 = 40.0;

/// `ln(10) / 20`: a gain in decibels to the exponent of its amplitude.
const DB_TO_LN: f64 = core::f64::consts::LN_10 / 20.0;

/// ⛔ TASK-636: **a band's gain from decibels, every sample of every band** — `level::from_db`'s
/// amplitude through `exp` rather than `powf` (the dearer call, twelve a sample at six unlinked
/// bands, four times that at 4x): the same to a few units in the last place, exactly one at 0 dB
/// and nothing at silence.
fn gain_of_db(db: f64) -> f64 {
    if db == 0.0 {
        1.0
    } else if db <= level::SILENCE_DB {
        0.0
    } else {
        (db * DB_TO_LN).exp()
    }
}

/// ⛔ **The smallest ratio between two corners.** Corners that would cross are clamped rather than
/// refused: a producer dragging one past another feels it stop.
const MIN_SPREAD: f64 = 1.05;

/// ⛔ The up-and-down mode's fixed corners (about 88 Hz and 2.5 kHz, as the three-band upward and
/// downward processors split).
pub(crate) const UP_AND_DOWN_CORNERS: [f64; 2] = [88.0, 2_500.0];
/// ⚠ The up-and-down mode's downward stage: near enough a wall at the threshold.
const UP_AND_DOWN_DOWN_RATIO: f64 = 60.0;
/// The up-and-down mode's upward stage.
const UP_AND_DOWN_UP_RATIO: f64 = 4.0;

/// The longest lookahead, in seconds.
const MAX_LOOKAHEAD_S: f64 = 0.020;
/// The oversampling factors the selector offers.
const FACTORS: [usize; 3] = [1, 2, 4];
/// ⛔ How often (in samples) a moving release law re-solves its times: often enough to follow a
/// reduction, rarely enough that two `exp` a band are nothing.
const RELEASE_EVERY: usize = 16;

/// `Wavelyne Multiband`'s control indices.
mod multiband_device {
    /// The first crossover.
    pub(super) const CROSSOVER_1: usize = 0;
    /// The second.
    pub(super) const CROSSOVER_2: usize = 1;
    /// The third.
    pub(super) const CROSSOVER_3: usize = 2;
    /// Where the first four bands' blocks start.
    pub(super) const FIRST_BAND: usize = 3;
    /// Dry/wet.
    pub(super) const MIX: usize = FIRST_BAND + super::LEGACY_BANDS * super::PER_BAND;
    /// Output trim.
    pub(super) const OUTPUT: usize = MIX + 1;
    // ── TASK-625, appended ──────────────────────────────────────────────────
    /// How many bands are in use, 1 to 6.
    pub(super) const BANDS: usize = OUTPUT + 1;
    /// The fourth crossover.
    pub(super) const CROSSOVER_4: usize = BANDS + 1;
    /// The fifth.
    pub(super) const CROSSOVER_5: usize = CROSSOVER_4 + 1;
    /// Minimum, linear or adaptive phase.
    pub(super) const PHASE: usize = CROSSOVER_5 + 1;
    /// 6 to 48 dB/oct.
    pub(super) const SLOPE: usize = PHASE + 1;
    /// Off, 2× or 4×.
    pub(super) const OVERSAMPLING: usize = SLOPE + 1;
    /// The lookahead, in milliseconds (each band takes its share).
    pub(super) const LOOKAHEAD: usize = OVERSAMPLING + 1;
    /// Off, the trigger, or what changed.
    pub(super) const LISTEN: usize = LOOKAHEAD + 1;
    /// Multiband, or the three-band up-and-down mode.
    pub(super) const MODE: usize = LISTEN + 1;
    /// How much of every gain change is applied, 0–200 %.
    pub(super) const DEPTH: usize = MODE + 1;
    /// Every attack and release scaled.
    pub(super) const TIME: usize = DEPTH + 1;
    /// The input's gain.
    pub(super) const INPUT: usize = TIME + 1;
    /// Every upward stage scaled.
    pub(super) const UPWARD: usize = INPUT + 1;
    /// Every downward stage scaled.
    pub(super) const DOWNWARD: usize = UPWARD + 1;
    /// Every band's threshold moved together.
    pub(super) const THRESHOLD_OFFSET: usize = DOWNWARD + 1;
    /// Every band's range moved together.
    pub(super) const RANGE_OFFSET: usize = THRESHOLD_OFFSET + 1;
    /// Manual, auto, dense or smooth release.
    pub(super) const RELEASE_MODE: usize = RANGE_OFFSET + 1;
    /// Where bands 5 and 6's first blocks start, laid out as bands 1–4's.
    pub(super) const LATE_BANDS: usize = RELEASE_MODE + 1;
    /// Where the per-band blocks TASK-625 appended start.
    pub(super) const FIRST_EXTRA: usize = LATE_BANDS + 2 * super::PER_BAND;
    /// How many controls in all, from the index arithmetic.
    #[cfg(test)]
    pub(super) const COUNT: usize = FIRST_EXTRA + super::MAX_BANDS * super::PER_EXTRA;
}

/// The offsets within one band's first block, in panel order.
mod band {
    /// Where it starts working.
    pub(super) const THRESHOLD: usize = 0;
    /// How hard the downward stage works.
    pub(super) const RATIO_DOWN: usize = 1;
    /// How hard the upward stage works.
    pub(super) const RATIO_UP: usize = 2;
    /// How fast it grabs.
    pub(super) const ATTACK: usize = 3;
    /// How fast it lets go.
    pub(super) const RELEASE: usize = 4;
    /// The band's own output level.
    pub(super) const GAIN: usize = 5;
    /// Normal, muted, soloed or bypassed.
    pub(super) const STATE: usize = 6;
}

/// The offsets within one band's appended block (TASK-625), in panel order.
mod extra {
    /// The knee, in dB.
    pub(super) const KNEE: usize = 0;
    /// The most gain change, in dB.
    pub(super) const RANGE: usize = 1;
    /// Compress or expand.
    pub(super) const MODE: usize = 2;
    /// How far under the threshold the lower stage starts.
    pub(super) const GAP: usize = 3;
    /// The downward stage, on or off.
    pub(super) const DOWN: usize = 4;
    /// The upward stage, on or off.
    pub(super) const UP: usize = 5;
    /// This band's share of the lookahead.
    pub(super) const LOOKAHEAD: usize = 6;
    /// Floating like an EQ bell rather than split.
    pub(super) const FLOATING: usize = 7;
    /// A floating band's centre.
    pub(super) const FREQUENCY: usize = 8;
    /// A floating band's Q.
    pub(super) const Q: usize = 9;
    /// The input or the external key.
    pub(super) const TRIGGER: usize = 10;
    /// The band, the whole range, or a free range.
    pub(super) const DETECT: usize = 11;
    /// The free range's bottom.
    pub(super) const DETECT_LOW: usize = 12;
    /// The free range's top.
    pub(super) const DETECT_HIGH: usize = 13;
    /// How linked the two sides' detectors are.
    pub(super) const LINK: usize = 14;
    /// Stereo, the mid alone or the side alone.
    pub(super) const CHANNELS: usize = 15;
    /// The band's mid/side balance.
    pub(super) const MID_SIDE: usize = 16;
}

/// ⛔ **The first control index of band `index`'s first block.** Bands 1–4 sit where they always
/// did; bands 5 and 6 after the globals TASK-625 appended.
pub(crate) const fn band_base(index: usize) -> usize {
    if index < LEGACY_BANDS {
        multiband_device::FIRST_BAND + index * PER_BAND
    } else {
        multiband_device::LATE_BANDS + (index - LEGACY_BANDS) * PER_BAND
    }
}

/// The first control index of band `index`'s appended block.
pub(crate) const fn extra_base(index: usize) -> usize {
    multiband_device::FIRST_EXTRA + index * PER_EXTRA
}

// ── What the engine is told ─────────────────────────────────────────────────

/// ⛔ **How the crossovers treat phase.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Phase {
    /// The Linkwitz-Riley tree: zero latency, the phase turned at each corner.
    #[default]
    Minimum,
    /// Zero-phase bands, one frame late.
    Linear,
    /// No phase turned where no gain moves.
    Adaptive,
}

/// What a band's state selector says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum State {
    /// Heard and working.
    #[default]
    Normal,
    /// Not heard.
    Mute,
    /// The only ones heard.
    Solo,
    /// Heard, untouched.
    Bypass,
}

/// What a band's detector listens to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Trigger {
    /// The device's own input.
    #[default]
    Input,
    /// The external key (the input when none is routed).
    Key,
}

/// Which part of the trigger a band's detector hears.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Region {
    /// The band itself.
    #[default]
    Band,
    /// The whole range.
    Wide,
    /// A range of its own, in Hz.
    Free {
        /// Its bottom.
        low_hz: f64,
        /// Its top.
        high_hz: f64,
    },
}

/// Which channels a band works on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Lanes {
    /// Left and right, linked as the band's Link says.
    #[default]
    Stereo,
    /// The mid alone.
    Mid,
    /// The side alone.
    Side,
}

/// ⛔ **How a band's release moves with what it is doing** (TASK-625: release laws of ours).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ReleaseLaw {
    /// The release control, as set.
    #[default]
    Manual,
    /// Programme-dependent: a transient (the envelope well over its own slow average) lets go
    /// four times faster than sustained material.
    Auto,
    /// Faster as the reduction nears nothing, slower when it is deep — density.
    Dense,
    /// Slower as the reduction nears nothing, faster when it is deep — an optical brake.
    Smooth,
}

/// What the output plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Listen {
    /// The processed signal.
    #[default]
    Off,
    /// What the soloed bands' detectors hear (every band's when none is soloed).
    Trigger,
    /// Only what the processing changed.
    Delta,
}

/// ⛔ **What one band does.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BandConfig {
    /// The upper threshold, in dB: the stages above it work from here.
    pub(crate) threshold_db: f64,
    /// How far under it the lower threshold sits, in dB.
    pub(crate) gap_db: f64,
    /// The downward stage's ratio.
    pub(crate) ratio_down: f64,
    /// The upward stage's ratio.
    pub(crate) ratio_up: f64,
    /// The knee, in dB.
    pub(crate) knee_db: f64,
    /// The most gain change either way, in dB.
    pub(crate) range_db: f64,
    /// ⚠ `false`: compression (down above the threshold, up below the lower one). `true`:
    /// expansion (down below the lower threshold, gating at high ratios; up above the threshold,
    /// transients lifted).
    pub(crate) expand: bool,
    /// The downward stage on.
    pub(crate) down_on: bool,
    /// The upward stage on.
    pub(crate) up_on: bool,
    /// Attack, in seconds.
    pub(crate) attack_s: f64,
    /// Release, in seconds.
    pub(crate) release_s: f64,
    /// The band's output level, in dB.
    pub(crate) gain_db: f64,
    /// Normal, muted, soloed or bypassed.
    pub(crate) state: State,
    /// Its share of the engine's lookahead, `0.0 ..= 1.0`.
    pub(crate) lookahead: f64,
    /// `Some((centre, q))` when the band floats like an EQ bell.
    pub(crate) floating: Option<(f64, f64)>,
    /// What its detector listens to.
    pub(crate) trigger: Trigger,
    /// Which part of it.
    pub(crate) region: Region,
    /// How linked the two sides are, `0.0 ..= 1.0`.
    pub(crate) link: f64,
    /// Stereo, mid or side.
    pub(crate) lanes: Lanes,
    /// The mid/side balance of what it outputs, `-1.0` (mid only) to `1.0` (side only).
    pub(crate) mid_side: f64,
}

impl BandConfig {
    /// A band that does nothing yet: a 2:1 downward compressor at −18 dB, as the panel opens.
    pub(crate) const DEFAULT: Self = Self {
        threshold_db: -18.0,
        gap_db: 0.0,
        ratio_down: 2.0,
        ratio_up: 1.0,
        knee_db: 6.0,
        range_db: 60.0,
        expand: false,
        down_on: true,
        up_on: true,
        attack_s: 0.010,
        release_s: 0.150,
        gain_db: 0.0,
        state: State::Normal,
        lookahead: 1.0,
        floating: None,
        trigger: Trigger::Input,
        region: Region::Band,
        link: 1.0,
        lanes: Lanes::Stereo,
        mid_side: 0.0,
    };
}

/// ⛔ **Everything the engine is told, once a block.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Config {
    /// How many bands are in use, 1 to [`MAX_BANDS`].
    pub(crate) bands: usize,
    /// Each band.
    pub(crate) band: [BandConfig; MAX_BANDS],
    /// ⚠ `corners[k]` sits between band `k` and band `k + 1`. A floating band leaves its corner
    /// to the split bands around it: the corner between two split bands is the one just under
    /// the higher of them.
    pub(crate) corners: [f64; MAX_CORNERS],
    /// How the crossovers treat phase.
    pub(crate) phase: Phase,
    /// How steep they are.
    pub(crate) slope: Slope,
    /// 1, 2 or 4.
    pub(crate) oversampling: usize,
    /// The lookahead, in seconds.
    pub(crate) lookahead_s: f64,
    /// How much of every gain change is applied (`1.0` all of it, up to `2.0`).
    pub(crate) depth: f64,
    /// Every upward gain change scaled.
    pub(crate) upward: f64,
    /// Every downward one scaled.
    pub(crate) downward: f64,
    /// The input's gain, in dB.
    pub(crate) input_db: f64,
    /// The output's gain, in dB.
    pub(crate) output_db: f64,
    /// Dry/wet, `0.0 ..= 1.0`.
    pub(crate) mix: f64,
    /// How releases move.
    pub(crate) release_law: ReleaseLaw,
    /// What the output plays.
    pub(crate) listen: Listen,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            bands: LEGACY_BANDS,
            band: [BandConfig::DEFAULT; MAX_BANDS],
            corners: [120.0, 800.0, 5_000.0, 9_000.0, 14_000.0],
            phase: Phase::Minimum,
            slope: Slope::TwentyFour,
            oversampling: 1,
            lookahead_s: 0.0,
            depth: 1.0,
            upward: 1.0,
            downward: 1.0,
            input_db: 0.0,
            output_db: 0.0,
            mix: 1.0,
            release_law: ReleaseLaw::Manual,
            listen: Listen::Off,
        }
    }
}

impl Config {
    /// ⛔⛔ **THE ENTRY FOR A THREE-BAND UPWARD-AND-DOWNWARD STYLE** — `Wavelyne Compressor`'s
    /// (TASK-622's fourteenth style) and this device's own Up and Down mode.
    ///
    /// Three bands split at [`UP_AND_DOWN_CORNERS`], each compressed downward above
    /// `threshold_db` and upward below it at `ratio`, with one `knee_db` blending the two stages
    /// (the threshold is the target level), and one attack and release. Everything else at its
    /// default; the caller moves what it has (`depth`, `input_db`, a band's `gain_db`).
    /// ⛔ `Wavelyne Compressor`'s Three-Band style is this (`compressor::three_band_config`).
    pub(crate) fn up_and_down(
        threshold_db: f64,
        ratio: f64,
        knee_db: f64,
        attack_s: f64,
        release_s: f64,
    ) -> Self {
        let band = BandConfig {
            threshold_db,
            ratio_down: ratio,
            ratio_up: ratio,
            knee_db,
            attack_s,
            release_s,
            ..BandConfig::DEFAULT
        };
        let mut corners = Self::default().corners;
        corners[..2].copy_from_slice(&UP_AND_DOWN_CORNERS);
        Self {
            bands: 3,
            band: [band; MAX_BANDS],
            corners,
            ..Self::default()
        }
    }

    /// ⛔ **The latency this config asks for**, in samples at `sample_rate`: the oversampler's
    /// round trip, the lookahead and, in linear phase, the frame.
    pub(crate) fn latency_at(&self, sample_rate: f64) -> usize {
        let factor = self.oversampling;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let round_trip = (2.0 * Oversampler::kernel_latency_at(factor)).round() as usize;
        let frame = if self.phase == Phase::Linear {
            linear_frame(sample_rate)
        } else {
            0
        };
        round_trip + lookahead_samples(self.lookahead_s, sample_rate) + frame
    }
}

/// The lookahead in samples at `sample_rate`.
fn lookahead_samples(seconds: f64, sample_rate: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let samples = (seconds.clamp(0.0, MAX_LOOKAHEAD_S) * sample_rate).round() as usize;
    samples
}

/// ⛔⛔ **The gain one band applies at this level**, in dB — every stage on the one gain computer
/// and its one set of mirrors (`devices::dynamics`).
///
/// - Compression: [`gain_reduction_db`] above the threshold (downward), and
///   [`upward_gain_db`] about the lower threshold below it (upward), floored
///   [`UPWARD_RANGE_DB`] under it.
/// - Expansion: [`expansion_below_db`] under the lower threshold, every dB under taking
///   `ratio_down − 1` more away (gating at high ratios); [`expansion_above_db`] over the
///   threshold, every dB over adding `ratio_up − 1` (transients lifted).
///
/// `down_scale` and `up_scale` scale each direction (depth, the up-and-down amounts); the sum is
/// held within the band's range.
pub(crate) fn band_gain_db(
    level_db: f64,
    band: &BandConfig,
    down_scale: f64,
    up_scale: f64,
) -> f64 {
    let high = band.threshold_db;
    let low = high - band.gap_db.max(0.0);
    let knee = band.knee_db;
    let (down, up) = if band.expand {
        let down = if band.down_on && band.ratio_down > 1.0 {
            expansion_below_db(level_db, low, band.ratio_down - 1.0, knee)
        } else {
            0.0
        };
        let up = if band.up_on && band.ratio_up > 1.0 {
            expansion_above_db(level_db, high, band.ratio_up - 1.0, knee)
        } else {
            0.0
        };
        (down, up)
    } else {
        let down = if band.down_on {
            gain_reduction_db(level_db, high, band.ratio_down, knee)
        } else {
            0.0
        };
        let up = if band.up_on && band.ratio_up > 1.0 {
            // ⛔ Floored: below `low − UPWARD_RANGE_DB` the lift stops growing.
            upward_gain_db(
                level_db.max(low - UPWARD_RANGE_DB),
                low,
                band.ratio_up,
                knee,
            )
        } else {
            0.0
        };
        (down, up)
    };
    let range = band.range_db.max(0.0);
    down.mul_add(down_scale, up * up_scale).clamp(-range, range)
}

// ── The engine ──────────────────────────────────────────────────────────────

/// What the engine works out from a [`Config`] before a block: which bands split, which float,
/// and the corners between them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Plan {
    /// How many bands are in the split.
    splits: usize,
    /// The slot of each.
    split_slot: [usize; MAX_BANDS],
    /// Each slot's place in the split.
    place: [usize; MAX_BANDS],
    /// How many float.
    floats: usize,
    /// The slot of each.
    float_slot: [usize; MAX_BANDS],
    /// The corners between the split bands, rising.
    corners: [f64; MAX_CORNERS],
    /// Whether any band is soloed.
    soloing: bool,
    /// Whether any band is soloed or muted.
    singling: bool,
    /// Whether any split band hears its own band of the input.
    det_tree: bool,
    /// Whether any split band hears its own band of the key.
    key_tree: bool,
    /// Whether the adaptive path needs its mid/side pass.
    mid_side_pass: bool,
}

/// What, if it changes, the filters are laid in again for.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Design {
    /// The engine's rate.
    rate: f64,
    /// The phase.
    phase: Phase,
    /// The slope.
    slope: Slope,
    /// The split.
    splits: usize,
    /// Its corners.
    corners: [f64; MAX_CORNERS],
    /// Each slot's float (centre, Q).
    floating: [Option<(f64, f64)>; MAX_BANDS],
    /// Each slot's free range.
    free: [Option<(f64, f64)>; MAX_BANDS],
    /// The bands in use.
    bands: usize,
}

/// ⛔ **Everything that runs at the engine's rate** — split from [`Engine`] so the oversamplers can
/// lend their buffers while it works.
struct Core {
    /// The engine's rate (the host's times the oversampling).
    rate: f64,
    /// What it was told.
    config: Config,
    /// What that works out to.
    plan: Plan,
    /// What the filters were laid in for.
    design: Option<Design>,
    /// The audio's split, per channel.
    audio_tree: [Tree; CHANNELS],
    /// The detectors' split of the input, per channel.
    det_tree: [Tree; CHANNELS],
    /// The detectors' split of the key, per channel.
    key_tree: [Tree; CHANNELS],
    /// ⚠ The adaptive path: `[the left/right pass, the mid/side pass][lane]`.
    shelves: [[ShelfCascade; CHANNELS]; 2],
    /// Each floating band's dynamic bell, per lane.
    bells: [[Svf; CHANNELS]; MAX_BANDS],
    /// Each floating band's bell, designed at 0 dB.
    bell_designs: [Coefficients; MAX_BANDS],
    /// Each floating band's region, heard alone (solo), per channel.
    float_audio: [[Svf; CHANNELS]; MAX_BANDS],
    /// Each floating band's region, for its detector, per channel.
    float_detect: [[Svf; CHANNELS]; MAX_BANDS],
    /// Each band's free detection range: a high-pass then a low-pass, per channel.
    free_detect: [[[Svf; 2]; CHANNELS]; MAX_BANDS],
    /// The linear-phase split, per channel.
    frames: BandFrames,
    /// The spectra the frames are worked in.
    work: FrameWork,
    /// Each linear output's gain per bin: the split bands, then the floating ones.
    curves: [Vec<f64>; MAX_BANDS],
    /// The audio's lookahead delay, per channel.
    input_delay: [DryPath; CHANNELS],
    /// ⚠ The detectors' inputs (input, then key) held back by the linear frame.
    det_input_delay: [DryPath; 2 * CHANNELS],
    /// Each band's detection signal, held back by the lookahead it does not take.
    det_delay: [[DryPath; CHANNELS]; MAX_BANDS],
    /// Each band's detectors: linked (or mid, or side), then each side its own.
    followers: [[Follower; 3]; MAX_BANDS],
    /// ⚠ Each band's slow average of its envelope, for the auto release.
    sustain: [OnePole; MAX_BANDS],
    /// Samples until the release laws re-solve.
    release_tick: usize,
    /// ⚠ Each band's attack and release as last laid into its followers (`None`: lay them in).
    times: [Option<(f64, f64)>; MAX_BANDS],
    /// The release law the times were laid in for.
    law: ReleaseLaw,
    /// Each band's output level, smoothed.
    trims: [Smoothed; MAX_BANDS],
    /// The input's gain, smoothed.
    input: Smoothed,
    /// The output's, smoothed.
    output: Smoothed,
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// Each band's last gain change, in dB (the deeper lane).
    last_gain_db: [f64; MAX_BANDS],
    /// Each band's most extreme gain change this block, in dB.
    block_gain_db: [f64; MAX_BANDS],
    /// ⚠ Whether the linear phase's frames were allocated (`Engine::prepare`), or a config asking
    /// for linear phase runs minimum phase (`Engine::prepare_without_linear_phase`).
    linear_ready: bool,
}

/// ⛔⛔ **THE MULTIBAND ENGINE** — the reusable piece (see the module note).
///
/// ▶ `new` → `prepare` (allocates everything, off the audio thread) → per block `configure` then
/// `process`. ⛔ `configure` and `process` allocate nothing, in any mode, at any oversampling.
pub(crate) struct Engine {
    /// The host's rate.
    base_rate: f64,
    /// The longest block it was prepared for.
    max_block: usize,
    /// The oversampling in use.
    factor: usize,
    /// The work at the engine's rate.
    core: Core,
    /// Per channel, the 2× and the 4× oversampler.
    oversamplers: [[Oversampler; 2]; CHANNELS],
    /// The key, held at the high rate.
    key_high: [Vec<f64>; CHANNELS],
}

impl Engine {
    /// An engine at its defaults; nothing is sized until [`Self::prepare`].
    pub(crate) fn new() -> Self {
        Self {
            base_rate: 48_000.0,
            max_block: 0,
            factor: 1,
            core: Core::new(),
            oversamplers: core::array::from_fn(|_| {
                [Oversampler::new(2, 1), Oversampler::new(4, 1)]
            }),
            key_high: [Vec::new(), Vec::new()],
        }
    }

    /// ⛔ **Sized here, allocated here, and nowhere else**: every mode's buffers at their largest,
    /// so a producer switching phase or oversampling mid-song allocates nothing.
    pub(crate) fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.prepare_with(sample_rate, max_block, true);
    }

    /// ⛔ **[`Self::prepare`] without the linear phase's frames** — for a host that never asks for
    /// it (`Wavelyne Compressor`'s style): the frames are most of the engine's memory (about
    /// 3 MB at 48 kHz), and a config asking for linear phase here runs minimum phase instead.
    pub(crate) fn prepare_without_linear_phase(&mut self, sample_rate: f64, max_block: usize) {
        self.prepare_with(sample_rate, max_block, false);
    }

    /// ⛔⛔ **The linear phase's frames built or let go** — TASK-679D's RAM rule: about 3 MB at
    /// 48 kHz, held by every Wavelyne Multiband whatever its Crossover Phase. Prepared again, with
    /// them or without, only when that changes (every buffer emptied, as a fresh one). ⚠ Allocates:
    /// off the audio thread only — Wavelyne Multiband's `set_param` for Crossover Phase, which
    /// `StockDevice::param_is_realtime` keeps off it.
    pub(crate) fn provision_linear(&mut self, linear: bool) {
        if self.max_block == 0 || self.core.linear_ready == linear {
            return;
        }
        self.prepare_with(self.base_rate, self.max_block, linear);
    }

    /// Whether the linear phase's frames are built ([`Self::provision_linear`]): without them a
    /// config asking for linear phase runs minimum phase, and its latency is minimum phase's.
    pub(crate) const fn linear_ready(&self) -> bool {
        self.core.linear_ready
    }

    /// Both preparations.
    fn prepare_with(&mut self, sample_rate: f64, max_block: usize, linear: bool) {
        let rate = crate::devices::usable_rate(sample_rate);
        let max_block = max_block.max(1);
        self.base_rate = rate;
        self.max_block = max_block;
        let top = FACTORS[FACTORS.len() - 1];
        self.oversamplers = core::array::from_fn(|_| {
            [
                Oversampler::new(2, max_block),
                Oversampler::new(4, max_block),
            ]
        });
        self.key_high = [vec![0.0; max_block * top], vec![0.0; max_block * top]];
        let max_frame = if linear { linear_frame(rate) * top } else { 0 };
        #[allow(clippy::cast_precision_loss)]
        let max_lookahead = lookahead_samples(MAX_LOOKAHEAD_S, rate * top as f64);
        let core = &mut self.core;
        core.linear_ready = linear;
        if linear {
            core.frames = BandFrames::new(max_frame, CHANNELS);
            core.work = FrameWork::new(max_frame);
            core.curves = core::array::from_fn(|_| vec![0.0; max_frame / 2 + 1]);
        } else {
            core.frames = BandFrames::default();
            core.work = FrameWork::default();
            core.curves = core::array::from_fn(|_| Vec::new());
        }
        for line in &mut core.input_delay {
            line.prepare(max_lookahead + 1);
        }
        for line in &mut core.det_input_delay {
            line.prepare(max_frame + 1);
        }
        for band in &mut core.det_delay {
            for line in band {
                line.prepare(max_lookahead + 1);
            }
        }
        core.design = None;
        let config = core.config;
        self.factor = 0;
        self.configure(&config);
        self.settle();
    }

    /// ⛔ **Take this block's config.** Lays the filters in again only when something they are
    /// built from moved. The audio thread: nothing allocated.
    pub(crate) fn configure(&mut self, config: &Config) {
        let factor = FACTORS
            .iter()
            .copied()
            .find(|candidate| *candidate == config.oversampling)
            .unwrap_or(1);
        if factor != self.factor {
            self.factor = factor;
            for pair in &mut self.oversamplers {
                for oversampler in pair {
                    oversampler.reset();
                }
            }
            #[allow(clippy::cast_precision_loss)]
            let rate = self.base_rate * factor as f64;
            self.core.retime(rate, self.base_rate);
        }
        let mut config = *config;
        config.oversampling = factor;
        self.core.configure(&config, self.base_rate);
    }

    /// ⛔ Every smoothed control where its control is, now (CRD16). Off the audio thread.
    pub(crate) fn settle(&mut self) {
        self.core.settle();
    }

    /// Empty every filter, line and detector.
    pub(crate) fn reset(&mut self) {
        for pair in &mut self.oversamplers {
            for oversampler in pair {
                oversampler.reset();
            }
        }
        self.core.reset();
    }

    /// ⛔ **What the graph has to delay everything else by**, exactly.
    pub(crate) fn latency_samples(&self) -> usize {
        let mut config = self.core.config;
        config.oversampling = self.factor.max(1);
        config.latency_at(self.base_rate)
    }

    /// ⛔ The deepest gain change any band made in the last block, in dB (negative for a cut).
    pub(crate) fn reduction_db(&self) -> f64 {
        self.core
            .block_gain_db
            .iter()
            .take(self.core.config.bands)
            .copied()
            .fold(0.0, f64::min)
    }

    /// Each band's most extreme gain change in the last block, in dB.
    pub(crate) fn band_gains_db(&self) -> [f64; MAX_BANDS] {
        self.core.block_gain_db
    }

    /// ⛔⛔ **One block, in place.** `key` is the external key, one lane per channel, as long as the
    /// block; `None` when nothing is routed (a band set to the key then hears the input). The
    /// audio thread: nothing allocated, no lock.
    pub(crate) fn process(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        key: Option<[&[f64]; CHANNELS]>,
    ) {
        let frames = left.len().min(right.len());
        self.core.block_gain_db = [0.0; MAX_BANDS];
        let mut at = 0;
        while at < frames {
            let take = (frames - at).min(self.max_block.max(1));
            let lanes = (&mut left[at..at + take], &mut right[at..at + take]);
            let key_part = key.map(|[l, r]| {
                [
                    &l[at.min(l.len())..(at + take).min(l.len())],
                    &r[at.min(r.len())..(at + take).min(r.len())],
                ]
            });
            self.run_chunk(lanes.0, lanes.1, key_part);
            at += take;
        }
    }

    /// One chunk no longer than the oversamplers were sized for.
    fn run_chunk(&mut self, left: &mut [f64], right: &mut [f64], key: Option<[&[f64]; CHANNELS]>) {
        if self.factor <= 1 {
            self.core.run(left, right, key);
            return;
        }
        let which = usize::from(self.factor == 4);
        let Self {
            core,
            oversamplers,
            key_high,
            factor,
            ..
        } = self;
        let [left_bank, right_bank] = oversamplers;
        let (up_left, up_right) = (&mut left_bank[which], &mut right_bank[which]);
        let (Ok(length), Ok(_)) = (up_left.up(left), up_right.up(right)) else {
            core.run(left, right, key);
            return;
        };
        // ⚠ The key at the high rate, each sample held: a detector reads its level, not its
        // spectrum above the base rate's Nyquist.
        let held = key.map(|lanes| {
            for (channel, lane) in lanes.iter().enumerate() {
                let line = &mut key_high[channel];
                for (index, slot) in line.iter_mut().enumerate().take(length) {
                    *slot = lane.get(index / *factor).copied().unwrap_or(0.0);
                }
            }
        });
        let key_lanes = held
            .filter(|&()| key_high[0].len() >= length && key_high[1].len() >= length)
            .map(|()| [&key_high[0][..length], &key_high[1][..length]]);
        core.run(up_left.high(length), up_right.high(length), key_lanes);
        up_left.down(left);
        up_right.down(right);
    }
}

impl Core {
    /// Every piece at its default, unsized.
    fn new() -> Self {
        Self {
            rate: 48_000.0,
            config: Config::default(),
            plan: Plan::default(),
            design: None,
            audio_tree: [Tree::default(), Tree::default()],
            det_tree: [Tree::default(), Tree::default()],
            key_tree: [Tree::default(), Tree::default()],
            shelves: [[ShelfCascade::default(); CHANNELS]; 2],
            bells: [[Svf::default(); CHANNELS]; MAX_BANDS],
            bell_designs: [Coefficients::default(); MAX_BANDS],
            float_audio: [[Svf::default(); CHANNELS]; MAX_BANDS],
            float_detect: [[Svf::default(); CHANNELS]; MAX_BANDS],
            free_detect: [[[Svf::default(); 2]; CHANNELS]; MAX_BANDS],
            frames: BandFrames::default(),
            work: FrameWork::default(),
            curves: core::array::from_fn(|_| Vec::new()),
            input_delay: [DryPath::default(), DryPath::default()],
            det_input_delay: core::array::from_fn(|_| DryPath::default()),
            det_delay: core::array::from_fn(|_| [DryPath::default(), DryPath::default()]),
            followers: [[Follower::new(Detection::Rms, 0.010, 0.150, 48_000.0); 3]; MAX_BANDS],
            sustain: [OnePole::default(); MAX_BANDS],
            release_tick: 0,
            times: [None; MAX_BANDS],
            law: ReleaseLaw::Manual,
            trims: [Smoothed::glide(1.0); MAX_BANDS],
            input: Smoothed::glide(1.0),
            output: Smoothed::glide(1.0),
            mix: Smoothed::glide(1.0),
            last_gain_db: [0.0; MAX_BANDS],
            block_gain_db: [0.0; MAX_BANDS],
            linear_ready: false,
        }
    }

    /// ⛔ A new engine rate (the oversampling moved): everything timed or tuned by the rate is
    /// laid in again, every line emptied.
    fn retime(&mut self, rate: f64, base_rate: f64) {
        self.rate = rate;
        let factor = (rate / base_rate).round().max(1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frame = linear_frame(base_rate) * factor as usize;
        self.frames.set_frame(frame);
        for smoothed in
            self.trims
                .iter_mut()
                .chain([&mut self.input, &mut self.output, &mut self.mix])
        {
            smoothed.prepare(rate);
        }
        for band in &mut self.followers {
            *band = [Follower::new(Detection::Rms, 0.010, 0.150, rate); 3];
        }
        self.times = [None; MAX_BANDS];
        self.design = None;
        self.reset();
    }

    /// Empty every filter, line and detector.
    fn reset(&mut self) {
        for tree in self
            .audio_tree
            .iter_mut()
            .chain(self.det_tree.iter_mut())
            .chain(self.key_tree.iter_mut())
        {
            tree.reset();
        }
        for pass in &mut self.shelves {
            for cascade in pass {
                cascade.reset();
            }
        }
        for band in self
            .bells
            .iter_mut()
            .chain(self.float_audio.iter_mut())
            .chain(self.float_detect.iter_mut())
        {
            for filter in band {
                filter.reset();
            }
        }
        for band in &mut self.free_detect {
            for channel in band {
                for filter in channel {
                    filter.reset();
                }
            }
        }
        self.frames.reset();
        for line in self
            .input_delay
            .iter_mut()
            .chain(self.det_input_delay.iter_mut())
        {
            line.reset();
        }
        for band in &mut self.det_delay {
            for line in band {
                line.reset();
            }
        }
        for band in &mut self.followers {
            for follower in band {
                follower.reset();
            }
        }
        for sustain in &mut self.sustain {
            sustain.reset();
        }
        self.last_gain_db = [0.0; MAX_BANDS];
        self.block_gain_db = [0.0; MAX_BANDS];
    }

    /// Every smoothed control where its control is.
    fn settle(&mut self) {
        let config = self.config;
        for (slot, trim) in self.trims.iter_mut().enumerate() {
            trim.jump(level::from_db(config.band[slot].gain_db));
        }
        self.input.jump(level::from_db(config.input_db));
        self.output.jump(level::from_db(config.output_db));
        self.mix.jump(config.mix);
    }

    /// ⛔ **The block's config taken in**: the plan worked out, the filters laid in again when
    /// their design moved, the detectors' times set.
    fn configure(&mut self, config: &Config, base_rate: f64) {
        self.config = *config;
        self.config.bands = config.bands.clamp(1, MAX_BANDS);
        if !self.linear_ready && self.config.phase == Phase::Linear {
            self.config.phase = Phase::Minimum;
        }
        let plan = self.plan_for(base_rate);
        let design = Design {
            rate: self.rate,
            phase: self.config.phase,
            slope: self.config.slope,
            splits: plan.splits,
            corners: plan.corners,
            floating: core::array::from_fn(|slot| self.config.band[slot].floating),
            free: core::array::from_fn(|slot| match self.config.band[slot].region {
                Region::Free { low_hz, high_hz } => Some((low_hz, high_hz)),
                _ => None,
            }),
            bands: self.config.bands,
        };
        self.plan = plan;
        if self.design != Some(design) {
            self.lay_in(&design);
            self.design = Some(design);
        }
        let lookahead = lookahead_samples(self.config.lookahead_s, self.rate);
        let frame = if self.config.phase == Phase::Linear {
            self.frames.latency()
        } else {
            0
        };
        for line in &mut self.input_delay {
            line.set_delay(lookahead);
        }
        for line in &mut self.det_input_delay {
            line.set_delay(frame);
        }
        if self.config.release_law != self.law {
            // ⚠ A new law: every band's times laid in again below (back to manual, as set).
            self.law = self.config.release_law;
            self.times = [None; MAX_BANDS];
        }
        for slot in 0..MAX_BANDS {
            let band = self.config.band[slot];
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss
            )]
            let own = ((lookahead as f64) * band.lookahead.clamp(0.0, 1.0)).round() as usize;
            for line in &mut self.det_delay[slot] {
                line.set_delay(lookahead - own.min(lookahead));
            }
            self.trims[slot].set(level::from_db(band.gain_db));
            // ⚠ Two `exp` a follower, so only when a time moved — a block of one sample would
            // otherwise pay them every sample.
            let times = (band.attack_s, band.release_s);
            if self.times[slot] != Some(times) {
                self.times[slot] = Some(times);
                if self.config.release_law == ReleaseLaw::Manual {
                    for follower in &mut self.followers[slot] {
                        follower.set_times(band.attack_s, band.release_s, self.rate);
                    }
                }
                self.sustain[slot].set_time(band.release_s * 4.0, self.rate);
            }
        }
        self.input.set(level::from_db(self.config.input_db));
        self.output.set(level::from_db(self.config.output_db));
        self.mix.set(self.config.mix.clamp(0.0, 1.0));
    }

    /// ⛔ **Which bands split, which float, and the corners between the split ones** — rising,
    /// never crossing ([`MIN_SPREAD`]), under the engine's Nyquist.
    fn plan_for(&self, base_rate: f64) -> Plan {
        let config = &self.config;
        let mut plan = Plan::default();
        let ceiling = base_rate.min(self.rate) * 0.45;
        let mut floor = 0.0_f64;
        for slot in 0..config.bands {
            let band = &config.band[slot];
            plan.soloing |= band.state == State::Solo;
            plan.singling |= matches!(band.state, State::Solo | State::Mute);
            if band.floating.is_some() {
                plan.float_slot[plan.floats] = slot;
                plan.place[slot] = plan.floats;
                plan.floats += 1;
                continue;
            }
            if plan.splits > 0 {
                // ⚠ The corner just under this band: a floating band between leaves its own.
                let corner = config.corners[slot - 1]
                    .max(floor * MIN_SPREAD)
                    .min(ceiling);
                plan.corners[plan.splits - 1] = corner;
                floor = corner;
            }
            plan.split_slot[plan.splits] = slot;
            plan.place[slot] = plan.splits;
            plan.splits += 1;
            plan.det_tree |= band.region == Region::Band && band.trigger == Trigger::Input;
            plan.key_tree |= band.region == Region::Band && band.trigger == Trigger::Key;
            plan.mid_side_pass |= band.lanes != Lanes::Stereo || band.mid_side != 0.0;
        }
        plan
    }

    /// ⛔ Every filter laid in for `design`. The audio thread when a corner moves: a `tan` a
    /// section, and in linear phase a curve a band — nothing allocated.
    fn lay_in(&mut self, design: &Design) {
        let rate = self.rate;
        let corners = &design.corners[..design.splits.saturating_sub(1)];
        for tree in self
            .audio_tree
            .iter_mut()
            .chain(self.det_tree.iter_mut())
            .chain(self.key_tree.iter_mut())
        {
            tree.design(corners, design.slope, rate);
        }
        for pass in &mut self.shelves {
            for cascade in pass {
                cascade.design(corners, design.slope, rate);
            }
        }
        for slot in 0..MAX_BANDS {
            if let Some((hz, q)) = design.floating[slot] {
                self.bell_designs[slot] = Band::bell(hz, q, 0.0).coefficients(rate);
                let region = normalised_band_pass(hz, q, rate);
                for channel in 0..CHANNELS {
                    self.float_audio[slot][channel].set_coefficients(region);
                    self.float_detect[slot][channel].set_coefficients(region);
                }
            }
            if let Some((low, high)) = design.free[slot] {
                let (low, high) = (low.min(high), high.max(low));
                let flat = core::f64::consts::FRAC_1_SQRT_2;
                for channel in 0..CHANNELS {
                    self.free_detect[slot][channel][0].set(Band::high_pass(low, flat), rate);
                    self.free_detect[slot][channel][1].set(Band::low_pass(high, flat), rate);
                }
            }
        }
        if design.phase == Phase::Linear {
            let frame = self.frames.latency();
            let plan = self.plan;
            for index in 0..plan.splits {
                band_curve(
                    &mut self.curves[index],
                    frame,
                    rate,
                    CurveShape::Split {
                        corners: plan.corners,
                        count: plan.splits.saturating_sub(1),
                        index,
                    },
                    design.slope,
                );
            }
            for index in 0..plan.floats {
                let (hz, q) = design.floating[plan.float_slot[index]].unwrap_or((1_000.0, 1.0));
                band_curve(
                    &mut self.curves[plan.splits + index],
                    frame,
                    rate,
                    CurveShape::Floating { hz, q },
                    design.slope,
                );
            }
        }
    }

    /// ⛔ **The release laws, re-solved** every [`RELEASE_EVERY`] samples (manual is set once a
    /// block in [`Self::configure`]).
    fn release_laws(&mut self) {
        let law = self.config.release_law;
        if law == ReleaseLaw::Manual {
            return;
        }
        for slot in 0..self.config.bands {
            let band = self.config.band[slot];
            let depth = (self.last_gain_db[slot].abs() / 6.0).min(1.0);
            let eased = depth * depth * 2.0f64.mul_add(-depth, 3.0);
            let scale = match law {
                ReleaseLaw::Auto => {
                    let envelope = self.followers[slot][0].value();
                    let sustained = if envelope > 1e-9 {
                        (self.sustain[slot].value() / envelope).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    0.75f64.mul_add(sustained, 0.25)
                }
                ReleaseLaw::Dense => 0.5 + eased,
                ReleaseLaw::Smooth => 1.5 - eased,
                ReleaseLaw::Manual => 1.0,
            };
            for follower in &mut self.followers[slot] {
                follower.set_times(band.attack_s, band.release_s * scale, self.rate);
            }
        }
    }

    /// ⛔⛔ **One chunk at the engine's rate, in place.**
    #[allow(clippy::too_many_lines)]
    fn run(&mut self, left: &mut [f64], right: &mut [f64], key: Option<[&[f64]; CHANNELS]>) {
        let config = self.config;
        let plan = self.plan;
        let frames = left.len().min(right.len());
        let lookahead = lookahead_samples(config.lookahead_s, self.rate);
        let linear = config.phase == Phase::Linear;
        let outputs = plan.splits + plan.floats;
        let down_scale = config.depth * config.downward;
        let up_scale = config.depth * config.upward;
        for index in 0..frames {
            if self.release_tick == 0 {
                self.release_laws();
                self.release_tick = RELEASE_EVERY;
            }
            self.release_tick -= 1;
            let input_gain = self.input.advance();
            let mix = self.mix.advance();
            let output = self.output.advance();
            let mut trims = [1.0; MAX_BANDS];
            for (slot, trim) in trims.iter_mut().enumerate() {
                *trim = self.trims[slot].advance();
            }
            let x = [left[index] * input_gain, right[index] * input_gain];
            let keyed = key.and_then(|[l, r]| Some([*l.get(index)?, *r.get(index)?]));

            // ── The detectors' inputs (held back by the frame in linear phase) ──
            let dx = if linear {
                [
                    self.det_input_delay[0].tick(x[0]),
                    self.det_input_delay[1].tick(x[1]),
                ]
            } else {
                x
            };
            let dk = keyed.map(|k| {
                if linear {
                    [
                        self.det_input_delay[2].tick(k[0]),
                        self.det_input_delay[3].tick(k[1]),
                    ]
                } else {
                    k
                }
            });

            // ── The audio, held back by the lookahead, split ──
            let xa = [
                self.input_delay[0].tick(x[0]),
                self.input_delay[1].tick(x[1]),
            ];
            let mut audio = [[0.0; MAX_BANDS]; CHANNELS];
            let mut floating = [[0.0; MAX_BANDS]; CHANNELS];
            let split_now = config.phase == Phase::Minimum
                || (config.phase == Phase::Adaptive && plan.singling);
            if split_now {
                // ⛔ TASK-636: both channels' trees side by side.
                Tree::split_pair(&mut self.audio_tree, xa, &mut audio);
            } else if linear {
                // ⚠ Both channels ride one transform (`BandFrames`).
                let mut out = [[0.0; MAX_BANDS]; CHANNELS];
                self.frames
                    .process_pair(xa, &self.curves, outputs, &mut self.work, &mut out);
                for channel in 0..CHANNELS {
                    audio[channel][..plan.splits].copy_from_slice(&out[channel][..plan.splits]);
                    floating[channel][..plan.floats]
                        .copy_from_slice(&out[channel][plan.splits..outputs]);
                }
            }
            // ⛔ The dry Mix blends against: the split's own sum wherever the audio was split (so
            // a part-wet mix never combs against a phase it does not share), the input itself
            // where it was not.
            let reference = if split_now || linear {
                [
                    audio[0][..plan.splits].iter().sum::<f64>(),
                    audio[1][..plan.splits].iter().sum::<f64>(),
                ]
            } else {
                xa
            };

            // ── The detectors' splits ──
            let mut heard_split = [[0.0; MAX_BANDS]; CHANNELS];
            if plan.det_tree {
                if config.phase == Phase::Minimum && lookahead == 0 {
                    heard_split = audio;
                } else {
                    Tree::split_pair(&mut self.det_tree, dx, &mut heard_split);
                }
            }
            let mut keyed_split = [[0.0; MAX_BANDS]; CHANNELS];
            if plan.key_tree {
                let source = dk.unwrap_or(dx);
                Tree::split_pair(&mut self.key_tree, source, &mut keyed_split);
            }

            // ── Each band's detector and gain ──
            let mut gains = [[1.0_f64; CHANNELS]; MAX_BANDS];
            let mut heard = [[0.0_f64; CHANNELS]; MAX_BANDS];
            for slot in 0..config.bands {
                let band = config.band[slot];
                let source = match band.trigger {
                    Trigger::Key => dk.unwrap_or(dx),
                    Trigger::Input => dx,
                };
                let place = plan.place[slot];
                let mut signal = [0.0; CHANNELS];
                for channel in 0..CHANNELS {
                    signal[channel] = match band.region {
                        Region::Band if band.floating.is_some() => {
                            self.float_detect[slot][channel].process(source[channel])
                        }
                        // ⚠ The key's split is of the input when no key is routed.
                        Region::Band if band.trigger == Trigger::Key => keyed_split[channel][place],
                        Region::Band => heard_split[channel][place],
                        Region::Wide => source[channel],
                        Region::Free { .. } => {
                            let [high_pass, low_pass] = &mut self.free_detect[slot][channel];
                            low_pass.process(high_pass.process(source[channel]))
                        }
                    };
                }
                let det = [
                    self.det_delay[slot][0].tick(signal[0]),
                    self.det_delay[slot][1].tick(signal[1]),
                ];
                heard[slot] = det;
                if band.state == State::Bypass {
                    continue;
                }
                let followers = &mut self.followers[slot];
                let envelopes = match band.lanes {
                    Lanes::Stereo => {
                        let linked = followers[0].process(det[0].abs().max(det[1].abs()));
                        if band.link >= 1.0 {
                            [linked, linked]
                        } else {
                            let link = band.link.max(0.0);
                            let own = [followers[1].process(det[0]), followers[2].process(det[1])];
                            [
                                link.mul_add(linked - own[0], own[0]),
                                link.mul_add(linked - own[1], own[1]),
                            ]
                        }
                    }
                    Lanes::Mid => [followers[0].process((det[0] + det[1]) * 0.5), 0.0],
                    Lanes::Side => [0.0, followers[0].process((det[0] - det[1]) * 0.5)],
                };
                self.sustain[slot].process(followers[0].value());
                let mut deepest = 0.0_f64;
                for lane in 0..CHANNELS {
                    let working = match band.lanes {
                        Lanes::Stereo => true,
                        Lanes::Mid => lane == 0,
                        Lanes::Side => lane == 1,
                    };
                    let gain_db = if working {
                        band_gain_db(level::to_db(envelopes[lane]), &band, down_scale, up_scale)
                    } else {
                        0.0
                    };
                    if gain_db.abs() > deepest.abs() {
                        deepest = gain_db;
                    }
                    gains[slot][lane] = gain_of_db(gain_db) * trims[slot];
                    if band.lanes == Lanes::Stereo && band.link >= 1.0 {
                        gains[slot][1] = gains[slot][0];
                        break;
                    }
                }
                self.last_gain_db[slot] = deepest;
                if deepest.abs() > self.block_gain_db[slot].abs() {
                    self.block_gain_db[slot] = deepest;
                }
            }

            // ── What each band is heard as ──
            let audible = |slot: usize| match config.band[slot].state {
                State::Mute => false,
                State::Solo => true,
                State::Normal | State::Bypass => !plan.soloing,
            };
            let mut wet = [0.0; CHANNELS];
            if split_now || linear {
                for (place, slot) in plan.split_slot.iter().take(plan.splits).enumerate() {
                    if !audible(*slot) {
                        continue;
                    }
                    let band = config.band[*slot];
                    let out = apply(
                        [audio[0][place], audio[1][place]],
                        gains[*slot],
                        band.lanes,
                        band.mid_side,
                    );
                    wet[0] += out[0];
                    wet[1] += out[1];
                }
            } else {
                wet = self.adaptive(xa, &gains);
            }
            for (place, slot) in plan.float_slot.iter().take(plan.floats).enumerate() {
                let slot = *slot;
                let band = config.band[slot];
                if band.state == State::Bypass && !plan.soloing {
                    continue;
                }
                let lanes = gains[slot];
                if linear {
                    let region = [floating[0][place], floating[1][place]];
                    if plan.soloing {
                        if band.state == State::Solo {
                            let out = apply(region, lanes, band.lanes, band.mid_side);
                            wet[0] += out[0];
                            wet[1] += out[1];
                        }
                        continue;
                    }
                    let lanes = if band.state == State::Mute {
                        [0.0; CHANNELS]
                    } else {
                        lanes
                    };
                    let out = apply(region, lanes, band.lanes, band.mid_side);
                    wet[0] += out[0] - region[0];
                    wet[1] += out[1] - region[1];
                } else if plan.soloing {
                    if band.state == State::Solo {
                        for channel in 0..CHANNELS {
                            wet[channel] += self.float_audio[slot][channel]
                                .process(reference[channel])
                                * lanes[channel];
                        }
                    }
                } else {
                    let lanes = if band.state == State::Mute {
                        [0.0; CHANNELS]
                    } else {
                        lanes
                    };
                    wet = self.bell(slot, wet, lanes, band.lanes, band.mid_side);
                }
            }

            // ── Out ──
            let out = match config.listen {
                Listen::Off => [
                    mix.mul_add(wet[0] - reference[0], reference[0]),
                    mix.mul_add(wet[1] - reference[1], reference[1]),
                ],
                Listen::Delta => [wet[0] - reference[0], wet[1] - reference[1]],
                Listen::Trigger => {
                    let mut sum = [0.0; CHANNELS];
                    for (band, signal) in config.band.iter().zip(&heard).take(config.bands) {
                        let picked = if plan.soloing {
                            band.state == State::Solo
                        } else {
                            band.state != State::Mute
                        };
                        if picked {
                            sum[0] += signal[0];
                            sum[1] += signal[1];
                        }
                    }
                    sum
                }
            };
            left[index] = out[0] * output;
            right[index] = out[1] * output;
        }
    }

    /// ⛔ **The adaptive path**: the left/right cascade over the stereo bands' gains, then (when any
    /// band works on the mid or the side, or balances them) the mid/side one over theirs.
    fn adaptive(
        &mut self,
        input: [f64; CHANNELS],
        gains: &[[f64; CHANNELS]; MAX_BANDS],
    ) -> [f64; CHANNELS] {
        let config = &self.config;
        let plan = &self.plan;
        let mut by_lane = [[1.0; MAX_BANDS]; CHANNELS];
        let mut by_ms = [[1.0; MAX_BANDS]; CHANNELS];
        for (place, slot) in plan.split_slot.iter().take(plan.splits).enumerate() {
            let band = config.band[*slot];
            let (mid, side) = balance(band.mid_side);
            match band.lanes {
                Lanes::Stereo => {
                    by_lane[0][place] = gains[*slot][0];
                    by_lane[1][place] = gains[*slot][1];
                    by_ms[0][place] = mid;
                    by_ms[1][place] = side;
                }
                Lanes::Mid | Lanes::Side => {
                    by_ms[0][place] = gains[*slot][0] * mid;
                    by_ms[1][place] = gains[*slot][1] * side;
                }
            }
        }
        let mut out = [
            self.shelves[0][0].process(input[0], &by_lane[0]),
            self.shelves[0][1].process(input[1], &by_lane[1]),
        ];
        if plan.mid_side_pass {
            let mid = self.shelves[1][0].process((out[0] + out[1]) * 0.5, &by_ms[0]);
            let side = self.shelves[1][1].process((out[0] - out[1]) * 0.5, &by_ms[1]);
            out = [mid + side, mid - side];
        }
        out
    }

    /// ⛔ **A floating band as a dynamic bell** on what has been built so far: each lane's bell
    /// at its gain (left/right, or mid/side when it works on one or balances them).
    fn bell(
        &mut self,
        slot: usize,
        signal: [f64; CHANNELS],
        gains: [f64; CHANNELS],
        lanes: Lanes,
        mid_side: f64,
    ) -> [f64; CHANNELS] {
        let design = self.bell_designs[slot];
        let floor = 1e-6_f64;
        if lanes == Lanes::Stereo && mid_side == 0.0 {
            let mut out = signal;
            for channel in 0..CHANNELS {
                let filter = &mut self.bells[slot][channel];
                filter.set_coefficients(design.bell_moved(gains[channel].max(floor).sqrt()));
                out[channel] = filter.process(signal[channel]);
            }
            return out;
        }
        let (mid_share, side_share) = balance(mid_side);
        let (mid_gain, side_gain) = match lanes {
            Lanes::Stereo => {
                let linked = (gains[0] + gains[1]) * 0.5;
                (linked * mid_share, linked * side_share)
            }
            Lanes::Mid | Lanes::Side => (gains[0] * mid_share, gains[1] * side_share),
        };
        let mid = (signal[0] + signal[1]) * 0.5;
        let side = (signal[0] - signal[1]) * 0.5;
        let filter = &mut self.bells[slot][0];
        filter.set_coefficients(design.bell_moved(mid_gain.max(floor).sqrt()));
        let mid = filter.process(mid);
        let filter = &mut self.bells[slot][1];
        filter.set_coefficients(design.bell_moved(side_gain.max(floor).sqrt()));
        let side = filter.process(side);
        [mid + side, mid - side]
    }
}

/// ⛔ The mid and side shares of a balance: `-1.0` keeps only the mid, `1.0` only the side.
fn balance(mid_side: f64) -> (f64, f64) {
    let balance = mid_side.clamp(-1.0, 1.0);
    (1.0 - balance.max(0.0), 1.0 + balance.min(0.0))
}

/// ⛔ **One band's signal at its gains**: per side (stereo), or on its mid or side alone, with its
/// mid/side balance.
fn apply(
    band: [f64; CHANNELS],
    gains: [f64; CHANNELS],
    lanes: Lanes,
    mid_side: f64,
) -> [f64; CHANNELS] {
    if lanes == Lanes::Stereo && mid_side == 0.0 {
        return [band[0] * gains[0], band[1] * gains[1]];
    }
    let (mid_share, side_share) = balance(mid_side);
    let (mid, side) = if lanes == Lanes::Stereo {
        let out = [band[0] * gains[0], band[1] * gains[1]];
        ((out[0] + out[1]) * 0.5, (out[0] - out[1]) * 0.5)
    } else {
        (
            (band[0] + band[1]) * 0.5 * gains[0],
            (band[0] - band[1]) * 0.5 * gains[1],
        )
    };
    let (mid, side) = (mid * mid_share, side * side_share);
    [mid + side, mid - side]
}

// ── The device ──────────────────────────────────────────────────────────────

/// `Wavelyne Multiband`.
pub(crate) struct Multiband {
    /// Its controls.
    params: Params,
    /// The work.
    engine: Engine,
    /// Each band's last gain change and the levels, for the face.
    readings: [f32; READINGS],
}

impl Multiband {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            engine: Engine::new(),
            readings: [0.0; READINGS],
        }
    }

    /// ⛔ **The controls as the engine's config.** The Up and Down mode is three split bands at
    /// fixed corners, each compressing down toward its threshold (near a wall) and up toward its
    /// lower one (4:1), scaled by Downward and Upward.
    fn config(&self) -> Config {
        use multiband_device as at;
        let p = &self.params;
        let up_and_down = p.index_at(at::MODE) == 1;
        let time = p.get(at::TIME) / 100.0;
        let threshold_offset = p.get(at::THRESHOLD_OFFSET);
        let range_offset = p.get(at::RANGE_OFFSET);
        let mut config = Config {
            bands: if up_and_down {
                3
            } else {
                p.index_at(at::BANDS).clamp(1, MAX_BANDS)
            },
            phase: match p.index_at(at::PHASE) {
                1 => Phase::Linear,
                2 => Phase::Adaptive,
                _ => Phase::Minimum,
            },
            slope: Slope::from_index(p.index_at(at::SLOPE)),
            oversampling: FACTORS[p.index_at(at::OVERSAMPLING).min(FACTORS.len() - 1)],
            lookahead_s: p.get(at::LOOKAHEAD) / 1_000.0,
            depth: p.get(at::DEPTH) / 100.0,
            upward: p.get(at::UPWARD) / 100.0,
            downward: p.get(at::DOWNWARD) / 100.0,
            input_db: p.get(at::INPUT),
            output_db: p.get(at::OUTPUT),
            mix: p.get(at::MIX) / 100.0,
            release_law: match p.index_at(at::RELEASE_MODE) {
                1 => ReleaseLaw::Auto,
                2 => ReleaseLaw::Dense,
                3 => ReleaseLaw::Smooth,
                _ => ReleaseLaw::Manual,
            },
            listen: match p.index_at(at::LISTEN) {
                1 => Listen::Trigger,
                2 => Listen::Delta,
                _ => Listen::Off,
            },
            ..Config::default()
        };
        config.corners = [
            p.get(at::CROSSOVER_1),
            p.get(at::CROSSOVER_2),
            p.get(at::CROSSOVER_3),
            p.get(at::CROSSOVER_4),
            p.get(at::CROSSOVER_5),
        ];
        if up_and_down {
            config.corners[..2].copy_from_slice(&UP_AND_DOWN_CORNERS);
        }
        for slot in 0..MAX_BANDS {
            let first = band_base(slot);
            let more = extra_base(slot);
            let detect = p.index_at(more + extra::DETECT);
            let mut band = BandConfig {
                threshold_db: p.get(first + band::THRESHOLD) + threshold_offset,
                gap_db: p.get(more + extra::GAP),
                ratio_down: p.get(first + band::RATIO_DOWN),
                ratio_up: p.get(first + band::RATIO_UP),
                knee_db: p.get(more + extra::KNEE),
                range_db: (p.get(more + extra::RANGE) + range_offset).max(0.0),
                expand: p.index_at(more + extra::MODE) == 1,
                down_on: p.on(more + extra::DOWN),
                up_on: p.on(more + extra::UP),
                attack_s: p.get(first + band::ATTACK) / 1_000.0 * time,
                release_s: p.get(first + band::RELEASE) / 1_000.0 * time,
                gain_db: p.get(first + band::GAIN),
                state: match p.index_at(first + band::STATE) {
                    1 => State::Mute,
                    2 => State::Solo,
                    3 => State::Bypass,
                    _ => State::Normal,
                },
                lookahead: p.get(more + extra::LOOKAHEAD) / 100.0,
                floating: p
                    .on(more + extra::FLOATING)
                    .then(|| (p.get(more + extra::FREQUENCY), p.get(more + extra::Q))),
                trigger: if p.index_at(more + extra::TRIGGER) == 1 {
                    Trigger::Key
                } else {
                    Trigger::Input
                },
                region: match detect {
                    1 => Region::Wide,
                    2 => Region::Free {
                        low_hz: p.get(more + extra::DETECT_LOW),
                        high_hz: p.get(more + extra::DETECT_HIGH),
                    },
                    _ => Region::Band,
                },
                link: p.get(more + extra::LINK) / 100.0,
                lanes: match p.index_at(more + extra::CHANNELS) {
                    1 => Lanes::Mid,
                    2 => Lanes::Side,
                    _ => Lanes::Stereo,
                },
                mid_side: p.get(more + extra::MID_SIDE) / 100.0,
            };
            if up_and_down {
                band.floating = None;
                band.expand = false;
                band.ratio_down = UP_AND_DOWN_DOWN_RATIO;
                band.ratio_up = UP_AND_DOWN_UP_RATIO;
            }
            config.band[slot] = band;
        }
        config
    }
}

impl StockDevice for Multiband {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(self.engine.reduction_db())
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        let config = self.config();
        // ⛔ TASK-679D: the linear phase's frames only when Crossover Phase is Linear.
        if config.phase == Phase::Linear {
            self.engine.prepare(sample_rate, max_block);
        } else {
            self.engine
                .prepare_without_linear_phase(sample_rate, max_block);
        }
        self.engine.configure(&config);
        self.engine.settle();
    }

    fn settle(&mut self) {
        let config = self.config();
        self.engine.configure(&config);
        self.engine.settle();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        if index == multiband_device::PHASE {
            // ⚠ Off the audio thread only (`param_is_realtime`): it builds or lets go frames.
            let config = self.config();
            self.engine.provision_linear(config.phase == Phase::Linear);
            self.engine.configure(&config);
            self.engine.settle();
        }
    }

    fn param_is_realtime(&self, index: usize) -> bool {
        // ⛔ TASK-679D: Crossover Phase builds or lets go the linear phase's frames, so the graph
        // moves it by building the multiband fresh, off the audio thread.
        index != multiband_device::PHASE
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ What the controls ask for, from the controls — so the graph is told before a block
        // has run. The rate is the one prepared. ⚠ Linear phase only with its frames built.
        let mut config = self.config();
        if config.phase == Phase::Linear && !self.engine.linear_ready() {
            config.phase = Phase::Minimum;
        }
        u32::try_from(config.latency_at(self.engine.base_rate)).unwrap_or(u32::MAX)
    }

    fn reset(&mut self) {
        self.engine.reset();
    }

    fn takes_key(&self) -> bool {
        true
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let config = self.config();
        self.engine.configure(&config);
        let [left, right] = &mut block.lanes;
        self.engine.process(left, right, None);
        self.take_readings();
    }

    fn process_keyed(&mut self, block: &mut Block<'_>, key: [&[f64]; CHANNELS]) {
        let config = self.config();
        self.engine.configure(&config);
        let [left, right] = &mut block.lanes;
        self.engine.process(left, right, Some(key));
        self.take_readings();
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        *out = self.readings;
        true
    }
}

impl Multiband {
    /// ⛔ The face's readings: each band's gain change this block (dB), then the band count.
    fn take_readings(&mut self) {
        let gains = self.engine.band_gains_db();
        for (slot, gain) in gains.iter().enumerate() {
            #[allow(clippy::cast_possible_truncation)]
            let reading = *gain as f32;
            self.readings[slot] = reading;
        }
        #[allow(clippy::cast_precision_loss)]
        let bands = self.engine.core.config.bands as f32;
        self.readings[MAX_BANDS] = bands;
        #[allow(clippy::cast_precision_loss)]
        let latency = self.engine.latency_samples() as f32;
        self.readings[MAX_BANDS + 1] = latency;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{measure_db_at, render, render_stereo, silence_in_silence_out, GATE_RATE};

    /// An `Wavelyne Multiband` prepared at the gate rate.
    fn multiband() -> Box<dyn StockDevice> {
        registry::build("multiband", GATE_RATE, 512).expect("the multiband is built")
    }

    /// ⛔ **One that is provably LINEAR**: every ratio at 1:1, so no band moves any gain and what is
    /// left is the split alone.
    fn linear_multiband() -> Box<dyn StockDevice> {
        let mut device = multiband();
        for index in 0..MAX_BANDS {
            let base = band_base(index);
            device.set_param(base + band::RATIO_DOWN, 1.0);
            device.set_param(base + band::RATIO_UP, 1.0);
        }
        device
    }

    /// ⛔ The magnitude at each of `probes`, in dB, from one impulse response (exact where a
    /// sine's correlation would be a ruler coarser than the ±0.01 dB held here).
    fn responses_db(device: &mut dyn StockDevice, probes: &[f64]) -> Vec<f64> {
        let length = 1 << 15;
        let mut input = vec![0.0_f64; length];
        input[0] = 1.0;
        let output = render(device, &input, 128);
        probes
            .iter()
            .map(|freq_hz| {
                let omega = core::f64::consts::TAU * freq_hz / GATE_RATE;
                let mut real = 0.0;
                let mut imag = 0.0;
                for (n, value) in output.iter().enumerate() {
                    #[allow(clippy::cast_precision_loss)]
                    let phase = omega * n as f64;
                    real += value * phase.cos();
                    imag -= value * phase.sin();
                }
                20.0 * real.hypot(imag).log10()
            })
            .collect()
    }

    /// The corners the probes bracket, and one either side of each.
    const CROSSOVER_PROBES: [f64; 17] = [
        30.0, 80.0, 110.0, 120.0, 130.0, 200.0, 600.0, 780.0, 800.0, 820.0, 1_500.0, 4_000.0,
        4_900.0, 5_000.0, 5_100.0, 9_000.0, 15_000.0,
    ];

    /// A burst of noise, the same every time.
    fn noise(frames: usize, amplitude: f64, seed: u64) -> Vec<f64> {
        let mut rng = crate::rng::stream(seed, "test/multiband");
        (0..frames).map(|_| amplitude * rng.bipolar()).collect()
    }

    #[test]
    fn the_control_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("multiband").expect("in the roster");
        assert_eq!(
            spec.params.len(),
            multiband_device::COUNT,
            "the roster and the index arithmetic disagree about how many controls the multiband has"
        );
        use multiband_device as at;
        for (index, id) in [
            (at::CROSSOVER_1, "crossover_1"),
            (at::CROSSOVER_2, "crossover_2"),
            (at::CROSSOVER_3, "crossover_3"),
            (at::MIX, "mix"),
            (at::OUTPUT, "output"),
            (at::BANDS, "bands"),
            (at::CROSSOVER_4, "crossover_4"),
            (at::CROSSOVER_5, "crossover_5"),
            (at::PHASE, "crossover_phase"),
            (at::SLOPE, "slope"),
            (at::OVERSAMPLING, "oversampling"),
            (at::LOOKAHEAD, "lookahead"),
            (at::LISTEN, "listen"),
            (at::MODE, "mode"),
            (at::DEPTH, "depth"),
            (at::TIME, "time"),
            (at::INPUT, "input"),
            (at::UPWARD, "upward"),
            (at::DOWNWARD, "downward"),
            (at::THRESHOLD_OFFSET, "threshold_offset"),
            (at::RANGE_OFFSET, "range_offset"),
            (at::RELEASE_MODE, "release_mode"),
        ] {
            assert_eq!(spec.params[index].id, id, "at {index}");
        }
        for index in 0..MAX_BANDS {
            let number = index + 1;
            for (offset, leaf) in [
                (band::THRESHOLD, "threshold"),
                (band::RATIO_DOWN, "ratio_down"),
                (band::RATIO_UP, "ratio_up"),
                (band::ATTACK, "attack"),
                (band::RELEASE, "release"),
                (band::GAIN, "gain"),
                (band::STATE, "state"),
            ] {
                assert_eq!(
                    spec.params[band_base(index) + offset].id,
                    format!("band{number}_{leaf}"),
                    "band {number} offset {offset}"
                );
            }
            for (offset, leaf) in [
                (extra::KNEE, "knee"),
                (extra::RANGE, "range"),
                (extra::MODE, "mode"),
                (extra::GAP, "gap"),
                (extra::DOWN, "down"),
                (extra::UP, "up"),
                (extra::LOOKAHEAD, "lookahead"),
                (extra::FLOATING, "floating"),
                (extra::FREQUENCY, "frequency"),
                (extra::Q, "q"),
                (extra::TRIGGER, "trigger"),
                (extra::DETECT, "detect"),
                (extra::DETECT_LOW, "detect_low"),
                (extra::DETECT_HIGH, "detect_high"),
                (extra::LINK, "link"),
                (extra::CHANNELS, "channels"),
                (extra::MID_SIDE, "mid_side"),
            ] {
                assert_eq!(
                    spec.params[extra_base(index) + offset].id,
                    format!("band{number}_{leaf}"),
                    "band {number} appended offset {offset}"
                );
            }
        }
        // ⚠ Every switch a switch, every selector its list.
        assert_eq!(
            spec.params[at::PHASE].choices,
            ["Minimum", "Linear", "Adaptive"]
        );
        assert_eq!(spec.params[at::MODE].choices, ["Multiband", "Up and Down"]);
        assert_eq!(
            spec.params[band_base(0) + band::STATE].choices,
            ["Normal", "Mute", "Solo", "Bypass"]
        );
        assert_eq!(
            spec.params[extra_base(0) + extra::DOWN].choices,
            ["Off", "On"]
        );
        assert_eq!(
            spec.params[extra_base(0) + extra::FLOATING].choices,
            ["Off", "On"]
        );
    }

    #[test]
    fn every_crossover_phase_and_slope_sums_flat() {
        // ⛔⛔ **TASK-625's Verify: the crossovers sum flat** — every phase, every slope, four and
        // six bands, ±0.01 dB at probes bracketing every corner. ⚠ Linear phase sums to the input a
        // frame late (its magnitude is what is measured here, the delay checked below).
        for phase in [0.0, 1.0, 2.0] {
            for slope in [0.0, 1.0, 2.0, 3.0, 4.0] {
                for bands in [4.0, 6.0] {
                    let mut device = linear_multiband();
                    device.set_param(multiband_device::PHASE, phase);
                    device.set_param(multiband_device::SLOPE, slope);
                    device.set_param(multiband_device::BANDS, bands);
                    device.settle();
                    let measured = responses_db(device.as_mut(), &CROSSOVER_PROBES);
                    for (probe, db) in CROSSOVER_PROBES.iter().zip(measured) {
                        assert!(
                            db.abs() < 0.01,
                            "phase {phase}, slope {slope}, {bands} bands summed to {db:.5} dB at {probe} Hz"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_band_with_no_gain_change_nulls() {
        // ⛔⛔ **TASK-625's Verify: a band with no gain change nulls.** Adaptive phase: the output IS
        // the input, to the bit. Linear: the input one frame late, under −120 dB of difference.
        // Minimum: the split's own dry (Mix at zero), to the bit — the all-pass is the crossover's.
        let input = noise(24_000, 0.4, 7);
        let mut adaptive = linear_multiband();
        adaptive.set_param(multiband_device::PHASE, 2.0);
        adaptive.set_param(multiband_device::BANDS, 6.0);
        let out = render(adaptive.as_mut(), &input, 480);
        assert!(
            out.iter()
                .zip(&input)
                .all(|(a, b)| a.to_bits() == b.to_bits()),
            "adaptive phase moved a sample with no band moving"
        );

        let mut linear = linear_multiband();
        linear.set_param(multiband_device::PHASE, 1.0);
        let late = linear.latency_samples() as usize;
        assert_eq!(late, linear_frame(GATE_RATE));
        let out = render(linear.as_mut(), &input, 480);
        let worst = out[late + 4_096..]
            .iter()
            .zip(&input[4_096..])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f64, f64::max);
        assert!(
            worst < 1e-6 * 0.4,
            "linear phase left {worst} of difference"
        );

        let mut minimum = linear_multiband();
        let mut dry = linear_multiband();
        dry.set_param(multiband_device::MIX, 0.0);
        let a = render(minimum.as_mut(), &input, 480);
        let b = render(dry.as_mut(), &input, 480);
        assert!(a.iter().zip(&b).all(|(x, y)| x.to_bits() == y.to_bits()));
    }

    #[test]
    fn every_mode_declares_the_latency_it_has() {
        // ⛔ The gate suite's gate 2, per mode: the impulse's peak lands on what is declared.
        for (phase, lookahead, oversampling) in [
            (0.0, 0.0, 0.0),
            (0.0, 5.0, 0.0),
            (2.0, 10.0, 1.0),
            (1.0, 0.0, 0.0),
            (1.0, 3.0, 2.0),
            (0.0, 0.0, 2.0),
        ] {
            let mut device = linear_multiband();
            device.set_param(multiband_device::PHASE, phase);
            device.set_param(multiband_device::LOOKAHEAD, lookahead);
            device.set_param(multiband_device::OVERSAMPLING, oversampling);
            // ⚠ The 6 dB/oct split sums to the input itself, so its impulse peaks where the
            // latency is (an LR tree's all-pass peaks a little late).
            device.set_param(multiband_device::SLOPE, 0.0);
            device.settle();
            let declared = device.latency_samples() as usize;
            let measured = crate::testing::measure_latency(device.as_mut(), 1 << 15);
            let measured = measured.expect("an impulse came out");
            assert!(
                measured.abs_diff(declared) <= 1,
                "phase {phase}, lookahead {lookahead} ms, oversampling {oversampling}: declared {declared}, measured {measured}"
            );
        }
    }

    #[test]
    fn a_band_that_is_over_its_threshold_comes_down_and_the_others_do_not() {
        // ⚠ The claim that makes it MULTIband, in every phase.
        for phase in [0.0, 1.0, 2.0] {
            let mut device = multiband();
            device.set_param(multiband_device::PHASE, phase);
            let base = band_base(1);
            device.set_param(base + band::THRESHOLD, -40.0);
            device.set_param(base + band::RATIO_DOWN, 8.0);
            device.settle();
            let squashed = measure_db_at(device.as_mut(), 400.0, GATE_RATE);
            assert!(
                squashed < -8.0,
                "phase {phase}: 400 Hz came down only {squashed:.2} dB"
            );

            let mut untouched = multiband();
            untouched.set_param(multiband_device::PHASE, phase);
            untouched.set_param(base + band::THRESHOLD, -40.0);
            untouched.set_param(base + band::RATIO_DOWN, 8.0);
            untouched.settle();
            let elsewhere = measure_db_at(untouched.as_mut(), 9_000.0, GATE_RATE);
            assert!(
                elsewhere.abs() < 0.1,
                "phase {phase}: compressing the low mid moved 9 kHz by {elsewhere:.3} dB"
            );
        }
    }

    #[test]
    fn upward_compression_lifts_what_is_under_the_threshold_and_stops_at_its_floor() {
        let mut device = multiband();
        let base = band_base(1);
        device.set_param(base + band::THRESHOLD, -6.0);
        device.set_param(base + band::RATIO_UP, 2.0);
        let lifted = measure_db_at(device.as_mut(), 400.0, GATE_RATE);
        assert!(
            lifted > 3.0,
            "a band under the threshold was lifted only {lifted:.2} dB"
        );

        let mut quiet = multiband();
        quiet.set_param(base + band::THRESHOLD, 0.0);
        quiet.set_param(base + band::RATIO_UP, 10.0);
        let lift = measure_db_at(quiet.as_mut(), 400.0, GATE_RATE);
        let ceiling = UPWARD_RANGE_DB * (1.0 - 1.0 / 10.0);
        assert!(
            lift <= ceiling + 0.5,
            "the lift reached {lift:.2} dB, the floor caps it at {ceiling:.2}"
        );
    }

    #[test]
    fn every_stage_is_the_one_gain_computer() {
        // ⛔ The four stages against their formulas, outside the knee: downward compression
        // `(L − T)(1/r − 1)`, upward compression `(T − L)(1 − 1/r)`, downward expansion
        // `−(T − L)(r − 1)`, upward expansion `(L − T)(r − 1)`; the range holds them.
        let mut band = BandConfig {
            knee_db: 0.0,
            threshold_db: -20.0,
            ratio_down: 4.0,
            ratio_up: 2.0,
            ..BandConfig::DEFAULT
        };
        assert!((band_gain_db(-8.0, &band, 1.0, 1.0) - 12.0 * (0.25 - 1.0)).abs() < 1e-9);
        assert!((band_gain_db(-30.0, &band, 1.0, 1.0) - 10.0 * 0.5).abs() < 1e-9);
        band.expand = true;
        assert!((band_gain_db(-30.0, &band, 1.0, 1.0) - -10.0 * 3.0).abs() < 1e-9);
        assert!((band_gain_db(-14.0, &band, 1.0, 1.0) - 6.0).abs() < 1e-9);
        band.range_db = 9.0;
        assert!((band_gain_db(-30.0, &band, 1.0, 1.0) + 9.0).abs() < 1e-9);
        // ⚠ Each direction scaled on its own, and a switched-off stage does nothing.
        band.range_db = 60.0;
        assert!((band_gain_db(-30.0, &band, 0.5, 1.0) + 15.0).abs() < 1e-9);
        band.down_on = false;
        assert!(band_gain_db(-30.0, &band, 1.0, 1.0).abs() < 1e-12);
        // ⚠ The gap: the lower threshold sits under the upper one.
        let gapped = BandConfig {
            knee_db: 0.0,
            threshold_db: -20.0,
            gap_db: 10.0,
            ratio_up: 2.0,
            ..BandConfig::DEFAULT
        };
        assert!(band_gain_db(-25.0, &gapped, 1.0, 1.0).abs() < 1e-12);
        assert!((band_gain_db(-40.0, &gapped, 1.0, 1.0) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn expansion_gates_a_quiet_band_and_lifts_a_loud_one() {
        // ⚠ Expand mode in the running device: a quiet low mid pushed down, a loud one pushed up.
        let base = band_base(1);
        let more = extra_base(1);
        let mut gate = multiband();
        gate.set_param(more + extra::MODE, 1.0);
        gate.set_param(base + band::THRESHOLD, -10.0);
        gate.set_param(base + band::RATIO_DOWN, 4.0);
        let gated = measure_db_at(gate.as_mut(), 400.0, GATE_RATE);
        assert!(
            gated < -20.0,
            "a band 10 dB under a 4:1 expander came down {gated:.2} dB"
        );

        let mut lift = multiband();
        lift.set_param(more + extra::MODE, 1.0);
        lift.set_param(base + band::THRESHOLD, -40.0);
        lift.set_param(base + band::RATIO_DOWN, 1.0);
        lift.set_param(base + band::RATIO_UP, 1.5);
        lift.set_param(more + extra::RANGE, 6.0);
        let lifted = measure_db_at(lift.as_mut(), 400.0, GATE_RATE);
        assert!(
            (lifted - 6.0).abs() < 0.5,
            "upward expansion lifted {lifted:.2} dB, its range is 6"
        );
    }

    #[test]
    fn a_floating_band_works_like_a_bell_and_leaves_the_rest() {
        // ⛔ `devices.multiband.floating`: a floating band at 3 kHz, Q 4, compressing; 3 kHz comes
        // down, 1 kHz and 10 kHz do not — in every phase. And its gain sits only where it floats.
        for phase in [0.0, 1.0, 2.0] {
            let probe = |hz: f64| {
                let mut device = multiband();
                device.set_param(multiband_device::PHASE, phase);
                for index in 0..4 {
                    device.set_param(band_base(index) + band::RATIO_DOWN, 1.0);
                }
                let base = band_base(4);
                let more = extra_base(4);
                device.set_param(multiband_device::BANDS, 5.0);
                device.set_param(more + extra::FLOATING, 1.0);
                device.set_param(more + extra::FREQUENCY, 3_000.0);
                device.set_param(more + extra::Q, 4.0);
                device.set_param(base + band::THRESHOLD, -40.0);
                device.set_param(base + band::RATIO_DOWN, 10.0);
                device.settle();
                measure_db_at(device.as_mut(), hz, GATE_RATE)
            };
            let centre = probe(3_000.0);
            assert!(
                centre < -10.0,
                "phase {phase}: the floating band took only {centre:.2} dB at its centre"
            );
            for elsewhere in [1_000.0, 10_000.0] {
                let db = probe(elsewhere);
                assert!(
                    db.abs() < 1.5,
                    "phase {phase}: {elsewhere} Hz moved {db:.2} dB"
                );
            }
        }
    }

    #[test]
    fn the_external_key_drives_a_band_that_listens_to_it() {
        // ⛔ An external key per band: band 2 set to the key, a loud key at 400 Hz pulls a quiet
        // input's band down; band 3 on its input is untouched.
        let mut device = multiband();
        let base = band_base(1);
        let more = extra_base(1);
        device.set_param(more + extra::TRIGGER, 1.0);
        device.set_param(base + band::THRESHOLD, -30.0);
        device.set_param(base + band::RATIO_DOWN, 10.0);
        device.settle();
        let frames = 24_000;
        let quiet = crate::testing::sine(400.0, 0.01, frames, GATE_RATE);
        let loud = crate::testing::sine(400.0, 0.8, frames, GATE_RATE);
        let mut lanes = quiet.clone();
        let mut right = quiet.clone();
        let mut block = Block {
            lanes: [&mut lanes, &mut right],
            notes: &[],
            context: crate::device::Context::default(),
        };
        device.process_keyed(&mut block, [&loud, &loud]);
        let keyed = crate::testing::magnitude_at(&lanes[frames / 2..], 400.0, GATE_RATE);
        let plain = crate::testing::magnitude_at(&quiet[frames / 2..], 400.0, GATE_RATE);
        let db = level::to_db(keyed / plain);
        assert!(
            db < -15.0,
            "a loud key took only {db:.2} dB off the band listening to it"
        );
        // ⚠ And without a key the band hears its own quiet input: nothing.
        let mut unkeyed = multiband();
        unkeyed.set_param(more + extra::TRIGGER, 1.0);
        unkeyed.set_param(base + band::THRESHOLD, -30.0);
        unkeyed.set_param(base + band::RATIO_DOWN, 10.0);
        let own = measure_db_at_level(unkeyed.as_mut(), 400.0, -40.0);
        assert!(
            own.abs() < 0.2,
            "with no key routed the band moved {own:.2} dB"
        );
    }

    /// `measure_db_at_level` through the testing helper.
    fn measure_db_at_level(device: &mut dyn StockDevice, hz: f64, level_db: f64) -> f64 {
        crate::testing::measure_db_at_level(device, hz, GATE_RATE, level_db)
    }

    #[test]
    fn a_mid_band_leaves_the_side_and_a_side_band_the_mid() {
        // ⛔ Mid/side per band: band 2 working on the mid alone squashes a mid tone and leaves a
        // side tone; set to the side, the other way round.
        let frames = 32_768;
        let tone = crate::testing::sine(400.0, 0.5, frames, GATE_RATE);
        let negated: Vec<f64> = tone.iter().map(|s| -s).collect();
        for (lanes, mid_moves) in [(1.0, true), (2.0, false)] {
            let run = |side: bool| {
                let mut device = multiband();
                let base = band_base(1);
                device.set_param(base + band::THRESHOLD, -40.0);
                device.set_param(base + band::RATIO_DOWN, 10.0);
                device.set_param(extra_base(1) + extra::CHANNELS, lanes);
                device.settle();
                let right = if side { &negated } else { &tone };
                let (l, _) = render_stereo(device.as_mut(), &tone, right, 128);
                level::to_db(crate::testing::magnitude_at(&l[frames / 2..], 400.0, GATE_RATE) / 0.5)
            };
            let (mid, side) = (run(false), run(true));
            if mid_moves {
                assert!(
                    mid < -10.0 && side.abs() < 0.2,
                    "mid band: mid {mid:.2}, side {side:.2}"
                );
            } else {
                assert!(
                    side < -10.0 && mid.abs() < 0.2,
                    "side band: mid {mid:.2}, side {side:.2}"
                );
            }
        }
    }

    #[test]
    fn a_band_s_mid_side_balance_narrows_only_its_own_band() {
        // ⛔ The per-band mid/side balance: band 2 at −100 % keeps only its mid, so a side tone at
        // 400 Hz is taken away (all but the neighbours' skirts) and one at 9 kHz is left.
        let frames = 32_768;
        for (hz, gone) in [(400.0, true), (9_000.0, false)] {
            let tone = crate::testing::sine(hz, 0.5, frames, GATE_RATE);
            let negated: Vec<f64> = tone.iter().map(|s| -s).collect();
            let mut device = linear_multiband();
            device.set_param(extra_base(1) + extra::MID_SIDE, -100.0);
            device.settle();
            let (left, _) = render_stereo(device.as_mut(), &tone, &negated, 128);
            let db = level::to_db(
                crate::testing::magnitude_at(&left[frames / 2..], hz, GATE_RATE) / 0.5,
            );
            if gone {
                assert!(
                    db < -20.0,
                    "the side at {hz} Hz in a mid-only band read {db:.2} dB"
                );
            } else {
                assert!(
                    db.abs() < 0.1,
                    "the side at {hz} Hz outside the band moved {db:.2} dB"
                );
            }
        }
    }

    #[test]
    fn link_at_zero_lets_each_side_compress_on_its_own() {
        let frames = 32_768;
        let loud = crate::testing::sine(400.0, 0.5, frames, GATE_RATE);
        let quiet = crate::testing::sine(400.0, 0.005, frames, GATE_RATE);
        let right_of = |link: f64| {
            let mut device = multiband();
            let base = band_base(1);
            device.set_param(base + band::THRESHOLD, -30.0);
            device.set_param(base + band::RATIO_DOWN, 10.0);
            device.set_param(extra_base(1) + extra::LINK, link);
            device.settle();
            let (_, right) = render_stereo(device.as_mut(), &loud, &quiet, 128);
            level::to_db(
                crate::testing::magnitude_at(&right[frames / 2..], 400.0, GATE_RATE) / 0.005,
            )
        };
        let unlinked = right_of(0.0);
        let linked = right_of(100.0);
        assert!(
            unlinked.abs() < 0.3,
            "unlinked, the quiet side moved {unlinked:.2} dB"
        );
        assert!(
            linked < -10.0,
            "linked, the quiet side moved only {linked:.2} dB"
        );
    }

    /// The band 2 reduction, block by block, through a loud 400 Hz burst of `burst` samples and
    /// then a quiet tone, under `law`.
    fn recovery(law: f64, burst: usize) -> Vec<f64> {
        let mut device = multiband();
        let base = band_base(1);
        device.set_param(base + band::THRESHOLD, -30.0);
        device.set_param(base + band::RATIO_DOWN, 10.0);
        device.set_param(base + band::RELEASE, 300.0);
        device.set_param(multiband_device::RELEASE_MODE, law);
        device.settle();
        let block = 64;
        let total = burst + 96_000;
        let tone = crate::testing::sine(400.0, 1.0, total, GATE_RATE);
        let mut readings = Vec::new();
        let mut at = 0;
        while at + block <= total {
            let level = if at < burst { 0.5 } else { 0.003 };
            let mut left: Vec<f64> = tone[at..at + block].iter().map(|s| s * level).collect();
            let mut right = left.clone();
            let mut frame = Block {
                lanes: [&mut left, &mut right],
                notes: &[],
                context: crate::device::Context::default(),
            };
            device.process(&mut frame);
            if at >= burst {
                readings.push(device.reduction_db().unwrap_or(0.0));
            }
            at += block;
        }
        readings
    }

    #[test]
    fn the_release_laws_move_the_release_as_they_say() {
        // ⛔ Auto: after a short burst the band lets go far faster than the manual 300 ms (a
        // transient); Dense lets go of its last decibels faster than Smooth does.
        let after = |readings: &[f64], ms: usize| readings[ms * 48 / 64];
        let manual = recovery(0.0, 960);
        let auto = recovery(1.0, 960);
        assert!(
            after(&auto, 100) > after(&manual, 100) + 3.0,
            "100 ms after a 20 ms burst: auto {:.2} dB, manual {:.2} dB",
            after(&auto, 100),
            after(&manual, 100)
        );
        // ⚠ The tail: from 3 dB of reduction to half a decibel.
        let tail = |readings: &[f64]| {
            let from = readings
                .iter()
                .position(|db| *db > -3.0)
                .unwrap_or(usize::MAX);
            let to = readings
                .iter()
                .position(|db| *db > -0.5)
                .unwrap_or(usize::MAX);
            to.saturating_sub(from)
        };
        let dense = tail(&recovery(2.0, 24_000));
        let smooth = tail(&recovery(3.0, 24_000));
        assert!(
            dense * 3 < smooth * 2,
            "dense let go of its last 3 dB in {dense} blocks, smooth in {smooth}"
        );
    }

    #[test]
    fn listen_trigger_plays_the_soloed_band_s_detector() {
        // ⚠ Band 4's detector on a free range of 200–400 Hz, soloed, Listen on Trigger: a 300 Hz
        // tone is heard, though band 4 itself holds nothing of it.
        let mut device = multiband();
        let more = extra_base(3);
        device.set_param(more + extra::DETECT, 2.0);
        device.set_param(more + extra::DETECT_LOW, 200.0);
        device.set_param(more + extra::DETECT_HIGH, 400.0);
        device.set_param(band_base(3) + band::STATE, 2.0);
        device.set_param(multiband_device::LISTEN, 1.0);
        device.settle();
        let heard = measure_db_at(device.as_mut(), 300.0, GATE_RATE);
        assert!(
            heard > -3.0,
            "the trigger at 300 Hz was heard at {heard:.2} dB"
        );
    }

    #[test]
    fn the_up_and_down_mode_raises_the_quiet_and_lowers_the_loud() {
        // ⛔⛔ `devices.multiband.updown`: three bands at fixed corners, a quiet tone raised and a
        // loud one lowered toward the threshold; Depth at zero is the input; each stage switched
        // off on its own leaves its direction alone; In and Out move the level.
        let set = |depth: f64, down: bool, up: bool| {
            let mut device = multiband();
            device.set_param(multiband_device::MODE, 1.0);
            device.set_param(multiband_device::DEPTH, depth);
            for index in 0..3 {
                device.set_param(band_base(index) + band::THRESHOLD, -20.0);
                device.set_param(
                    extra_base(index) + extra::DOWN,
                    if down { 1.0 } else { 0.0 },
                );
                device.set_param(extra_base(index) + extra::UP, if up { 1.0 } else { 0.0 });
            }
            device.settle();
            device
        };
        let quiet = measure_db_at_level(set(100.0, true, true).as_mut(), 1_000.0, -40.0);
        let loud = measure_db_at_level(set(100.0, true, true).as_mut(), 1_000.0, -3.0);
        assert!(quiet > 8.0, "a quiet mid was raised only {quiet:.2} dB");
        // ⚠ Lowered by less than the mid band's own 14 dB: the high band hears the tone's skirt
        // 32 dB down and lifts it — what an up-and-down processor does to a neighbour's leak.
        assert!(loud < -6.0, "a loud mid was lowered only {loud:.2} dB");
        let none = measure_db_at_level(set(0.0, true, true).as_mut(), 1_000.0, -40.0);
        assert!(none.abs() < 0.05, "Depth at zero moved {none:.3} dB");
        let no_up = measure_db_at_level(set(100.0, true, false).as_mut(), 1_000.0, -40.0);
        assert!(
            no_up.abs() < 0.2,
            "the upward stage switched off still lifted {no_up:.2} dB"
        );
        let no_down = measure_db_at_level(set(100.0, false, true).as_mut(), 1_000.0, -3.0);
        assert!(
            no_down > -0.2,
            "the downward stage switched off still cut {no_down:.2} dB"
        );
        // ⚠ Its corners are its own, whatever the crossover controls say.
        let mut fixed = Multiband::new(registry::find("multiband").expect("roster"));
        fixed.set_param(multiband_device::MODE, 1.0);
        fixed.set_param(multiband_device::CROSSOVER_1, 400.0);
        let config = fixed.config();
        assert_eq!(config.corners[..2], UP_AND_DOWN_CORNERS);
        assert_eq!(config.bands, 3);
        // ⚠ Time scales every attack and release.
        let mut timed = Multiband::new(registry::find("multiband").expect("roster"));
        timed.set_param(multiband_device::TIME, 200.0);
        assert!((timed.config().band[0].attack_s - 0.020).abs() < 1e-12);
    }

    #[test]
    fn the_compressor_s_entry_builds_three_bands_at_the_fixed_corners() {
        // ⛔ The entry `Wavelyne Compressor`'s style plugs into: one threshold, one ratio both
        // ways, the fixed corners.
        let config = Config::up_and_down(-24.0, 3.0, 6.0, 0.005, 0.1);
        assert_eq!(config.bands, 3);
        assert_eq!(config.corners[..2], UP_AND_DOWN_CORNERS);
        let mut engine = Engine::new();
        engine.prepare(GATE_RATE, 256);
        engine.configure(&config);
        let frames = 24_000;
        let mut left = crate::testing::sine(1_000.0, 0.001, frames, GATE_RATE);
        let mut right = left.clone();
        engine.process(&mut left, &mut right, None);
        let lifted = level::to_db(
            crate::testing::magnitude_at(&left[frames / 2..], 1_000.0, GATE_RATE) / 0.001,
        );
        assert!(
            lifted > 15.0,
            "a quiet tone 36 dB under a 3:1 target came up only {lifted:.2} dB"
        );
        // ⚠ Prepared without the linear phase's frames, a config asking for it runs minimum phase
        // (no latency), and the same lift.
        let mut slim = Engine::new();
        slim.prepare_without_linear_phase(GATE_RATE, 256);
        let linear = Config {
            phase: Phase::Linear,
            ..config
        };
        slim.configure(&linear);
        assert_eq!(slim.latency_samples(), 0);
        let mut left = crate::testing::sine(1_000.0, 0.001, frames, GATE_RATE);
        let mut right = left.clone();
        slim.process(&mut left, &mut right, None);
        let slim_lift = level::to_db(
            crate::testing::magnitude_at(&left[frames / 2..], 1_000.0, GATE_RATE) / 0.001,
        );
        assert!(
            (slim_lift - lifted).abs() < 0.01,
            "{slim_lift:.3} against {lifted:.3}"
        );
    }

    #[test]
    fn solo_is_exclusive_mute_is_not_and_bypass_passes() {
        let mut soloed = multiband();
        soloed.set_param(band_base(0) + band::STATE, 2.0);
        let inside = measure_db_at(soloed.as_mut(), 40.0, GATE_RATE);
        assert!(inside.abs() < 0.5, "the soloed band moved {inside:.2} dB");
        let mut elsewhere = multiband();
        elsewhere.set_param(band_base(0) + band::STATE, 2.0);
        let outside = measure_db_at(elsewhere.as_mut(), 9_000.0, GATE_RATE);
        assert!(outside < -40.0, "solo left 9 kHz at {outside:.2} dB");
        let mut muted = multiband();
        muted.set_param(band_base(0) + band::STATE, 1.0);
        let kept = measure_db_at(muted.as_mut(), 9_000.0, GATE_RATE);
        assert!(
            kept.abs() < 0.05,
            "muting the low band moved 9 kHz by {kept:.3} dB"
        );
        // ⚠ Bypass: a band that would squash, bypassed, passes.
        let mut bypassed = multiband();
        let base = band_base(1);
        bypassed.set_param(base + band::THRESHOLD, -40.0);
        bypassed.set_param(base + band::RATIO_DOWN, 10.0);
        bypassed.set_param(base + band::STATE, 3.0);
        let passed = measure_db_at(bypassed.as_mut(), 400.0, GATE_RATE);
        assert!(passed.abs() < 0.1, "a bypassed band moved {passed:.2} dB");
    }

    #[test]
    fn the_mix_control_does_not_comb_against_its_own_dry() {
        let probes = [110.0, 120.0, 130.0, 790.0, 800.0, 810.0, 5_000.0];
        for mix in [0.0, 25.0, 50.0, 75.0] {
            let mut device = linear_multiband();
            device.set_param(multiband_device::MIX, mix);
            device.settle();
            for (probe, db) in probes.iter().zip(responses_db(device.as_mut(), &probes)) {
                assert!(
                    db.abs() < 0.01,
                    "at {mix} % mix, {probe} Hz read {db:.5} dB"
                );
            }
        }
    }

    #[test]
    fn depth_over_a_hundred_exaggerates_and_listen_plays_the_change() {
        let base = band_base(1);
        let at = |depth: f64, listen: f64| {
            let mut device = multiband();
            device.set_param(base + band::THRESHOLD, -40.0);
            device.set_param(base + band::RATIO_DOWN, 4.0);
            device.set_param(multiband_device::DEPTH, depth);
            device.set_param(multiband_device::LISTEN, listen);
            device.settle();
            let db = measure_db_at(device.as_mut(), 400.0, GATE_RATE);
            (db, device.reduction_db().unwrap_or(0.0))
        };
        // ⚠ The band's own gain change, read from the device: the output also carries the
        // neighbours' skirts, which no depth moves.
        let (_, full) = at(100.0, 0.0);
        let (_, double) = at(200.0, 0.0);
        assert!(full < -10.0, "100 % changed the band by {full:.2} dB");
        assert!(
            (double - 2.0 * full).abs() < 0.5,
            "200 % gave {double:.2} where 100 % gave {full:.2}"
        );
        // ⛔ Delta is exactly what changed: the output less the delta is the untouched split (Mix
        // at zero), sample for sample.
        let input = noise(16_000, 0.3, 21);
        let run = |listen: f64, mix: f64| {
            let mut device = multiband();
            device.set_param(base + band::THRESHOLD, -40.0);
            device.set_param(base + band::RATIO_DOWN, 4.0);
            device.set_param(multiband_device::LISTEN, listen);
            device.set_param(multiband_device::MIX, mix);
            device.settle();
            render(device.as_mut(), &input, 256)
        };
        let (wet, delta, dry) = (run(0.0, 100.0), run(2.0, 100.0), run(0.0, 0.0));
        for n in 0..input.len() {
            assert!((wet[n] - delta[n] - dry[n]).abs() < 1e-12, "at {n}");
        }
        assert!(
            delta.iter().any(|sample| sample.abs() > 0.01),
            "the delta was silent"
        );
    }

    #[test]
    fn the_free_trigger_range_hears_only_its_own_range() {
        // ⚠ Band 4's detector set to a free range of 200–400 Hz: a loud 300 Hz tone under it pulls
        // band 4 down although nothing sits in band 4 itself.
        let mut device = multiband();
        let base = band_base(3);
        let more = extra_base(3);
        device.set_param(more + extra::DETECT, 2.0);
        device.set_param(more + extra::DETECT_LOW, 200.0);
        device.set_param(more + extra::DETECT_HIGH, 400.0);
        device.set_param(base + band::THRESHOLD, -30.0);
        device.set_param(base + band::RATIO_DOWN, 20.0);
        device.settle();
        let frames = 32_768;
        let low = crate::testing::sine(300.0, 0.5, frames, GATE_RATE);
        let high = crate::testing::sine(9_000.0, 0.01, frames, GATE_RATE);
        let mixed: Vec<f64> = low.iter().zip(&high).map(|(a, b)| a + b).collect();
        let out = render(device.as_mut(), &mixed, 128);
        let db = level::to_db(
            crate::testing::magnitude_at(&out[frames / 2..], 9_000.0, GATE_RATE) / 0.01,
        );
        assert!(
            db < -10.0,
            "the top band hearing 300 Hz came down only {db:.2} dB"
        );
    }

    #[test]
    fn crossovers_that_would_cross_are_clamped_rather_than_refused() {
        let mut device = multiband();
        device.set_param(multiband_device::CROSSOVER_1, 2_000.0);
        device.set_param(multiband_device::CROSSOVER_2, 100.0);
        device.set_param(multiband_device::CROSSOVER_3, 50.0);
        let db = measure_db_at(device.as_mut(), 1_000.0, GATE_RATE);
        assert!(
            db.abs() < 0.05,
            "crossed corners cost {db:.4} dB rather than being clamped"
        );
    }

    #[test]
    fn multiband_makes_no_sound_out_of_silence() {
        assert!(silence_in_silence_out("multiband"));
    }

    /// ⚠ **What the heaviest settings cost**, printed (`--ignored --nocapture`): a measurement for
    /// the report and TASK-636's budget, not a gate (a clock under load is not one).
    #[test]
    #[ignore = "a measurement, read by hand"]
    fn what_the_heaviest_settings_cost() {
        let block = 128;
        let seconds = 4.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = (seconds * GATE_RATE) as usize;
        let input = noise(frames, 0.3, 5);
        // ⚠ A yardstick in the same run: the machine's load moves every figure here, not their
        // ratio to this.
        let mut yardstick = registry::build("compressor", GATE_RATE, 512).expect("built");
        let started = std::time::Instant::now();
        let _ = render(yardstick.as_mut(), &input, block);
        println!(
            "yardstick, Wavelyne Compressor at its defaults: {:.2} % of one core in real time",
            100.0 * started.elapsed().as_secs_f64() / seconds
        );
        for (name, settings) in [
            ("4 bands, minimum (defaults)", vec![]),
            (
                "6 bands, minimum, 48 dB/oct",
                vec![
                    (multiband_device::BANDS, 6.0),
                    (multiband_device::SLOPE, 4.0),
                ],
            ),
            (
                "6 bands, adaptive, 48 dB/oct, 2 floating",
                vec![
                    (multiband_device::BANDS, 6.0),
                    (multiband_device::SLOPE, 4.0),
                    (multiband_device::PHASE, 2.0),
                    (extra_base(4) + extra::FLOATING, 1.0),
                    (extra_base(5) + extra::FLOATING, 1.0),
                ],
            ),
            (
                "6 bands, linear",
                vec![
                    (multiband_device::BANDS, 6.0),
                    (multiband_device::PHASE, 1.0),
                ],
            ),
            (
                "6 bands, linear, 4x, lookahead 20 ms",
                vec![
                    (multiband_device::BANDS, 6.0),
                    (multiband_device::PHASE, 1.0),
                    (multiband_device::OVERSAMPLING, 2.0),
                    (multiband_device::LOOKAHEAD, 20.0),
                ],
            ),
        ] {
            let mut device = multiband();
            for (index, value) in &settings {
                device.set_param(*index, *value);
            }
            device.settle();
            let started = std::time::Instant::now();
            let _ = render(device.as_mut(), &input, block);
            let spent = started.elapsed().as_secs_f64();
            println!(
                "{name}: {:.2} % of one core in real time",
                100.0 * spent / seconds
            );
        }
    }

    #[test]
    fn only_crossover_phase_is_kept_off_the_audio_thread() {
        // ⛔ TASK-679D: the one control that builds or lets go the linear phase's frames answers
        // no to `param_is_realtime` (the graph builds the multiband fresh when it moves).
        let device = multiband();
        let kept: Vec<&str> = device
            .spec()
            .params
            .iter()
            .enumerate()
            .filter(|(index, _)| !device.param_is_realtime(*index))
            .map(|(_, param)| param.id)
            .collect();
        assert_eq!(kept, ["crossover_phase"]);
    }
}
