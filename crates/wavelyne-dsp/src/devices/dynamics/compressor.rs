//! `Wavelyne Compressor` — TASK-622: thirteen styles on the one gain computer and a fourteenth,
//! the three-band upward-and-downward style, on `Wavelyne Multiband`'s engine (see
//! [`STYLES`]), with the controls a flagship compressor has around them.
//!
//! ## ⛔ The styles, and what makes each one itself
//!
//! The **Style** control picks one; its first choice, *Circuit*, hands the choice to the
//! existing **Cell** control (VCA, Opto, FET, Tube), so every project saved before TASK-622
//! opens on the circuit it was saved with. Each style is a detection law, a topology, a time
//! law and a curve law — never a label on the same compressor:
//!
//! | Style | Hears | Reads | Time law | Curve |
//! |---|---|---|---|---|
//! | VCA (bus glue) | Sense | Topology | the knobs | the knobs |
//! | Opto (an optical cell into a tube stage) | Sense | Topology | attack ×2.5; the cell's two-stage, programme-dependent release | the knobs |
//! | FET (the feedback-era limiting amplifier) | Sense | Topology | attack ×0.25, release ×0.7 | its threshold rises with the ratio; Limit is its all-ratios mode |
//! | Tube (variable-mu) | Sense | Topology | a fast grab, then a slow settle; deeper is slower | the ratio rises with the level; a knee of 12 dB at least |
//! | Pure | hybrid | input | the knobs, the release a little programme-dependent | the knobs |
//! | Flexible | peak | input | the knobs | the knobs |
//! | Gentle | RMS | input | ×1.5; faster near nothing, slower deep | a knee of 6 dB at least |
//! | Impact | peak | output | the knobs | the knobs |
//! | Lift | RMS | input | release ×1.2 | upward: quiet material raised toward the threshold |
//! | Slow Opto | RMS | input | attack ×3; a slow optical cell | a knee of 18 dB at least |
//! | Voice | hybrid | input | the knobs | ratio and knee follow the threshold |
//! | Polish | hybrid | input | the release programme-dependent | the knobs |
//! | Pump | peak | input | a held, then sudden release | half as deep again |
//! | Three-Band | each band its own, on the side-chain | input | the knobs | each band down above the threshold, up below it |
//!
//! ## ⛔ One gain computer, and nothing else decides a gain
//!
//! Every curve here — compression, the upward lift, the expansion side, the expander below, the
//! FET's all-ratios fall — is [`super::gain_reduction_db`] or one of its mirrors in `super`. The
//! styles change what it is ASKED (the level, the threshold, the ratio, the knee) and how its
//! answer moves in time; they never draw a second knee.

use super::colour::{character_mode, CircuitVoice, ColourMode, ColourStage, Noise};
use super::detect::{
    release_between, HeldNotes, OptoCell, OptoLaw, PeakHold, ProgramRelease, Pulse, PULSE_DIVISIONS,
};
use super::key_eq::{KeyBandSettings, KeyEq, KEY_BANDS};
use super::{
    expansion_above_db, expansion_below_db, finite, gain_reduction_db, guard_clip, key_sample,
    ms_to_samples, upward_gain_db, Sidechain,
};
use crate::device::{Block, Context, DeviceSpec, StockDevice, TimedNote, CHANNELS, READINGS};
use crate::devices::drive::OversamplerBank;
use crate::devices::multiband::{
    band_gain_db, BandConfig, Config as BandsConfig, Engine as BandsEngine, Lanes as BandLanes,
    Trigger as BandTrigger,
};
use crate::devices::{DryPath, Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::filter::{Band, OnePole, Svf};
use crate::level;
use crate::oversample::Oversampler;

// ── The controls ────────────────────────────────────────────────────────────────────────────
// ⛔ Positional in every saved project: 0–11 are the controls the compressor had before
// TASK-622, unchanged; everything after them was appended.

/// Threshold.
pub(super) const THRESHOLD: usize = 0;
/// Ratio.
pub(super) const RATIO: usize = 1;
/// Attack.
pub(super) const ATTACK: usize = 2;
/// Release.
pub(super) const RELEASE: usize = 3;
/// Knee.
pub(super) const KNEE: usize = 4;
/// Which modelled circuit, when the Style is *Circuit*.
pub(super) const CELL: usize = 5;
/// Feed-forward or feed-back, for the circuits.
pub(super) const TOPOLOGY: usize = 6;
/// Peak, RMS or hybrid, for the circuits.
pub(super) const SENSE: usize = 7;
/// Sidechain high-pass.
pub(super) const SIDECHAIN_HPF: usize = 8;
/// Look-ahead.
pub(super) const LOOKAHEAD: usize = 9;
/// Dry/wet.
pub(super) const MIX: usize = 10;
/// Makeup.
pub(super) const MAKEUP: usize = 11;
/// ⛔ TASK-622 from here. The style.
pub(super) const STYLE: usize = 12;
/// Which of two voicings the FET and the opto circuits take.
pub(super) const VOICING: usize = 13;
/// The ratio at infinity (and the FET's all-ratios mode).
pub(super) const LIMIT: usize = 14;
/// The most gain may change, either way.
pub(super) const RANGE: usize = 15;
/// Hold before the release.
pub(super) const HOLD: usize = 16;
/// The programme-dependent release.
pub(super) const AUTO_RELEASE: usize = 17;
/// Make-up from the curve.
pub(super) const AUTO_MAKEUP: usize = 18;
/// A threshold relative to the programme's own level.
pub(super) const AUTO_THRESHOLD: usize = 19;
/// Gain into the compressor.
pub(super) const INPUT: usize = 20;
/// The trim after everything.
pub(super) const OUTPUT: usize = 21;
/// The dry signal added back, for parallel compression.
pub(super) const DRY: usize = 22;
/// The character colour.
pub(super) const CHARACTER: usize = 23;
/// How hard the colour is pushed.
pub(super) const DRIVE: usize = 24;
/// The colour after the gain or before it.
pub(super) const CHARACTER_POSITION: usize = 25;
/// The circuit's noise and hum.
pub(super) const CIRCUIT_NOISE: usize = 26;
/// What the detector listens to.
pub(super) const TRIGGER: usize = 27;
/// The tempo pulse's division.
pub(super) const PULSE_RATE: usize = 28;
/// The pulse's feel, for dotted and triplet values.
pub(super) const PULSE_FEEL: usize = 29;
/// How much of each pulse is on.
pub(super) const PULSE_LENGTH: usize = 30;
/// The detector's level trim.
pub(super) const SIDECHAIN_GAIN: usize = 31;
/// What the output plays instead, to listen.
pub(super) const AUDITION: usize = 32;
/// How much each channel's detector hears the other.
pub(super) const STEREO_LINK: usize = 33;
/// Left and right, or mid and side, and which of them.
pub(super) const CHANNEL_MODE: usize = 34;
/// Which part of the other channel the link hears.
pub(super) const LINK_FILTER: usize = 35;
/// The gain stage oversampled.
pub(super) const OVERSAMPLING: usize = 36;
/// A fixed latency the lookahead lives inside.
pub(super) const LOOKAHEAD_MAX: usize = 37;
/// The downward expander's threshold.
pub(super) const EXPANDER_THRESHOLD: usize = 38;
/// Upward expansion above the threshold.
pub(super) const UPWARD_EXPANSION: usize = 39;
/// The output's guard.
pub(super) const CLIP_GUARD: usize = 40;
/// The gain change taken past the ratio, 100–200 %.
pub(super) const EXAGGERATE: usize = 41;
/// The first side-chain band's Shape; each band is five controls from here.
pub(super) const KEY_BAND_FIRST: usize = 42;
/// Controls per side-chain band: shape, frequency, gain, Q, placement.
pub(super) const KEY_BAND_CONTROLS: usize = 5;
/// The make-up's balance between the mid and the side.
pub(super) const MAKEUP_BALANCE: usize = KEY_BAND_FIRST + KEY_BANDS * KEY_BAND_CONTROLS;
/// How many controls in all.
#[cfg(test)]
pub(super) const COUNT: usize = MAKEUP_BALANCE + 1;

/// ⛔ **The Style selector's choices**, in order. Index 0 hands the choice to [`CELL`].
///
/// ⚠ **The fourteenth, Three-Band, is appended at the end** (the integration follow-ups,
/// 2026-11-14): three bands compressed upward and downward on `Wavelyne Multiband`'s engine,
/// never a second one (TASK-625). No released build has saved a Style, so appending it before
/// `v0.20.0` moves nobody's project.
#[cfg(test)]
pub(super) const STYLES: [&str; 11] = [
    "Circuit",
    "Pure",
    "Flexible",
    "Gentle",
    "Impact",
    "Lift",
    "Slow Opto",
    "Voice",
    "Polish",
    "Pump",
    "Three-Band",
];

/// The Trigger selector's choices.
#[cfg(test)]
pub(super) const TRIGGERS: [&str; 4] = ["Input", "Key", "Tempo", "Notes"];
/// The Channels selector's choices.
#[cfg(test)]
pub(super) const CHANNEL_MODES: [&str; 6] = [
    "Left/Right",
    "Mid/Side",
    "Mid",
    "Side",
    "Mid from Side",
    "Side from Mid",
];
/// The Link Filter selector's choices.
#[cfg(test)]
pub(super) const LINK_FILTERS: [&str; 4] =
    ["Full", "Above 200 Hz", "Below 2 kHz", "200 Hz to 2 kHz"];
/// The Audition selector's choices.
#[cfg(test)]
pub(super) const AUDITIONS: [&str; 3] = ["Off", "Trigger", "Delta"];
/// The Oversampling selector's choices, and the factors they are.
#[cfg(test)]
pub(super) const OVERSAMPLINGS: [&str; 5] = ["Off", "2x", "4x", "8x", "16x"];
/// The factors.
const OVERSAMPLE_FACTORS: [usize; 5] = [1, 2, 4, 8, 16];
/// ⚠ The most `Wavelyne Multiband`'s engine oversamples: the three-band style runs a higher
/// choice at this.
const THREE_BAND_TOP_FACTOR: usize = 4;

/// The longest lookahead, in milliseconds (Lookahead Max's top).
const LONGEST_LOOKAHEAD_MS: f64 = 20.0;
/// The Lookahead control's top: a Lookahead Max scales it so its full travel reaches the max.
const LOOKAHEAD_TOP_MS: f64 = 10.0;
/// ⛔ At or above this, Range is off — the compressor before TASK-622 had none.
pub(super) const RANGE_OFF_DB: f64 = 60.0;
/// At or below this, the expander is off.
pub(super) const EXPANDER_OFF_DB: f64 = -90.0;
/// The deepest the expander goes.
const EXPANDER_FLOOR_DB: f64 = 60.0;
/// The expander's own knee.
const EXPANDER_KNEE_DB: f64 = 6.0;
/// The most the Lift style raises, whatever the Range.
pub(super) const LIFT_MAX_DB: f64 = 30.0;
/// The FET's all-ratios mode: how far over the threshold its curve turns down.
pub(super) const ALL_RATIOS_BEYOND_DB: f64 = 10.0;
/// …and how steeply: the output falls 0.2 dB per decibel past that.
pub(super) const ALL_RATIOS_FALL_RATIO: f64 = 1.25;
/// The Pump style's extra depth.
pub(super) const PUMP_DEPTH: f64 = 1.5;
/// The release the Opto styles' detector runs at; the cell does the real letting go.
const OPTO_FOLLOWER_RELEASE_S: f64 = 0.02;
/// The attack the Opto styles' detector runs at: it rides the peaks, and the cell's own attack
/// (the knob times the style's) is the one a producer hears.
const OPTO_FOLLOWER_ATTACK_S: f64 = 0.0002;
/// The release, in seconds, the cells' laws are written for.
const CELL_RELEASE_REFERENCE_S: f64 = 0.15;
/// How often a programme-dependent release is re-solved, in samples.
const RELEASE_EVERY: u64 = 16;
/// The level the Auto Threshold is anchored at: with the programme's RMS here the threshold
/// is where the knob says.
pub(super) const AUTO_THRESHOLD_ANCHOR_DB: f64 = -18.0;
/// The window the Auto Threshold's programme level is taken over, in seconds.
const AUTO_THRESHOLD_WINDOW_S: f64 = 3.0;
/// Below this the programme level is not updated: silence does not drag the threshold down.
const AUTO_THRESHOLD_GATE: f64 = 0.001;
/// The FET's threshold at 4:1 is where the knob says; it rises 6 dB by 20:1.
pub(super) const FET_RISE_DB: f64 = 6.0;
/// The tube style's two attack stages: the fast grab while it is more than this far off.
const TUBE_GRAB_DB: f64 = 3.0;
/// How many samples of gain history a block keeps before its first frame.
const GAIN_PAD: usize = 40;
/// ⛔ The ratio a face reads for ∞.
pub(super) const RATIO_INFINITE_READING: f32 = 1_000.0;

/// The tube opto's law (an optical cell into a tube stage).
pub(super) const OPTO_VINTAGE: OptoLaw = OptoLaw {
    attack_s: 0.0,
    fast_s: 0.06,
    slow_s: 0.5,
    share: 0.3,
    share_memory: 0.45,
    charge_s: 1.5,
    forget_s: 6.0,
};
/// The solid-state opto's: faster and cleaner, the same memory.
pub(super) const OPTO_MODERN: OptoLaw = OptoLaw {
    attack_s: 0.0,
    fast_s: 0.04,
    slow_s: 0.4,
    share: 0.25,
    share_memory: 0.45,
    charge_s: 1.5,
    forget_s: 6.0,
};
/// The Slow Opto style's.
pub(super) const OPTO_SLOW: OptoLaw = OptoLaw {
    attack_s: 0.0,
    fast_s: 0.2,
    slow_s: 0.8,
    share: 0.5,
    share_memory: 0.4,
    charge_s: 2.0,
    forget_s: 8.0,
};

/// ⛔ **The fourteen behaviours.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Style {
    /// The VCA bus channel (Circuit · VCA).
    Vca,
    /// The optical cell into a tube stage (Circuit · Opto).
    Opto,
    /// The FET limiting amplifier (Circuit · FET).
    Fet,
    /// The variable-mu tube compressor (Circuit · Tube).
    Tube,
    /// Clean feed-forward.
    Pure,
    /// Punchy slow, tight fast.
    Flexible,
    /// Never anything but smooth.
    Gentle,
    /// Analogue-like feedback punch.
    Impact,
    /// Upward compression.
    Lift,
    /// A slow, soft, near-linear optical cell.
    SlowOpto,
    /// Ratio and knee follow the threshold.
    Voice,
    /// Transparent, catches transients.
    Polish,
    /// Exaggerated pumping.
    Pump,
    /// ⛔ Three bands, each compressed down above the threshold and up below it — `Wavelyne
    /// Multiband`'s engine (`Config::up_and_down`), never a second one.
    ThreeBand,
}

impl Style {
    /// ⛔ The style the two selectors name.
    #[must_use]
    pub(super) const fn of(style: usize, cell: usize) -> Self {
        // ⚠ Style 10 is the three-band style: `Compressor::run_chunk` hands its chunks to
        // Wavelyne Multiband's up-and-down engine. A Style past the list reads as Circuit.
        match style {
            1 => Self::Pure,
            2 => Self::Flexible,
            3 => Self::Gentle,
            4 => Self::Impact,
            5 => Self::Lift,
            6 => Self::SlowOpto,
            7 => Self::Voice,
            8 => Self::Polish,
            9 => Self::Pump,
            10 => Self::ThreeBand,
            _ => match cell {
                1 => Self::Opto,
                2 => Self::Fet,
                3 => Self::Tube,
                _ => Self::Vca,
            },
        }
    }
}

/// What a style does to the gain after the curve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Post {
    /// Nothing.
    None,
    /// The optical cell's two stages.
    Opto,
    /// The tube's fast grab and slow settle.
    Tube,
    /// The pump's hold and sudden release.
    Pump,
}

/// What the curve is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shape {
    /// Downward compression (and the expansion side).
    Down,
    /// The FET's all-ratios mode.
    AllRatios,
    /// The tube's ratio rising with the level.
    TubeRising,
    /// Upward compression.
    Lift,
    /// ⛔ The three-band style's: each band down above the threshold and up below it, the
    /// engine's own band curve ([`band_gain_db`]).
    UpDown,
}

/// ⛔ **A style's law** — how it hears, how fast it moves and what it does after the curve.
#[derive(Clone, Copy, Debug)]
struct Law {
    /// `None`: the Sense control decides.
    detection: Option<Detection>,
    /// `None`: the Topology control decides.
    feedback: Option<bool>,
    /// The attack, times the knob.
    attack: f64,
    /// The release, times the knob.
    release: f64,
    /// A programme-dependent release between these multiples of the knob, on its own.
    program: Option<(f64, f64)>,
    /// After the curve.
    post: Post,
    /// The narrowest knee it allows.
    min_knee: f64,
    /// Its circuit colour.
    voice: CircuitVoice,
    /// The release grows with the depth (Gentle and Tube).
    deep_slower: bool,
    /// The release is faster near no reduction (Gentle).
    near_faster: bool,
}

