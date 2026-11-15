//! ⛔⛔ **`Wavelyne Saturator`'s controls** (TASK-641), in panel order.
//!
//! ⛔ **The first ten are the device before it had bands, and they never move**: a project stores
//! a stock device's controls by position, so every one here after them is APPENDED — the
//! globals, the six bands, the modulation sources and the fifty matrix slots. Each group is
//! written once as a macro over its numbers (Wavelyne Grain Layers' pattern) and its indices are
//! computed, never typed.

use crate::device::{ParamSpec, Taper, Unit};

use super::styles::STYLE_NAMES;

// ── The device before the bands: positions 0 ..= 9, for ever ─────────────────────────────────

/// How hard it is driven — every band's drive starts here.
pub(crate) const DRIVE: usize = 0;
/// The Harmonics style's second harmonic.
pub(crate) const SECOND: usize = 1;
/// Its third.
pub(crate) const THIRD: usize = 2;
/// Its fifth.
pub(crate) const FIFTH: usize = 3;
/// Its seventh.
pub(crate) const SEVENTH: usize = 4;
/// Its offset.
pub(crate) const BIAS: usize = 5;
/// Where its pre-emphasis sits.
pub(crate) const TONE: usize = 6;
/// How much the input's level moves its drive.
pub(crate) const DYNAMICS: usize = 7;
/// Output.
pub(crate) const OUTPUT: usize = 8;
/// Dry/wet, against the delay-matched dry.
pub(crate) const MIX: usize = 9;

// ── The globals ──────────────────────────────────────────────────────────────────────────────

/// How many bands, `1 ..= 6`.
pub(crate) const BANDS: usize = 10;
/// The first crossover; the other four follow it.
pub(crate) const CROSSOVER_1: usize = 11;
/// The crossovers' slope.
pub(crate) const SLOPE: usize = 16;
/// Minimum or linear phase.
pub(crate) const CROSSOVER_MODE: usize = 17;
/// The oversampling factor.
pub(crate) const OVERSAMPLE: usize = 18;
/// Stereo or mid/side.
pub(crate) const CHANNELS: usize = 19;
/// Whether band feedback may ring for ever.
pub(crate) const ENDLESS: usize = 20;
/// Input gain.
pub(crate) const INPUT: usize = 21;
/// Pan.
pub(crate) const PAN: usize = 22;
/// The measured level match.
pub(crate) const AUTO_GAIN: usize = 23;
/// The output limiter.
pub(crate) const LIMITER: usize = 24;
/// Which module first.
pub(crate) const ORDER: usize = 25;
/// The convolution stage on.
pub(crate) const CONVOLUTION: usize = 26;
/// Its mix.
pub(crate) const CONVOLUTION_MIX: usize = 27;
/// Its blend's X.
pub(crate) const CONVOLUTION_X: usize = 28;
/// Its blend's Y.
pub(crate) const CONVOLUTION_Y: usize = 29;
/// Its width.
pub(crate) const CONVOLUTION_WIDTH: usize = 30;
/// The post filter on.
pub(crate) const FILTER_ON: usize = 31;
/// Its cutoff.
pub(crate) const FILTER_CUTOFF: usize = 32;
/// Its resonance — past full, it sings on its own.
pub(crate) const FILTER_RESONANCE: usize = 33;
/// Its own drive.
pub(crate) const FILTER_DRIVE: usize = 34;
/// The air stage on — it and the post filter run in one oversampled pass, whose latency is
/// declared while either is on.
pub(crate) const AIR_ON: usize = 35;
/// The air stage's body (the upper mids).
pub(crate) const AIR_BODY: usize = 36;
/// Its top octave.
pub(crate) const AIR_TOP: usize = 37;
/// The two moved together.
pub(crate) const AIR_LINK: usize = 38;
/// How many global controls.
pub(crate) const GLOBALS: usize = AIR_LINK + 1;

// ── The bands, at `band(n, FIELD)` ───────────────────────────────────────────────────────────

/// The most bands.
pub(crate) const MAX_BANDS: usize = 6;
/// A band's style — the blend's first corner.
pub(crate) const B_STYLE: usize = 0;
/// Its drive, on the device's.
pub(crate) const B_DRIVE: usize = 1;
/// Its own dry/wet.
pub(crate) const B_MIX: usize = 2;
/// Its level; the bottom is silence.
pub(crate) const B_LEVEL: usize = 3;
/// On — off passes it dry.
pub(crate) const B_ON: usize = 4;
/// Solo.
pub(crate) const B_SOLO: usize = 5;
/// Mute.
pub(crate) const B_MUTE: usize = 6;
/// How much of its output is fed back.
pub(crate) const B_FEEDBACK: usize = 7;
/// Where that loop rings.
pub(crate) const B_FEEDBACK_FREQ: usize = 8;
/// Expansion one way, pumping compression the other.
pub(crate) const B_DYNAMICS: usize = 9;
/// Its tone's bass.
pub(crate) const B_BASS: usize = 10;
/// Mid.
pub(crate) const B_MID: usize = 11;
/// Treble.
pub(crate) const B_TREBLE: usize = 12;
/// Presence.
pub(crate) const B_PRESENCE: usize = 13;
/// The drive's balance across the channels.
pub(crate) const B_DRIVE_BALANCE: usize = 14;
/// The level's.
pub(crate) const B_BALANCE: usize = 15;
/// The blend's second corner.
pub(crate) const B_STYLE_B: usize = 16;
/// Third.
pub(crate) const B_STYLE_C: usize = 17;
/// Fourth.
pub(crate) const B_STYLE_D: usize = 18;
/// The blend across.
pub(crate) const B_BLEND_X: usize = 19;
/// The blend up.
pub(crate) const B_BLEND_Y: usize = 20;
/// How hard each style is played into itself.
pub(crate) const B_CHARACTER: usize = 21;
/// The tilt before the drive.
pub(crate) const B_TILT: usize = 22;
/// Where it pivots.
pub(crate) const B_TILT_FREQ: usize = 23;
/// How many controls a band has.
pub(crate) const BAND_FIELDS: usize = B_TILT_FREQ + 1;
/// Where the first band's controls start.
pub(crate) const BAND_BASE: usize = GLOBALS;

