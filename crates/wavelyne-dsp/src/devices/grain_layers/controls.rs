//! ⛔ **`Wavelyne Grain Layers`' controls, in panel order** — TASK-464 (Freally Stratum's
//! plan, Part A: FR-001, FR-003–FR-015, FR-020, FR-022).
//!
//! ▶ **Every number a producer moves is a control**, so every one is automated, carried by a
//! recipe line and reachable by the modulation matrix's targets like any knob. The eight
//! layers, four LFOs, two envelopes and sixteen matrix slots are each one shape repeated, so
//! each group is written once as a macro over its numbers and the indices below are computed
//! from the same counts — ⛔ `the_indices_name_the_controls_they_say` holds the two together.
//!
//! ⚠ **199 controls**, under the project's `MAX_DEVICE_PARAMS` (256).

use crate::device::{ParamSpec, Taper, Unit};

/// How many layers the column holds.
pub const LAYERS: usize = 8;
/// How many LFOs.
pub const LFOS: usize = 4;
/// How many modulation envelopes.
pub const ENVELOPES: usize = 2;
/// How many matrix slots.
pub const SLOTS: usize = 16;

// ── The whole device's controls ────────────────────────────────────────────────

/// Where the drill bit is, top (0 %) to bottom (100 %).
pub const DRILL: usize = 0;
/// The kernel's shape.
pub const KERNEL: usize = 1;
/// How far the kernel reaches, as a share of the column.
pub const KERNEL_WIDTH: usize = 2;
/// How the weights are normalised.
pub const NORMALISE: usize = 3;
/// What a layer's weight scales: its grains' amplitude, their density, or both.
pub const WEIGHT_TO: usize = 4;
/// How much erosion wears the column.
pub const EROSION: usize = 5;
/// How long full erosion takes to wear the whole column, Free or Per Note.
pub const EROSION_TIME: usize = 6;
/// The same, in bars, when synced.
pub const EROSION_BARS: usize = 7;
/// Erosion's clock: Free, Sync or Per Note.
pub const EROSION_CLOCK: usize = 8;
/// The drill's offset into deeper layers.
pub const UPLIFT: usize = 9;
/// How fast uplift drifts, per second.
pub const UPLIFT_RATE: usize = 10;
/// How far the column is folded.
pub const FOLD: usize = 11;
/// How many turns the fold makes.
pub const FOLD_COUNT: usize = 12;
/// Where the fault cuts the column.
pub const FAULT: usize = 13;
/// How far the column below the fault is thrown.
pub const THROW: usize = 14;
/// The unconformity's sharpness: a soft crossfade to a hard step.
pub const SHARPNESS: usize = 15;
/// How long a layer's grains take to fade when the drill leaves it.
pub const CROSSFADE: usize = 16;
/// Whether crossing to another layer cracks.
pub const CRACK: usize = 17;
/// How fast the scan pointer moves through each layer.
pub const SCAN_SPEED: usize = 18;
/// Which window every grain wears.
pub const WINDOW: usize = 19;
/// The interpolation tier: Draft, Normal or High.
pub const QUALITY: usize = 20;
/// How many notes sound at once.
pub const VOICES: usize = 21;
/// Which note gives way when there are more.
pub const VOICE_STEAL: usize = 22;
/// The most grains sounding at once, across every voice and layer.
pub const GRAIN_CAP: usize = 23;
/// The key every layer plays at its own pitch.
pub const ROOT_KEY: usize = 24;
/// How far velocity moves the drill.
pub const VELOCITY_TO_DRILL: usize = 25;
/// How far a note's slide moves the drill.
pub const SLIDE_TO_DRILL: usize = 26;
/// Where a note's pressure goes.
pub const PRESSURE_TO: usize = 27;
/// How far it moves it.
pub const PRESSURE_DEPTH: usize = 28;
/// The amplitude envelope's attack.
pub const ATTACK: usize = 29;
/// Its decay.
pub const DECAY: usize = 30;
/// Its sustain.
pub const SUSTAIN: usize = 31;
/// Its release.
pub const RELEASE: usize = 32;
/// This device's own seed.
pub const SEED: usize = 33;
/// Output.
pub const LEVEL: usize = 34;