/// ⛔ The law of `style`, voiced by `vintage`.
const fn law(style: Style, vintage: bool) -> Law {
    let base = Law {
        detection: None,
        feedback: None,
        attack: 1.0,
        release: 1.0,
        program: None,
        post: Post::None,
        min_knee: 0.0,
        voice: CircuitVoice::Clean,
        deep_slower: false,
        near_faster: false,
    };
    match style {
        Style::Vca => Law {
            voice: CircuitVoice::Vca,
            ..base
        },
        Style::Opto => Law {
            attack: if vintage { 2.5 } else { 1.25 },
            post: Post::Opto,
            voice: if vintage {
                CircuitVoice::OptoTube
            } else {
                CircuitVoice::OptoSolid
            },
            ..base
        },
        Style::Fet => Law {
            attack: 0.25,
            release: if vintage { 0.875 } else { 0.7 },
            voice: if vintage {
                CircuitVoice::FetEarly
            } else {
                CircuitVoice::FetLate
            },
            ..base
        },
        Style::Tube => Law {
            attack: 0.5,
            release: 1.4,
            post: Post::Tube,
            min_knee: 12.0,
            voice: CircuitVoice::Tube,
            deep_slower: true,
            ..base
        },
        Style::Pure => Law {
            detection: Some(Detection::Hybrid),
            feedback: Some(false),
            program: Some((0.7, 1.5)),
            ..base
        },
        Style::Flexible => Law {
            detection: Some(Detection::Peak),
            feedback: Some(false),
            ..base
        },
        Style::Gentle => Law {
            detection: Some(Detection::Rms),
            feedback: Some(false),
            attack: 1.5,
            release: 1.5,
            min_knee: 6.0,
            deep_slower: true,
            near_faster: true,
            ..base
        },
        Style::Impact => Law {
            detection: Some(Detection::Peak),
            feedback: Some(true),
            ..base
        },
        Style::Lift => Law {
            detection: Some(Detection::Rms),
            feedback: Some(false),
            release: 1.2,
            ..base
        },
        Style::SlowOpto => Law {
            detection: Some(Detection::Rms),
            feedback: Some(false),
            attack: 3.0,
            post: Post::Opto,
            min_knee: 18.0,
            voice: CircuitVoice::OptoTube,
            ..base
        },
        Style::Voice => Law {
            detection: Some(Detection::Hybrid),
            feedback: Some(false),
            ..base
        },
        Style::Polish => Law {
            detection: Some(Detection::Hybrid),
            feedback: Some(false),
            program: Some((0.5, 2.0)),
            ..base
        },
        Style::Pump => Law {
            detection: Some(Detection::Peak),
            feedback: Some(false),
            release: 0.3,
            post: Post::Pump,
            ..base
        },
        // ⚠ The engine's detectors are its own (RMS): this keeps the face reading as they do.
        Style::ThreeBand => Law {
            detection: Some(Detection::Rms),
            feedback: Some(false),
            ..base
        },
    }
}

/// ⛔ **One band of the three-band style**, as `Wavelyne Multiband`'s engine runs it: the
/// threshold, ratio and knee of `Config::up_and_down`.
fn up_and_down_band(threshold_db: f64, ratio: f64, knee_db: f64) -> BandConfig {
    BandsConfig::up_and_down(threshold_db, ratio, knee_db, 0.0, 0.0).band[0]
}

/// ⛔⛔ **THE MIXER STRIP'S COMPRESSOR, BY WHAT IT IS COMPRESSING** — TASK-867 (the owner,
/// 2026-11-14: *"comp has general, vocal, guitar, bass, synthesizer, drums"*).
///
/// The strip keeps its one compressor (`crate::strip`); a source is a way that compressor
/// listens and moves, and each is one of this device's styles — its [`law`] is where the
/// detection, the attack and the release come from, and the floor of the knee, so a style
/// retuned here is retuned on the strip:
///
/// | source | this device's style | from its law |
/// |---|---|---|
/// | Vocal | Gentle | RMS; the attack and the release half as long again; a knee of 6 dB or more |
/// | Guitar | the optical cell | the attack a quarter longer |
/// | Bass | the slow optical cell | RMS; the attack three times as long; a knee of 18 dB |
/// | Synth | Pure | RMS with peak safety; the knobs' own times |
/// | Drums | the FET | a quarter of the attack; the release 0.7 as long |
///
/// Beside the law, each source has three numbers of its own: its knee (never under its
/// style's floor), how much of the ratio knob it applies, and where its detector is
/// high-passed, so what is not the instrument does not move the gain. ⚠ A source that hears
/// RMS has its threshold lowered by what a sine's RMS sits under its peak (3.01 dB), so the
/// same tone meets the same knob at the same place whatever the source.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StripSource {
    /// How the level is heard.
    pub detection: Detection,
    /// The attack, times the knob.
    pub attack: f64,
    /// The release, times the knob.
    pub release: f64,
    /// The knee, dB.
    pub knee_db: f64,
    /// The ratio knob's excess over 1:1, times this: under one is gentler than the knob
    /// reads, over one is firmer.
    pub ratio: f64,
    /// Where the detector is high-passed, Hz.
    pub sidechain_hz: f64,
    /// Added to the threshold knob, dB.
    pub threshold_offset_db: f64,
}

/// ⛔ What a sine's RMS sits under its peak, dB: `20·log10(1/√2)`.
const RMS_UNDER_PEAK_DB: f64 = -3.010_299_956_639_812;

/// ⛔ **The strip compressor's voicing for `source`** (1 Vocal, 2 Guitar, 3 Bass, 4 Synth,
/// 5 Drums) — `None` for General and for anything else, which is the strip's own compressor
/// as it always was.
#[must_use]
pub(crate) fn strip_source(source: usize) -> Option<StripSource> {
    // (the style whose law it is; how it hears where the law leaves that to a control; its
    // knee; how much of the ratio; where its detector is high-passed)
    let (style, heard, knee_db, ratio, sidechain_hz) = match source {
        // Levelled, never grabbed: slow, soft and a little gentler than the knob.
        1 => (Style::Gentle, Detection::Rms, 9.0, 0.75, 120.0),
        // The cell's slower attack keeps the pick.
        2 => (Style::Opto, Detection::Rms, 6.0, 1.0, 80.0),
        // The pluck gets through, the body is held firmly, and only the sub-bass under
        // the lowest string is kept from the detector.
        3 => (Style::SlowOpto, Detection::Rms, 18.0, 1.5, 30.0),
        // A tight hold on plucks and sweeps: a hard knee, a little firmer.
        4 => (Style::Pure, Detection::Hybrid, 3.0, 1.25, 40.0),
        // Peaks caught at once and let go fast, on a hard knee: the punch.
        5 => (Style::Fet, Detection::Peak, 2.0, 1.5, 60.0),
        _ => return None,
    };
    let law = law(style, false);
    let detection = law.detection.unwrap_or(heard);
    Some(StripSource {
        detection,
        attack: law.attack,
        release: law.release,
        knee_db: f64::max(knee_db, law.min_knee),
        ratio,
        sidechain_hz,
        threshold_offset_db: if matches!(detection, Detection::Rms) {
            RMS_UNDER_PEAK_DB
        } else {
            0.0
        },
    })
}

/// ⛔ **The Voice style's ratio**, from the threshold: 2:1 at −18 dB, a step of 1 every 6 dB
/// lower, between 1.5:1 and 8:1.
#[must_use]
pub(super) fn voice_ratio(threshold_db: f64) -> f64 {
    (2.0 + (AUTO_THRESHOLD_ANCHOR_DB - threshold_db) / 6.0).clamp(1.5, 8.0)
}

/// ⛔ **The Voice style's knee**: 6 dB at −18, 1 dB wider every 2 dB lower, up to 18.
#[must_use]
pub(super) fn voice_knee(threshold_db: f64) -> f64 {
    (6.0 + (AUTO_THRESHOLD_ANCHOR_DB - threshold_db) / 2.0).clamp(6.0, 18.0)
}

/// ⛔ **The FET's threshold rise with the ratio**: none at 4:1, [`FET_RISE_DB`] at 20:1, on
/// a log scale between (the hardware's threshold goes up as its ratio does, so a lower ratio
/// can compress more).
#[must_use]
pub(super) fn fet_rise_db(ratio: f64) -> f64 {
    FET_RISE_DB * (ratio.clamp(1.0, 20.0) / 4.0).ln() / 5.0f64.ln()
}

/// ⛔ **The tube's ratio at `over` decibels past the threshold**: 35 % of the way from 1:1 to
/// the set ratio at the threshold, all of it 15.6 dB past.
#[must_use]
pub(super) fn tube_ratio(ratio: f64, over_db: f64) -> f64 {
    (ratio - 1.0).mul_add((0.35 + over_db / 24.0).clamp(0.35, 1.0), 1.0)
}

/// ⛔⛔ **THE STATIC CURVE** — what the one gain computer is asked, and its answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Curve {
    /// Where it starts, dB.
    pub(super) threshold: f64,
    /// The ratio; `f64::INFINITY` at Limit.
    pub(super) ratio: f64,
    /// The knee's width, dB.
    pub(super) knee: f64,
    /// The most it changes the gain, either way; [`RANGE_OFF_DB`] and up is off.
    pub(super) range: f64,
    /// Upward expansion above the threshold, `0.0 ..= 1.0`.
    pub(super) expansion: f64,
    /// The expander's threshold; [`EXPANDER_OFF_DB`] and below is off.
    pub(super) expander: f64,
    /// What kind of curve.
    pub(super) shape: Shape,
    /// The extra depth a style gives it after the curve (the Pump's).
    pub(super) depth: f64,
}

impl Curve {
    /// ⛔ **The gain at a detected level**, in decibels.
    #[must_use]
    pub(super) fn gain_db(&self, level_db: f64) -> f64 {
        let (threshold, ratio, knee) = (self.threshold, self.ratio, self.knee);
        let mut gain = match self.shape {
            Shape::Down => {
                gain_reduction_db(level_db, threshold, ratio, knee)
                    + expansion_above_db(level_db, threshold, self.expansion, knee)
            }
            Shape::AllRatios => {
                gain_reduction_db(level_db, threshold, f64::INFINITY, knee)
                    + gain_reduction_db(
                        level_db,
                        threshold + ALL_RATIOS_BEYOND_DB,
                        ALL_RATIOS_FALL_RATIO,
                        knee,
                    )
            }
            Shape::TubeRising => gain_reduction_db(
                level_db,
                threshold,
                tube_ratio(ratio, level_db - threshold),
                knee,
            ),
            Shape::Lift => upward_gain_db(level_db, threshold, ratio, knee).min(LIFT_MAX_DB),
            // ⛔ A band's curve, the engine's own: the face draws what the bands do to a level
            // inside one of them.
            Shape::UpDown => band_gain_db(
                level_db,
                &up_and_down_band(threshold, ratio, knee),
                1.0,
                1.0,
            ),
        };
        if self.expander > EXPANDER_OFF_DB && self.shape != Shape::UpDown {
            // ⚠ A 1:2 expander: a slope of one.
            gain += expansion_below_db(level_db, self.expander, 1.0, EXPANDER_KNEE_DB)
                .max(-EXPANDER_FLOOR_DB);
        }
        self.bounded(gain * self.depth)
    }

    /// The gain held inside the Range.
    fn bounded(&self, gain: f64) -> f64 {
        if self.range < RANGE_OFF_DB {
            gain.clamp(-self.range, self.range)
        } else {
            gain
        }
    }

    /// ⛔ **The gain a steady level settles at**, feed-forward or (`feedback`) fed back: a
    /// fed-back detector hears the output, so the output `o` satisfies `o = level + gain(o)`,
    /// found by bisection (the gain never rises with its input, so there is one answer).
    #[must_use]
    pub(super) fn steady_gain_db(&self, level_db: f64, feedback: bool) -> f64 {
        if !feedback {
            return self.gain_db(level_db);
        }
        let (mut low, mut high) = (level_db - 200.0, level_db + 200.0);
        for _ in 0..80 {
            let out = 0.5 * (low + high);
            if level_db + self.gain_db(out) > out {
                low = out;
            } else {
                high = out;
            }
        }
        0.5 * (low + high) - level_db
    }
}

/// ⛔⛔ **EVERYTHING A BLOCK NEEDS, READ ONCE FROM THE CONTROLS** — and the face's transfer
/// curve reads the same, so the panel and the audio cannot disagree.
#[derive(Clone, Copy, Debug)]
struct Plan {
    /// The style.
    style: Style,
    /// Its law.
    law: Law,
    /// The detection law in force.
    detection: Detection,
    /// Whether the detector hears the output.
    feedback: bool,
    /// The curve, with the threshold before the Auto Threshold's offset.
    curve: Curve,
    /// Attack, seconds (the knob).
    attack_s: f64,
    /// Release, seconds (the knob).
    release_s: f64,
    /// Hold, seconds.
    hold_s: f64,
    /// Whether the release is programme-dependent by the Auto Release switch.
    auto_release: bool,
    /// Whether the threshold follows the programme.
    auto_threshold: bool,
    /// Whether the make-up follows the curve.
    auto_makeup: bool,
    /// Input gain, dB.
    input_db: f64,
    /// Manual make-up, dB.
    makeup_db: f64,
    /// The make-up's balance, `−1.0` all to the side … `1.0` all to the mid.
    makeup_balance: f64,
    /// What the detector listens to.
    trigger: usize,
    /// The detector's trim, linear.
    sidechain_gain: f64,
    /// Left/right, mid/side, …
    channel_mode: usize,
    /// The stereo link, `0.0 ..= 1.0`.
    link: f64,
    /// The link filter.
    link_filter: usize,
    /// The oversampling choice.
    oversampling: usize,
    /// Audio delay, ms.
    audio_delay_ms: f64,
    /// The lookahead the detector gets, ms.
    lookahead_ms: f64,
    /// The colour.
    colour: ColourMode,
    /// The colour's drive, linear.
    drive: f64,
    /// The colour before the gain.
    colour_before: bool,
    /// The noise choice.
    noise: usize,
    /// The gain change multiplied past the ratio.
    exaggerate: f64,
    /// Dry/wet, `0.0 ..= 1.0`.
    mix: f64,
    /// Dry added back, dB.
    dry_db: f64,
    /// The output's guard.
    clip: bool,
    /// The audition choice.
    audition: usize,
    /// Output trim, dB.
    output_db: f64,
    /// The pulse's period, beats.
    pulse_period: f64,
    /// The pulse's on share.
    pulse_length: f64,
}

/// Read a choice.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn choice(value: f64) -> usize {
    value.round().max(0.0) as usize
}

/// ⛔ The side-chain EQ's six bands, from the controls `read` gives — the audio's and the
/// face's both.
fn key_bands_from(read: &dyn Fn(usize) -> f64) -> [KeyBandSettings; KEY_BANDS] {
    core::array::from_fn(|band| {
        let at = KEY_BAND_FIRST + band * KEY_BAND_CONTROLS;
        KeyBandSettings {
            shape: choice(read(at)),
            freq_hz: read(at + 1),
            gain_db: read(at + 2),
            q: read(at + 3),
            placement: choice(read(at + 4)),
        }
    })
}

impl Plan {
    /// ⛔ **The plan the controls `read` describe.**
    fn read(read: &dyn Fn(usize) -> f64) -> Self {
        let style = Style::of(choice(read(STYLE)), choice(read(CELL)));
        let vintage = choice(read(VOICING)) == 0;
        let law = law(style, vintage);
        let detection = law.detection.unwrap_or(match choice(read(SENSE)) {
            0 => Detection::Peak,
            1 => Detection::Rms,
            _ => Detection::Hybrid,
        });
        let feedback = law.feedback.unwrap_or(choice(read(TOPOLOGY)) == 1);
        let limit = choice(read(LIMIT)) == 1;
        let character = choice(read(CHARACTER));
        let drive_db = read(DRIVE);
        let mut threshold = read(THRESHOLD);
        let mut ratio = read(RATIO);
        let mut knee = read(KNEE);
        if style == Style::Voice {
            ratio = voice_ratio(threshold);
            knee = voice_knee(threshold);
        }
        if style == Style::Fet {
            threshold += fet_rise_db(if limit { 20.0 } else { ratio });
        }
        // ⛔ The character's drive is reverse-linked to the threshold: more colour, less
        // compression, one move. ⚠ Not the three-band style's, which has no colour stage.
        if character != 0 && style != Style::ThreeBand {
            threshold += drive_db;
        }
        if limit {
            ratio = f64::INFINITY;
        }
        knee = knee.max(law.min_knee);
        let shape = match style {
            Style::Fet if limit => Shape::AllRatios,
            Style::Tube => Shape::TubeRising,
            Style::Lift => Shape::Lift,
            Style::ThreeBand => Shape::UpDown,
            _ => Shape::Down,
        };
        let lookahead_max = read(LOOKAHEAD_MAX);
        let (audio_delay_ms, lookahead_ms) = if lookahead_max > 0.0 {
            (
                lookahead_max,
                (read(LOOKAHEAD) / LOOKAHEAD_TOP_MS).min(1.0) * lookahead_max,
            )
        } else {
            (read(LOOKAHEAD), read(LOOKAHEAD))
        };
        let period = PULSE_DIVISIONS
            .get(choice(read(PULSE_RATE)))
            .copied()
            .unwrap_or(1.0);
        Self {
            style,
            law,
            detection,
            feedback,
            curve: Curve {
                threshold,
                ratio,
                knee,
                range: read(RANGE),
                expansion: (read(UPWARD_EXPANSION) / 100.0).clamp(0.0, 1.0),
                expander: read(EXPANDER_THRESHOLD),
                shape,
                depth: if law.post == Post::Pump {
                    PUMP_DEPTH
                } else {
                    1.0
                },
            },
            attack_s: read(ATTACK) / 1_000.0,
            release_s: read(RELEASE) / 1_000.0,
            hold_s: read(HOLD) / 1_000.0,
            auto_release: choice(read(AUTO_RELEASE)) == 1,
            auto_threshold: choice(read(AUTO_THRESHOLD)) == 1,
            auto_makeup: choice(read(AUTO_MAKEUP)) == 1,
            input_db: read(INPUT),
            makeup_db: read(MAKEUP),
            makeup_balance: (read(MAKEUP_BALANCE) / 100.0).clamp(-1.0, 1.0),
            trigger: choice(read(TRIGGER)),
            sidechain_gain: level::from_db(read(SIDECHAIN_GAIN)),
            channel_mode: choice(read(CHANNEL_MODE)),
            link: (read(STEREO_LINK) / 100.0).clamp(0.0, 1.0),
            link_filter: choice(read(LINK_FILTER)),
            oversampling: choice(read(OVERSAMPLING)).min(OVERSAMPLE_FACTORS.len() - 1),
            audio_delay_ms,
            lookahead_ms,
            colour: character_mode(character, law.voice),
            drive: level::from_db(drive_db),
            colour_before: choice(read(CHARACTER_POSITION)) == 1,
            noise: choice(read(CIRCUIT_NOISE)),
            exaggerate: (read(EXAGGERATE) / 100.0).max(1.0),
            mix: read(MIX) / 100.0,
            dry_db: read(DRY),
            clip: choice(read(CLIP_GUARD)) == 1,
            audition: choice(read(AUDITION)),
            output_db: read(OUTPUT),
            pulse_period: period * read(PULSE_FEEL) / 100.0,
            pulse_length: read(PULSE_LENGTH) / 100.0,
        }
    }