/// ⛔ **Band `band`'s control `field`.**
pub(crate) const fn band(band: usize, field: usize) -> usize {
    BAND_BASE + band * BAND_FIELDS + field
}

// ── The LFOs ─────────────────────────────────────────────────────────────────────────────────

/// How many LFOs.
pub(crate) const LFOS: usize = 4;
/// Free rate.
pub(crate) const L_RATE: usize = 0;
/// Synced length, or Free.
pub(crate) const L_SYNC: usize = 1;
/// How many steps play.
pub(crate) const L_STEPS: usize = 2;
/// How far each step glides into the next.
pub(crate) const L_SMOOTH: usize = 3;
/// The glide's curve.
pub(crate) const L_CURVE: usize = 4;
/// Where the cycle starts.
pub(crate) const L_PHASE: usize = 5;
/// Leaning up or down.
pub(crate) const L_BALANCE: usize = 6;
/// Free, retriggered by a note, or legato.
pub(crate) const L_MODE: usize = 7;
/// The steps snapped to semitones over two octaves.
pub(crate) const L_SNAP: usize = 8;
/// The rate multiplied, `0.5 ..= 2`.
pub(crate) const L_OFFSET: usize = 9;
/// How many controls an LFO has.
pub(crate) const LFO_FIELDS: usize = L_OFFSET + 1;
/// Where the first LFO's controls start.
pub(crate) const LFO_BASE: usize = BAND_BASE + MAX_BANDS * BAND_FIELDS;

/// LFO `lfo`'s control `field`.
pub(crate) const fn lfo(lfo: usize, field: usize) -> usize {
    LFO_BASE + lfo * LFO_FIELDS + field
}

// ── The envelope generators ──────────────────────────────────────────────────────────────────

/// How many envelopes.
pub(crate) const ENVELOPES: usize = 2;
/// Delay.
pub(crate) const E_DELAY: usize = 0;
/// Attack.
pub(crate) const E_ATTACK: usize = 1;
/// Hold.
pub(crate) const E_HOLD: usize = 2;
/// Decay.
pub(crate) const E_DECAY: usize = 3;
/// Sustain.
pub(crate) const E_SUSTAIN: usize = 4;
/// Release.
pub(crate) const E_RELEASE: usize = 5;
/// What starts it.
pub(crate) const E_TRIGGER: usize = 6;
/// The level that starts it.
pub(crate) const E_THRESHOLD: usize = 7;
/// Every segment's curve.
pub(crate) const E_CURVE: usize = 8;
/// How far under the threshold the level must fall before it releases.
pub(crate) const E_RANGE: usize = 9;
/// How many controls an envelope has.
pub(crate) const ENVELOPE_FIELDS: usize = E_RANGE + 1;
/// Where the first envelope's controls start.
pub(crate) const ENVELOPE_BASE: usize = LFO_BASE + LFOS * LFO_FIELDS;

/// Envelope `envelope`'s control `field`.
pub(crate) const fn envelope(envelope: usize, field: usize) -> usize {
    ENVELOPE_BASE + envelope * ENVELOPE_FIELDS + field
}

// ── The followers ────────────────────────────────────────────────────────────────────────────

/// How many followers.
pub(crate) const FOLLOWERS: usize = 2;
/// Attack.
pub(crate) const F_ATTACK: usize = 0;
/// Release.
pub(crate) const F_RELEASE: usize = 1;
/// What it follows.
pub(crate) const F_SOURCE: usize = 2;
/// Level or transients.
pub(crate) const F_MODE: usize = 3;
/// How hard it reads.
pub(crate) const F_GAIN: usize = 4;
/// How many controls a follower has.
pub(crate) const FOLLOWER_FIELDS: usize = F_GAIN + 1;
/// Where the first follower's controls start.
pub(crate) const FOLLOWER_BASE: usize = ENVELOPE_BASE + ENVELOPES * ENVELOPE_FIELDS;

/// Follower `follower`'s control `field`.
pub(crate) const fn follower(follower: usize, field: usize) -> usize {
    FOLLOWER_BASE + follower * FOLLOWER_FIELDS + field
}