/// How many of the whole device's controls there are.
pub const GLOBALS: usize = LEVEL + 1;

// ── One layer's controls, at `layer(n, FIELD)` ─────────────────────────────────

/// A layer's level.
pub const L_LEVEL: usize = 0;
/// Its pan.
pub const L_PAN: usize = 1;
/// Its thickness in the column.
pub const L_THICKNESS: usize = 2;
/// Where its region starts in its sample.
pub const L_START: usize = 3;
/// Where its region ends.
pub const L_END: usize = 4;
/// How long its grains are.
pub const L_SIZE: usize = 5;
/// How many start a second.
pub const L_DENSITY: usize = 6;
/// How far their spacing wanders.
pub const L_JITTER: usize = 7;
/// How far their start scatters through the region.
pub const L_SPRAY: usize = 8;
/// Its transposition.
pub const L_PITCH: usize = 9;
/// How many of its grains play backwards.
pub const L_REVERSE: usize = 10;
/// How hard it is to wear away.
pub const L_HARDNESS: usize = 11;
/// How many controls a layer has.
pub const LAYER_FIELDS: usize = L_HARDNESS + 1;
/// Where the first layer's controls start.
pub const LAYER_BASE: usize = GLOBALS;

/// ⛔ **Layer `layer`'s control `field`.**
#[must_use]
pub const fn layer(layer: usize, field: usize) -> usize {
    LAYER_BASE + layer * LAYER_FIELDS + field
}

// ── The LFOs, at `lfo(n, FIELD)` ───────────────────────────────────────────────

/// An LFO's shape.
pub const LFO_SHAPE: usize = 0;
/// Its rate, free.
pub const LFO_RATE: usize = 1;
/// Its rate, synced — or Free.
pub const LFO_SYNC: usize = 2;
/// How many controls an LFO has.
pub const LFO_FIELDS: usize = LFO_SYNC + 1;
/// Where the first LFO's controls start.
pub const LFO_BASE: usize = LAYER_BASE + LAYERS * LAYER_FIELDS;

/// ⛔ **LFO `lfo`'s control `field`.**
#[must_use]
pub const fn lfo(lfo: usize, field: usize) -> usize {
    LFO_BASE + lfo * LFO_FIELDS + field
}

// ── The envelopes, at `envelope(n, FIELD)` ─────────────────────────────────────

/// An envelope's attack.
pub const E_ATTACK: usize = 0;
/// Its decay.
pub const E_DECAY: usize = 1;
/// Its sustain.
pub const E_SUSTAIN: usize = 2;
/// Its release.
pub const E_RELEASE: usize = 3;
/// How many controls an envelope has.
pub const ENVELOPE_FIELDS: usize = E_RELEASE + 1;
/// Where the first envelope's controls start.
pub const ENVELOPE_BASE: usize = LFO_BASE + LFOS * LFO_FIELDS;

/// ⛔ **Envelope `envelope`'s control `field`.**
#[must_use]
pub const fn envelope(envelope: usize, field: usize) -> usize {
    ENVELOPE_BASE + envelope * ENVELOPE_FIELDS + field
}

// ── The matrix, at `slot(n, FIELD)` ────────────────────────────────────────────

/// A slot's source.
pub const M_SOURCE: usize = 0;
/// Its target.
pub const M_TARGET: usize = 1;
/// How much, bipolar.
pub const M_AMOUNT: usize = 2;
/// How many controls a slot has.
pub const SLOT_FIELDS: usize = M_AMOUNT + 1;
/// Where the first slot's controls start.
pub const SLOT_BASE: usize = ENVELOPE_BASE + ENVELOPES * ENVELOPE_FIELDS;

/// ⛔ **Matrix slot `slot`'s control `field`.**
#[must_use]
pub const fn slot(slot: usize, field: usize) -> usize {
    SLOT_BASE + slot * SLOT_FIELDS + field
}

/// ⛔ **How many controls the device has.**
pub const COUNT: usize = SLOT_BASE + SLOTS * SLOT_FIELDS;