    /// ⛔ **The make-up the Auto Makeup switch adds**: the Input undone, and half the reduction
    /// a full-scale signal settles at once the Input has driven it in.
    fn auto_makeup_db(&self) -> f64 {
        -self.input_db
            - 0.5 * self.curve.steady_gain_db(self.input_db, self.feedback) * self.exaggerate
    }

    /// The make-up in force, dB.
    fn makeup_total_db(&self) -> f64 {
        if self.auto_makeup {
            self.makeup_db + self.auto_makeup_db()
        } else {
            self.makeup_db
        }
    }

    /// ⛔ **The make-up's balance as two gains on top of it**, `(mid, side)`: at the centre
    /// both take all of it; turned to the mid, the side keeps less of it, all the way to none —
    /// and the other way about.
    fn balance_gains(&self) -> (f64, f64) {
        let makeup = self.makeup_total_db();
        let share = |towards: f64| makeup * ((1.0 + towards).min(1.0) - 1.0);
        (
            level::from_db(share(self.makeup_balance)),
            level::from_db(share(-self.makeup_balance)),
        )
    }

    /// Whether the detector's lanes are mid and side.
    const fn mid_side(&self) -> bool {
        self.channel_mode >= 1
    }

    /// Whether one lane serves both channels exactly as the compressor always linked them.
    fn fully_linked(&self) -> bool {
        self.channel_mode == 0 && self.link >= 1.0 && self.link_filter == 0
    }
}

/// ⛔ **The face's side of Wavelyne Compressor**: where each live reading sits, and the
/// transfer curve the panel draws — from the same plan the audio runs.
pub mod face {
    /// Where each of the eight readings sits.
    pub mod reading {
        /// The level the gain computer last heard, dB.
        pub const DETECTOR_DB: usize = 0;
        /// The threshold in force (the Auto Threshold, the FET's rise and the drive link in it), dB.
        pub const THRESHOLD_DB: usize = 1;
        /// The ratio in force; [`super::super::RATIO_INFINITE_READING`] for ∞.
        pub const RATIO: usize = 2;
        /// The knee in force, dB.
        pub const KNEE_DB: usize = 3;
        /// The make-up in force, dB.
        pub const MAKEUP_DB: usize = 4;
        /// The trigger's loudest in the block, dBFS — the side-chain's own meter.
        pub const KEY_DB: usize = 5;
        /// The highest gain in the block, dB (above zero: lifted or expanded).
        pub const GAIN_MAX_DB: usize = 6;
        /// `1.0` while the Clip Guard is shaving, else `0.0` — its light.
        pub const CLIP: usize = 7;
    }

    /// ⛔ **The transfer curve**: the level that comes out, dB, for a steady level going in
    /// that the detector reads as `level_db`, with the controls `held` (a project's values,
    /// positional; missing ones at their defaults) and the Auto Threshold's offset at
    /// `threshold_offset_db` (read it from [`reading::THRESHOLD_DB`]). It is the Input, the
    /// curve — fed back where the style is — the exaggeration and the make-up; not the mix,
    /// the dry, the guard or the trim.
    #[must_use]
    pub fn transfer_db(held: &[f64], threshold_offset_db: f64, level_db: f64) -> f64 {
        let Some(spec) = crate::registry::find("compressor") else {
            return level_db;
        };
        let values = spec.completed(held);
        let plan = super::Plan::read(&|index| values.get(index).copied().unwrap_or(0.0));
        let mut curve = plan.curve;
        curve.threshold += threshold_offset_db;
        let driven = level_db + plan.input_db;
        driven
            + curve.steady_gain_db(driven, plan.feedback) * plan.exaggerate
            + plan.makeup_total_db()
    }

    /// ⛔ TASK-635: **the threshold the controls `held` plan**, dB — what [`transfer_db`] draws at
    /// an offset of zero. The live [`reading::THRESHOLD_DB`] less this is the Auto Threshold's
    /// offset, which the face hands back to [`transfer_db`] so the curve is the one in force.
    #[must_use]
    pub fn planned_threshold_db(held: &[f64]) -> f64 {
        let Some(spec) = crate::registry::find("compressor") else {
            return 0.0;
        };
        let values = spec.completed(held);
        super::Plan::read(&|index| values.get(index).copied().unwrap_or(0.0))
            .curve
            .threshold
    }

    /// ⛔ **The side-chain EQ's curve**, dB at `freq_hz`, for the controls `held` at
    /// `sample_rate` — the bands' own response function, the one the detector runs through.
    /// ⚠ Builds an EQ: the face's thread, never the audio's.
    #[must_use]
    pub fn key_curve_db(held: &[f64], freq_hz: f64, sample_rate: f64) -> f64 {
        let Some(spec) = crate::registry::find("compressor") else {
            return 0.0;
        };
        let values = spec.completed(held);
        let bands = super::key_bands_from(&|index| values.get(index).copied().unwrap_or(0.0));
        let mut eq = super::KeyEq::default();
        eq.set(&bands, sample_rate);
        eq.response_db(freq_hz)
    }
}

/// ⛔ **One detector lane** — a whole compressor's detector, of which there are two: left and
/// right, or mid and side, or one serving both.
#[derive(Clone, Copy, Debug)]
struct Lane {
    /// The hold before the follower.
    hold: PeakHold,
    /// The one follower.
    follower: Follower,
    /// The programme-dependent release's weight.
    program: ProgramRelease,
    /// The optical cell.
    opto: OptoCell,
    /// The cell's law in force, re-solved with the release.
    opto_law: OptoLaw,
    /// The tube's and the pump's gain state, dB.
    shaped: f64,
    /// The pump's hold left.
    pump_left: usize,
    /// The last gain, dB.
    gain_db: f64,
    /// The last level heard, dB.
    level_db: f64,
}

impl Lane {
    /// A lane at `sample_rate`.
    fn new(sample_rate: f64) -> Self {
        let mut program = ProgramRelease::default();
        program.prepare(sample_rate);
        Self {
            hold: PeakHold::default(),
            follower: Follower::new(Detection::Hybrid, 0.01, 0.15, sample_rate),
            program,
            opto: OptoCell::default(),
            opto_law: OPTO_VINTAGE,
            shaped: 0.0,
            pump_left: 0,
            gain_db: 0.0,
            level_db: level::SILENCE_DB,
        }
    }

    /// Empty it.
    fn reset(&mut self) {
        self.hold.reset();
        self.follower.reset();
        self.program.reset();
        self.opto.reset();
        self.shaped = 0.0;
        self.pump_left = 0;
        self.gain_db = 0.0;
        self.level_db = level::SILENCE_DB;
    }
}

/// The per-block numbers the lanes move by.
#[derive(Clone, Copy, Debug)]
struct Pace {
    /// Hold, samples.
    hold: usize,
    /// The follower's attack, seconds.
    attack_s: f64,
    /// The tube's grab per sample.
    tube_grab: f64,
    /// The tube's settle per sample.
    tube_settle: f64,
    /// The pump's hold, samples.
    pump_hold: usize,
    /// The pump's release per sample.
    pump_fall: f64,
}