// ── The MIDI sources ─────────────────────────────────────────────────────────────────────────

/// How many MIDI sources.
pub(crate) const MIDIS: usize = 2;
/// Velocity, a wheel or a controller.
pub(crate) const M_KIND: usize = 0;
/// Which controller.
pub(crate) const M_CONTROLLER: usize = 1;
/// Its response.
pub(crate) const M_CURVE: usize = 2;
/// How many controls a MIDI source has.
pub(crate) const MIDI_FIELDS: usize = M_CURVE + 1;
/// Where the first MIDI source's controls start.
pub(crate) const MIDI_BASE: usize = FOLLOWER_BASE + FOLLOWERS * FOLLOWER_FIELDS;

/// MIDI source `midi`'s control `field`.
pub(crate) const fn midi(midi: usize, field: usize) -> usize {
    MIDI_BASE + midi * MIDI_FIELDS + field
}

// ── The macros: sliders, two of them an XY pad ───────────────────────────────────────────────

/// How many macros.
pub(crate) const MACROS: usize = 6;
/// Its value.
pub(crate) const K_VALUE: usize = 0;
/// Unipolar or bipolar.
pub(crate) const K_POLARITY: usize = 1;
/// How many controls a macro has.
pub(crate) const MACRO_FIELDS: usize = K_POLARITY + 1;
/// Where the first macro's controls start.
pub(crate) const MACRO_BASE: usize = MIDI_BASE + MIDIS * MIDI_FIELDS;

/// Macro `index`'s control `field`.
pub(crate) const fn macro_control(index: usize, field: usize) -> usize {
    MACRO_BASE + index * MACRO_FIELDS + field
}

// ── The matrix ───────────────────────────────────────────────────────────────────────────────

/// How many slots — the reference's fifty.
pub(crate) const SLOTS: usize = 50;
/// A slot's source.
pub(crate) const S_SOURCE: usize = 0;
/// Its target.
pub(crate) const S_TARGET: usize = 1;
/// How much, bipolar: a negative amount is the slot inverted.
pub(crate) const S_AMOUNT: usize = 2;
/// How many controls a slot has.
pub(crate) const SLOT_FIELDS: usize = S_AMOUNT + 1;
/// Where the first slot's controls start.
pub(crate) const SLOT_BASE: usize = MACRO_BASE + MACROS * MACRO_FIELDS;

/// Slot `slot`'s control `field`.
pub(crate) const fn slot(slot: usize, field: usize) -> usize {
    SLOT_BASE + slot * SLOT_FIELDS + field
}

/// ⛔ **How many controls the device has.**
pub(crate) const COUNT: usize = SLOT_BASE + SLOTS * SLOT_FIELDS;

// ── The choices ──────────────────────────────────────────────────────────────────────────────

/// Every two-state control's. ⚠ "Off" first: `Params::on`'s rule.
pub(crate) const OFF_ON: &[&str] = &["Off", "On"];
/// The crossovers' slopes, in decibels an octave.
pub(crate) const SLOPES: &[&str] = &["6 dB/oct", "12 dB/oct", "24 dB/oct", "48 dB/oct"];
/// The crossovers' phase.
pub(crate) const CROSSOVER_MODES: &[&str] = &["Minimum Phase", "Linear Phase"];
/// The oversampling factors, in `styles::FACTORS`' order.
pub(crate) const OVERSAMPLING: &[&str] = &["Off", "2x", "4x", "8x", "16x"];
/// Stereo or mid/side.
pub(crate) const CHANNEL_MODES: &[&str] = &["Stereo", "Mid/Side"];
/// Which module first.
pub(crate) const ORDERS: &[&str] = &["Drive First", "Convolution First"];
/// An LFO's synced lengths — or Free, which reads its Rate.
pub(crate) const LFO_SYNCS: &[&str] = &[
    "Free",
    "16 bars",
    "8 bars",
    "4 bars",
    "2 bars",
    "1 bar",
    "1/2",
    "1/2 dotted",
    "1/2 triplet",
    "1/4",
    "1/4 dotted",
    "1/4 triplet",
    "1/8",
    "1/8 dotted",
    "1/8 triplet",
    "1/16",
    "1/16 dotted",
    "1/16 triplet",
    "1/32",
    "1/64",
];
/// Each synced length in beats (quarter notes), by [`LFO_SYNCS`]' index. ⚠ 0 is Free.
pub(crate) const LFO_SYNC_BEATS: [f64; 20] = [
    0.0,
    64.0,
    32.0,
    16.0,
    8.0,
    4.0,
    2.0,
    3.0,
    4.0 / 3.0,
    1.0,
    1.5,
    2.0 / 3.0,
    0.5,
    0.75,
    1.0 / 3.0,
    0.25,
    0.375,
    1.0 / 6.0,
    0.125,
    0.0625,
];
/// How a step glides into the next.
pub(crate) const LFO_CURVES: &[&str] = &["Linear", "Square", "Root", "Sine"];
/// When an LFO starts over.
pub(crate) const LFO_MODES: &[&str] = &["Free", "Retrigger", "Legato"];
/// What starts an envelope.
pub(crate) const ENVELOPE_TRIGGERS: &[&str] = &[
    "Input",
    "Side Chain",
    "Band 1",
    "Band 2",
    "Band 3",
    "Band 4",
    "Band 5",
    "Band 6",
    "MIDI",
];
/// What a follower follows.
pub(crate) const FOLLOWER_SOURCES: &[&str] = &[
    "Input",
    "Side Chain",
    "Band 1",
    "Band 2",
    "Band 3",
    "Band 4",
    "Band 5",
    "Band 6",
];
/// Level or transients.
pub(crate) const FOLLOWER_MODES: &[&str] = &["Level", "Transient"];
/// What a MIDI source reads.
pub(crate) const MIDI_KINDS: &[&str] = &[
    "Velocity",
    "Pitch Bend",
    "Mod Wheel",
    "Pressure",
    "Controller",
];
/// A MIDI source's response.
pub(crate) const MIDI_CURVES: &[&str] = &[
    "Linear",
    "Exponential",
    "Logarithmic",
    "Square",
    "Root",
    "Sine",
];
/// A macro's range.
pub(crate) const POLARITIES: &[&str] = &["Unipolar", "Bipolar"];
/// ⛔ **The matrix's sources**, in `modulation::Source`'s order. ⚠ "Off" first.
pub(crate) const SOURCES: &[&str] = &[
    "Off",
    "LFO 1",
    "LFO 2",
    "LFO 3",
    "LFO 4",
    "Envelope 1",
    "Envelope 2",
    "Follower 1",
    "Follower 2",
    "MIDI 1",
    "MIDI 2",
    "Macro 1",
    "Macro 2",
    "Macro 3",
    "Macro 4",
    "Macro 5",
    "Macro 6",
];