// ── The choices ────────────────────────────────────────────────────────────────

/// The kernel's shapes, in [`super::strata::Kernel`]'s order.
pub const KERNELS: &[&str] = &["Gaussian", "Raised Cosine", "Triangular", "Flat-Top"];
/// The normalisations, in [`super::strata::Normalise`]'s order.
pub const NORMALISATIONS: &[&str] = &["Equal Power", "Equal Amplitude", "None"];
/// What a weight scales.
pub const WEIGHTS_TO: &[&str] = &["Amplitude", "Density", "Both"];
/// Erosion's clocks.
pub const CLOCKS: &[&str] = &["Free", "Sync", "Per Note"];
/// The windows, in [`super::grain::Shape`]'s order.
pub const WINDOWS: &[&str] = &["Hann", "Tukey", "Gaussian", "Trapezoid", "Exponential"];
/// The interpolation tiers.
pub const QUALITIES: &[&str] = &["Draft", "Normal", "High"];
/// Which voice gives way.
pub const STEALS: &[&str] = &["Oldest", "Quietest", "Released First"];
/// Where pressure goes. ⚠ "Off" first: `Params::on`'s rule.
pub const PRESSURE_TARGETS: &[&str] = &[
    "Off",
    "Drill",
    "Erosion",
    "Level",
    "Grain Size",
    "Density",
    "Spray",
];
/// An LFO's shapes.
pub const LFO_SHAPES: &[&str] = &[
    "Sine",
    "Triangle",
    "Saw",
    "Square",
    "Gliding Random",
    "Sample and Hold",
];
/// An LFO's synced lengths — or Free, which reads its Rate.
pub const LFO_SYNCS: &[&str] = &[
    "Free", "4 bars", "2 bars", "1 bar", "1/2", "1/4", "1/8", "1/16",
];
/// Each synced length, in beats (quarter notes), by [`LFO_SYNCS`]' index. ⚠ 0 is Free.
pub const LFO_SYNC_BEATS: [f64; 8] = [0.0, 16.0, 8.0, 4.0, 2.0, 1.0, 0.5, 0.25];
/// The matrix's sources, in [`super::Source`]'s order. ⚠ "Off" first.
pub const SOURCES: &[&str] = &[
    "Off",
    "LFO 1",
    "LFO 2",
    "LFO 3",
    "LFO 4",
    "Envelope 1",
    "Envelope 2",
    "Velocity",
    "Key",
    "Mod Wheel",
    "Pressure",
    "Slide",
    "Random",
];
/// The matrix's targets, in [`super::Target`]'s order.
pub const TARGETS: &[&str] = &[
    "Drill",
    "Kernel Width",
    "Erosion",
    "Uplift",
    "Fold",
    "Throw",
    "Sharpness",
    "Scan Speed",
    "Pitch",
    "Grain Size",
    "Density",
    "Spray",
    "Jitter",
    "Pan",
    "Level",
];

/// A percentage control.
const fn percent(
    id: &'static str,
    name: &'static str,
    min: f64,
    max: f64,
    default: f64,
) -> ParamSpec {
    ParamSpec::new(id, name, Unit::Percent, min, max, default, Taper::Linear, 0)
}

/// A time in milliseconds, `0 ..= max`.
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