/// `Wavelyne Compressor`.
pub(crate) struct Compressor {
    /// Its controls.
    params: Params,
    /// The detector's high-pass, per channel.
    sidechain: Sidechain,
    /// The side-chain EQ.
    key_eq: KeyEq,
    /// The link filter, per channel.
    link_filters: [Svf; CHANNELS],
    /// The detector lanes.
    lanes: [Lane; 2],
    /// The Auto Threshold's programme level (mean square).
    program_level: OnePole,
    /// Its offset now, dB.
    auto_offset_db: f64,
    /// The tempo pulse.
    pulse: Pulse,
    /// The held MIDI notes.
    notes: HeldNotes,
    /// ⛔ The main path's lookahead, **per channel** (memory, not measurement). Its output is
    /// the dry too — see `DryPath`.
    delay: [DryPath; CHANNELS],
    /// The detector's own delay, so a lookahead inside Lookahead Max moves the detector and
    /// never the audio.
    detector_delay: [DryPath; CHANNELS],
    /// The key, delayed as the detector is.
    key_delay: [DryPath; CHANNELS],
    /// The dry, delayed by the oversampler's round trip.
    dry_align: [DryPath; CHANNELS],
    /// The trigger audition, delayed to line up with the output.
    listen: [DryPath; CHANNELS],
    /// One bank of oversamplers per audio lane.
    oversamplers: [OversamplerBank; 2],
    /// One colour stage per audio lane.
    colour: [ColourStage; 2],
    /// ⛔ The three-band style: `Wavelyne Multiband`'s engine, never a second one.
    three_band: BandsEngine,
    /// What its bands' detectors hear, per lane: the side-chain.
    three_band_key: [Vec<f64>; 2],
    /// The noise, per channel.
    noise: [Noise; CHANNELS],
    /// Make-up, smoothed (linear).
    makeup: Smoothed,
    /// Input, smoothed (linear).
    input: Smoothed,
    /// Output trim, smoothed (linear).
    output: Smoothed,
    /// Dry added back, smoothed (linear).
    dry_level: Smoothed,
    /// The audio lanes going through the gain stage.
    work: [Vec<f64>; 2],
    /// The lookahead-delayed input, per channel.
    held_dry: [Vec<f64>; CHANNELS],
    /// What the detector heard, per channel.
    heard: [Vec<f64>; CHANNELS],
    /// The linear gain per audio lane, [`GAIN_PAD`] frames of the last block first.
    gain_line: [Vec<f64>; 2],
    /// How deep the compression is (`0.0 ..= 1.0`), alongside.
    depth_line: [Vec<f64>; 2],
    /// Make-up per frame.
    makeup_line: Vec<f64>,
    /// Input per frame.
    input_line: Vec<f64>,
    /// ⛔ The fed-back output, per channel and signed (CRD9: through the same filters).
    last_out: [f64; CHANNELS],
    /// The deepest gain of the last block, dB — the trace.
    last_reduction_db: f64,
    /// The last block's readings.
    readings: [f32; READINGS],
    /// Samples run, for the release's re-solve.
    counter: u64,
    /// Where the block's notes have been read to.
    note_cursor: usize,
    /// The largest block it was prepared for.
    max_block: usize,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Compressor {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            sidechain: Sidechain::default(),
            key_eq: KeyEq::default(),
            link_filters: [Svf::default(); CHANNELS],
            lanes: [Lane::new(48_000.0); 2],
            program_level: OnePole::default(),
            auto_offset_db: 0.0,
            pulse: Pulse::default(),
            notes: HeldNotes::default(),
            delay: core::array::from_fn(|_| DryPath::default()),
            detector_delay: core::array::from_fn(|_| DryPath::default()),
            key_delay: core::array::from_fn(|_| DryPath::default()),
            dry_align: core::array::from_fn(|_| DryPath::default()),
            listen: core::array::from_fn(|_| DryPath::default()),
            oversamplers: core::array::from_fn(|_| OversamplerBank::default()),
            colour: [ColourStage::default(); 2],
            three_band: BandsEngine::new(),
            three_band_key: core::array::from_fn(|_| Vec::new()),
            noise: core::array::from_fn(|channel| Noise::new(channel, "compressor/noise")),
            makeup: Smoothed::glide(1.0),
            input: Smoothed::glide(1.0),
            output: Smoothed::glide(1.0),
            dry_level: Smoothed::glide(0.0),
            work: core::array::from_fn(|_| Vec::new()),
            held_dry: core::array::from_fn(|_| Vec::new()),
            heard: core::array::from_fn(|_| Vec::new()),
            gain_line: core::array::from_fn(|_| Vec::new()),
            depth_line: core::array::from_fn(|_| Vec::new()),
            makeup_line: Vec::new(),
            input_line: Vec::new(),
            last_out: [0.0; CHANNELS],
            last_reduction_db: 0.0,
            readings: [0.0; READINGS],
            counter: 0,
            note_cursor: 0,
            max_block: 0,
            sample_rate: 48_000.0,
        }
    }

    /// The plan the controls describe now.
    fn plan(&self) -> Plan {
        Plan::read(&|index| self.params.get(index))
    }

    /// ⛔ The oversampler's round trip at `choice`, in samples.
    fn oversampler_latency(choice: usize) -> usize {
        let factor = OVERSAMPLE_FACTORS.get(choice).copied().unwrap_or(1);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = (2.0 * Oversampler::kernel_latency_at(factor)).round() as usize;
        samples
    }

    /// The Dry control as a gain: off at its bottom.
    fn dry_gain(dry_db: f64) -> f64 {
        if dry_db <= -60.0 {
            0.0
        } else {
            level::from_db(dry_db)
        }
    }

    /// The side-chain EQ's settings, from the controls.
    fn key_bands(&self) -> [KeyBandSettings; KEY_BANDS] {
        key_bands_from(&|index| self.params.get(index))
    }

    /// ⛔⛔ **The three-band style's config for `Wavelyne Multiband`'s engine** —
    /// `Config::up_and_down` at the curve's threshold, ratio and knee, and the knobs around it:
    /// Exaggerate is the engine's depth, Range each band's, the Lookahead Max (or the Lookahead)
    /// the audio's delay with each band's detector the Lookahead into it, the link and the
    /// channels. ⛔ Every band hears the compressor's own side-chain (its high-pass, its EQ, its
    /// trim — the input, the key, the pulse or the notes), so those knobs work here too.
    fn three_band_config(plan: &Plan) -> BandsConfig {
        let curve = &plan.curve;
        let mut config = BandsConfig::up_and_down(
            curve.threshold,
            curve.ratio,
            curve.knee,
            plan.attack_s,
            plan.release_s,
        );
        config.depth = plan.exaggerate;
        config.oversampling = OVERSAMPLE_FACTORS[plan.oversampling].min(THREE_BAND_TOP_FACTOR);
        config.lookahead_s = plan.audio_delay_ms / 1_000.0;
        let share = if plan.audio_delay_ms > 0.0 {
            (plan.lookahead_ms / plan.audio_delay_ms).clamp(0.0, 1.0)
        } else {
            1.0
        };
        // ⚠ Mid and Side, and each heard from the other, are the engine's own lanes (the key
        // crossed over in `run_three_band`); Mid/Side both is left and right encoded around it.
        let lanes = match plan.channel_mode {
            2 | 4 => BandLanes::Mid,
            3 | 5 => BandLanes::Side,
            _ => BandLanes::Stereo,
        };
        for band in &mut config.band {
            band.trigger = BandTrigger::Key;
            band.range_db = curve.range;
            band.lookahead = share;
            band.link = plan.link;
            band.lanes = lanes;
        }
        config
    }

    /// ⛔ The release the follower of `lane` runs at, seconds.
    fn lane_release(plan: &Plan, lane: &Lane) -> f64 {
        let mut base = plan.release_s;
        if plan.auto_release {
            base = release_between(lane.program.weight(), base * 0.25, base * 2.0);
        } else if let Some((fast, slow)) = plan.law.program {
            base = release_between(lane.program.weight(), base * fast, base * slow);
        }
        if plan.law.post == Post::Opto {
            return OPTO_FOLLOWER_RELEASE_S;
        }
        let depth = (-lane.gain_db).max(0.0);
        let mut scale = plan.law.release;
        if plan.law.deep_slower {
            scale *= if plan.law.near_faster {
                (0.5 + depth / 6.0).clamp(0.5, 2.0)
            } else {
                (1.0 + depth / 6.0).min(3.0)
            };
        }
        base * scale
    }

    /// ⛔ The optical cell's law, scaled by the release (and its programme weight).
    fn opto_law(plan: &Plan, lane: &Lane) -> OptoLaw {
        let mut law = match plan.style {
            Style::SlowOpto => OPTO_SLOW,
            Style::Opto if !matches!(plan.law.voice, CircuitVoice::OptoTube) => OPTO_MODERN,
            _ => OPTO_VINTAGE,
        };
        let mut scale = plan.release_s / CELL_RELEASE_REFERENCE_S;
        if plan.auto_release {
            scale *= release_between(lane.program.weight(), 0.25, 2.0);
        }
        law.fast_s *= scale;
        law.slow_s *= scale;
        law.attack_s = plan.attack_s * plan.law.attack;
        law
    }

    /// ⛔ **Solve a lane's times again** — the follower's, and the optical cell's law.
    fn retime(lane: &mut Lane, plan: &Plan, pace: &Pace, sample_rate: f64) {
        let release = Self::lane_release(plan, lane);
        lane.follower.set_times(pace.attack_s, release, sample_rate);
        if plan.law.post == Post::Opto {
            lane.opto_law = Self::opto_law(plan, lane);
            let law = lane.opto_law;
            lane.opto.set(&law, sample_rate);
        }
    }

    /// ⛔ **One lane: what it heard, to a gain in dB.**
    fn run_lane(
        lane: &mut Lane,
        plan: &Plan,
        pace: &Pace,
        heard: f64,
        threshold_offset: f64,
        resolve: bool,
        sample_rate: f64,
    ) -> f64 {
        let compressing = lane.gain_db < -0.5;
        if plan.auto_release || plan.law.program.is_some() {
            lane.program.process(heard, compressing);
        }
        if resolve {
            Self::retime(lane, plan, pace, sample_rate);
        }
        let held = lane.hold.process(heard, pace.hold);
        let envelope = lane.follower.process(held);
        let level_db = level::to_db(envelope);
        lane.level_db = level_db;
        let mut curve = plan.curve;
        curve.threshold += threshold_offset;
        let mut gain = curve.gain_db(level_db);
        match plan.law.post {
            Post::None => {}
            Post::Opto => {
                // ⚠ The cell lets go of a reduction; a lift above the threshold (Upward
                // Expansion) is no reduction, so it passes the cell as the curve answered it —
                // the face draws it, and the other styles all give it.
                let law = lane.opto_law;
                let reduced = -lane.opto.process(-gain, &law);
                gain = if gain > 0.0 { reduced + gain } else { reduced };
            }
            Post::Tube => {
                if gain < lane.shaped {
                    let k = if lane.shaped - gain > TUBE_GRAB_DB {
                        pace.tube_grab
                    } else {
                        pace.tube_settle
                    };
                    lane.shaped = k.mul_add(lane.shaped - gain, gain);
                } else {
                    lane.shaped = gain;
                }
                gain = lane.shaped;
            }
            Post::Pump => {
                if gain < lane.shaped {
                    lane.shaped = gain;
                    lane.pump_left = pace.pump_hold;
                } else if lane.pump_left > 0 {
                    lane.pump_left -= 1;
                } else {
                    lane.shaped = pace.pump_fall.mul_add(lane.shaped - gain, gain);
                }
                gain = lane.shaped;
            }
        }
        lane.gain_db = gain;
        gain
    }

    /// ⛔ **What every style sets once a block**: the side-chain's high-pass and EQ, and the
    /// make-up, input, output and dry gains the smoothers glide to.
    fn set_block(&mut self, plan: &Plan) {
        let rate = self.sample_rate;
        self.sidechain
            .set(self.params.get(SIDECHAIN_HPF), None, rate);
        let bands = self.key_bands();
        self.key_eq.set(&bands, rate);
        self.makeup.set(level::from_db(plan.makeup_total_db()));
        self.input.set(level::from_db(plan.input_db));
        self.output.set(level::from_db(plan.output_db));
        self.dry_level.set(Self::dry_gain(plan.dry_db));
    }

    /// ⛔ **What the side-chain hears at frame `at` of the host's block** — every style's, the
    /// three-band one's included. The notes up to `at` are heard first. The tempo pulse and the
    /// held notes are a level of their own, past the filters; otherwise the key (Trigger Key,
    /// when there is one), the fed-back OUTPUT (a style fed back) or the input `towards`,
    /// trimmed and through the high-pass and the side-chain EQ.
    fn hear(
        &mut self,
        plan: &Plan,
        notes: &[TimedNote],
        context: &Context<'_>,
        at: usize,
        keyed: Option<[f64; CHANNELS]>,
        towards: [f64; CHANNELS],
    ) -> [f64; CHANNELS] {
        while let Some(note) = notes.get(self.note_cursor) {
            if (note.frame as usize) > at {
                break;
            }
            self.notes.hear(note.message);
            self.note_cursor += 1;
        }
        let level = match plan.trigger {
            2 => self
                .pulse
                .level(context, at, plan.pulse_period, plan.pulse_length),
            3 => {
                if self.notes.any() {
                    1.0
                } else {
                    0.0
                }
            }
            _ => {
                let source = match (plan.trigger, keyed) {
                    (1, Some(keyed)) => keyed,
                    _ if plan.feedback => self.last_out,
                    _ => towards,
                };
                let trimmed = [
                    source[0] * plan.sidechain_gain,
                    source[1] * plan.sidechain_gain,
                ];
                return self.key_eq.process(self.sidechain.filter(trimmed));
            }
        };
        [level, level]
    }

    /// ⛔ **The block's readings**: the detector's level and the threshold in force as the
    /// style has them, the rest as every style reads them.
    #[allow(clippy::cast_possible_truncation)]
    fn write_readings(
        &mut self,
        plan: &Plan,
        detector_db: f64,
        threshold_db: f64,
        key_peak: f64,
        gain_max: f64,
        clipped: bool,
    ) {
        let makeup_db = level::to_db(self.makeup.now());
        let readings = &mut self.readings;
        readings[face::reading::DETECTOR_DB] = detector_db as f32;
        readings[face::reading::THRESHOLD_DB] = threshold_db as f32;
        readings[face::reading::RATIO] = if plan.curve.ratio.is_finite() {
            plan.curve.ratio as f32
        } else {
            RATIO_INFINITE_READING
        };
        readings[face::reading::KNEE_DB] = plan.curve.knee as f32;
        readings[face::reading::MAKEUP_DB] = makeup_db as f32;
        readings[face::reading::KEY_DB] = level::to_db(key_peak) as f32;
        readings[face::reading::GAIN_MAX_DB] = if gain_max.is_finite() {
            gain_max as f32
        } else {
            0.0
        };
        readings[face::reading::CLIP] = if clipped { 1.0 } else { 0.0 };
    }

    /// ⛔⛔ **ONE CHUNK, NO LONGER THAN `max_block`.** `offset` is where it starts in the
    /// host's block, for the notes and the pulse.
    #[allow(clippy::too_many_lines)]
    fn run_chunk(
        &mut self,
        lanes: [&mut [f64]; CHANNELS],
        key: Option<[&[f64]; CHANNELS]>,
        notes: &[TimedNote],
        context: &Context<'_>,
        offset: usize,
    ) {
        let [left, right] = lanes;
        let frames = left.len().min(right.len()).min(self.max_block);
        if frames == 0 {
            return;
        }
        let plan = self.plan();
        if plan.style == Style::ThreeBand {
            self.run_three_band([left, right], key, notes, context, offset, &plan);
            return;
        }
        let rate = self.sample_rate;
        let link_filter_on = plan.link_filter > 0;
        let lanes_used = if plan.fully_linked() || matches!(plan.channel_mode, 2..=5) {
            1
        } else {
            2
        };
        let pace = Pace {
            hold: ms_to_samples(plan.hold_s * 1_000.0, rate),
            attack_s: if plan.law.post == Post::Opto {
                OPTO_FOLLOWER_ATTACK_S
            } else {
                plan.attack_s * plan.law.attack
            },
            tube_grab: (-1.0 / (plan.attack_s * 0.5 * rate).max(1e-9)).exp(),
            tube_settle: (-1.0 / (plan.attack_s * 2.0 * rate).max(1e-9)).exp(),
            pump_hold: ms_to_samples(plan.release_s * 400.0, rate),
            pump_fall: (-1.0 / (plan.release_s * 0.3 * rate).max(1e-9)).exp(),
        };
        let dynamic_release = plan.auto_release
            || plan.law.program.is_some()
            || plan.law.deep_slower
            || plan.law.post == Post::Opto;
        for lane in &mut self.lanes {
            lane.follower.set_detection(plan.detection);
            // ⛔ A release that moves with the programme is re-solved on the sample count
            // alone (every 16, the first included), never at a block's edge: re-solving there
            // from the state of the moment made the output depend on the host's block size.
            if !dynamic_release {
                Self::retime(lane, &plan, &pace, rate);
            }
        }
        let audio_delay = ms_to_samples(plan.audio_delay_ms, rate);
        let detector_delay = audio_delay.saturating_sub(ms_to_samples(plan.lookahead_ms, rate));
        let round_trip = Self::oversampler_latency(plan.oversampling);
        for channel in 0..CHANNELS {
            self.delay[channel].set_delay(audio_delay);
            self.detector_delay[channel].set_delay(detector_delay);
            self.key_delay[channel].set_delay(detector_delay);
            self.dry_align[channel].set_delay(round_trip);
            self.listen[channel].set_delay(audio_delay + round_trip - detector_delay);
        }
        self.set_block(&plan);
        if link_filter_on {
            let band = match plan.link_filter {
                1 => Band::high_pass(200.0, core::f64::consts::FRAC_1_SQRT_2),
                2 => Band::low_pass(2_000.0, core::f64::consts::FRAC_1_SQRT_2),
                _ => Band::band_pass(632.0, 0.5),
            };
            let coefficients = band.coefficients(rate);
            for filter in &mut self.link_filters {
                filter.set_coefficients(coefficients);
            }
        }

        let mut gain_min = f64::INFINITY;
        let mut gain_max = f64::NEG_INFINITY;
        let mut key_peak = 0.0_f64;
        let mut threshold_now = plan.curve.threshold;
        let ms_lanes = plan.mid_side();

        // ── Pass 1: the detector, and the gain per frame ────────────────────────────────────
        for index in 0..frames {
            let makeup = self.makeup.advance();
            let input_gain = self.input.advance();
            self.makeup_line[index] = makeup;
            self.input_line[index] = input_gain;
            let raw = [finite(left[index]), finite(right[index])];
            let delayed = [self.delay[0].tick(raw[0]), self.delay[1].tick(raw[1])];
            self.held_dry[0][index] = delayed[0];
            self.held_dry[1][index] = delayed[1];
            let towards = [
                self.detector_delay[0].tick(raw[0]) * input_gain,
                self.detector_delay[1].tick(raw[1]) * input_gain,
            ];
            let keyed = key.map(|[key_left, key_right]| {
                [
                    self.key_delay[0].tick(key_sample(key_left, index)),
                    self.key_delay[1].tick(key_sample(key_right, index)),
                ]
            });
            let filtered = self.hear(&plan, notes, context, offset + index, keyed, towards);
            self.heard[0][index] = filtered[0];
            self.heard[1][index] = filtered[1];
            key_peak = key_peak.max(filtered[0].abs()).max(filtered[1].abs());

            // ⛔ Each lane's input.
            let [f_left, f_right] = filtered;
            let mid = 0.5 * (f_left + f_right);
            let side = 0.5 * (f_left - f_right);
            let link = plan.link;
            let blend = |own: f64, other: f64| {
                let own = own.abs();
                (1.0 - link).mul_add(own, link * own.max(other.abs()))
            };
            let hears: [f64; 2] = match plan.channel_mode {
                0 if lanes_used == 1 => [f_left.abs().max(f_right.abs()), 0.0],
                0 => {
                    let (other_left, other_right) = if link_filter_on {
                        (
                            self.link_filters[0].process(f_right),
                            self.link_filters[1].process(f_left),
                        )
                    } else {
                        (f_right, f_left)
                    };
                    [blend(f_left, other_left), blend(f_right, other_right)]
                }
                1 => [blend(mid, side), blend(side, mid)],
                2 | 5 => [mid.abs(), 0.0],
                _ => [side.abs(), 0.0],
            };

            // ⛔ The Auto Threshold's programme level, gated.
            if plan.auto_threshold {
                let loudest = hears[0].max(hears[1]);
                if loudest > AUTO_THRESHOLD_GATE {
                    self.program_level.process(loudest * loudest);
                }
                if self.counter.is_multiple_of(RELEASE_EVERY) {
                    self.auto_offset_db =
                        level::power_to_db(self.program_level.value()) - AUTO_THRESHOLD_ANCHOR_DB;
                }
            }
            let offset_db = if plan.auto_threshold {
                self.auto_offset_db
            } else {
                0.0
            };
            threshold_now = plan.curve.threshold + offset_db;
            let resolve = dynamic_release && self.counter.is_multiple_of(RELEASE_EVERY);
            let mut gains = [0.0; 2];
            for (lane_index, gain) in gains.iter_mut().enumerate().take(lanes_used) {
                *gain = Self::run_lane(
                    &mut self.lanes[lane_index],
                    &plan,
                    &pace,
                    hears[lane_index],
                    offset_db,
                    resolve,
                    rate,
                );
            }
            self.counter = self.counter.wrapping_add(1);
            // ⛔ Lane gains to the audio's two lanes: left and right, or mid and side.
            let [first, second] = gains;
            let applied = match plan.channel_mode {
                0 if lanes_used == 1 => [first, first],
                0 | 1 => [first, second],
                2 | 4 => [first, 0.0],
                _ => [0.0, first],
            };
            for (audio_lane, gain_db) in applied.iter().enumerate() {
                gain_min = gain_min.min(*gain_db);
                gain_max = gain_max.max(*gain_db);
                self.gain_line[audio_lane][GAIN_PAD + index] =
                    level::from_db(gain_db * plan.exaggerate);
                self.depth_line[audio_lane][GAIN_PAD + index] = (-gain_db / 12.0).clamp(0.0, 1.0);
            }
            // ⛔ The base-rate output the feed-back detector hears next sample.
            let gain_a = self.gain_line[0][GAIN_PAD + index];
            let gain_b = self.gain_line[1][GAIN_PAD + index];
            self.last_out = if ms_lanes {
                let mid = 0.5 * (delayed[0] + delayed[1]) * input_gain * gain_a;
                let side = 0.5 * (delayed[0] - delayed[1]) * input_gain * gain_b;
                [(mid + side) * makeup, (mid - side) * makeup]
            } else {
                [
                    delayed[0] * input_gain * gain_a * makeup,
                    delayed[1] * input_gain * gain_b * makeup,
                ]
            };
            // ⛔ What the gain stage is handed: left and right, or mid and side.
            if ms_lanes {
                self.work[0][index] = 0.5 * (delayed[0] + delayed[1]) * input_gain;
                self.work[1][index] = 0.5 * (delayed[0] - delayed[1]) * input_gain;
            } else {
                self.work[0][index] = delayed[0] * input_gain;
                self.work[1][index] = delayed[1] * input_gain;
            }
        }

        // ── Pass 2: the gain stage, oversampled, with its colour ────────────────────────────
        let factor = OVERSAMPLE_FACTORS[plan.oversampling];
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let kernel_late = Oversampler::kernel_latency_at(factor).round() as usize;
        #[allow(clippy::cast_precision_loss)]
        let high_rate = rate * factor as f64;
        for audio_lane in 0..2 {
            let colour = &mut self.colour[audio_lane];
            colour.configure(plan.colour, high_rate);
            let gains = &self.gain_line[audio_lane];
            let depths = &self.depth_line[audio_lane];
            let drive = plan.drive;
            let before = plan.colour_before;
            let coloured = plan.colour != ColourMode::Off;
            self.oversamplers[audio_lane].run(
                plan.oversampling,
                &mut self.work[audio_lane][..frames],
                |over| {
                    #[allow(clippy::cast_precision_loss)]
                    let step = 1.0 / factor as f64;
                    for (at, sample) in over.iter_mut().enumerate() {
                        let (gain, depth) = if factor == 1 {
                            (gains[GAIN_PAD + at], depths[GAIN_PAD + at])
                        } else {
                            #[allow(clippy::cast_precision_loss)]
                            let position =
                                (at as f64).mul_add(step, GAIN_PAD as f64) - kernel_late as f64;
                            let floor = position.floor();
                            let fraction = position - floor;
                            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                            let base = floor as usize;
                            let next = (base + 1).min(gains.len() - 1);
                            (
                                fraction.mul_add(gains[next] - gains[base], gains[base]),
                                depths[base],
                            )
                        };
                        let x = *sample;
                        *sample = if !coloured {
                            x * gain
                        } else if before {
                            colour.process(x, drive, depth) * gain
                        } else {
                            colour.process(x * gain, drive, depth)
                        };
                    }
                },
            );
        }

        // ── The output: make-up, mix, dry, audition, noise, guard, trim ─────────────────────
        let clipped = self.output_stage([&mut *left, &mut *right], frames, &plan, ms_lanes);

        // ⛔ The gain history the oversampler reaches back into, carried to the next chunk.
        for line in self.gain_line.iter_mut().chain(self.depth_line.iter_mut()) {
            line.copy_within(frames..frames + GAIN_PAD, 0);
        }

        // ── Readings ────────────────────────────────────────────────────────────────────────
        let loudest = self.lanes[..lanes_used]
            .iter()
            .map(|lane| lane.level_db)
            .fold(level::SILENCE_DB, f64::max);
        self.last_reduction_db = if gain_min.is_finite() {
            gain_min.min(0.0)
        } else {
            0.0
        };
        self.write_readings(&plan, loudest, threshold_now, key_peak, gain_max, clipped);
    }

    /// ⛔ **The output stage every style shares**: the make-up (and its balance), the mix and the
    /// dry, the auditions, the circuit noise, the guard and the trim — the gain stage's work in
    /// `self.work` (mid and side when `ms_lanes`) into the host's lanes. Answers whether the
    /// guard shaved anything.
    fn output_stage(
        &mut self,
        lanes: [&mut [f64]; CHANNELS],
        frames: usize,
        plan: &Plan,
        ms_lanes: bool,
    ) -> bool {
        let [left, right] = lanes;
        let mut clipped = false;
        // ⛔ The make-up's balance: off at the centre, so the wet passes as it always did.
        let balanced = plan.makeup_balance != 0.0;
        let (mid_share, side_share) = plan.balance_gains();
        for index in 0..frames {
            let wet = if ms_lanes {
                [
                    self.work[0][index] + self.work[1][index],
                    self.work[0][index] - self.work[1][index],
                ]
            } else {
                [self.work[0][index], self.work[1][index]]
            };
            let makeup = self.makeup_line[index];
            let input_gain = self.input_line[index];
            let dry_level = self.dry_level.advance();
            let output = self.output.advance();
            let made_up = if balanced {
                let mid = 0.5 * (wet[0] + wet[1]) * makeup * mid_share;
                let side = 0.5 * (wet[0] - wet[1]) * makeup * side_share;
                [mid + side, mid - side]
            } else {
                [wet[0] * makeup, wet[1] * makeup]
            };
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let dry = self.dry_align[channel].tick(self.held_dry[channel][index]);
                let heard = self.listen[channel].tick(self.heard[channel][index]);
                let made_up = made_up[channel];
                let mut out = plan.mix.mul_add(made_up - dry, dry);
                if dry_level > 0.0 {
                    out = dry.mul_add(dry_level, out);
                }
                match plan.audition {
                    1 => out = heard,
                    2 => out = dry.mul_add(input_gain, -wet[channel]),
                    _ => {}
                }
                out += self.noise[channel].process(out, plan.noise);
                if plan.clip {
                    let guarded = guard_clip(out);
                    clipped |= guarded != out;
                    out = guarded;
                }
                lane[index] = out * output;
            }
        }
        clipped
    }

    /// ⛔⛔ **THE THREE-BAND STYLE: one chunk through `Wavelyne Multiband`'s engine** — never a
    /// second one (the integration follow-ups, 2026-11-14; `never_two_of_the_same`).
    ///
    /// The compressor's side-chain makes the key every band hears (the input or the key, the
    /// pulse or the notes, through its high-pass, its EQ and its trim); the engine splits the
    /// input-gained audio at 88 Hz and 2.5 kHz and compresses each band down above the threshold
    /// and up below it; the output stage every style shares does the rest. The dry and the
    /// trigger audition wait out the engine's latency. ⚠ No colour stage (Character), no
    /// expander, no Auto Threshold or Auto Release, no Hold: the engine's bands are the curve.
    fn run_three_band(
        &mut self,
        lanes: [&mut [f64]; CHANNELS],
        key: Option<[&[f64]; CHANNELS]>,
        notes: &[TimedNote],
        context: &Context<'_>,
        offset: usize,
        plan: &Plan,
    ) {
        let [left, right] = lanes;
        let frames = left.len().min(right.len()).min(self.max_block);
        let rate = self.sample_rate;
        let config = Self::three_band_config(plan);
        let latency = config.latency_at(rate);
        for channel in 0..CHANNELS {
            self.dry_align[channel].set_delay(latency);
            self.listen[channel].set_delay(latency);
        }
        self.set_block(plan);
        let ms_lanes = plan.channel_mode == 1;
        let mut key_peak = 0.0_f64;
        for index in 0..frames {
            let makeup = self.makeup.advance();
            let input_gain = self.input.advance();
            self.makeup_line[index] = makeup;
            self.input_line[index] = input_gain;
            let raw = [finite(left[index]), finite(right[index])];
            self.held_dry[0][index] = raw[0];
            self.held_dry[1][index] = raw[1];
            let towards = [raw[0] * input_gain, raw[1] * input_gain];
            // ⛔ The side-chain, as every style hears it (feed-forward: the style's law is never
            // fed back, so the engine's bands read their own input, never an output).
            let keyed = key.map(|[key_left, key_right]| {
                [key_sample(key_left, index), key_sample(key_right, index)]
            });
            let filtered = self.hear(plan, notes, context, offset + index, keyed, towards);
            self.heard[0][index] = filtered[0];
            self.heard[1][index] = filtered[1];
            key_peak = key_peak.max(filtered[0].abs()).max(filtered[1].abs());
            // ⛔ What the bands' detectors hear: mid and side for Mid/Side, and crossed over for
            // each heard from the other (the engine's mid of `[s, s]` is `s`, its side of
            // `[m, −m]` is `m`).
            let [heard_left, heard_right] = filtered;
            let mid = 0.5 * (heard_left + heard_right);
            let side = 0.5 * (heard_left - heard_right);
            let detected = match plan.channel_mode {
                1 => [mid, side],
                4 => [side, side],
                5 => [mid, -mid],
                _ => filtered,
            };
            self.three_band_key[0][index] = detected[0];
            self.three_band_key[1][index] = detected[1];
            if ms_lanes {
                self.work[0][index] = 0.5 * (towards[0] + towards[1]);
                self.work[1][index] = 0.5 * (towards[0] - towards[1]);
            } else {
                self.work[0][index] = towards[0];
                self.work[1][index] = towards[1];
            }
        }
        self.three_band.configure(&config);
        {
            let [work_left, work_right] = &mut self.work;
            let [key_left, key_right] = &self.three_band_key;
            self.three_band.process(
                &mut work_left[..frames],
                &mut work_right[..frames],
                Some([&key_left[..frames], &key_right[..frames]]),
            );
        }
        let clipped = self.output_stage([&mut *left, &mut *right], frames, plan, ms_lanes);

        // ── Readings: the bands' deepest and highest gain changes ──────────────────────────
        let gains = self.three_band.band_gains_db();
        let gain_max = gains
            .iter()
            .take(config.bands)
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        self.last_reduction_db = self.three_band.reduction_db();
        let key_db = level::to_db(key_peak);
        self.write_readings(
            plan,
            key_db,
            plan.curve.threshold,
            key_peak,
            gain_max,
            clipped,
        );
    }

    /// ⛔ **The whole block**, in chunks the buffers were sized for.
    fn run(&mut self, block: &mut Block<'_>, key: Option<[&[f64]; CHANNELS]>) {
        let frames = block.frames();
        let context = block.context;
        let notes = block.notes;
        self.note_cursor = 0;
        let chunk = self.max_block.max(1);
        let [left, right] = &mut block.lanes;
        let mut start = 0;
        while start < frames {
            let end = (start + chunk).min(frames);
            let key_part = key.map(|[key_left, key_right]| {
                [
                    key_left.get(start..end.min(key_left.len())).unwrap_or(&[]),
                    key_right
                        .get(start..end.min(key_right.len()))
                        .unwrap_or(&[]),
                ]
            });
            self.run_chunk(
                [&mut left[start..end], &mut right[start..end]],
                key_part,
                notes,
                &context,
                start,
            );
            start = end;
        }
        // Notes after the last frame still change what is held.
        while let Some(note) = notes.get(self.note_cursor) {
            self.notes.hear(note.message);
            self.note_cursor += 1;
        }
    }
}