/// ⛔ **The globals a slot may move**, by control index.
pub(crate) const GLOBAL_TARGETS: [usize; 26] = [
    DRIVE,
    SECOND,
    THIRD,
    FIFTH,
    SEVENTH,
    BIAS,
    TONE,
    DYNAMICS,
    OUTPUT,
    MIX,
    CROSSOVER_1,
    CROSSOVER_1 + 1,
    CROSSOVER_1 + 2,
    CROSSOVER_1 + 3,
    CROSSOVER_1 + 4,
    INPUT,
    PAN,
    CONVOLUTION_MIX,
    CONVOLUTION_X,
    CONVOLUTION_Y,
    CONVOLUTION_WIDTH,
    FILTER_CUTOFF,
    FILTER_RESONANCE,
    FILTER_DRIVE,
    AIR_BODY,
    AIR_TOP,
];

/// ⛔ **A band's controls a slot may move** — every continuous one — by field.
pub(crate) const BAND_TARGETS: [usize; 17] = [
    B_DRIVE,
    B_MIX,
    B_LEVEL,
    B_FEEDBACK,
    B_FEEDBACK_FREQ,
    B_DYNAMICS,
    B_BASS,
    B_MID,
    B_TREBLE,
    B_PRESENCE,
    B_DRIVE_BALANCE,
    B_BALANCE,
    B_BLEND_X,
    B_BLEND_Y,
    B_CHARACTER,
    B_TILT,
    B_TILT_FREQ,
];

/// The globals' names, in [`GLOBAL_TARGETS`]' order.
const GLOBAL_TARGET_NAMES: [&str; 26] = [
    "Drive",
    "2nd",
    "3rd",
    "5th",
    "7th",
    "Bias",
    "Tone",
    "Dynamics",
    "Output",
    "Mix",
    "Crossover 1",
    "Crossover 2",
    "Crossover 3",
    "Crossover 4",
    "Crossover 5",
    "Input",
    "Pan",
    "Convolution Mix",
    "Convolution X",
    "Convolution Y",
    "Convolution Width",
    "Filter Cutoff",
    "Filter Resonance",
    "Filter Drive",
    "Air Body",
    "Air Top",
];

/// A band's target names, every band.
macro_rules! band_target_names {
    ($($n:literal)*) => {
        [$(
            concat!("Band ", $n, " Drive"),
            concat!("Band ", $n, " Mix"),
            concat!("Band ", $n, " Level"),
            concat!("Band ", $n, " Feedback"),
            concat!("Band ", $n, " Feedback Frequency"),
            concat!("Band ", $n, " Dynamics"),
            concat!("Band ", $n, " Bass"),
            concat!("Band ", $n, " Mid"),
            concat!("Band ", $n, " Treble"),
            concat!("Band ", $n, " Presence"),
            concat!("Band ", $n, " Drive Balance"),
            concat!("Band ", $n, " Balance"),
            concat!("Band ", $n, " Blend X"),
            concat!("Band ", $n, " Blend Y"),
            concat!("Band ", $n, " Character"),
            concat!("Band ", $n, " Tilt"),
            concat!("Band ", $n, " Tilt Frequency"),
        )*]
    };
}

/// Every band's target names.
const BAND_TARGET_NAMES: [&str; 17 * MAX_BANDS] = band_target_names!("1" "2" "3" "4" "5" "6");