/// The whole device's controls.
const GLOBAL_PARAMS: [ParamSpec; GLOBALS] = [
    percent("drill", "Drill", 0.0, 100.0, 25.0),
    ParamSpec::choice("kernel", "Kernel", KERNELS, 0.0),
    ParamSpec::new(
        "kernel_width",
        "Kernel Width",
        Unit::Percent,
        2.0,
        100.0,
        15.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("normalise", "Normalise", NORMALISATIONS, 0.0),
    ParamSpec::choice("weight_to", "Weight To", WEIGHTS_TO, 2.0),
    percent("erosion", "Erosion", 0.0, 100.0, 0.0),
    ParamSpec::new(
        "erosion_time",
        "Erosion Time",
        Unit::Seconds,
        1.0,
        600.0,
        60.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "erosion_bars",
        "Erosion Bars",
        Unit::Count,
        1.0,
        256.0,
        16.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("erosion_clock", "Erosion Clock", CLOCKS, 0.0),
    percent("uplift", "Uplift", -100.0, 100.0, 0.0),
    ParamSpec::new(
        "uplift_rate",
        "Uplift Rate",
        Unit::Percent,
        -10.0,
        10.0,
        0.0,
        Taper::Linear,
        1,
    ),
    percent("fold", "Fold", 0.0, 100.0, 0.0),
    ParamSpec::new(
        "fold_count",
        "Fold Count",
        Unit::Count,
        1.0,
        4.0,
        1.0,
        Taper::Stepped,
        0,
    ),
    percent("fault", "Fault", 0.0, 100.0, 50.0),
    percent("throw", "Throw", -100.0, 100.0, 0.0),
    percent("sharpness", "Sharpness", 0.0, 100.0, 0.0),
    ParamSpec::new(
        "crossfade",
        "Crossfade",
        Unit::Milliseconds,
        0.0,
        100.0,
        20.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("crack", "Crack", &["Off", "On"], 0.0),
    ParamSpec::new(
        "scan_speed",
        "Scan Speed",
        Unit::None,
        -4.0,
        4.0,
        1.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice("window", "Window", WINDOWS, 0.0),
    ParamSpec::choice("quality", "Quality", QUALITIES, 1.0),
    ParamSpec::new(
        "voices",
        "Voices",
        Unit::Count,
        1.0,
        16.0,
        16.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("voice_steal", "Voice Steal", STEALS, 2.0),
    ParamSpec::new(
        "grain_cap",
        "Grain Cap",
        Unit::Count,
        16.0,
        64.0,
        48.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "root_key",
        "Root Key",
        Unit::None,
        0.0,
        127.0,
        60.0,
        Taper::Stepped,
        0,
    ),
    percent("velocity_to_drill", "Velocity To Drill", -100.0, 100.0, 0.0),
    percent("slide_to_drill", "Slide To Drill", -100.0, 100.0, 50.0),
    ParamSpec::choice("pressure_to", "Pressure To", PRESSURE_TARGETS, 0.0),
    percent("pressure_depth", "Pressure Depth", 0.0, 100.0, 50.0),
    millis("attack", "Attack", 5_000.0, 10.0),
    millis("decay", "Decay", 5_000.0, 300.0),
    percent("sustain", "Sustain", 0.0, 100.0, 100.0),
    millis("release", "Release", 10_000.0, 600.0),
    ParamSpec::new(
        "seed",
        "Seed",
        Unit::Count,
        0.0,
        9_999.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "level",
        "Level",
        Unit::Decibels,
        -24.0,
        6.0,
        -6.0,
        Taper::Linear,
        1,
    ),
];

/// ⛔ Every layer's controls, layer by layer.
macro_rules! layer_params {
    ($($n:literal)*) => {
        [$(
            ParamSpec::new(concat!("layer", $n, "_level"), concat!("Layer ", $n, " Level"), Unit::Decibels, -60.0, 12.0, 0.0, Taper::Linear, 1),
            percent(concat!("layer", $n, "_pan"), concat!("Layer ", $n, " Pan"), -100.0, 100.0, 0.0),
            ParamSpec::new(concat!("layer", $n, "_thickness"), concat!("Layer ", $n, " Thickness"), Unit::None, 0.1, 4.0, 1.0, Taper::Logarithmic, 2),
            percent(concat!("layer", $n, "_start"), concat!("Layer ", $n, " Start"), 0.0, 100.0, 0.0),
            percent(concat!("layer", $n, "_end"), concat!("Layer ", $n, " End"), 0.0, 100.0, 100.0),
            ParamSpec::new(concat!("layer", $n, "_size"), concat!("Layer ", $n, " Grain Size"), Unit::Milliseconds, 5.0, 2_000.0, 80.0, Taper::Logarithmic, 0),
            ParamSpec::new(concat!("layer", $n, "_density"), concat!("Layer ", $n, " Density"), Unit::Hertz, 0.5, 400.0, 24.0, Taper::Logarithmic, 1),
            percent(concat!("layer", $n, "_jitter"), concat!("Layer ", $n, " Jitter"), 0.0, 100.0, 20.0),
            percent(concat!("layer", $n, "_spray"), concat!("Layer ", $n, " Spray"), 0.0, 100.0, 10.0),
            ParamSpec::new(concat!("layer", $n, "_pitch"), concat!("Layer ", $n, " Pitch"), Unit::Semitones, -24.0, 24.0, 0.0, Taper::Linear, 1),
            percent(concat!("layer", $n, "_reverse"), concat!("Layer ", $n, " Reverse"), 0.0, 100.0, 0.0),
            ParamSpec::new(concat!("layer", $n, "_hardness"), concat!("Layer ", $n, " Hardness"), Unit::None, 0.1, 4.0, 1.0, Taper::Logarithmic, 2),
        )*]
    };
}

/// Every layer's controls.
const LAYER_PARAMS: [ParamSpec; LAYERS * LAYER_FIELDS] =
    layer_params!("1" "2" "3" "4" "5" "6" "7" "8");

/// ⛔ Every LFO's controls.
macro_rules! lfo_params {
    ($($n:literal)*) => {
        [$(
            ParamSpec::choice(concat!("lfo", $n, "_shape"), concat!("LFO ", $n, " Shape"), LFO_SHAPES, 0.0),
            ParamSpec::new(concat!("lfo", $n, "_rate"), concat!("LFO ", $n, " Rate"), Unit::Hertz, 0.01, 40.0, 0.5, Taper::Logarithmic, 2),
            ParamSpec::choice(concat!("lfo", $n, "_sync"), concat!("LFO ", $n, " Sync"), LFO_SYNCS, 0.0),
        )*]
    };
}

/// Every LFO's controls.
const LFO_PARAMS: [ParamSpec; LFOS * LFO_FIELDS] = lfo_params!("1" "2" "3" "4");

/// ⛔ Every envelope's controls.
macro_rules! envelope_params {
    ($($n:literal)*) => {
        [$(
            millis(concat!("env", $n, "_attack"), concat!("Envelope ", $n, " Attack"), 5_000.0, 200.0),
            millis(concat!("env", $n, "_decay"), concat!("Envelope ", $n, " Decay"), 5_000.0, 800.0),
            percent(concat!("env", $n, "_sustain"), concat!("Envelope ", $n, " Sustain"), 0.0, 100.0, 50.0),
            millis(concat!("env", $n, "_release"), concat!("Envelope ", $n, " Release"), 10_000.0, 800.0),
        )*]
    };
}

/// Every envelope's controls.
const ENVELOPE_PARAMS: [ParamSpec; ENVELOPES * ENVELOPE_FIELDS] = envelope_params!("1" "2");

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
const SLOT_PARAMS: [ParamSpec; SLOTS * SLOT_FIELDS] =
    slot_params!("1" "2" "3" "4" "5" "6" "7" "8" "9" "10" "11" "12" "13" "14" "15" "16");

/// The four groups, joined in panel order.
const fn joined() -> [ParamSpec; COUNT] {
    let mut out = [GLOBAL_PARAMS[0]; COUNT];
    let mut at = 0;
    let mut i = 0;
    while i < GLOBAL_PARAMS.len() {
        out[at] = GLOBAL_PARAMS[i];
        at += 1;
        i += 1;
    }
    i = 0;
    while i < LAYER_PARAMS.len() {
        out[at] = LAYER_PARAMS[i];
        at += 1;
        i += 1;
    }
    i = 0;
    while i < LFO_PARAMS.len() {
        out[at] = LFO_PARAMS[i];
        at += 1;
        i += 1;
    }
    i = 0;
    while i < ENVELOPE_PARAMS.len() {
        out[at] = ENVELOPE_PARAMS[i];
        at += 1;
        i += 1;
    }
    i = 0;
    while i < SLOT_PARAMS.len() {
        out[at] = SLOT_PARAMS[i];
        at += 1;
        i += 1;
    }
    out
}

/// ⛔ **Every control, in panel order** — what the registry's spec carries.
pub const PARAMS: &[ParamSpec] = &joined();

/// ⛔ **The eight places a file goes**, top to bottom. ⚠ Their ids are stable for ever: a
/// project stores each layer's file under one.
pub const SAMPLE_SLOTS: &[crate::sample::SampleSlot] = &[
    crate::sample::SampleSlot::new("layer1", "Layer 1"),
    crate::sample::SampleSlot::new("layer2", "Layer 2"),
    crate::sample::SampleSlot::new("layer3", "Layer 3"),
    crate::sample::SampleSlot::new("layer4", "Layer 4"),
    crate::sample::SampleSlot::new("layer5", "Layer 5"),
    crate::sample::SampleSlot::new("layer6", "Layer 6"),
    crate::sample::SampleSlot::new("layer7", "Layer 7"),
    crate::sample::SampleSlot::new("layer8", "Layer 8"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_indices_name_the_controls_they_say() {
        // ⛔ The DSP reads every control by index; a reordered table would point the drill at
        // the kernel. Every group's first and last, and every whole-device control, by id.
        assert_eq!(PARAMS.len(), COUNT);
        assert_eq!(COUNT, 199);
        for (index, id) in [
            (DRILL, "drill"),
            (KERNEL, "kernel"),
            (KERNEL_WIDTH, "kernel_width"),
            (NORMALISE, "normalise"),
            (WEIGHT_TO, "weight_to"),
            (EROSION, "erosion"),
            (EROSION_TIME, "erosion_time"),
            (EROSION_BARS, "erosion_bars"),
            (EROSION_CLOCK, "erosion_clock"),
            (UPLIFT, "uplift"),
            (UPLIFT_RATE, "uplift_rate"),
            (FOLD, "fold"),
            (FOLD_COUNT, "fold_count"),
            (FAULT, "fault"),
            (THROW, "throw"),
            (SHARPNESS, "sharpness"),
            (CROSSFADE, "crossfade"),
            (CRACK, "crack"),
            (SCAN_SPEED, "scan_speed"),
            (WINDOW, "window"),
            (QUALITY, "quality"),
            (VOICES, "voices"),
            (VOICE_STEAL, "voice_steal"),
            (GRAIN_CAP, "grain_cap"),
            (ROOT_KEY, "root_key"),
            (VELOCITY_TO_DRILL, "velocity_to_drill"),
            (SLIDE_TO_DRILL, "slide_to_drill"),
            (PRESSURE_TO, "pressure_to"),
            (PRESSURE_DEPTH, "pressure_depth"),
            (ATTACK, "attack"),
            (DECAY, "decay"),
            (SUSTAIN, "sustain"),
            (RELEASE, "release"),
            (SEED, "seed"),
            (LEVEL, "level"),
            (layer(0, L_LEVEL), "layer1_level"),
            (layer(0, L_HARDNESS), "layer1_hardness"),
            (layer(3, L_DENSITY), "layer4_density"),
            (layer(7, L_HARDNESS), "layer8_hardness"),
            (lfo(0, LFO_SHAPE), "lfo1_shape"),
            (lfo(3, LFO_SYNC), "lfo4_sync"),
            (envelope(0, E_ATTACK), "env1_attack"),
            (envelope(1, E_RELEASE), "env2_release"),
            (slot(0, M_SOURCE), "mod1_source"),
            (slot(15, M_AMOUNT), "mod16_amount"),
        ] {
            assert_eq!(PARAMS[index].id, id, "index {index}");
        }
        // ⚠ No two controls share an id: a recipe and a project store them by position, but a
        // panel test finds them by id.
        let mut ids: Vec<&str> = PARAMS.iter().map(|param| param.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), COUNT);
    }

    #[test]
    fn every_choice_list_matches_what_reads_it() {
        assert_eq!(LFO_SYNCS.len(), LFO_SYNC_BEATS.len());
        assert_eq!(super::super::strata::KERNELS, KERNELS.len());
        assert_eq!(SOURCES.len(), super::super::Source::COUNT);
        assert_eq!(TARGETS.len(), super::super::Target::COUNT);
        assert_eq!(WINDOWS.len(), super::super::grain::SHAPES);
    }
}