impl StockDevice for Compressor {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(self.last_reduction_db)
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        *out = self.readings;
        true
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        let sample_rate = crate::devices::usable_rate(sample_rate);
        self.sample_rate = sample_rate;
        self.max_block = max_block.max(1);
        let reserve = ms_to_samples(LONGEST_LOOKAHEAD_MS, sample_rate)
            + 2 * Self::oversampler_latency(OVERSAMPLE_FACTORS.len() - 1)
            + 2;
        for path in self
            .delay
            .iter_mut()
            .chain(&mut self.detector_delay)
            .chain(&mut self.key_delay)
            .chain(&mut self.dry_align)
            .chain(&mut self.listen)
        {
            path.prepare(reserve);
        }
        for bank in &mut self.oversamplers {
            bank.prepare(&OVERSAMPLE_FACTORS, self.max_block);
        }
        // ⚠ Without the linear phase's frames: the three-band style never asks for them.
        self.three_band
            .prepare_without_linear_phase(sample_rate, self.max_block);
        for noise in &mut self.noise {
            noise.prepare(sample_rate);
        }
        self.lanes = [Lane::new(sample_rate); 2];
        self.program_level = OnePole::from_time(AUTO_THRESHOLD_WINDOW_S, sample_rate);
        let frames = self.max_block;
        self.work = core::array::from_fn(|_| vec![0.0; frames]);
        self.held_dry = core::array::from_fn(|_| vec![0.0; frames]);
        self.heard = core::array::from_fn(|_| vec![0.0; frames]);
        self.three_band_key = core::array::from_fn(|_| vec![0.0; frames]);
        self.gain_line = core::array::from_fn(|_| vec![1.0; frames + GAIN_PAD + 1]);
        self.depth_line = core::array::from_fn(|_| vec![0.0; frames + GAIN_PAD + 1]);
        self.makeup_line = vec![1.0; frames];
        self.input_line = vec![1.0; frames];
        for smoothed in [
            &mut self.makeup,
            &mut self.input,
            &mut self.output,
            &mut self.dry_level,
        ] {
            smoothed.prepare(sample_rate);
        }
        self.reset();
        self.settle();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn settle(&mut self) {
        let plan = self.plan();
        self.makeup.jump(level::from_db(plan.makeup_total_db()));
        self.input.jump(level::from_db(plan.input_db));
        self.output.jump(level::from_db(plan.output_db));
        self.dry_level.jump(Self::dry_gain(plan.dry_db));
        self.three_band.configure(&Self::three_band_config(&plan));
        self.three_band.settle();
    }

    fn latency_samples(&self) -> u32 {
        let plan = self.plan();
        if plan.style == Style::ThreeBand {
            // ⛔ The engine's own: its oversampler's round trip and the lookahead it holds.
            return u32::try_from(Self::three_band_config(&plan).latency_at(self.sample_rate))
                .unwrap_or(u32::MAX);
        }
        u32::try_from(
            ms_to_samples(plan.audio_delay_ms, self.sample_rate)
                + Self::oversampler_latency(plan.oversampling),
        )
        .unwrap_or(u32::MAX)
    }

    fn reset(&mut self) {
        self.sidechain.reset();
        self.key_eq.reset();
        for filter in &mut self.link_filters {
            filter.reset();
        }
        for lane in &mut self.lanes {
            lane.reset();
        }
        self.program_level.reset();
        self.program_level.prime(
            level::from_db(AUTO_THRESHOLD_ANCHOR_DB) * level::from_db(AUTO_THRESHOLD_ANCHOR_DB),
        );
        self.auto_offset_db = 0.0;
        self.pulse.reset();
        self.notes.reset();
        for path in self
            .delay
            .iter_mut()
            .chain(&mut self.detector_delay)
            .chain(&mut self.key_delay)
            .chain(&mut self.dry_align)
            .chain(&mut self.listen)
        {
            path.reset();
        }
        for bank in &mut self.oversamplers {
            bank.reset();
        }
        for colour in &mut self.colour {
            colour.reset();
        }
        self.three_band.reset();
        for noise in &mut self.noise {
            noise.reset();
        }
        for line in &mut self.gain_line {
            line.fill(1.0);
        }
        for line in &mut self.depth_line {
            line.fill(0.0);
        }
        self.last_reduction_db = 0.0;
        self.last_out = [0.0; CHANNELS];
        self.readings = [0.0; READINGS];
        self.counter = 0;
    }

    fn takes_key(&self) -> bool {
        true
    }

    /// ⛔ Its Notes trigger: a held key of its track is a full-scale trigger.
    fn takes_notes(&self) -> bool {
        true
    }

    fn process(&mut self, block: &mut Block<'_>) {
        self.run(block, None);
    }

    fn process_keyed(&mut self, block: &mut Block<'_>, key: [&[f64]; CHANNELS]) {
        self.run(block, Some(key));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::NoteMessage;
    use crate::registry;
    use crate::testing::{magnitude_at, render, render_stereo, sine, GATE_RATE};

    const RATE: f64 = GATE_RATE;

    /// The compressor through the one door, with `saved` applied and settled.
    fn compressor(saved: &[(usize, f64)]) -> Box<dyn StockDevice> {
        registry::build_with("compressor", saved, RATE, 512).expect("it builds")
    }

    /// What a run one frame at a time gave: the output and the readings after every frame.
    struct Trace {
        left: Vec<f64>,
        right: Vec<f64>,
        reduction: Vec<f64>,
        readings: Vec<[f32; READINGS]>,
    }

    /// `device` one frame at a time, with an optional key.
    fn trace(
        device: &mut dyn StockDevice,
        left: &[f64],
        right: &[f64],
        key: Option<(&[f64], &[f64])>,
    ) -> Trace {
        let mut out = Trace {
            left: Vec::with_capacity(left.len()),
            right: Vec::with_capacity(left.len()),
            reduction: Vec::with_capacity(left.len()),
            readings: Vec::with_capacity(left.len()),
        };
        let context = Context {
            sample_rate: RATE,
            rolling: true,
            ..Context::default()
        };
        for index in 0..left.len() {
            let mut l = [left[index]];
            let mut r = [right[index]];
            let mut block = Block {
                lanes: [&mut l, &mut r],
                notes: &[],
                context,
            };
            match key {
                Some((key_left, key_right)) => device.process_keyed(
                    &mut block,
                    [&key_left[index..=index], &key_right[index..=index]],
                ),
                None => device.process(&mut block),
            }
            out.left.push(l[0]);
            out.right.push(r[0]);
            out.reduction.push(device.reduction_db().unwrap_or(0.0));
            let mut readings = [0.0; READINGS];
            device.readings(&mut readings);
            out.readings.push(readings);
        }
        out
    }

    /// The steady gain a 1 kHz tone at `level_db` gets, dB.
    fn steady_gain(device: &mut dyn StockDevice, level_db: f64) -> f64 {
        let amplitude = level::from_db(level_db);
        let input = sine(1_000.0, amplitude, 48_000, RATE);
        let output = render(device, &input, 480);
        level::to_db(
            magnitude_at(&output[24_000..], 1_000.0, RATE)
                / magnitude_at(&input[24_000..], 1_000.0, RATE),
        )
    }

    /// The fourteen styles as (Style, Cell) settings.
    const EVERY_STYLE: [(f64, f64); 14] = [
        (0.0, 0.0),
        (0.0, 1.0),
        (0.0, 2.0),
        (0.0, 3.0),
        (1.0, 0.0),
        (2.0, 0.0),
        (3.0, 0.0),
        (4.0, 0.0),
        (5.0, 0.0),
        (6.0, 0.0),
        (7.0, 0.0),
        (8.0, 0.0),
        (9.0, 0.0),
        (10.0, 0.0),
    ];

    // ── Back-compat ─────────────────────────────────────────────────────────────────────────

    /// ⛔ **The compressor as it was before TASK-622**, its VCA cell, written out again: the
    /// reference an old project must still sound like.
    struct Before {
        values: [f64; 12],
        sidechain: Sidechain,
        follower: Follower,
        delay: [DryPath; CHANNELS],
        makeup: Smoothed,
        last_out: [f64; CHANNELS],
    }

    impl Before {
        fn new(saved: &[(usize, f64)]) -> Self {
            let spec = registry::find("compressor").expect("in the roster");
            let mut values = [0.0; 12];
            for (index, value) in values.iter_mut().enumerate() {
                *value = spec.params[index].default;
            }
            for (index, value) in saved {
                values[*index] = spec.params[*index].clamp(*value);
            }
            let mut delay: [DryPath; CHANNELS] = core::array::from_fn(|_| DryPath::default());
            for path in &mut delay {
                path.prepare(ms_to_samples(10.0, RATE) + 2);
            }
            let mut makeup = Smoothed::glide(1.0);
            makeup.prepare(RATE);
            makeup.jump(level::from_db(values[MAKEUP]));
            Self {
                values,
                sidechain: Sidechain::default(),
                follower: Follower::new(Detection::Hybrid, 0.01, 0.15, RATE),
                delay,
                makeup,
                last_out: [0.0; CHANNELS],
            }
        }

        fn process(&mut self, left: &mut [f64], right: &mut [f64]) {
            let v = self.values;
            let feedback = v[TOPOLOGY].round() as usize == 1;
            let mix = v[MIX] / 100.0;
            let detection = match v[SENSE].round() as usize {
                0 => Detection::Peak,
                1 => Detection::Rms,
                _ => Detection::Hybrid,
            };
            self.follower.set_detection(detection);
            self.follower
                .set_times(v[ATTACK] / 1_000.0, v[RELEASE] / 1_000.0, RATE);
            let lookahead = ms_to_samples(v[LOOKAHEAD], RATE);
            for path in &mut self.delay {
                path.set_delay(lookahead);
            }
            self.sidechain.set(v[SIDECHAIN_HPF], None, RATE);
            self.makeup.set(level::from_db(v[MAKEUP]));
            for index in 0..left.len() {
                let makeup = self.makeup.advance();
                let inputs = [left[index], right[index]];
                let detector_input = if feedback { self.last_out } else { inputs };
                let sensed = self.sidechain.sense(detector_input);
                let envelope = self.follower.process(sensed);
                let reduction =
                    gain_reduction_db(level::to_db(envelope), v[THRESHOLD], v[RATIO], v[KNEE]);
                let gain = level::from_db(reduction);
                for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                    let dry = self.delay[channel].tick(inputs[channel]);
                    let wet = dry * gain * makeup;
                    self.last_out[channel] = wet;
                    lane[index] = mix.mul_add(wet - dry, dry);
                }
            }
        }
    }

    #[test]
    fn an_old_project_on_its_vca_sounds_as_it_did_to_the_bit() {
        // ⛔ Back-compat: TASK-622 appended thirty controls and four new paths, and a project
        // saved before them — any of the old twelve moved — renders the same samples.
        let (left, right) = crate::testing::host_signal(24_000);
        for saved in [
            vec![],
            vec![
                (THRESHOLD, -36.0),
                (RATIO, 8.0),
                (ATTACK, 0.5),
                (RELEASE, 400.0),
                (KNEE, 0.0),
                (SENSE, 0.0),
                (SIDECHAIN_HPF, 150.0),
                (LOOKAHEAD, 3.0),
                (MIX, 60.0),
                (MAKEUP, 6.0),
            ],
            vec![(TOPOLOGY, 1.0), (SENSE, 1.0), (THRESHOLD, -30.0)],
        ] {
            let mut device = compressor(&saved);
            let mut before = Before::new(&saved);
            let (new_left, new_right) = render_stereo(device.as_mut(), &left, &right, 480);
            let (mut old_left, mut old_right) = (left.clone(), right.clone());
            for (l, r) in old_left.chunks_mut(480).zip(old_right.chunks_mut(480)) {
                before.process(l, r);
            }
            for (index, (new, old)) in new_left
                .iter()
                .zip(&old_left)
                .chain(new_right.iter().zip(&old_right))
                .enumerate()
            {
                assert_eq!(
                    new.to_bits(),
                    old.to_bits(),
                    "{saved:?}: sample {index} is {new} and was {old}"
                );
            }
        }
    }

    // ── The styles ──────────────────────────────────────────────────────────────────────────

    #[test]
    fn every_style_is_a_behaviour_of_its_own() {
        // ⛔ "Two devices in a batch turn out to be the same device → they are, and one of them
        // is wrong." Fourteen styles, one burst, fourteen different answers.
        let mut input = sine(300.0, 0.7, 24_000, RATE);
        input.extend(sine(300.0, 0.02, 24_000, RATE));
        let outputs: Vec<Vec<f64>> = EVERY_STYLE
            .iter()
            .map(|(style, cell)| {
                let mut device = compressor(&[
                    (STYLE, *style),
                    (CELL, *cell),
                    (THRESHOLD, -30.0),
                    (RATIO, 6.0),
                ]);
                render(device.as_mut(), &input, 480)
            })
            .collect();
        for (a, first) in outputs.iter().enumerate() {
            for (b, second) in outputs.iter().enumerate().skip(a + 1) {
                let apart = first
                    .iter()
                    .zip(second)
                    .fold(0.0_f64, |most, (x, y)| most.max((x - y).abs()));
                assert!(
                    apart > 1e-4,
                    "{:?} and {:?} behaved the same",
                    EVERY_STYLE[a],
                    EVERY_STYLE[b]
                );
            }
        }
    }

    #[test]
    fn each_styles_static_curve_is_its_formula() {
        // ⛔ TASK-622's Verify: each circuit's static curve against its formula. The formula is
        // `face::transfer_db` — the curve the panel draws — and each style's tone settles where
        // it says, at the level the style's detector reads (an RMS detector reads a sine
        // 3.01 dB under its peak). ⚠ Not the three-band style: its curve is each band's, and a
        // tone's leak into the bands beside its own is lifted by their upward stage — it has its
        // own tests below.
        for (style, cell) in EVERY_STYLE.into_iter().filter(|(style, _)| *style < 10.0) {
            let held_pairs = [
                (STYLE, style),
                (CELL, cell),
                (THRESHOLD, -30.0),
                (RATIO, 4.0),
                (KNEE, 6.0),
                (ATTACK, 0.1),
                (RELEASE, 200.0),
            ];
            let spec = registry::find("compressor").expect("in the roster");
            let mut held = spec.defaults();
            for (index, value) in held_pairs {
                held[index] = value;
            }
            let plan = Plan::read(&|index| held[index]);
            let reads_rms = plan.detection == Detection::Rms;
            // ⚠ A peak detector reads a tone's peak only with a fast attack; an RMS detector's
            // window is its attack, and wants one long enough not to ripple.
            let attack = if reads_rms { 10.0 } else { 0.1 };
            held[ATTACK] = attack;
            let mut held_pairs = held_pairs.to_vec();
            held_pairs.push((ATTACK, attack));
            for level_db in [-50.0, -40.0, -30.0, -24.0, -18.0, -12.0, -6.0] {
                let mut device = compressor(&held_pairs);
                let measured = steady_gain(device.as_mut(), level_db);
                let detected = if reads_rms {
                    level_db - 3.0103
                } else {
                    level_db
                };
                let expected = face::transfer_db(&held, 0.0, detected) - detected;
                assert!(
                    (measured - expected).abs() < 0.35,
                    "{:?} at {level_db} dBFS: measured {measured:.2} dB, its curve says {expected:.2} dB",
                    plan.style
                );
            }
        }
    }