/// A slot's amount as a target — a slot moving another slot's depth.
macro_rules! slot_target_names {
    ($($n:literal)*) => {
        [$( concat!("Mod ", $n, " Amount"), )*]
    };
}

/// Every slot's amount as a target.
const SLOT_TARGET_NAMES: [&str; SLOTS] = slot_target_names!(
    "1" "2" "3" "4" "5" "6" "7" "8" "9" "10" "11" "12" "13" "14" "15" "16" "17" "18" "19" "20"
    "21" "22" "23" "24" "25" "26" "27" "28" "29" "30" "31" "32" "33" "34" "35" "36" "37" "38"
    "39" "40" "41" "42" "43" "44" "45" "46" "47" "48" "49" "50"
);

/// How many targets.
pub(crate) const TARGET_COUNT: usize =
    GLOBAL_TARGET_NAMES.len() + BAND_TARGET_NAMES.len() + SLOT_TARGET_NAMES.len();

/// The three lists of target names, joined.
const fn joined_targets() -> [&'static str; TARGET_COUNT] {
    let mut out = [""; TARGET_COUNT];
    let mut at = 0;
    let mut i = 0;
    while i < GLOBAL_TARGET_NAMES.len() {
        out[at] = GLOBAL_TARGET_NAMES[i];
        at += 1;
        i += 1;
    }
    i = 0;
    while i < BAND_TARGET_NAMES.len() {
        out[at] = BAND_TARGET_NAMES[i];
        at += 1;
        i += 1;
    }
    i = 0;
    while i < SLOT_TARGET_NAMES.len() {
        out[at] = SLOT_TARGET_NAMES[i];
        at += 1;
        i += 1;
    }
    out
}

/// ⛔ **The matrix's targets**, by name — the Target selectors' labels.
pub(crate) const TARGETS: &[&str] = &joined_targets();

/// ⛔ **What target `index` moves**: a control's index, or a slot's amount.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// The control at this index.
    Control(usize),
    /// This slot's amount.
    SlotAmount(usize),
}

/// The target at `index` of [`TARGETS`].
pub(crate) const fn target(index: usize) -> Target {
    let globals = GLOBAL_TARGETS.len();
    let bands = BAND_TARGETS.len() * MAX_BANDS;
    if index < globals {
        Target::Control(GLOBAL_TARGETS[index])
    } else if index < globals + bands {
        let at = index - globals;
        Target::Control(band(
            at / BAND_TARGETS.len(),
            BAND_TARGETS[at % BAND_TARGETS.len()],
        ))
    } else {
        let at = index - globals - bands;
        Target::SlotAmount(if at < SLOTS { at } else { SLOTS - 1 })
    }
}

// ── The specs ────────────────────────────────────────────────────────────────────────────────

/// A percentage.
const fn percent(
    id: &'static str,
    name: &'static str,
    min: f64,
    max: f64,
    default: f64,
) -> ParamSpec {
    ParamSpec::new(id, name, Unit::Percent, min, max, default, Taper::Linear, 0)
}

/// Decibels.
const fn decibels(
    id: &'static str,
    name: &'static str,
    min: f64,
    max: f64,
    default: f64,
) -> ParamSpec {
    ParamSpec::new(
        id,
        name,
        Unit::Decibels,
        min,
        max,
        default,
        Taper::Linear,
        1,
    )
}

/// Hertz, logarithmic.
const fn hertz(
    id: &'static str,
    name: &'static str,
    min: f64,
    max: f64,
    default: f64,
) -> ParamSpec {
    ParamSpec::new(
        id,
        name,
        Unit::Hertz,
        min,
        max,
        default,
        Taper::Logarithmic,
        0,
    )
}

/// Milliseconds, squared, from zero.
const fn millis(id: &'static str, name: &'static str, max: f64, default: f64) -> ParamSpec {
    ParamSpec::new(
        id,
        name,
        Unit::Milliseconds,
        0.0,
        max,
        default,
        Taper::Squared,
        0,
    )
}