    #[test]
    fn the_curve_laws_are_the_ones_written_down() {
        let curve = |shape, ratio| Curve {
            threshold: -20.0,
            ratio,
            knee: 0.0,
            range: RANGE_OFF_DB,
            expansion: 0.0,
            expander: EXPANDER_OFF_DB,
            shape,
            depth: 1.0,
        };
        // Downward, and Limit is a ratio of infinity: the output stops at the threshold.
        assert!((curve(Shape::Down, 4.0).gain_db(-8.0) - -9.0).abs() < 1e-12);
        assert!((curve(Shape::Down, f64::INFINITY).gain_db(-8.0) - -12.0).abs() < 1e-12);
        // ⛔ The FET's all-ratios mode: flat to ten past, then the output FALLS 0.2 dB a dB.
        let all = curve(Shape::AllRatios, f64::INFINITY);
        let out = |level: f64| level + all.gain_db(level);
        assert!((out(-15.0) - -20.0).abs() < 1e-12);
        assert!((out(10.0) - (-20.0 - 0.2 * 20.0)).abs() < 1e-9);
        assert!(
            out(10.0) < out(-5.0),
            "the all-ratios curve did not turn down"
        );
        // The tube: at the threshold a gentler ratio than set, the full one 16 dB past.
        assert!((tube_ratio(5.0, 0.0) - 2.4).abs() < 1e-12);
        assert!((tube_ratio(5.0, 20.0) - 5.0).abs() < 1e-12);
        // Lift: 12 dB under the threshold at 4:1 is raised 9 dB, and never past 30.
        let lift = curve(Shape::Lift, 4.0);
        assert!((lift.gain_db(-32.0) - 9.0).abs() < 1e-12);
        assert!((lift.gain_db(-200.0) - LIFT_MAX_DB).abs() < 1e-12);
        assert!(
            lift.gain_db(-10.0).abs() < 1e-12,
            "lift touched the loud part"
        );
        // Upward expansion at 100 %: ten over comes out twenty over (1:2).
        let mut wide = curve(Shape::Down, 1.0);
        wide.expansion = 1.0;
        assert!((wide.gain_db(-10.0) - 10.0).abs() < 1e-12);
        // The expander: 1:2 under its threshold, never deeper than its floor.
        let mut gate = curve(Shape::Down, 1.0);
        gate.expander = -50.0;
        assert!((gate.gain_db(-60.0) - -10.0).abs() < 1e-9);
        assert!((gate.gain_db(-200.0) - -EXPANDER_FLOOR_DB).abs() < 1e-9);
        // Range caps both ways.
        let mut capped = curve(Shape::Down, f64::INFINITY);
        capped.range = 6.0;
        assert!((capped.gain_db(0.0) - -6.0).abs() < 1e-12);
        // The Voice style's ratio and knee follow the threshold.
        assert!((voice_ratio(-18.0) - 2.0).abs() < 1e-12);
        assert!((voice_ratio(-42.0) - 6.0).abs() < 1e-12);
        assert!((voice_knee(-42.0) - 18.0).abs() < 1e-12);
        assert!((voice_ratio(0.0) - 1.5).abs() < 1e-12);
        // The FET's threshold rises with its ratio.
        assert!(fet_rise_db(4.0).abs() < 1e-12);
        assert!((fet_rise_db(20.0) - FET_RISE_DB).abs() < 1e-12);
        assert!(fet_rise_db(8.0) > 0.0 && fet_rise_db(8.0) < FET_RISE_DB);
    }

    #[test]
    fn the_fets_input_sets_how_hard_it_works() {
        // ⛔ The FET's threshold is the circuit's: at the same knob a higher ratio raises it, so
        // a lower ratio can compress more — and driving the Input in is what compresses.
        let at = |ratio: f64, input: f64| {
            let mut device = compressor(&[
                (CELL, 2.0),
                (THRESHOLD, -30.0),
                (RATIO, ratio),
                (KNEE, 0.0),
                (INPUT, input),
            ]);
            steady_gain(device.as_mut(), -12.0)
        };
        let four = at(4.0, 0.0);
        let twenty = at(20.0, 0.0);
        // 4:1 at −30: 18 over, 13.5 off. 20:1 at −24: 12 over, 11.4 off.
        assert!((four - -13.5).abs() < 0.3, "4:1 took {four:.2}");
        assert!((twenty - -11.4).abs() < 0.3, "20:1 took {twenty:.2}");
        let pushed = at(4.0, 6.0);
        // Six more in: 4.5 more off, and the six come out as more level.
        assert!(
            ((pushed - 6.0) - (four - 4.5)).abs() < 0.3,
            "pushed six in, got {pushed:.2}"
        );
    }

    #[test]
    fn limit_holds_the_output_at_the_threshold() {
        // ⚠ A fast attack, so the peak detector reads the tone's peak and not under it.
        let settings = [
            (STYLE, 2.0),
            (LIMIT, 1.0),
            (THRESHOLD, -20.0),
            (KNEE, 0.0),
            (ATTACK, 0.1),
        ];
        let mut quiet = compressor(&settings);
        let mut loud = compressor(&settings);
        let a = -12.0 + steady_gain(quiet.as_mut(), -12.0);
        let b = -3.0 + steady_gain(loud.as_mut(), -3.0);
        assert!(
            (a - -20.0).abs() < 0.3 && (b - -20.0).abs() < 0.3,
            "{a:.2}, {b:.2}"
        );
    }

    /// An alternating square at `amplitude`: every sample full magnitude, so a peak and an
    /// RMS detector both read exactly `amplitude` and the follower's steps are clean poles.
    fn steps(levels: &[(f64, usize)]) -> Vec<f64> {
        let mut out = Vec::new();
        for (amplitude, frames) in levels {
            for _ in 0..*frames {
                let sign = if out.len().is_multiple_of(2) {
                    1.0
                } else {
                    -1.0
                };
                out.push(sign * amplitude);
            }
        }
        out
    }

    /// The detector's envelope, linear, frame by frame.
    fn envelope(readings: &[[f32; READINGS]]) -> Vec<f64> {
        readings
            .iter()
            .map(|reading| level::from_db(f64::from(reading[face::reading::DETECTOR_DB])))
            .collect()
    }

    /// The time constant of `values` relaxing towards `towards` between where it has 50 % and
    /// 10 % of its way left, in seconds.
    #[allow(clippy::cast_precision_loss)]
    fn tail_constant(values: &[f64], towards: f64) -> f64 {
        let start = values[0] - towards;
        let first = values
            .iter()
            .position(|v| (v - towards).abs() <= 0.5 * start.abs())
            .expect("it got half way");
        let second = values
            .iter()
            .position(|v| (v - towards).abs() <= 0.1 * start.abs())
            .expect("it got nine tenths of the way");
        let ratio = (values[first] - towards) / (values[second] - towards);
        (second - first) as f64 / ratio.ln() / RATE
    }

    #[test]
    fn attack_and_release_constants_are_within_five_percent() {
        // ⛔ TASK-622's Verify. Each style's follower runs at the knob times its own law; the
        // detector's envelope (its reading, frame by frame) is measured against that. ⚠ Ratio
        // 1:1, so nothing is compressed and a fed-back detector hears the input.
        let attack_ms = 10.0;
        let release_ms = 200.0;
        let (low, high) = (0.01, 0.5);
        let signal = steps(&[(low, 9_600), (high, 19_200), (low, 96_000)]);
        // (style, cell, sense, attack ×, release ×): the attack only where the follower is one
        // pole on a rise (peak and hybrid detection).
        let cases: [(f64, f64, f64, Option<f64>, f64); 11] = [
            (0.0, 0.0, 0.0, Some(1.0), 1.0),
            (0.0, 2.0, 0.0, Some(0.25), 0.875),
            (0.0, 3.0, 0.0, Some(0.5), 1.4),
            (1.0, 0.0, 2.0, Some(1.0), 0.7),
            (2.0, 0.0, 2.0, Some(1.0), 1.0),
            (3.0, 0.0, 2.0, None, 0.75),
            (4.0, 0.0, 2.0, Some(1.0), 1.0),
            (5.0, 0.0, 2.0, None, 1.2),
            (7.0, 0.0, 2.0, Some(1.0), 1.0),
            (8.0, 0.0, 2.0, Some(1.0), 0.5),
            (9.0, 0.0, 2.0, Some(1.0), 0.3),
        ];
        for (style, cell, sense, attack_scale, release_scale) in cases {
            let mut device = compressor(&[
                (STYLE, style),
                (CELL, cell),
                (SENSE, sense),
                (RATIO, 1.0),
                (THRESHOLD, 0.0),
                (ATTACK, attack_ms),
                (RELEASE, release_ms),
            ]);
            let run = trace(device.as_mut(), &signal, &signal, None);
            let envelope = envelope(&run.readings);
            if let Some(scale) = attack_scale {
                let before = envelope[9_599];
                let crossing = envelope[9_600..]
                    .iter()
                    .position(|v| *v >= before + 0.632_12 * (high - before))
                    .expect("it rose");
                #[allow(clippy::cast_precision_loss)]
                let measured = (crossing + 1) as f64 / RATE;
                let expected = attack_ms / 1_000.0 * scale;
                assert!(
                    (measured / expected - 1.0).abs() < 0.05,
                    "style {style}/{cell}: attack {measured:.5} s against {expected:.5} s"
                );
            }
            let release = tail_constant(&envelope[28_800..], low);
            let expected = release_ms / 1_000.0 * release_scale;
            assert!(
                (release / expected - 1.0).abs() < 0.05,
                "style {style}/{cell}: release {release:.4} s against {expected:.4} s"
            );
        }
    }

    #[test]
    fn the_optical_cell_lets_go_in_two_measured_stages() {
        // ⛔ TASK-622's Verify: the opto's two-stage release, measured. Worked hard for 0.2 s
        // and for 4 s, then let go: each release is a fast stage and a slow tail, each to 5 %
        // of its law at the memory the work left — and the long one's tail is far longer.
        let mut tails = Vec::new();
        for worked_s in [0.2, 4.0] {
            let law = OPTO_VINTAGE;
            let mut cell = OptoCell::default();
            cell.set(&law, RATE);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            for _ in 0..(worked_s * RATE) as usize {
                cell.process(12.0, &law);
            }
            let memory = cell.memory();
            let out: Vec<f64> = (0..(6.0 * RATE) as usize)
                .map(|_| cell.process(0.0, &law))
                .collect();
            let share = law.share_at(memory);
            let slow_expected = law.slow_at(memory);
            // The tail, well past the fast stage.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let (t1, t2) = (
                (6.0 * law.fast_s * RATE) as usize,
                ((6.0 * law.fast_s + 0.5 * slow_expected) * RATE) as usize,
            );
            #[allow(clippy::cast_precision_loss)]
            let slow = (t2 - t1) as f64 / RATE / (out[t1] / out[t2]).ln();
            assert!(
                (slow / slow_expected - 1.0).abs() < 0.05,
                "after {worked_s} s the tail let go in {slow:.3} s, its law says {slow_expected:.3} s"
            );
            // The fast stage: what is left once the tail is taken off.
            let fast_part: Vec<f64> = out
                .iter()
                .enumerate()
                .map(|(n, v)| {
                    #[allow(clippy::cast_precision_loss)]
                    let t = n as f64 / RATE;
                    v - share * 12.0 * (-t / slow).exp()
                })
                .collect();
            let start = (1.0 - share) * 12.0;
            let crossing = fast_part
                .iter()
                .position(|v| *v <= start / core::f64::consts::E)
                .expect("the fast stage let go");
            #[allow(clippy::cast_precision_loss)]
            let fast = (crossing + 1) as f64 / RATE;
            assert!(
                (fast / law.fast_s - 1.0).abs() < 0.05,
                "after {worked_s} s the first stage let go in {fast:.4} s, its law says {:.4} s",
                law.fast_s
            );
            tails.push(slow);
        }
        assert!(
            tails[1] > 2.5 * tails[0],
            "a long passage's tail ({:.2} s) is not much longer than a burst's ({:.2} s)",
            tails[1],
            tails[0]
        );
    }

    #[test]
    fn the_opto_style_remembers_how_long_it_worked() {
        // The device itself: a long heavy passage leaves far more reduction a second after it
        // than a short burst does.
        let left_after = |burst_s: f64| {
            let mut device = compressor(&[(CELL, 1.0), (THRESHOLD, -36.0), (RATIO, 10.0)]);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let mut input = sine(500.0, 0.7, (burst_s * RATE) as usize, RATE);
            let quiet_from = input.len();
            input.extend(sine(500.0, 0.001, 72_000, RATE));
            let run = trace(device.as_mut(), &input, &input, None);
            run.reduction[quiet_from + 48_000]
        };
        let short = left_after(0.15);
        let long = left_after(4.0);
        assert!(
            long < 2.0 * short && long < -1.0,
            "a second after: {long:.2} dB after a long passage, {short:.2} dB after a burst"
        );
    }

    // ── The controls around the curve ───────────────────────────────────────────────────────

    #[test]
    fn hold_keeps_the_reduction_before_it_lets_go() {
        let left_after = |hold: f64| {
            let mut device = compressor(&[
                (STYLE, 2.0),
                (THRESHOLD, -30.0),
                (RATIO, 8.0),
                (ATTACK, 0.1),
                (RELEASE, 50.0),
                (HOLD, hold),
            ]);
            let mut input = sine(1_000.0, 0.5, 14_400, RATE);
            input.extend(vec![0.0; 14_400]);
            let run = trace(device.as_mut(), &input, &input, None);
            (run.reduction[14_399], run.reduction[14_400 + 7_200])
        };
        let (at_end, held) = left_after(200.0);
        assert!(
            held < 0.9 * at_end,
            "200 ms of hold let go: {at_end:.2} then {held:.2}"
        );
        let (at_end, free) = left_after(0.0);
        assert!(
            free > 0.1 * at_end,
            "with no hold it stayed: {at_end:.2} then {free:.2}"
        );
    }

    #[test]
    fn auto_threshold_holds_the_compression_whatever_the_level() {
        // Twelve decibels apart, the same reduction once the programme level has been read.
        let reduction_at = |level_db: f64| {
            let mut device = compressor(&[
                (STYLE, 2.0),
                (AUTO_THRESHOLD, 1.0),
                (THRESHOLD, -24.0),
                (RATIO, 4.0),
                (KNEE, 0.0),
            ]);
            let input = sine(1_000.0, level::from_db(level_db), 720_000, RATE);
            let output = render(device.as_mut(), &input, 480);
            level::to_db(
                magnitude_at(&output[700_000..], 1_000.0, RATE)
                    / magnitude_at(&input[700_000..], 1_000.0, RATE),
            )
        };
        let loud = reduction_at(-6.0);
        let quiet = reduction_at(-18.0);
        assert!(loud < -3.0, "it did not compress: {loud:.2}");
        assert!(
            (loud - quiet).abs() < 0.5,
            "{loud:.2} dB at −6 dBFS, {quiet:.2} dB at −18"
        );
    }

    #[test]
    fn auto_makeup_is_the_input_undone_and_half_the_full_scale_reduction() {
        let saved = [
            (STYLE, 2.0),
            (THRESHOLD, -40.0),
            (RATIO, 4.0),
            (KNEE, 0.0),
            (AUTO_MAKEUP, 1.0),
            (INPUT, 3.0),
            (MAKEUP, 2.0),
        ];
        let mut device = compressor(&saved);
        let run = trace(device.as_mut(), &[0.0; 4], &[0.0; 4], None);
        // G(0 dBFS + 3) = −32.25; half undone is 16.125; −3 for the input; +2 by hand.
        let expected = 2.0 - 3.0 + 0.5 * 0.75 * 43.0;
        let read = f64::from(run.readings[3][face::reading::MAKEUP_DB]);
        assert!(
            (read - expected).abs() < 0.01,
            "auto make-up read {read:.3}, expected {expected:.3}"
        );
    }

    #[test]
    fn range_exaggerate_and_the_dry_level_do_what_they_say() {
        let base = [
            (STYLE, 2.0),
            (THRESHOLD, -30.0),
            (RATIO, 4.0),
            (KNEE, 0.0),
            (ATTACK, 0.1),
        ];
        let plain = steady_gain(compressor(&base).as_mut(), -10.0);
        assert!((plain - -15.0).abs() < 0.3, "{plain:.2}");
        let mut capped = base.to_vec();
        capped.push((RANGE, 6.0));
        let held = steady_gain(compressor(&capped).as_mut(), -10.0);
        assert!((held - -6.0).abs() < 0.2, "a 6 dB range took {held:.2}");
        let mut doubled = base.to_vec();
        doubled.push((EXAGGERATE, 200.0));
        let twice = steady_gain(compressor(&doubled).as_mut(), -10.0);
        assert!(
            (twice - 2.0 * plain).abs() < 0.4,
            "200 % took {twice:.2} against {plain:.2}"
        );
        // Unity ratio, the dry added back at 0 dB: twice the signal.
        let both = steady_gain(compressor(&[(RATIO, 1.0), (DRY, 0.0)]).as_mut(), -20.0);
        assert!((both - 6.02).abs() < 0.05, "the dry added {both:.2} dB");
    }

    #[test]
    fn the_makeup_balance_gives_the_makeup_to_the_mid_or_the_side() {
        // A signal on the left alone is half mid and half side. Six of make-up all to the mid:
        // the mid doubles and the side stays, so the left is 1.5 and the right 0.5 of it.
        let left = sine(1_000.0, 0.2, 9_600, RATE);
        let silent = vec![0.0; 9_600];
        let through = |balance: f64| {
            let mut device =
                compressor(&[(RATIO, 1.0), (MAKEUP, 6.0206), (MAKEUP_BALANCE, balance)]);
            render_stereo(device.as_mut(), &left, &silent, 480)
        };
        let (l, r) = through(100.0);
        assert!((magnitude_at(&l[4_800..], 1_000.0, RATE) - 0.3).abs() < 1e-4);
        assert!((magnitude_at(&r[4_800..], 1_000.0, RATE) - 0.1).abs() < 1e-4);
        // All to the side: the right comes out turned over, the left the same 1.5.
        let (l, r) = through(-100.0);
        assert!((magnitude_at(&l[4_800..], 1_000.0, RATE) - 0.3).abs() < 1e-4);
        assert!((magnitude_at(&r[4_800..], 1_000.0, RATE) - 0.1).abs() < 1e-4);
        // At the centre both take it all: the left doubled, the right silent.
        let (l, r) = through(0.0);
        assert!((magnitude_at(&l[4_800..], 1_000.0, RATE) - 0.4).abs() < 1e-4);
        assert!(r.iter().all(|x| *x == 0.0));
    }

    #[test]
    fn the_clip_guard_never_lets_the_output_past_full_scale() {
        let mut device = compressor(&[(RATIO, 1.0), (MAKEUP, 24.0), (CLIP_GUARD, 1.0)]);
        let input = sine(200.0, 0.9, 24_000, RATE);
        let run = trace(device.as_mut(), &input, &input, None);
        assert!(run.left.iter().all(|x| x.abs() <= 1.0));
        assert!(
            run.readings.iter().any(|r| r[face::reading::CLIP] > 0.5),
            "the light never lit"
        );
        // Quiet material passes it untouched.
        let mut device = compressor(&[(RATIO, 1.0), (CLIP_GUARD, 1.0)]);
        let quiet = sine(200.0, 0.3, 4_800, RATE);
        let out = render(device.as_mut(), &quiet, 480);
        assert_eq!(out, quiet);
    }

    #[test]
    fn the_key_the_eq_and_the_link_steer_the_detector() {
        let tone = |level_db: f64| sine(1_000.0, level::from_db(level_db), 48_000, RATE);
        // ⛔ A key: a quiet input ducked by a loud key, and the Input trigger ignores it.
        let input = tone(-40.0);
        let key = tone(-6.0);
        let keyed = |trigger: f64| {
            let mut device = compressor(&[
                (STYLE, 2.0),
                (TRIGGER, trigger),
                (THRESHOLD, -30.0),
                (RATIO, 8.0),
            ]);
            let run = trace(device.as_mut(), &input, &input, Some((&key, &key)));
            run.reduction[47_999]
        };
        assert!(
            keyed(1.0) < -15.0,
            "the key did not drive it: {:.2}",
            keyed(1.0)
        );
        assert!(keyed(0.0).abs() < 0.01, "the input trigger heard the key");
        // ⛔ The side-chain EQ: a 6 dB bell on the tone's frequency is 6 dB more over.
        let eq = |boost: f64| {
            let mut device = compressor(&[
                (STYLE, 2.0),
                (THRESHOLD, -30.0),
                (RATIO, 4.0),
                (KNEE, 0.0),
                (KEY_BAND_FIRST, 3.0),
                (KEY_BAND_FIRST + 1, 1_000.0),
                (KEY_BAND_FIRST + 2, boost),
                (KEY_BAND_FIRST + 3, 1.0),
            ]);
            steady_gain(device.as_mut(), -20.0)
        };
        let lifted = eq(6.0) - eq(0.0);
        assert!(
            (lifted - -4.5).abs() < 0.3,
            "a 6 dB key boost moved the gain {lifted:.2} dB"
        );
        // ⛔ Unlinked, a loud left does not duck a quiet right.
        let left = tone(-6.0);
        let right = tone(-40.0);
        let unlinked = |link: f64| {
            let mut device = compressor(&[
                (STYLE, 2.0),
                (THRESHOLD, -30.0),
                (RATIO, 8.0),
                (STEREO_LINK, link),
            ]);
            let (_, out) = render_stereo(device.as_mut(), &left, &right, 480);
            level::to_db(
                magnitude_at(&out[24_000..], 1_000.0, RATE)
                    / magnitude_at(&right[24_000..], 1_000.0, RATE),
            )
        };
        assert!(
            unlinked(0.0).abs() < 0.05,
            "unlinked, the right moved {:.2}",
            unlinked(0.0)
        );
        assert!(
            unlinked(100.0) < -15.0,
            "linked, the right stayed {:.2}",
            unlinked(100.0)
        );
    }

    #[test]
    fn mid_and_side_are_compressed_as_named() {
        // A signal all side: the Mid channel mode leaves it alone, the Side mode compresses it.
        let side = sine(1_000.0, 0.5, 48_000, RATE);
        let negative: Vec<f64> = side.iter().map(|x| -x).collect();
        let gain = |mode: f64| {
            let mut device = compressor(&[
                (STYLE, 2.0),
                (CHANNEL_MODE, mode),
                (THRESHOLD, -30.0),
                (RATIO, 8.0),
            ]);
            let (out, _) = render_stereo(device.as_mut(), &side, &negative, 480);
            level::to_db(
                magnitude_at(&out[24_000..], 1_000.0, RATE)
                    / magnitude_at(&side[24_000..], 1_000.0, RATE),
            )
        };
        assert!(
            gain(2.0).abs() < 0.01,
            "the mid mode moved a side signal {:.3}",
            gain(2.0)
        );
        assert!(gain(3.0) < -15.0, "the side mode left it {:.2}", gain(3.0));
        assert!(gain(1.0) < -15.0, "mid/side left it {:.2}", gain(1.0));
        assert!(
            gain(4.0).abs() < 0.01,
            "mid-from-side moved the side {:.3}",
            gain(4.0)
        );
    }

    #[test]
    fn a_tempo_pulse_and_a_held_note_trigger_it() {
        // ⛔ The pulse: 125 BPM, 960 ticks a beat — 24 frames a tick, a beat 23 040 frames —
        // a quarter-note pulse a quarter long.
        let mut device = compressor(&[
            (STYLE, 2.0),
            (TRIGGER, 2.0),
            (THRESHOLD, -20.0),
            (RATIO, 8.0),
            (ATTACK, 0.5),
            (RELEASE, 20.0),
        ]);
        let mut reductions = Vec::new();
        let mut lanes = vec![0.1_f64; 960];
        for block in 0..96_u64 {
            let context = Context {
                sample_rate: RATE,
                tempo_bpm: 125.0,
                ppq: 960,
                rolling: true,
                playhead_ticks: block * 20,
                ..Context::default()
            };
            lanes.fill(0.1);
            let mut frame = Block::split(&mut lanes, context);
            device.process(&mut frame);
            reductions.push(device.reduction_db().unwrap_or(0.0));
        }
        // Each beat is 48 blocks of 480; the pulse is its first twelve.
        assert!(reductions[4] < -10.0, "on the beat: {:.2}", reductions[4]);
        assert!(
            reductions[30] > -1.0,
            "between the beats: {:.2}",
            reductions[30]
        );
        assert!(
            reductions[52] < -10.0,
            "the next beat: {:.2}",
            reductions[52]
        );
        // ⛔ A held note is a full-scale trigger.
        let mut device = compressor(&[
            (STYLE, 2.0),
            (TRIGGER, 3.0),
            (THRESHOLD, -20.0),
            (RATIO, 8.0),
        ]);
        let on = [TimedNote {
            frame: 0,
            message: NoteMessage::on(60, 0.9),
        }];
        let off = [TimedNote {
            frame: 0,
            message: NoteMessage::off(60),
        }];
        let mut run = |notes: &[TimedNote]| {
            let mut lanes = vec![0.1_f64; 960];
            let mut frame = Block::split_with_notes(&mut lanes, notes, Context::default());
            device.process(&mut frame);
            device.reduction_db().unwrap_or(0.0)
        };
        run(&[]);
        assert!(run(&[]).abs() < 0.01);
        run(&on);
        for _ in 0..10 {
            run(&[]);
        }
        assert!(run(&[]) < -10.0, "a held note did not trigger it");
        run(&off);
        for _ in 0..50 {
            run(&[]);
        }
        assert!(run(&[]) > -0.5, "a released note kept it down");
    }

    #[test]
    fn the_auditions_play_the_trigger_and_what_was_taken() {
        let (left, right) = crate::testing::host_signal(24_000);
        let base = [
            (STYLE, 2.0),
            (THRESHOLD, -30.0),
            (RATIO, 6.0),
            (LOOKAHEAD, 2.0),
        ];
        let mut delta_settings = base.to_vec();
        delta_settings.push((AUDITION, 2.0));
        let (wet_l, wet_r) = render_stereo(compressor(&base).as_mut(), &left, &right, 480);
        let (delta_l, delta_r) =
            render_stereo(compressor(&delta_settings).as_mut(), &left, &right, 480);
        let latency = ms_to_samples(2.0, RATE);
        // ⛔ What was taken and what was left sum to the input, late by the latency.
        for index in latency..left.len() {
            assert!((wet_l[index] + delta_l[index] - left[index - latency]).abs() < 1e-9);
            assert!((wet_r[index] + delta_r[index] - right[index - latency]).abs() < 1e-9);
        }
        // ⛔ The trigger audition is what the detector hears, lined up with the output.
        let mut trigger = base.to_vec();
        trigger.push((AUDITION, 1.0));
        trigger.push((SIDECHAIN_HPF, 20.0));
        let (heard, _) = render_stereo(compressor(&trigger).as_mut(), &left, &right, 480);
        let a = magnitude_at(&heard[8_000..], 220.0, RATE);
        let b = magnitude_at(&left[8_000 - latency..left.len() - latency], 220.0, RATE);
        assert!(
            level::to_db(a / b).abs() < 0.2,
            "the trigger audition was not the input"
        );
    }

    #[test]
    fn oversampling_and_lookahead_max_declare_the_latency_they_have() {
        for choice in 0..OVERSAMPLE_FACTORS.len() {
            #[allow(clippy::cast_precision_loss)]
            let mut device =
                compressor(&[(OVERSAMPLING, choice as f64), (RATIO, 1.0), (MIX, 50.0)]);
            let declared = device.latency_samples() as usize;
            let measured = crate::testing::measure_latency(device.as_mut(), 8_192);
            assert_eq!(Some(declared), measured, "oversampling {choice}");
            // ⛔ The dry is lined up: half and half is the input, no comb.
            for probe in [1_000.0, 9_000.0] {
                let mut device =
                    compressor(&[(OVERSAMPLING, choice as f64), (RATIO, 1.0), (MIX, 50.0)]);
                let gain = crate::testing::measure_db_at(device.as_mut(), probe, RATE);
                assert!(
                    gain.abs() < 0.1,
                    "oversampling {choice} at {probe} Hz: {gain:.3} dB"
                );
            }
        }
        // ⛔ Lookahead Max: the latency is the max whatever the lookahead inside it.
        for lookahead in [0.0, 4.0, 10.0] {
            let device = compressor(&[(LOOKAHEAD_MAX, 15.0), (LOOKAHEAD, lookahead)]);
            assert_eq!(device.latency_samples() as usize, ms_to_samples(15.0, RATE));
        }
        // …and the whole of it ahead: a step reaches the output already compressed.
        let ahead = |lookahead: f64| {
            let mut device = compressor(&[
                (STYLE, 2.0),
                (LOOKAHEAD_MAX, 20.0),
                (LOOKAHEAD, lookahead),
                (THRESHOLD, -30.0),
                (RATIO, 10.0),
                (ATTACK, 2.0),
            ]);
            let mut input = vec![0.0; 9_600];
            input.extend(sine(1_000.0, 0.5, 9_600, RATE));
            let out = render(device.as_mut(), &input, 480);
            let at = 9_600 + ms_to_samples(20.0, RATE);
            out[at..at + 48]
                .iter()
                .fold(0.0_f64, |most, x| most.max(x.abs()))
        };
        assert!(
            ahead(10.0) < 0.5 * ahead(0.0),
            "the lookahead did not lead the step"
        );
    }

    #[test]
    fn the_character_colours_and_its_drive_trades_compression_for_saturation() {
        let base = [(STYLE, 2.0), (THRESHOLD, -30.0), (RATIO, 4.0), (KNEE, 0.0)];
        let reduction = |character: f64, drive: f64| {
            let mut settings = base.to_vec();
            settings.push((CHARACTER, character));
            settings.push((DRIVE, drive));
            let mut device = compressor(&settings);
            let input = sine(1_000.0, level::from_db(-12.0), 24_000, RATE);
            let run = trace(device.as_mut(), &input[..9_600], &input[..9_600], None);
            run.reduction[9_599]
        };
        // ⛔ Drive up six: the threshold up six, a quarter of it less off at 4:1… 4.5 dB less.
        let traded = reduction(3.0, 6.0) - reduction(3.0, 0.0);
        assert!(
            (traded - 4.5).abs() < 0.3,
            "six of drive gave back {traded:.2} dB"
        );
        // Each colour makes harmonics the clean path does not.
        for character in 1..=5 {
            let mut settings = base.to_vec();
            settings.push((CHARACTER, f64::from(character)));
            settings.push((DRIVE, 18.0));
            let mut device = compressor(&settings);
            let input = sine(200.0, 0.5, 48_000, RATE);
            let out = render(device.as_mut(), &input, 480);
            let fundamental = magnitude_at(&out[24_000..], 200.0, RATE);
            let harmonics = magnitude_at(&out[24_000..], 400.0, RATE)
                + magnitude_at(&out[24_000..], 600.0, RATE)
                + magnitude_at(&out[24_000..], 2_600.0, RATE)
                + magnitude_at(&out[24_000..], 3_000.0, RATE);
            assert!(
                level::to_db(harmonics / fundamental) > -60.0,
                "character {character} made no harmonics"
            );
        }
    }

    #[test]
    fn circuit_noise_rides_on_the_signal() {
        let mut device = compressor(&[(RATIO, 1.0), (CIRCUIT_NOISE, 2.0)]);
        let silent = render(device.as_mut(), &[0.0; 9_600], 480);
        assert!(silent.iter().all(|x| *x == 0.0), "it hummed on silence");
        let input = sine(1_000.0, 0.5, 96_000, RATE);
        let out = render(device.as_mut(), &input, 480);
        let hum = level::to_db(magnitude_at(&out[48_000..], 50.0, RATE));
        assert!(hum > -100.0 && hum < -80.0, "the hum sat at {hum:.1} dB");
    }

    #[test]
    fn upward_expansion_and_the_expander_move_the_ends() {
        let up = steady_gain(
            compressor(&[
                (RATIO, 1.0),
                (THRESHOLD, -30.0),
                (KNEE, 0.0),
                (UPWARD_EXPANSION, 50.0),
                (STYLE, 2.0),
                (ATTACK, 0.1),
            ])
            .as_mut(),
            -20.0,
        );
        assert!((up - 5.0).abs() < 0.3, "half expansion, ten over: {up:.2}");
        let down = steady_gain(
            compressor(&[
                (RATIO, 1.0),
                (EXPANDER_THRESHOLD, -40.0),
                (STYLE, 2.0),
                (ATTACK, 0.1),
            ])
            .as_mut(),
            -50.0,
        );
        assert!(
            (down - -10.0).abs() < 0.5,
            "ten under a 1:2 expander: {down:.2}"
        );
    }

    /// ⛔ Review of M12 (slice 4): the optical cell let go of reductions only, so in the Opto
    /// styles Upward Expansion did nothing while the face drew it. Peak and feed-forward, so the
    /// level read is the one the Flexible test above reads.
    #[test]
    fn the_opto_styles_give_the_upward_expansion_the_face_draws() {
        for style in [(CELL, 1.0), (STYLE, 6.0)] {
            let up = steady_gain(
                compressor(&[
                    (RATIO, 1.0),
                    (THRESHOLD, -30.0),
                    (KNEE, 0.0),
                    (UPWARD_EXPANSION, 50.0),
                    (SENSE, 0.0),
                    (TOPOLOGY, 0.0),
                    style,
                    (ATTACK, 0.1),
                ])
                .as_mut(),
                -20.0,
            );
            // The cell's own knee and detector set the size (Slow Opto: RMS, an 18 dB knee);
            // before the fix it was nothing at all.
            assert!(
                up > 1.0,
                "{style:?}: the lift was {up:.2} dB; the curve lifts it"
            );
        }
    }

    #[test]
    fn the_lift_style_raises_what_falls_below_and_leaves_what_is_over() {
        let lift = |level_db: f64| {
            let mut device =
                compressor(&[(STYLE, 5.0), (THRESHOLD, -20.0), (RATIO, 2.0), (KNEE, 0.0)]);
            steady_gain(device.as_mut(), level_db)
        };
        // RMS reads the sine 3 dB under its peak: −43 dBFS peak is 26 dB under, half raised.
        assert!((lift(-43.0) - 13.0).abs() < 0.4, "{:.2}", lift(-43.0));
        assert!(
            lift(-6.0).abs() < 0.05,
            "it touched the loud part: {:.2}",
            lift(-6.0)
        );
    }

    #[test]
    fn the_styles_do_not_depend_on_how_the_host_splits_the_stream() {
        let (left, right) = crate::testing::host_signal(24_000);
        let mut settings: Vec<Vec<(usize, f64)>> = EVERY_STYLE
            .iter()
            .map(|(style, cell)| {
                vec![
                    (STYLE, *style),
                    (CELL, *cell),
                    (THRESHOLD, -30.0),
                    (RATIO, 6.0),
                ]
            })
            .collect();
        settings.push(vec![
            (AUTO_RELEASE, 1.0),
            (AUTO_THRESHOLD, 1.0),
            (HOLD, 80.0),
            (THRESHOLD, -30.0),
        ]);
        settings.push(vec![
            (CHANNEL_MODE, 1.0),
            (STEREO_LINK, 40.0),
            (THRESHOLD, -30.0),
        ]);
        settings.push(vec![
            (STEREO_LINK, 30.0),
            (LINK_FILTER, 3.0),
            (THRESHOLD, -30.0),
        ]);
        settings.push(vec![
            (OVERSAMPLING, 2.0),
            (CHARACTER, 3.0),
            (DRIVE, 9.0),
            (THRESHOLD, -30.0),
        ]);
        settings.push(vec![
            (OVERSAMPLING, 4.0),
            (CHARACTER, 2.0),
            (CHARACTER_POSITION, 1.0),
            (THRESHOLD, -30.0),
        ]);
        settings.push(vec![
            (LOOKAHEAD_MAX, 15.0),
            (LOOKAHEAD, 5.0),
            (THRESHOLD, -30.0),
        ]);
        settings.push(vec![
            (KEY_BAND_FIRST, 8.0),
            (KEY_BAND_FIRST + 2, 9.0),
            (EXPANDER_THRESHOLD, -50.0),
            (CLIP_GUARD, 1.0),
            (MAKEUP, 12.0),
        ]);
        settings.push(vec![
            (CIRCUIT_NOISE, 3.0),
            (DRY, -6.0),
            (MIX, 60.0),
            (EXAGGERATE, 150.0),
            (MAKEUP, 4.0),
            (MAKEUP_BALANCE, -40.0),
        ]);
        for saved in settings {
            let (block, worst) =
                crate::testing::block_size_deviation("compressor", &saved, &left, &right)
                    .expect("built");
            assert!(
                worst < 1e-9,
                "{saved:?}: {block}-frame blocks differed by {worst:e}"
            );
        }
    }

    // ── The trace and the face ──────────────────────────────────────────────────────────────

    #[test]
    fn a_compressor_reduces_and_says_by_how_much() {
        // ⛔ § 3.5: the trace is "the actual gain applied, sampled from the DSP, not an
        // approximation drawn from the settings."
        let mut device =
            compressor(&[(THRESHOLD, -24.0), (RATIO, 4.0), (ATTACK, 1.0), (KNEE, 0.0)]);
        let input = sine(200.0, 0.5, 48_000, RATE);
        let output = render(device.as_mut(), &input, 128);
        let settled_in = magnitude_at(&input[24_000..], 200.0, RATE);
        let settled_out = magnitude_at(&output[24_000..], 200.0, RATE);
        let measured = level::to_db(settled_out / settled_in);
        assert!(measured < -4.0, "it barely compressed: {measured:.2} dB");
        let traced = device.reduction_db().expect("it reduces gain");
        assert!(
            (measured - traced).abs() < 1.5,
            "the trace says {traced:.2} dB and the audio measured {measured:.2} dB"
        );
    }

    #[test]
    fn the_four_cells_are_four_behaviours_rather_than_four_labels() {
        let recover = |cell: f64| {
            let mut device = compressor(&[(THRESHOLD, -30.0), (RATIO, 8.0), (CELL, cell)]);
            let mut input = sine(300.0, 0.7, 12_000, RATE);
            input.extend(sine(300.0, 0.02, 24_000, RATE));
            let output = render(device.as_mut(), &input, 128);
            magnitude_at(&output[14_000..18_000], 300.0, RATE)
        };
        let mut recoveries: Vec<f64> = (0..4).map(|cell| recover(f64::from(cell))).collect();
        recoveries.sort_by(f64::total_cmp);
        for pair in recoveries.windows(2) {
            assert!(
                (pair[1] - pair[0]).abs() > 1e-6,
                "two cells behaved identically: {pair:?}"
            );
        }
    }

    #[test]
    fn the_readings_draw_the_transfer_curve_the_audio_is_on() {
        // ⛔ The lit point on the transfer curve: the level the detector read and the gain the
        // trace shows sit on the curve the face draws.
        let saved = [(STYLE, 7.0), (THRESHOLD, -30.0)];
        let mut device = compressor(&saved);
        let input = sine(1_000.0, 0.5, 48_000, RATE);
        let run = trace(device.as_mut(), &input, &input, None);
        let reading = run.readings[47_999];
        let spec = registry::find("compressor").expect("in the roster");
        let mut held = spec.defaults();
        for (index, value) in saved {
            held[index] = value;
        }
        assert!((f64::from(reading[face::reading::RATIO]) - voice_ratio(-30.0)).abs() < 1e-4);
        assert!((f64::from(reading[face::reading::KNEE_DB]) - voice_knee(-30.0)).abs() < 1e-4);
        let detected = f64::from(reading[face::reading::DETECTOR_DB]);
        let drawn = face::transfer_db(&held, 0.0, detected) - detected;
        // The trace is the block's deepest; one frame a block, it is this frame's.
        assert!(
            (drawn - run.reduction[47_999]).abs() < 0.01,
            "the curve says {drawn:.3} at {detected:.2} dB and the trace {:.3}",
            run.reduction[47_999]
        );
        assert!(run.readings.iter().all(|r| r.iter().all(|v| v.is_finite())));
    }

    /// ⛔ TASK-635: the threshold the face plans from the controls is the one in force while no
    /// Auto Threshold moves it — so the offset the face hands `transfer_db` is zero then.
    #[test]
    fn the_planned_threshold_is_the_one_in_force_without_auto_threshold() {
        let saved = [(THRESHOLD, -24.0)];
        let mut device = compressor(&saved);
        let input = sine(1_000.0, 0.5, 48_000, RATE);
        let run = trace(device.as_mut(), &input, &input, None);
        let reading = run.readings[47_999];
        let spec = registry::find("compressor").expect("in the roster");
        let mut held = spec.defaults();
        held[THRESHOLD] = -24.0;
        let planned = face::planned_threshold_db(&held);
        assert!(
            (f64::from(reading[face::reading::THRESHOLD_DB]) - planned).abs() < 1e-3,
            "in force {} dB, planned {planned} dB",
            reading[face::reading::THRESHOLD_DB]
        );
    }

    #[test]
    fn the_face_draws_the_side_chain_eq_the_detector_hears() {
        // ⛔ A 9 dB bell at 1 kHz: the face's curve is 9 dB there and flat far from it. (That the
        // detector hears the same curve is `each_shape_measures_as_the_curve_it_draws` and the
        // key-EQ half of `the_key_the_eq_and_the_link_steer_the_detector`.)
        let spec = registry::find("compressor").expect("in the roster");
        let mut held = spec.defaults();
        held[KEY_BAND_FIRST] = 3.0;
        held[KEY_BAND_FIRST + 1] = 1_000.0;
        held[KEY_BAND_FIRST + 2] = 9.0;
        held[KEY_BAND_FIRST + 3] = 1.0;
        assert!((face::key_curve_db(&held, 1_000.0, RATE) - 9.0).abs() < 1e-6);
        assert!(face::key_curve_db(&held, 40.0, RATE).abs() < 0.1);
        assert!(face::key_curve_db(&spec.defaults(), 1_000.0, RATE).abs() < 1e-12);
    }

    #[test]
    fn nothing_but_finite_numbers_reach_its_state() {
        let mut device = compressor(&[(STYLE, 3.0), (AUTO_RELEASE, 1.0)]);
        let mut input = sine(500.0, 0.5, 4_800, RATE);
        input[100] = f64::NAN;
        input[200] = f64::INFINITY;
        let out = render(device.as_mut(), &input, 480);
        assert!(
            out[1_000..].iter().all(|x| x.is_finite()),
            "one bad sample poisoned it"
        );
    }

    // ── The three-band style: Wavelyne Multiband's engine ──────────────────────────────────

    #[test]
    fn the_three_band_style_is_wavelyne_multibands_engine() {
        // ⛔⛔ Never two of the same: the style's output is `Wavelyne Multiband`'s engine run on
        // `Config::up_and_down`, hearing the compressor's side-chain — reproduced here from the
        // engine itself and the side-chain's own parts, sample for sample (to the output stage's
        // rounding: its mix is `1·(wet − dry) + dry`).
        let saved = [
            (STYLE, 10.0),
            (THRESHOLD, -28.0),
            (RATIO, 3.0),
            (KNEE, 6.0),
            (ATTACK, 4.0),
            (RELEASE, 120.0),
            (SIDECHAIN_HPF, 80.0),
        ];
        let mut device = compressor(&saved);
        assert_eq!(device.latency_samples(), 0);
        let (left, right) = crate::testing::host_signal(24_000);
        let (out_left, out_right) = render_stereo(device.as_mut(), &left, &right, 480);

        let spec = registry::find("compressor").expect("in the roster");
        let mut held = spec.defaults();
        for (index, value) in saved {
            held[index] = value;
        }
        let plan = Plan::read(&|index| held[index]);
        let config = Compressor::three_band_config(&plan);
        assert_eq!(config.bands, 3);
        let mut engine = BandsEngine::new();
        engine.prepare_without_linear_phase(RATE, 512);
        engine.configure(&config);
        engine.settle();
        let mut sidechain = Sidechain::default();
        sidechain.set(80.0, None, RATE);
        let mut key_eq = KeyEq::default();
        key_eq.set(&key_bands_from(&|index| held[index]), RATE);
        let (mut want_left, mut want_right) = (left.clone(), right.clone());
        let mut key = [vec![0.0; 480], vec![0.0; 480]];
        for (chunk_left, chunk_right) in want_left.chunks_mut(480).zip(want_right.chunks_mut(480)) {
            for (index, (l, r)) in chunk_left.iter().zip(chunk_right.iter()).enumerate() {
                let heard = key_eq.process(sidechain.filter([*l, *r]));
                key[0][index] = heard[0];
                key[1][index] = heard[1];
            }
            let frames = chunk_left.len();
            engine.configure(&config);
            engine.process(
                chunk_left,
                chunk_right,
                Some([&key[0][..frames], &key[1][..frames]]),
            );
        }
        let worst = out_left
            .iter()
            .zip(&want_left)
            .chain(out_right.iter().zip(&want_right))
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f64, f64::max);
        assert!(worst < 1e-12, "the style left the engine by {worst:e}");
        // ⚠ …and the engine did something: this is not a null between two silences.
        let moved = out_left
            .iter()
            .zip(&left)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f64, f64::max);
        assert!(moved > 0.01, "the three bands moved nothing ({moved})");
    }

    #[test]
    fn the_three_band_style_raises_the_quiet_and_lowers_the_loud() {
        // ⛔ TASK-622's fourteenth style: a loud tone comes down toward the threshold and a quiet
        // one comes up toward it — the quiet one by its band's curve, which is the curve the face
        // draws (the engine's detectors read RMS: a sine 3.01 dB under its peak). ⚠ A loud tone
        // is not held to the drawn curve: its leak into the bands either side sits far under the
        // threshold, and their upward stage lifts it — the style's nature, not an error.
        let saved = [
            (STYLE, 10.0),
            (THRESHOLD, -30.0),
            (RATIO, 4.0),
            (KNEE, 0.0),
            (ATTACK, 10.0),
            (RELEASE, 100.0),
        ];
        let spec = registry::find("compressor").expect("in the roster");
        let mut held = spec.defaults();
        for (index, value) in saved {
            held[index] = value;
        }
        let loud = steady_gain(compressor(&saved).as_mut(), -10.0);
        assert!(loud < -6.0, "a loud tone moved {loud:.2} dB");
        let quiet = steady_gain(compressor(&saved).as_mut(), -50.0);
        let detected = -50.0 - 3.0103;
        let drawn = face::transfer_db(&held, 0.0, detected) - detected;
        assert!(quiet > 10.0, "a quiet tone moved {quiet:.2} dB");
        assert!(
            (quiet - drawn).abs() < 1.0,
            "a quiet tone: measured {quiet:.2} dB, the face draws {drawn:.2} dB"
        );
    }

    #[test]
    fn the_three_band_style_declares_the_engines_latency_and_hears_its_side_chain() {
        // ⛔ Its oversampling (the engine's 2× and 4×; a higher choice runs at 4×) and its
        // Lookahead Max, declared; the dry lined up with them (all dry is the input that late,
        // to the bit) and the wet (an impulse through the bands at 1:1 peaks there).
        for (choice, lookahead_max) in [(0_usize, 0.0), (1, 0.0), (2, 5.0), (4, 0.0)] {
            #[allow(clippy::cast_precision_loss)]
            let settings = [
                (STYLE, 10.0),
                (RATIO, 1.0),
                (OVERSAMPLING, choice as f64),
                (LOOKAHEAD_MAX, lookahead_max),
            ];
            let mut device = compressor(&settings);
            let declared = device.latency_samples() as usize;
            assert_eq!(
                declared,
                Compressor::oversampler_latency(choice.min(2)) + ms_to_samples(lookahead_max, RATE),
                "oversampling {choice}, Lookahead Max {lookahead_max}"
            );
            let mut impulse = vec![0.0_f64; 8_192];
            impulse[1_000] = 1.0;
            let out = render(device.as_mut(), &impulse, 480);
            let (peak, _) = out
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .expect("an output");
            assert!(
                (declared..=declared + 4).contains(&(peak - 1_000)),
                "oversampling {choice}: declared {declared}, peaked at {}",
                peak - 1_000
            );
            let mut dry = settings.to_vec();
            dry.push((MIX, 0.0));
            let (left, _) = crate::testing::host_signal(9_600);
            let out = render(compressor(&dry).as_mut(), &left, 480);
            // ⚠ By value: the mix answers `+0.0` for an input's `−0.0`.
            for (at, sample) in out.iter().enumerate().skip(declared) {
                assert!(
                    (sample - left[at - declared]).abs() == 0.0,
                    "oversampling {choice}: the dry missed at {at}"
                );
            }
        }
        // ⛔ The key: a quiet stem pushed down by a loud key, the trigger set to it.
        let stem = sine(1_000.0, 0.05, 24_000, RATE);
        let loud = sine(1_000.0, 0.9, 24_000, RATE);
        let mut device = compressor(&[
            (STYLE, 10.0),
            (THRESHOLD, -30.0),
            (RATIO, 4.0),
            (TRIGGER, 1.0),
        ]);
        let mut out = Vec::new();
        let mut lanes = vec![0.0; 960];
        for (chunk, key) in stem.chunks(480).zip(loud.chunks(480)) {
            lanes[..480].copy_from_slice(chunk);
            lanes[480..].copy_from_slice(chunk);
            let mut block = Block::split(&mut lanes, Context::default());
            device.process_keyed(&mut block, [key, key]);
            out.extend_from_slice(&lanes[..480]);
        }
        let gain = level::to_db(
            magnitude_at(&out[12_000..], 1_000.0, RATE)
                / magnitude_at(&stem[12_000..], 1_000.0, RATE),
        );
        assert!(gain < -10.0, "the key moved the stem {gain:.2} dB");
    }

    // ── The widened ranges ──────────────────────────────────────────────────────────────────

    #[test]
    fn the_widened_ranges_reach_the_gain_computer() {
        // ⛔ The owner's answer of 2026-11-14 (TASK-620's second table): the knee to 72 dB, the
        // attack down to 5 µs, the release up to 5 s, the ratio up to 50:1 and the make-up down to
        // −60 dB — each one TAKEN by the DSP, never only drawn wider on the panel. Each is compared
        // with the old end of its travel, which a control still clamped there cannot tell apart.
        // (An old project's lanes on these five are read across by `crate::widened`.)
        for (index, value) in [
            (KNEE, 72.0),
            (ATTACK, 0.005),
            (RELEASE, 5_000.0),
            (RATIO, 50.0),
            (MAKEUP, -60.0),
        ] {
            assert!(
                (compressor(&[(index, value)]).param(index) - value).abs() < 1e-12,
                "control {index} does not reach {value}"
            );
        }
        // VCA, on the knobs: 40 dB over, 50:1 takes more than 20:1 (39.2 against 38 dB).
        let gain = |saved: &[(usize, f64)]| steady_gain(compressor(saved).as_mut(), -10.0);
        let at_twenty = gain(&[(THRESHOLD, -50.0), (RATIO, 20.0), (KNEE, 0.0)]);
        let at_fifty = gain(&[(THRESHOLD, -50.0), (RATIO, 50.0), (KNEE, 0.0)]);
        assert!(
            at_fifty < at_twenty - 0.8,
            "50:1 gave {at_fifty:.2} dB and 20:1 {at_twenty:.2} dB"
        );
        // A 72 dB knee is inside its parabola 20 dB over, where a 24 dB knee is past it.
        let hard = gain(&[(THRESHOLD, -30.0), (RATIO, 4.0), (KNEE, 24.0)]);
        let soft = gain(&[(THRESHOLD, -30.0), (RATIO, 4.0), (KNEE, 72.0)]);
        assert!(
            soft < hard - 1.0,
            "a 72 dB knee gave {soft:.2} dB and a 24 dB one {hard:.2} dB"
        );
        // Nothing compressed, the make-up alone: −60 dB.
        let made_up = gain(&[(RATIO, 1.0), (MAKEUP, -60.0)]);
        assert!(
            (made_up + 60.0).abs() < 0.5,
            "a −60 dB make-up gave {made_up:.2} dB"
        );
        // The attack: the detector's peak follower crosses 63 % of a step sooner at 5 µs than at
        // the old floor of 50 µs (the first frame against the third, at 48 kHz).
        let signal = steps(&[(0.01, 4_800), (0.5, 4_800)]);
        let crossing = |attack_ms: f64| {
            let mut device = compressor(&[
                (SENSE, 0.0),
                (RATIO, 1.0),
                (THRESHOLD, 0.0),
                (ATTACK, attack_ms),
            ]);
            let run = trace(device.as_mut(), &signal, &signal, None);
            let envelope = envelope(&run.readings);
            let before = envelope[4_799];
            envelope[4_800..]
                .iter()
                .position(|v| *v >= before + 0.632_12 * (0.5 - before))
                .expect("it rose")
        };
        assert!(
            crossing(0.005) < crossing(0.05),
            "5 µs crossed at frame {} and 50 µs at frame {}",
            crossing(0.005),
            crossing(0.05)
        );
        // The release: half a second after a drop, a 5 s release has let go less than 3 s has.
        let signal = steps(&[(0.5, 9_600), (0.01, 24_000)]);
        let held_after = |release_ms: f64| {
            let mut device = compressor(&[
                (SENSE, 0.0),
                (RATIO, 1.0),
                (THRESHOLD, 0.0),
                (ATTACK, 1.0),
                (RELEASE, release_ms),
            ]);
            let run = trace(device.as_mut(), &signal, &signal, None);
            envelope(&run.readings)[signal.len() - 1]
        };
        let (five, three) = (held_after(5_000.0), held_after(3_000.0));
        assert!(
            five > three + 0.01,
            "after 0.5 s a 5 s release held {five:.4} and a 3 s one {three:.4}"
        );
    }
}