/// ⛔ **The device before the bands** — every one where it always was.
const CLASSIC_PARAMS: [ParamSpec; 10] = [
    decibels("drive", "Drive", -12.0, 36.0, 6.0),
    ParamSpec::new(
        "second",
        "2nd",
        Unit::Percent,
        -100.0,
        100.0,
        25.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "third",
        "3rd",
        Unit::Percent,
        -100.0,
        100.0,
        15.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "fifth",
        "5th",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "seventh",
        "7th",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "bias",
        "Bias",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    hertz("tone", "Tone", 500.0, 12_000.0, 3_000.0),
    ParamSpec::new(
        "dynamics",
        "Dynamics",
        Unit::Percent,
        0.0,
        100.0,
        25.0,
        Taper::Linear,
        0,
    ),
    decibels("output", "Output", -24.0, 12.0, 0.0),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
];

/// The globals.
const GLOBAL_PARAMS: [ParamSpec; GLOBALS - 10] = [
    ParamSpec::new(
        "bands",
        "Bands",
        Unit::Count,
        1.0,
        6.0,
        1.0,
        Taper::Stepped,
        0,
    ),
    hertz("crossover1", "Crossover 1", 20.0, 20_000.0, 120.0),
    hertz("crossover2", "Crossover 2", 20.0, 20_000.0, 500.0),
    hertz("crossover3", "Crossover 3", 20.0, 20_000.0, 2_000.0),
    hertz("crossover4", "Crossover 4", 20.0, 20_000.0, 6_000.0),
    hertz("crossover5", "Crossover 5", 20.0, 20_000.0, 12_000.0),
    ParamSpec::choice("slope", "Slope", SLOPES, 2.0),
    ParamSpec::choice("crossover_mode", "Crossover Mode", CROSSOVER_MODES, 0.0),
    // ⛔ 4× by default — the owner, 2026-11-15 ("4× default + exception"; his rule: a cheaper
    // default, the best kept). 8× and 16× stay in the menu for the cleanest top end; 8× was the
    // default until then.
    ParamSpec::choice("oversample", "Oversampling", OVERSAMPLING, 2.0),
    ParamSpec::choice("channels", "Channels", CHANNEL_MODES, 0.0),
    ParamSpec::choice("endless", "Endless Feedback", OFF_ON, 0.0),
    decibels("input", "Input", -36.0, 36.0, 0.0),
    percent("pan", "Pan", -100.0, 100.0, 0.0),
    ParamSpec::choice("auto_gain", "Auto Gain", OFF_ON, 0.0),
    ParamSpec::choice("limiter", "Limiter", OFF_ON, 0.0),
    ParamSpec::choice("order", "Order", ORDERS, 0.0),
    ParamSpec::choice("convolution", "Convolution", OFF_ON, 0.0),
    percent("convolution_mix", "Convolution Mix", 0.0, 100.0, 50.0),
    percent("convolution_x", "Convolution X", 0.0, 100.0, 0.0),
    percent("convolution_y", "Convolution Y", 0.0, 100.0, 0.0),
    percent("convolution_width", "Convolution Width", 0.0, 200.0, 100.0),
    ParamSpec::choice("filter_on", "Filter On", OFF_ON, 0.0),
    hertz("filter_cutoff", "Filter Cutoff", 20.0, 20_000.0, 8_000.0),
    percent("filter_resonance", "Filter Resonance", 0.0, 100.0, 20.0),
    decibels("filter_drive", "Filter Drive", 0.0, 24.0, 0.0),
    ParamSpec::choice("air", "Air", OFF_ON, 0.0),
    percent("air_body", "Air Body", 0.0, 100.0, 0.0),
    percent("air_top", "Air Top", 0.0, 100.0, 0.0),
    ParamSpec::choice("air_link", "Air Link", OFF_ON, 0.0),
];

/// ⛔ Every band's controls, band by band.
macro_rules! band_params {
    ($($n:literal)*) => {
        [$(
            ParamSpec::choice(concat!("band", $n, "_style"), concat!("Band ", $n, " Style"), &STYLE_NAMES, 0.0),
            decibels(concat!("band", $n, "_drive"), concat!("Band ", $n, " Drive"), -24.0, 24.0, 0.0),
            percent(concat!("band", $n, "_mix"), concat!("Band ", $n, " Mix"), 0.0, 100.0, 100.0),
            decibels(concat!("band", $n, "_level"), concat!("Band ", $n, " Level"), -60.0, 36.0, 0.0),
            ParamSpec::choice(concat!("band", $n, "_on"), concat!("Band ", $n, " On"), OFF_ON, 1.0),
            ParamSpec::choice(concat!("band", $n, "_solo"), concat!("Band ", $n, " Solo"), OFF_ON, 0.0),
            ParamSpec::choice(concat!("band", $n, "_mute"), concat!("Band ", $n, " Mute"), OFF_ON, 0.0),
            percent(concat!("band", $n, "_feedback"), concat!("Band ", $n, " Feedback"), 0.0, 100.0, 0.0),
            hertz(concat!("band", $n, "_feedback_freq"), concat!("Band ", $n, " Feedback Frequency"), 20.0, 20_000.0, 1_000.0),
            percent(concat!("band", $n, "_dynamics"), concat!("Band ", $n, " Dynamics"), -100.0, 100.0, 0.0),
            decibels(concat!("band", $n, "_bass"), concat!("Band ", $n, " Bass"), -12.0, 12.0, 0.0),
            decibels(concat!("band", $n, "_mid"), concat!("Band ", $n, " Mid"), -12.0, 12.0, 0.0),
            decibels(concat!("band", $n, "_treble"), concat!("Band ", $n, " Treble"), -12.0, 12.0, 0.0),
            decibels(concat!("band", $n, "_presence"), concat!("Band ", $n, " Presence"), -12.0, 12.0, 0.0),
            percent(concat!("band", $n, "_drive_balance"), concat!("Band ", $n, " Drive Balance"), -100.0, 100.0, 0.0),
            percent(concat!("band", $n, "_balance"), concat!("Band ", $n, " Balance"), -100.0, 100.0, 0.0),
            ParamSpec::choice(concat!("band", $n, "_style_b"), concat!("Band ", $n, " Style B"), &STYLE_NAMES, 6.0),
            ParamSpec::choice(concat!("band", $n, "_style_c"), concat!("Band ", $n, " Style C"), &STYLE_NAMES, 13.0),
            ParamSpec::choice(concat!("band", $n, "_style_d"), concat!("Band ", $n, " Style D"), &STYLE_NAMES, 26.0),
            percent(concat!("band", $n, "_blend_x"), concat!("Band ", $n, " Blend X"), 0.0, 100.0, 0.0),
            percent(concat!("band", $n, "_blend_y"), concat!("Band ", $n, " Blend Y"), 0.0, 100.0, 0.0),
            percent(concat!("band", $n, "_character"), concat!("Band ", $n, " Character"), 0.0, 100.0, 50.0),
            decibels(concat!("band", $n, "_tilt"), concat!("Band ", $n, " Tilt"), -12.0, 12.0, 0.0),
            hertz(concat!("band", $n, "_tilt_freq"), concat!("Band ", $n, " Tilt Frequency"), 100.0, 10_000.0, 1_000.0),
        )*]
    };
}

/// Every band's controls.
const BAND_PARAMS: [ParamSpec; MAX_BANDS * BAND_FIELDS] = band_params!("1" "2" "3" "4" "5" "6");

/// ⛔ Every LFO's controls.
macro_rules! lfo_params {
    ($($n:literal)*) => {
        [$(
            ParamSpec::new(concat!("lfo", $n, "_rate"), concat!("LFO ", $n, " Rate"), Unit::Hertz, 0.02, 500.0, 1.0, Taper::Logarithmic, 2),
            ParamSpec::choice(concat!("lfo", $n, "_sync"), concat!("LFO ", $n, " Sync"), LFO_SYNCS, 0.0),
            ParamSpec::new(concat!("lfo", $n, "_steps"), concat!("LFO ", $n, " Steps"), Unit::Count, 1.0, 16.0, 16.0, Taper::Stepped, 0),
            percent(concat!("lfo", $n, "_smooth"), concat!("LFO ", $n, " Smooth"), 0.0, 100.0, 50.0),
            ParamSpec::choice(concat!("lfo", $n, "_curve"), concat!("LFO ", $n, " Curve"), LFO_CURVES, 3.0),
            ParamSpec::new(concat!("lfo", $n, "_phase"), concat!("LFO ", $n, " Phase"), Unit::Degrees, 0.0, 360.0, 0.0, Taper::Linear, 0),
            percent(concat!("lfo", $n, "_balance"), concat!("LFO ", $n, " Balance"), -100.0, 100.0, 0.0),
            ParamSpec::choice(concat!("lfo", $n, "_mode"), concat!("LFO ", $n, " Mode"), LFO_MODES, 0.0),
            ParamSpec::choice(concat!("lfo", $n, "_snap"), concat!("LFO ", $n, " Snap"), OFF_ON, 0.0),
            ParamSpec::new(concat!("lfo", $n, "_offset"), concat!("LFO ", $n, " Offset"), Unit::None, 0.5, 2.0, 1.0, Taper::Logarithmic, 2),
        )*]
    };
}

/// Every LFO's controls.
const LFO_PARAMS: [ParamSpec; LFOS * LFO_FIELDS] = lfo_params!("1" "2" "3" "4");

/// ⛔ Every envelope's controls.
macro_rules! envelope_params {
    ($($n:literal)*) => {
        [$(
            millis(concat!("env", $n, "_delay"), concat!("Envelope ", $n, " Delay"), 2_000.0, 0.0),
            millis(concat!("env", $n, "_attack"), concat!("Envelope ", $n, " Attack"), 5_000.0, 10.0),
            millis(concat!("env", $n, "_hold"), concat!("Envelope ", $n, " Hold"), 5_000.0, 0.0),
            millis(concat!("env", $n, "_decay"), concat!("Envelope ", $n, " Decay"), 5_000.0, 200.0),
            percent(concat!("env", $n, "_sustain"), concat!("Envelope ", $n, " Sustain"), 0.0, 100.0, 50.0),
            millis(concat!("env", $n, "_release"), concat!("Envelope ", $n, " Release"), 10_000.0, 300.0),
            ParamSpec::choice(concat!("env", $n, "_trigger"), concat!("Envelope ", $n, " Trigger"), ENVELOPE_TRIGGERS, 0.0),
            decibels(concat!("env", $n, "_threshold"), concat!("Envelope ", $n, " Threshold"), -80.0, 0.0, -30.0),
            percent(concat!("env", $n, "_curve"), concat!("Envelope ", $n, " Curve"), -100.0, 100.0, 0.0),
            decibels(concat!("env", $n, "_range"), concat!("Envelope ", $n, " Range"), 0.0, 48.0, 6.0),
        )*]
    };
}

/// Every envelope's controls.
const ENVELOPE_PARAMS: [ParamSpec; ENVELOPES * ENVELOPE_FIELDS] = envelope_params!("1" "2");

/// ⛔ Every follower's controls.
macro_rules! follower_params {
    ($($n:literal)*) => {
        [$(
            ParamSpec::new(concat!("follower", $n, "_attack"), concat!("Follower ", $n, " Attack"), Unit::Milliseconds, 0.1, 500.0, 10.0, Taper::Logarithmic, 1),
            ParamSpec::new(concat!("follower", $n, "_release"), concat!("Follower ", $n, " Release"), Unit::Milliseconds, 5.0, 5_000.0, 150.0, Taper::Logarithmic, 0),
            ParamSpec::choice(concat!("follower", $n, "_source"), concat!("Follower ", $n, " Source"), FOLLOWER_SOURCES, 0.0),
            ParamSpec::choice(concat!("follower", $n, "_mode"), concat!("Follower ", $n, " Mode"), FOLLOWER_MODES, 0.0),
            decibels(concat!("follower", $n, "_gain"), concat!("Follower ", $n, " Gain"), -24.0, 24.0, 0.0),
        )*]
    };
}

/// Every follower's controls.
const FOLLOWER_PARAMS: [ParamSpec; FOLLOWERS * FOLLOWER_FIELDS] = follower_params!("1" "2");

/// ⛔ Every MIDI source's controls.
macro_rules! midi_params {
    ($($n:literal)*) => {
        [$(
            ParamSpec::choice(concat!("midi", $n, "_kind"), concat!("MIDI ", $n, " Source"), MIDI_KINDS, 0.0),
            ParamSpec::new(concat!("midi", $n, "_controller"), concat!("MIDI ", $n, " Controller"), Unit::Count, 0.0, 127.0, 1.0, Taper::Stepped, 0),
            ParamSpec::choice(concat!("midi", $n, "_curve"), concat!("MIDI ", $n, " Curve"), MIDI_CURVES, 0.0),
        )*]
    };
}

/// Every MIDI source's controls.
const MIDI_PARAMS: [ParamSpec; MIDIS * MIDI_FIELDS] = midi_params!("1" "2");

/// ⛔ Every macro's controls.
macro_rules! macro_params {
    ($($n:literal)*) => {
        [$(
            percent(concat!("macro", $n), concat!("Macro ", $n), 0.0, 100.0, 0.0),
            ParamSpec::choice(concat!("macro", $n, "_polarity"), concat!("Macro ", $n, " Polarity"), POLARITIES, 0.0),
        )*]
    };
}

/// Every macro's controls.
const MACRO_PARAMS: [ParamSpec; MACROS * MACRO_FIELDS] = macro_params!("1" "2" "3" "4" "5" "6");

/// ⛔ Every matrix slot's controls.
macro_rules! slot_params {
    ($($n:literal)*) => {
        [$(
            ParamSpec::choice(concat!("mod", $n, "_source"), concat!("Mod ", $n, " Source"), SOURCES, 0.0),
            ParamSpec::choice(concat!("mod", $n, "_target"), concat!("Mod ", $n, " Target"), TARGETS, 0.0),
            percent(concat!("mod", $n, "_amount"), concat!("Mod ", $n, " Amount"), -100.0, 100.0, 0.0),
        )*]
    };
}

/// Every matrix slot's controls.
const SLOT_PARAMS: [ParamSpec; SLOTS * SLOT_FIELDS] = slot_params!(
    "1" "2" "3" "4" "5" "6" "7" "8" "9" "10" "11" "12" "13" "14" "15" "16" "17" "18" "19" "20"
    "21" "22" "23" "24" "25" "26" "27" "28" "29" "30" "31" "32" "33" "34" "35" "36" "37" "38"
    "39" "40" "41" "42" "43" "44" "45" "46" "47" "48" "49" "50"
);

/// Copy `group` into `out` from `at`, answering where it ended.
const fn copy_into(out: &mut [ParamSpec; COUNT], group: &[ParamSpec], at: usize) -> usize {
    let mut i = 0;
    while i < group.len() {
        out[at + i] = group[i];
        i += 1;
    }
    at + group.len()
}

/// Every group, joined in panel order.
const fn joined() -> [ParamSpec; COUNT] {
    let mut out = [CLASSIC_PARAMS[0]; COUNT];
    let mut at = copy_into(&mut out, &CLASSIC_PARAMS, 0);
    at = copy_into(&mut out, &GLOBAL_PARAMS, at);
    at = copy_into(&mut out, &BAND_PARAMS, at);
    at = copy_into(&mut out, &LFO_PARAMS, at);
    at = copy_into(&mut out, &ENVELOPE_PARAMS, at);
    at = copy_into(&mut out, &FOLLOWER_PARAMS, at);
    at = copy_into(&mut out, &MIDI_PARAMS, at);
    at = copy_into(&mut out, &MACRO_PARAMS, at);
    let end = copy_into(&mut out, &SLOT_PARAMS, at);
    assert!(end == COUNT, "the groups do not add up to COUNT");
    out
}

/// ⛔ **Every control, in panel order** — what the registry's spec carries.
pub(crate) const PARAMS: &[ParamSpec] = &joined();

/// ⛔ **The one place a file goes**: the convolution stage's own impulse (an audio file up to a
/// second long — the reference's limit). ⚠ Its id is stable for ever.
pub(crate) const SAMPLE_SLOTS: &[crate::sample::SampleSlot] =
    &[crate::sample::SampleSlot::new("impulse", "Impulse File")];
