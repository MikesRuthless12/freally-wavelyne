//! ⛔ **The roster — all 75 stock devices, counted the way the spec counts
//! them**, and the one place `DeviceKind::Stock { type_id }` resolves through.
//!
//! ▶ **`build-stock-plugins-prompts.md` § 1 states the count in public**, and
//! § 5 gate 11 asserts it here rather than in a README that would drift:
//! *"A count in a README that drifts from the code is exactly the failure
//! `build-prompts-guide.md` records about the 132,192 preset claim."*
//!
//! ## ⛔ 75 is the ROSTER. [`implemented_count`] is the honest number.
//!
//! Four times in three phases this project has shipped a mechanism that was
//! correct with nothing calling it, and every time the suite was green. A
//! roster of 75 names with no way to say which ones make a sound would be the
//! fifth, so [`crate::device::Status`] is a field and not a comment:
//!
//! - **`Built`** — its DSP exists, its gates run, and [`build`] returns one.
//! - **`Declared`** — its slot, name, domain and category are fixed and its DSP
//!   is not written. ⛔ [`build`] returns `None`, and it carries **no
//!   parameters at all**, because a control list without the DSP that gives its
//!   numbers meaning is a set of invented ranges that would look authoritative
//!   and be guesses. The spec's Controls column is the source when it is built.
//!
//! ⛔ **The README, the CHANGELOG and the docs site quote
//! [`implemented_count`], never [`ALL`]`.len()`.** `tests/roster.rs` asserts
//! both numbers and asserts they are reported separately.
//!
//! ## ▶ Six stereo devices were BLOCKED, and none of them is any more
//!
//! `Wavelyne Utility`, `Wavelyne Reverb`, `Wavelyne Plate`, `Wavelyne Spring`, `Wavelyne Chorus` and `Wavelyne Room` are stereo devices,
//! and the render graph used to have no stereo node: every node held one buffer
//! and the pan law was applied once, at the master. Running two independent mono
//! instances would have given a widener that cannot widen and a correlation
//! meter stuck at 1.0, so they waited rather than shipping as something that
//! looked like them.
//!
//! ⛔ **Phase 7's stereo pass removed that, five of the six are built, and the
//! test that pinned them has been deleted.** `Wavelyne Room` is `Declared` for the same
//! reason as every other unwritten device — nobody has written it — and no
//! comment anywhere should still say otherwise. ⚠ A blocker that is gone and a
//! note that still names it is how a roster starts lying about itself, which is
//! what [`Status`] exists to prevent.
//! See [`crate::device::CHANNELS`] and [`crate::device::Block`].

// ⛔ **Every entry in `ALL` declares a face** — TASK-101. See `crate::face`.
use crate::device::{
    Audition, Category, DeviceSpec, Domain, ParamSpec, Status, StockDevice, Taper, Unit,
};
use crate::devices::mod_matrix::{self, Target};
use crate::face::{Face, Visual};
use crate::sample::SampleSlot;

/// ⛔ **The shapes every `Wavelyne EQ` band offers**, in its selector's order (TASK-621). ⛔ The
/// first six are the six bands 1–4 always had, at the indices they always had, so a saved project's
/// shape still names its shape; the four after them were appended.
const EQ_SHAPES: &[&str] = &[
    "Low cut",
    "Low shelf",
    "Bell",
    "High shelf",
    "High cut",
    "Notch",
    "Band pass",
    "Tilt shelf",
    "Flat tilt",
    "All pass",
];

/// ⛔⛔ **`Wavelyne EQ`'s controls, built from three lists** — TASK-621's 24 bands.
///
/// ⛔ A project stores a stock device's controls by POSITION, so the list grows only at its end:
/// - `old`: the eighteen it always had, unchanged — bands 1–4 (shape, frequency, gain, Q), then
///   Auto Gain and Output Trim;
/// - `more`: bands 5–24's shape, frequency, gain and Q (each band's number and its default
///   frequency);
/// - `every`: sixteen more for EVERY band, 1–24 (each band's number and whether it starts on —
///   bands 1–4 do, as they always sounded; 5–24 start off);
/// - `globals`: the device-wide controls after them.
///
/// ⚠ A macro because twenty-four bands of the same sixteen controls written out by hand are 384
/// chances for one range to drift from its siblings. The ids are `<field><band>`, stable for ever.
/// The indices are `devices::eq`'s (`eq_device.rs`), held by a test.
macro_rules! eq_params {
    (
        old: [$($old:expr),* $(,)?],
        more: [$(($n:literal, $freq:literal)),* $(,)?],
        every: [$(($m:literal, $on:literal)),* $(,)?],
        globals: [$($global:expr),* $(,)?] $(,)?
    ) => {
        &[
            $($old,)*
            $(
                ParamSpec::choice(concat!("shape", $n), concat!("Band ", $n, " Shape"), EQ_SHAPES, 2.0),
                ParamSpec::new(
                    concat!("freq", $n),
                    concat!("Band ", $n, " Frequency"),
                    Unit::Hertz,
                    20.0,
                    20000.0,
                    $freq,
                    Taper::Logarithmic,
                    0,
                ),
                ParamSpec::new(
                    concat!("gain", $n),
                    concat!("Band ", $n, " Gain"),
                    Unit::Decibels,
                    -24.0,
                    24.0,
                    0.0,
                    Taper::Linear,
                    1,
                ),
                ParamSpec::new(
                    concat!("q", $n),
                    concat!("Band ", $n, " Q"),
                    Unit::None,
                    0.1,
                    18.0,
                    1.0,
                    Taper::Logarithmic,
                    2,
                ),
            )*
            $(
                ParamSpec::choice(concat!("on", $m), concat!("Band ", $m, " On"), &["Off", "On"], $on),
                ParamSpec::new(
                    concat!("slope", $m),
                    concat!("Band ", $m, " Slope"),
                    Unit::None,
                    0.0,
                    96.0,
                    12.0,
                    Taper::Linear,
                    1,
                ),
                ParamSpec::choice(
                    concat!("brickwall", $m),
                    concat!("Band ", $m, " Brickwall"),
                    &["Off", "On"],
                    0.0,
                ),
                ParamSpec::choice(
                    concat!("place", $m),
                    concat!("Band ", $m, " Placement"),
                    &["Stereo", "Left", "Right", "Mid", "Side"],
                    0.0,
                ),
                ParamSpec::choice(
                    concat!("dynamics", $m),
                    concat!("Band ", $m, " Dynamics"),
                    &["Off", "Dynamic", "Spectral"],
                    0.0,
                ),
                ParamSpec::new(
                    concat!("threshold", $m),
                    concat!("Band ", $m, " Threshold"),
                    Unit::Decibels,
                    -80.0,
                    0.0,
                    -24.0,
                    Taper::Linear,
                    1,
                ),
                ParamSpec::new(
                    concat!("range", $m),
                    concat!("Band ", $m, " Range"),
                    Unit::Decibels,
                    -30.0,
                    30.0,
                    -6.0,
                    Taper::Linear,
                    1,
                ),
                ParamSpec::new(
                    concat!("ratio", $m),
                    concat!("Band ", $m, " Ratio"),
                    Unit::Ratio,
                    1.0,
                    100.0,
                    4.0,
                    Taper::Logarithmic,
                    1,
                ),
                ParamSpec::new(
                    concat!("attack", $m),
                    concat!("Band ", $m, " Attack"),
                    Unit::Milliseconds,
                    0.1,
                    500.0,
                    10.0,
                    Taper::Logarithmic,
                    1,
                ),
                ParamSpec::new(
                    concat!("release", $m),
                    concat!("Band ", $m, " Release"),
                    Unit::Milliseconds,
                    5.0,
                    5000.0,
                    150.0,
                    Taper::Logarithmic,
                    0,
                ),
                ParamSpec::choice(
                    concat!("auto_threshold", $m),
                    concat!("Band ", $m, " Auto Threshold"),
                    &["Off", "On"],
                    0.0,
                ),
                ParamSpec::choice(
                    concat!("trigger", $m),
                    concat!("Band ", $m, " Trigger"),
                    &["Above", "Below"],
                    0.0,
                ),
                ParamSpec::choice(
                    concat!("key", $m),
                    concat!("Band ", $m, " Key"),
                    &["Input", "External", "Opposite side"],
                    0.0,
                ),
                ParamSpec::choice(
                    concat!("detector", $m),
                    concat!("Band ", $m, " Detector"),
                    &["Band", "Wide", "Free"],
                    0.0,
                ),
                ParamSpec::new(
                    concat!("key_low", $m),
                    concat!("Band ", $m, " Key Low"),
                    Unit::Hertz,
                    20.0,
                    20000.0,
                    20.0,
                    Taper::Logarithmic,
                    0,
                ),
                ParamSpec::new(
                    concat!("key_high", $m),
                    concat!("Band ", $m, " Key High"),
                    Unit::Hertz,
                    20.0,
                    20000.0,
                    20000.0,
                    Taper::Logarithmic,
                    0,
                ),
            )*
            $($global,)*
        ]
    };
}

/// `Wavelyne EQ`'s controls, in panel order — see [`eq_params`].
const EQ_PARAMS: &[ParamSpec] = eq_params!(
    old: [
        ParamSpec::choice("shape1", "Band 1 Shape", EQ_SHAPES, 1.0),
        ParamSpec::new(
            "freq1",
            "Band 1 Frequency",
            Unit::Hertz,
            20.0,
            20000.0,
            80.0,
            Taper::Logarithmic,
            0,
        ),
        ParamSpec::new(
            "gain1",
            "Band 1 Gain",
            Unit::Decibels,
            -24.0,
            24.0,
            0.0,
            Taper::Linear,
            1,
        ),
        ParamSpec::new(
            "q1",
            "Band 1 Q",
            Unit::None,
            0.1,
            18.0,
            0.707,
            Taper::Logarithmic,
            2,
        ),
        ParamSpec::choice("shape2", "Band 2 Shape", EQ_SHAPES, 2.0),
        ParamSpec::new(
            "freq2",
            "Band 2 Frequency",
            Unit::Hertz,
            20.0,
            20000.0,
            400.0,
            Taper::Logarithmic,
            0,
        ),
        ParamSpec::new(
            "gain2",
            "Band 2 Gain",
            Unit::Decibels,
            -24.0,
            24.0,
            0.0,
            Taper::Linear,
            1,
        ),
        ParamSpec::new(
            "q2",
            "Band 2 Q",
            Unit::None,
            0.1,
            18.0,
            0.707,
            Taper::Logarithmic,
            2,
        ),
        ParamSpec::choice("shape3", "Band 3 Shape", EQ_SHAPES, 2.0),
        ParamSpec::new(
            "freq3",
            "Band 3 Frequency",
            Unit::Hertz,
            20.0,
            20000.0,
            1600.0,
            Taper::Logarithmic,
            0,
        ),
        ParamSpec::new(
            "gain3",
            "Band 3 Gain",
            Unit::Decibels,
            -24.0,
            24.0,
            0.0,
            Taper::Linear,
            1,
        ),
        ParamSpec::new(
            "q3",
            "Band 3 Q",
            Unit::None,
            0.1,
            18.0,
            0.707,
            Taper::Logarithmic,
            2,
        ),
        ParamSpec::choice("shape4", "Band 4 Shape", EQ_SHAPES, 3.0),
        ParamSpec::new(
            "freq4",
            "Band 4 Frequency",
            Unit::Hertz,
            20.0,
            20000.0,
            8000.0,
            Taper::Logarithmic,
            0,
        ),
        ParamSpec::new(
            "gain4",
            "Band 4 Gain",
            Unit::Decibels,
            -24.0,
            24.0,
            0.0,
            Taper::Linear,
            1,
        ),
        ParamSpec::new(
            "q4",
            "Band 4 Q",
            Unit::None,
            0.1,
            18.0,
            0.707,
            Taper::Logarithmic,
            2,
        ),
        ParamSpec::choice("auto_gain", "Auto Gain", &["Off", "On"], 0.0),
        ParamSpec::new(
            "output",
            "Output Trim",
            Unit::Decibels,
            -24.0,
            24.0,
            0.0,
            Taper::Linear,
            1,
        ),
    ],
    more: [
        (5, 30.0),
        (6, 42.0),
        (7, 58.0),
        (8, 81.0),
        (9, 115.0),
        (10, 155.0),
        (11, 220.0),
        (12, 305.0),
        (13, 420.0),
        (14, 585.0),
        (15, 815.0),
        (16, 1150.0),
        (17, 1600.0),
        (18, 2200.0),
        (19, 3050.0),
        (20, 4250.0),
        (21, 5950.0),
        (22, 8250.0),
        (23, 11500.0),
        (24, 16000.0),
    ],
    every: [
        (1, 1.0),
        (2, 1.0),
        (3, 1.0),
        (4, 1.0),
        (5, 0.0),
        (6, 0.0),
        (7, 0.0),
        (8, 0.0),
        (9, 0.0),
        (10, 0.0),
        (11, 0.0),
        (12, 0.0),
        (13, 0.0),
        (14, 0.0),
        (15, 0.0),
        (16, 0.0),
        (17, 0.0),
        (18, 0.0),
        (19, 0.0),
        (20, 0.0),
        (21, 0.0),
        (22, 0.0),
        (23, 0.0),
        (24, 0.0),
    ],
    globals: [
        ParamSpec::choice(
            "phase_mode",
            "Phase Mode",
            &["Zero latency", "Analog match", "Linear phase"],
            0.0,
        ),
        ParamSpec::choice(
            "resolution",
            "Resolution",
            &["Low", "Medium", "High", "Very high", "Maximum"],
            1.0,
        ),
        ParamSpec::choice("character", "Character", &["Clean", "Gentle", "Rich"], 0.0),
        ParamSpec::new(
            "gain_scale",
            "Gain Scale",
            Unit::Percent,
            -200.0,
            200.0,
            100.0,
            Taper::Linear,
            0,
        ),
        ParamSpec::choice(
            "bell_q",
            "Bell Q",
            &["Constant", "Proportional", "Wider boosts"],
            0.0,
        ),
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
        ParamSpec::new(
            "spectral_density",
            "Spectral Density",
            Unit::Percent,
            0.0,
            100.0,
            50.0,
            Taper::Linear,
            0,
        ),
        ParamSpec::choice("detector_tilt", "Detector Tilt", &["Off", "On"], 1.0),
        ParamSpec::choice("auto_release", "Auto Release", &["Off", "On"], 0.0),
        ParamSpec::new(
            "solo_band",
            "Solo Band",
            Unit::Count,
            0.0,
            24.0,
            0.0,
            Taper::Stepped,
            0,
        ),
        ParamSpec::choice("solo_source", "Solo Source", &["Band", "Trigger"], 0.0),
        ParamSpec::new(
            "output_pan",
            "Output Pan",
            Unit::Percent,
            -100.0,
            100.0,
            0.0,
            Taper::Linear,
            0,
        ),
        ParamSpec::choice("pan_mode", "Pan Mode", &["Left/right", "Mid/side"], 0.0),
        ParamSpec::choice("polarity", "Polarity", &["Normal", "Inverted"], 0.0),
        ParamSpec::choice("delta", "Delta", &["Off", "On"], 0.0),
        ParamSpec::choice(
            "input_format",
            "Input Format",
            &["Stereo", "Mid/side mics"],
            0.0,
        ),
    ],
);

/// hilt's controls, in panel order.
const CHANNEL_STRIP_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "high_pass",
        "High Pass",
        Unit::Hertz,
        16.0,
        800.0,
        16.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "low_gain",
        "Low Shelf",
        Unit::Decibels,
        -18.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "low_freq",
        "Low Frequency",
        Unit::Hertz,
        30.0,
        600.0,
        100.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "low_mid_gain",
        "Low Mid",
        Unit::Decibels,
        -18.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "low_mid_freq",
        "Low Mid Frequency",
        Unit::Hertz,
        100.0,
        2000.0,
        400.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "high_mid_gain",
        "High Mid",
        Unit::Decibels,
        -18.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "high_mid_freq",
        "High Mid Frequency",
        Unit::Hertz,
        600.0,
        12000.0,
        3000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "mid_q",
        "Mid Q",
        Unit::None,
        0.2,
        6.0,
        0.9,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "high_gain",
        "High Shelf",
        Unit::Decibels,
        -18.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "high_freq",
        "High Frequency",
        Unit::Hertz,
        1500.0,
        20000.0,
        8000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ── M12's TASK-629, appended (a project stores controls by position) ──
    // ⛔ **Plain is today's EQ**, on the studio's core; the others are the console-era families,
    // each described by behaviour in `devices::eq`'s channel strip.
    ParamSpec::choice(
        "eq_family",
        "EQ Family",
        &[
            "Plain",
            "Early Console",
            "Late Console",
            "Proportional",
            "Proportional 3-Band",
            "Class A",
            "Free",
            "Graphic",
        ],
        0.0,
    ),
    ParamSpec::choice(
        "low_shape",
        "Low Shape",
        &["Shelf", "Bell", "Resonant Shelf"],
        0.0,
    ),
    ParamSpec::choice(
        "high_shape",
        "High Shape",
        &["Shelf", "Bell", "Resonant Shelf"],
        0.0,
    ),
    ParamSpec::new(
        "outer_q",
        "Outer Q",
        Unit::None,
        0.2,
        10.0,
        0.71,
        Taper::Logarithmic,
        2,
    ),
    // ⚠ Off keeps the one Mid Q on both mids, as every project saved before M12 has it.
    ParamSpec::choice("split_q", "Split Q", &["Off", "On"], 0.0),
    ParamSpec::new(
        "high_mid_q",
        "High Mid Q",
        Unit::None,
        0.2,
        6.0,
        0.9,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("low_mid_range", "Low Mid Range", &["Normal", "÷3"], 0.0),
    ParamSpec::choice("high_mid_range", "High Mid Range", &["Normal", "×3"], 0.0),
    channel_strip_graphic("graphic_31", "Graphic 31 Hz"),
    channel_strip_graphic("graphic_63", "Graphic 63 Hz"),
    channel_strip_graphic("graphic_125", "Graphic 125 Hz"),
    channel_strip_graphic("graphic_250", "Graphic 250 Hz"),
    channel_strip_graphic("graphic_500", "Graphic 500 Hz"),
    channel_strip_graphic("graphic_1k", "Graphic 1 kHz"),
    channel_strip_graphic("graphic_2k", "Graphic 2 kHz"),
    channel_strip_graphic("graphic_4k", "Graphic 4 kHz"),
    channel_strip_graphic("graphic_8k", "Graphic 8 kHz"),
    channel_strip_graphic("graphic_16k", "Graphic 16 kHz"),
    ParamSpec::choice(
        "eq_channels",
        "EQ Channels",
        &["Stereo", "Mid", "Side"],
        0.0,
    ),
    // ⚠ 12 dB/oct is the slope every project saved before M12 has.
    ParamSpec::choice(
        "hp_slope",
        "High Pass Slope",
        &["12 dB/oct", "18 dB/oct", "6 dB/oct", "24 dB/oct"],
        0.0,
    ),
    // ⛔ Off at its end stop.
    ParamSpec::new(
        "low_pass",
        "Low Pass",
        Unit::Hertz,
        200.0,
        22_000.0,
        22_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice(
        "lp_slope",
        "Low Pass Slope",
        &["12 dB/oct", "18 dB/oct", "6 dB/oct", "24 dB/oct"],
        0.0,
    ),
    ParamSpec::new(
        "filter_resonance",
        "Filter Resonance",
        Unit::None,
        0.1,
        4.0,
        0.71,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice(
        "low_resonance",
        "Low Resonance",
        &["Off", "+2 dB", "+4 dB"],
        0.0,
    ),
    // ⛔ **The five sections' order, any of 120** (filters, EQ, dynamics, dynamic bands,
    // saturation), read as a permutation's number; the face drags them. 48 is dynamics, then
    // filters and EQ — the console default.
    ParamSpec::new(
        "section_order",
        "Section Order",
        Unit::None,
        0.0,
        119.0,
        48.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "eq_to_key",
        "EQ to Key",
        &["Off", "Filters", "EQ and Filters"],
        0.0,
    ),
    ParamSpec::choice("comp_on", "Compressor", &["Off", "On"], 0.0),
    ParamSpec::choice(
        "comp_character",
        "Comp Character",
        &[
            "Clean",
            "Feedback",
            "Optical",
            "Soft Knee",
            "Early VCA",
            "Late VCA",
        ],
        0.0,
    ),
    ParamSpec::new(
        "comp_threshold",
        "Comp Threshold",
        Unit::Decibels,
        -50.0,
        10.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ⚠ The top of the travel is limiting: ∞:1.
    ParamSpec::new(
        "comp_ratio",
        "Comp Ratio",
        Unit::Ratio,
        1.0,
        100.0,
        4.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::choice(
        "comp_attack_mode",
        "Comp Attack Mode",
        &["Manual", "Auto", "Fast"],
        0.0,
    ),
    ParamSpec::new(
        "comp_attack",
        "Comp Attack",
        Unit::Milliseconds,
        0.1,
        150.0,
        10.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::choice(
        "comp_release_mode",
        "Comp Release Mode",
        &["Manual", "Dual", "Auto"],
        0.0,
    ),
    ParamSpec::new(
        "comp_release",
        "Comp Release",
        Unit::Milliseconds,
        50.0,
        5_000.0,
        300.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("comp_auto_makeup", "Comp Auto Makeup", &["Off", "On"], 1.0),
    ParamSpec::new(
        "comp_output",
        "Comp Output",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "comp_mix",
        "Comp Mix",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "comp_key_hp",
        "Comp Key High Pass",
        Unit::Hertz,
        20.0,
        500.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "comp_key_shelf",
        "Comp Key Low Shelf",
        Unit::Decibels,
        -18.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "comp_key_shelf_freq",
        "Comp Key Shelf Frequency",
        Unit::Hertz,
        30.0,
        500.0,
        120.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "comp_key_bell",
        "Comp Key Bell",
        Unit::Decibels,
        -18.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "comp_key_bell_freq",
        "Comp Key Bell Frequency",
        Unit::Hertz,
        200.0,
        15_000.0,
        3_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("gate_on", "Expander/Gate", &["Off", "On"], 0.0),
    ParamSpec::choice("gate_mode", "Gate Mode", &["Expander", "Gate"], 0.0),
    ParamSpec::new(
        "gate_threshold",
        "Gate Threshold",
        Unit::Decibels,
        -80.0,
        10.0,
        -40.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "gate_range",
        "Gate Range",
        Unit::Decibels,
        0.0,
        60.0,
        40.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "gate_hysteresis",
        "Hysteresis",
        Unit::Decibels,
        0.0,
        25.0,
        3.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "gate_attack",
        "Gate Attack",
        Unit::Milliseconds,
        0.1,
        100.0,
        1.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "gate_release",
        "Gate Release",
        Unit::Milliseconds,
        5.0,
        10_000.0,
        300.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("gate_invert", "Gate Invert", &["Off", "On"], 0.0),
    ParamSpec::new(
        "gate_key_hp",
        "Gate Key High Pass",
        Unit::Hertz,
        20.0,
        15_000.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "gate_key_lp",
        "Gate Key Low Pass",
        Unit::Hertz,
        50.0,
        20_000.0,
        20_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice(
        "dyn_stereo",
        "Dynamics Stereo",
        &["Stereo", "Dual", "Mid/Side"],
        0.0,
    ),
    ParamSpec::choice("external_key", "External Key", &["Off", "On"], 0.0),
    ParamSpec::choice(
        "key_listen",
        "Key Listen",
        &["Off", "Compressor", "Gate"],
        0.0,
    ),
    ParamSpec::choice("dyn1_on", "Dynamic Band 1", &["Off", "On"], 0.0),
    ParamSpec::choice(
        "dyn1_shape",
        "Dynamic Band 1 Shape",
        &["Low Shelf", "Bell", "Notch", "High Shelf"],
        1.0,
    ),
    ParamSpec::new(
        "dyn1_freq",
        "Dynamic Band 1 Frequency",
        Unit::Hertz,
        20.0,
        20_000.0,
        250.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "dyn1_q",
        "Dynamic Band 1 Q",
        Unit::None,
        0.3,
        10.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "dyn1_threshold",
        "Dynamic Band 1 Threshold",
        Unit::Decibels,
        -48.0,
        0.0,
        -20.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "dyn1_range",
        "Dynamic Band 1 Range",
        Unit::Decibels,
        0.0,
        24.0,
        6.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("dyn2_on", "Dynamic Band 2", &["Off", "On"], 0.0),
    ParamSpec::choice(
        "dyn2_shape",
        "Dynamic Band 2 Shape",
        &["Low Shelf", "Bell", "Notch", "High Shelf"],
        1.0,
    ),
    ParamSpec::new(
        "dyn2_freq",
        "Dynamic Band 2 Frequency",
        Unit::Hertz,
        20.0,
        20_000.0,
        6_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "dyn2_q",
        "Dynamic Band 2 Q",
        Unit::None,
        0.3,
        10.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "dyn2_threshold",
        "Dynamic Band 2 Threshold",
        Unit::Decibels,
        -48.0,
        0.0,
        -20.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "dyn2_range",
        "Dynamic Band 2 Range",
        Unit::Decibels,
        0.0,
        24.0,
        6.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "dyn_output",
        "Dynamic Bands Output",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "sat_character",
        "Saturation Character",
        &["Odd", "Even", "Clipper", "Crush"],
        0.0,
    ),
    ParamSpec::new(
        "sat_amount",
        "Saturation Amount",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    // ⛔ **Off is today's strip**: no colour, no noise, no variation.
    ParamSpec::choice(
        "console",
        "Console",
        &["Off", "Large Format", "Vintage Desk", "Class A", "Discrete"],
        0.0,
    ),
    ParamSpec::choice("console_stage", "Console Stage", &["Channel", "Bus"], 0.0),
    ParamSpec::new(
        "drive",
        "Drive",
        Unit::Decibels,
        0.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("mic_input", "Mic Input", &["Off", "On"], 0.0),
    ParamSpec::new(
        "thd",
        "Distortion",
        Unit::Decibels,
        -120.0,
        -30.0,
        -60.0,
        Taper::Linear,
        0,
    ),
    // ⚠ A switch, so not `Wavelyne Tape`'s `Hiss` (a level): two meanings, two labels.
    ParamSpec::choice("hiss", "Console Noise", &["Off", "On"], 1.0),
    ParamSpec::new(
        "preamp_gain",
        "Preamp Gain",
        Unit::Decibels,
        0.0,
        30.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("crosstalk", "Crosstalk", &["Off", "On"], 1.0),
    // ⛔ D5: the channel's seed — its own settings offset from it, the same on every run. ⛔ 0
    // is Auto (the default): the channel the device's identity picks, so every new strip is a
    // different channel (`StockDevice::set_identity`); 1–96 a channel chosen.
    ParamSpec::new(
        "console_channel",
        "Console Channel",
        Unit::Count,
        0.0,
        96.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("matched_pair", "Matched Pair", &["Off", "On"], 0.0),
    ParamSpec::new(
        "input_trim",
        "Input Trim",
        Unit::Decibels,
        -18.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("polarity", "Polarity", &["Off", "On"], 0.0),
    ParamSpec::choice(
        "monitor",
        "Monitor",
        &["Stereo", "Mono", "Left", "Right", "Mid", "Side"],
        0.0,
    ),
];

/// One of `Wavelyne Channel Strip`'s ten graphic bands, ±12 dB.
const fn channel_strip_graphic(id: &'static str, name: &'static str) -> ParamSpec {
    ParamSpec::new(id, name, Unit::Decibels, -12.0, 12.0, 0.0, Taper::Linear, 1)
}

// ⛔⛔ The owner's answer of 2026-11-14 (TASK-620's second table): the Ratio to 50:1, the Attack
// down to 5 µs, the Release up to 5 s, the Knee to 72 dB and the Makeup down to −60 dB. ⚠ An old
// project's VALUES load as they were (each is inside its wider range); its automation LANES on
// these five are fractions of the old travel, read across at open (`crate::widened`).
/// vise's controls, in panel order.
const COMPRESSOR_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "threshold",
        "Threshold",
        Unit::Decibels,
        -60.0,
        0.0,
        -18.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "ratio",
        "Ratio",
        Unit::Ratio,
        1.0,
        50.0,
        4.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.005,
        300.0,
        10.0,
        Taper::Logarithmic,
        // ⚠ Three places, so the bottom of the travel reads as 0.005 ms rather than 0.01.
        3,
    ),
    ParamSpec::new(
        "release",
        "Release",
        Unit::Milliseconds,
        5.0,
        5000.0,
        150.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "knee",
        "Knee",
        Unit::Decibels,
        0.0,
        72.0,
        6.0,
        Taper::Linear,
        1,
    ),
    // ⚠ The fourth was "Vari-Mu" until TASK-622: a hardware maker's mark sits on the long form,
    // so the circuit is named for what it is. The index — what a project stores — is unchanged.
    ParamSpec::choice("cell", "Cell", &["VCA", "Opto", "FET", "Tube"], 0.0),
    ParamSpec::choice("topology", "Topology", &["Feed forward", "Feed back"], 0.0),
    ParamSpec::choice("sense", "Sense", &["Peak", "RMS", "Hybrid"], 2.0),
    ParamSpec::new(
        "sidechain_hpf",
        "Sidechain HPF",
        Unit::Hertz,
        20.0,
        2000.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "lookahead",
        "Lookahead",
        Unit::Milliseconds,
        0.0,
        10.0,
        0.0,
        Taper::Linear,
        2,
    ),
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
    ParamSpec::new(
        "makeup",
        "Makeup",
        Unit::Decibels,
        -60.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ⛔⛔ TASK-622 from here, APPENDED: the twelve above keep their places and ids, so every
    // project saved before opens as it was saved (`devices::dynamics::compressor`) — five of
    // them wider since 2026-11-14, their old lanes read across (`crate::widened`).
    ParamSpec::choice(
        "style",
        "Style",
        &[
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
            // ⛔ Appended at the end (the integration follow-ups): `Wavelyne Multiband`'s engine.
            "Three-Band",
        ],
        0.0,
    ),
    ParamSpec::choice("voicing", "Voicing", &["Vintage", "Modern"], 0.0),
    ParamSpec::choice("limit", "Limit", &["Off", "On"], 0.0),
    ParamSpec::new(
        "range",
        "Range",
        Unit::Decibels,
        0.0,
        60.0,
        60.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "hold",
        "Hold",
        Unit::Milliseconds,
        0.0,
        500.0,
        0.0,
        Taper::Squared,
        0,
    ),
    ParamSpec::choice("auto_release", "Auto Release", &["Off", "On"], 0.0),
    ParamSpec::choice("auto_makeup", "Auto Makeup", &["Off", "On"], 0.0),
    ParamSpec::choice("auto_threshold", "Auto Threshold", &["Off", "On"], 0.0),
    ParamSpec::new(
        "input",
        "Input",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -18.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "dry",
        "Dry Level",
        Unit::Decibels,
        -60.0,
        12.0,
        -60.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "character",
        "Character",
        &["Off", "Circuit", "Warmth", "Valve", "Grit", "Sheen"],
        0.0,
    ),
    ParamSpec::new(
        "drive",
        "Drive",
        Unit::Decibels,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "character_position",
        "Character Position",
        &["After", "Before"],
        0.0,
    ),
    ParamSpec::choice(
        "circuit_noise",
        "Circuit Noise",
        &["Off", "Hiss", "Hiss and 50 Hz Hum", "Hiss and 60 Hz Hum"],
        0.0,
    ),
    ParamSpec::choice(
        "trigger",
        "Trigger",
        &["Input", "Key", "Tempo", "Notes"],
        0.0,
    ),
    ParamSpec::choice(
        "pulse_rate",
        "Pulse Rate",
        &["1/1", "1/2", "1/4", "1/8", "1/16", "1/32"],
        2.0,
    ),
    ParamSpec::new(
        "pulse_feel",
        "Pulse Feel",
        Unit::Percent,
        50.0,
        200.0,
        100.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "pulse_length",
        "Pulse Length",
        Unit::Percent,
        1.0,
        100.0,
        25.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "sidechain_gain",
        "Sidechain Gain",
        Unit::Decibels,
        -36.0,
        36.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("audition", "Audition", &["Off", "Trigger", "Delta"], 0.0),
    ParamSpec::new(
        "stereo_link",
        "Stereo Link",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "channel_mode",
        "Channels",
        &[
            "Left/Right",
            "Mid/Side",
            "Mid",
            "Side",
            "Mid from Side",
            "Side from Mid",
        ],
        0.0,
    ),
    ParamSpec::choice(
        "link_filter",
        "Link Filter",
        &["Full", "Above 200 Hz", "Below 2 kHz", "200 Hz to 2 kHz"],
        0.0,
    ),
    ParamSpec::choice(
        "oversampling",
        "Oversampling",
        &["Off", "2x", "4x", "8x", "16x"],
        0.0,
    ),
    ParamSpec::new(
        "lookahead_max",
        "Lookahead Max",
        Unit::Milliseconds,
        0.0,
        20.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "expander_threshold",
        "Expander Threshold",
        Unit::Decibels,
        -90.0,
        -20.0,
        -90.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "upward_expansion",
        "Upward Expansion",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("clip_guard", "Clip Guard", &["Off", "On"], 0.0),
    ParamSpec::new(
        "exaggerate",
        "Exaggerate",
        Unit::Percent,
        100.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    key_band_shape("key_shape1", "Band 1 Shape"),
    key_band_frequency("key_freq1", "Band 1 Frequency", 100.0),
    key_band_gain("key_gain1", "Band 1 Gain"),
    key_band_q("key_q1", "Band 1 Q"),
    key_band_placement("key_place1", "Band 1 Placement"),
    key_band_shape("key_shape2", "Band 2 Shape"),
    key_band_frequency("key_freq2", "Band 2 Frequency", 300.0),
    key_band_gain("key_gain2", "Band 2 Gain"),
    key_band_q("key_q2", "Band 2 Q"),
    key_band_placement("key_place2", "Band 2 Placement"),
    key_band_shape("key_shape3", "Band 3 Shape"),
    key_band_frequency("key_freq3", "Band 3 Frequency", 1_000.0),
    key_band_gain("key_gain3", "Band 3 Gain"),
    key_band_q("key_q3", "Band 3 Q"),
    key_band_placement("key_place3", "Band 3 Placement"),
    key_band_shape("key_shape4", "Band 4 Shape"),
    key_band_frequency("key_freq4", "Band 4 Frequency", 3_000.0),
    key_band_gain("key_gain4", "Band 4 Gain"),
    key_band_q("key_q4", "Band 4 Q"),
    key_band_placement("key_place4", "Band 4 Placement"),
    key_band_shape("key_shape5", "Band 5 Shape"),
    key_band_frequency("key_freq5", "Band 5 Frequency", 6_000.0),
    key_band_gain("key_gain5", "Band 5 Gain"),
    key_band_q("key_q5", "Band 5 Q"),
    key_band_placement("key_place5", "Band 5 Placement"),
    key_band_shape("key_shape6", "Band 6 Shape"),
    key_band_frequency("key_freq6", "Band 6 Frequency", 10_000.0),
    key_band_gain("key_gain6", "Band 6 Gain"),
    key_band_q("key_q6", "Band 6 Q"),
    key_band_placement("key_place6", "Band 6 Placement"),
    ParamSpec::new(
        "makeup_balance",
        "Makeup Balance",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
];

/// ⛔ A side-chain band's Shape (TASK-622): `Off` first, so a band starts switched off.
const fn key_band_shape(id: &'static str, name: &'static str) -> ParamSpec {
    ParamSpec::choice(
        id,
        name,
        &[
            "Off",
            "Low Cut",
            "Low Shelf",
            "Bell",
            "Notch",
            "Band Pass",
            "High Shelf",
            "High Cut",
            "Tilt",
            "All Pass",
        ],
        0.0,
    )
}

/// A side-chain band's frequency.
const fn key_band_frequency(id: &'static str, name: &'static str, default: f64) -> ParamSpec {
    ParamSpec::new(
        id,
        name,
        Unit::Hertz,
        20.0,
        20_000.0,
        default,
        Taper::Logarithmic,
        0,
    )
}

/// A side-chain band's gain.
const fn key_band_gain(id: &'static str, name: &'static str) -> ParamSpec {
    ParamSpec::new(id, name, Unit::Decibels, -24.0, 24.0, 0.0, Taper::Linear, 1)
}

/// A side-chain band's Q.
const fn key_band_q(id: &'static str, name: &'static str) -> ParamSpec {
    ParamSpec::new(
        id,
        name,
        Unit::None,
        0.1,
        18.0,
        0.707,
        Taper::Logarithmic,
        2,
    )
}

/// Where a side-chain band acts: both channels, the mid or the side.
const fn key_band_placement(id: &'static str, name: &'static str) -> ParamSpec {
    ParamSpec::choice(id, name, &["Stereo", "Mid", "Side"], 0.0)
}

/// weld's controls, in panel order.
const BUS_COMPRESSOR_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "threshold",
        "Threshold",
        Unit::Decibels,
        -40.0,
        0.0,
        -12.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("ratio", "Ratio", &["2:1", "4:1", "10:1"], 0.0),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.1,
        30.0,
        10.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice(
        "release",
        "Release",
        &["0.1 s", "0.3 s", "0.6 s", "1.2 s", "Auto"],
        4.0,
    ),
    ParamSpec::new(
        "knee",
        "Knee",
        Unit::Decibels,
        0.0,
        18.0,
        6.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "sidechain_hpf",
        "Sidechain HPF",
        Unit::Hertz,
        20.0,
        500.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "range",
        "Range",
        Unit::Decibels,
        0.0,
        24.0,
        24.0,
        Taper::Linear,
        1,
    ),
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
    ParamSpec::new(
        "makeup",
        "Makeup",
        Unit::Decibels,
        -12.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ⛔⛔ TASK-623 from here, APPENDED: the nine above keep their places, ids and ranges.
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -18.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("topology", "Topology", &["Feed forward", "Feed back"], 0.0),
    ParamSpec::choice("fade", "Fade", &["Off", "Fade Out", "Fade In"], 0.0),
    ParamSpec::new(
        "fade_time",
        "Fade Time",
        Unit::Seconds,
        1.0,
        60.0,
        10.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::choice("analogue", "Analogue", &["Off", "On"], 0.0),
    ParamSpec::choice("mode", "Mode", &["Bus", "Mastering"], 0.0),
    ParamSpec::new(
        "mastering_ratio",
        "Mastering Ratio",
        Unit::Ratio,
        1.1,
        7.0,
        2.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "peak_offset",
        "Peak Offset",
        Unit::Decibels,
        0.0,
        24.0,
        6.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "peak_release",
        "Peak Release",
        Unit::Milliseconds,
        5.0,
        500.0,
        50.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "rms_release",
        "RMS Release",
        Unit::Milliseconds,
        50.0,
        3000.0,
        300.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "depth_timing",
        "Depth Timing",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "ratio_shape",
        "Ratio Shape",
        &["Flat", "Low Shelf", "High Shelf", "Bell", "Loudness"],
        0.0,
    ),
    ParamSpec::new(
        "ratio_shape_amount",
        "Ratio Shape Amount",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "sidechain_slope",
        "Sidechain HPF Slope",
        &["12 dB/oct", "6 dB/oct", "3 dB/oct"],
        0.0,
    ),
    ParamSpec::new(
        "stereo_sensitivity",
        "Stereo Sensitivity",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "target",
        "Target",
        &["Stereo", "Mono", "Mid", "Side", "Left", "Right"],
        0.0,
    ),
    ParamSpec::choice("low_colour", "Low Colour", &["Off", "On"], 0.0),
    ParamSpec::choice("high_colour", "High Colour", &["Off", "On"], 0.0),
    ParamSpec::choice("delta", "Delta Listen", &["Off", "On"], 0.0),
    ParamSpec::choice("trigger", "Trigger", &["Input", "Key"], 0.0),
];

/// `Wavelyne Gate`'s controls, in panel order. ⛔ TASK-627's are appended after `mix`; the
/// first thirteen keep their places, ids and ranges (`devices::dynamics::gate`).
const GATE_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "threshold",
        "Threshold",
        Unit::Decibels,
        -80.0,
        0.0,
        -40.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "hysteresis",
        "Hysteresis",
        Unit::Decibels,
        0.0,
        24.0,
        3.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "ratio_down",
        "Ratio Down",
        Unit::Ratio,
        1.0,
        50.0,
        4.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "ratio_up",
        "Ratio Up",
        Unit::Ratio,
        1.0,
        4.0,
        1.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.02,
        50.0,
        0.5,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "hold",
        "Hold",
        Unit::Milliseconds,
        0.0,
        500.0,
        10.0,
        Taper::Squared,
        1,
    ),
    ParamSpec::new(
        "release",
        "Release",
        Unit::Milliseconds,
        5.0,
        2000.0,
        100.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "floor",
        "Floor",
        Unit::Decibels,
        -80.0,
        0.0,
        -40.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "lookahead",
        "Lookahead",
        Unit::Milliseconds,
        0.0,
        10.0,
        1.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "sidechain_hpf",
        "Sidechain HPF",
        Unit::Hertz,
        20.0,
        2000.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "sidechain_lpf",
        "Sidechain LPF",
        Unit::Hertz,
        200.0,
        20000.0,
        20000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("listen", "Listen", &["Off", "Sidechain"], 0.0),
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
    // ⛔⛔ TASK-627 from here, APPENDED. ⚠ The styles and slopes are the engine's own lists
    // (`gate::STYLES`, `gate::SLOPES`), held to these by `the_indices_name_the_controls…`.
    ParamSpec::choice(
        "style",
        "Style",
        &["Gate", "Smooth", "Voice", "Expander", "Lift", "Duck"],
        0.0,
    ),
    ParamSpec::new(
        "knee",
        "Knee",
        Unit::Decibels,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("trigger", "Trigger", &["Input", "Key"], 0.0),
    // ⚠ −100 % is cross-linked (each side opened by the other), 0 % each its own, 100 % linked.
    ParamSpec::new(
        "stereo_link",
        "Stereo Link",
        Unit::Percent,
        -100.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("channel_mode", "Channels", &["Left/Right", "Mid/Side"], 0.0),
    ParamSpec::choice(
        "sidechain_slope",
        "Sidechain Slope",
        &["12 dB/oct", "24 dB/oct", "48 dB/oct"],
        0.0,
    ),
    ParamSpec::new(
        "wet_level",
        "Wet Level",
        Unit::Decibels,
        -36.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ⚠ At its minimum the dry path is off.
    ParamSpec::new(
        "dry_level",
        "Dry Level",
        Unit::Decibels,
        -60.0,
        12.0,
        -60.0,
        Taper::Linear,
        1,
    ),
    // ⚠ The track whose held notes open it, as `Wavelyne Harmony`'s Source Track counts them;
    // 0 is off.
    ParamSpec::new(
        "note_trigger",
        "Note Trigger",
        Unit::Count,
        0.0,
        64.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("oversampling", "Oversampling", &["Off", "2x", "4x"], 0.0),
];

/// ceiling's controls, in panel order.
const LIMITER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "ceiling",
        "Ceiling",
        Unit::TruePeakDecibels,
        -24.0,
        0.0,
        -1.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "gain",
        "Gain",
        Unit::Decibels,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "release",
        "Release",
        Unit::Milliseconds,
        1.0,
        1000.0,
        60.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "lookahead",
        "Lookahead",
        Unit::Milliseconds,
        0.1,
        10.0,
        1.5,
        Taper::Logarithmic,
        2,
    ),
    // ⛔ TASK-624: the eight algorithms (TASK-620's answer), named ours. ⚠ The first three are the
    // three it always had, at their indices and with their law (renamed only: the reference's own
    // words are not ours to show); the five after them are appended.
    ParamSpec::choice(
        "character",
        "Character",
        &[
            "Clear", "Snap", "Hold", "Crisp", "Balanced", "Dense", "Adaptive", "Glue",
        ],
        0.0,
    ),
    // ⚠ TASK-624: 16× and 32× appended; 1× reads the samples alone, 2× the points halfway, 4× is
    // BS.1770's own meter and every factor over it reads every point that meter reads.
    ParamSpec::choice(
        "oversample",
        "Oversample",
        &["1x", "2x", "4x", "8x", "16x", "32x"],
        3.0,
    ),
    ParamSpec::choice("delta", "Delta Listen", &["Off", "On"], 0.0),
    // ⛔⛔ TASK-624 — everything below is appended, so a project saved before it opens with
    // each at its default, and the defaults are the limiter it saved.
    // How soon the release stage engages (0: at once).
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.0,
        500.0,
        0.0,
        Taper::Squared,
        1,
    ),
    ParamSpec::new(
        "transient_link",
        "Transient Link",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "release_link",
        "Release Link",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("unity_gain", "Unity Gain", &["Off", "On"], 0.0),
    ParamSpec::choice("dc_filter", "DC Filter", &["Off", "On"], 0.0),
    ParamSpec::choice(
        "bit_depth",
        "Bit Depth",
        &["Off", "24", "22", "20", "18", "16", "12", "8"],
        0.0,
    ),
    ParamSpec::choice(
        "dither",
        "Dither",
        &["Off", "Triangular", "Rectangular"],
        1.0,
    ),
    ParamSpec::choice(
        "noise_shaping",
        "Noise Shaping",
        &["Off", "Gentle", "Steep", "Ear"],
        0.0,
    ),
    ParamSpec::new(
        "loudness_target",
        "Loudness Target",
        Unit::Lufs,
        -30.0,
        -5.0,
        -14.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "loudness_scale",
        "Loudness Scale",
        &["+9 LU", "+18 LU"],
        0.0,
    ),
    ParamSpec::choice(
        "loudness_view",
        "Loudness View",
        &["Absolute", "Relative"],
        0.0,
    ),
    ParamSpec::choice("meter", "Meter", &["Run", "Pause", "Reset"], 0.0),
    ParamSpec::choice("auto_reset", "Auto Reset", &["Off", "On"], 1.0),
    ParamSpec::choice("multiband", "Multiband", &["Off", "On"], 0.0),
    ParamSpec::new(
        "crossover1",
        "Crossover 1",
        Unit::Hertz,
        40.0,
        350.0,
        120.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "crossover2",
        "Crossover 2",
        Unit::Hertz,
        150.0,
        2_000.0,
        600.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "crossover3",
        "Crossover 3",
        Unit::Hertz,
        600.0,
        8_000.0,
        2_500.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "crossover4",
        "Crossover 4",
        Unit::Hertz,
        4_000.0,
        16_000.0,
        8_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "band1_gain",
        "Band 1 Gain",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band2_gain",
        "Band 2 Gain",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band3_gain",
        "Band 3 Gain",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band4_gain",
        "Band 4 Gain",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band5_gain",
        "Band 5 Gain",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band1_priority",
        "Band 1 Priority",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band2_priority",
        "Band 2 Priority",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band3_priority",
        "Band 3 Priority",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band4_priority",
        "Band 4 Priority",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band5_priority",
        "Band 5 Priority",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "separation",
        "Separation",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "band_solo",
        "Band Solo",
        &["Off", "1", "2", "3", "4", "5"],
        0.0,
    ),
    ParamSpec::choice("priority_link", "Priority Link", &["Off", "On"], 0.0),
    // ⛔ The integration follow-ups (2026-11-14), APPENDED: the multiband split's phase, on the
    // crate's one crossover (`crate::crossover`) — Minimum, the tree it always had; Linear,
    // `Wavelyne Multiband`'s zero-phase bands, a frame late.
    ParamSpec::choice(
        "crossover_phase",
        "Crossover Phase",
        &["Minimum", "Linear"],
        0.0,
    ),
];

/// shear's controls, in panel order.
const CLIPPER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "drive",
        "Drive",
        Unit::Decibels,
        0.0,
        36.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "ceiling",
        "Ceiling",
        Unit::Decibels,
        -24.0,
        0.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "knee",
        "Knee Shape",
        &["Hard", "Cubic", "Tanh", "Arctan"],
        0.0,
    ),
    ParamSpec::choice(
        "oversample",
        "Oversampling",
        &["2x", "4x", "8x", "16x"],
        1.0,
    ),
    ParamSpec::new("bias", "Bias", Unit::None, -1.0, 1.0, 0.0, Taper::Linear, 2),
    ParamSpec::choice("delta", "Delta Listen", &["Off", "On"], 0.0),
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
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ⛔ TASK-641 — the swell curves and the level-crusher, appended. ⚠ Mode
    // Clip with no knee width is the clipper as it always was.
    ParamSpec::choice("mode", "Mode", &["Clip", "Swell", "Slam"], 0.0),
    ParamSpec::new(
        "knee_width",
        "Knee Width",
        Unit::Decibels,
        0.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "curve",
        "Curve",
        Unit::None,
        -50.0,
        50.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "internal_headroom",
        "Internal Headroom",
        &["0 dB", "+6 dB"],
        0.0,
    ),
    ParamSpec::choice("bands", "Bands", &["Full Band", "Three Bands"], 0.0),
    ParamSpec::new(
        "squash",
        "Squash",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "grit",
        "Grit",
        Unit::Percent,
        0.0,
        100.0,
        30.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("release", "Release", &["Slow", "Fast"], 0.0),
    ParamSpec::new(
        "high_cut",
        "High Cut",
        Unit::Hertz,
        1_000.0,
        20_000.0,
        20_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "channel_link",
        "Channel Link",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
];

/// `Wavelyne Transient Shaper`'s controls, in panel order. ⛔ TASK-630's are appended after
/// `output`; the first nine keep their places, ids and ranges
/// (`devices::dynamics::transient_shaper`).
const TRANSIENT_SHAPER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Decibels,
        -20.0,
        20.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "sustain",
        "Sustain",
        Unit::Decibels,
        -20.0,
        20.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "fast_time",
        "Fast Time",
        Unit::Milliseconds,
        0.5,
        20.0,
        3.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "slow_time",
        "Slow Time",
        Unit::Milliseconds,
        20.0,
        500.0,
        120.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("detect", "Detect", &["Peak", "RMS"], 0.0),
    ParamSpec::new(
        "sidechain_hpf",
        "Sidechain HPF",
        Unit::Hertz,
        20.0,
        2000.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("clip_guard", "Clip Guard", &["Off", "On"], 1.0),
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
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ⛔⛔ TASK-630 from here, APPENDED. ⚠ Each list is the device's own
    // (`transient_shaper::ATTACK_SHAPES` …), held to these by its index test.
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): it marked auditory events in the input
    // (a transient frame, or an armed onset) and moved the gain on them — Dolby's 2006 family (US 8,428,270 B2,
    // US 12,218,642 B2 …, `docs/legal-review.md`). Its place is kept (`ParamSpec::retired`).
    ParamSpec::choice("mode", "Mode", &["Envelope", "Spectral"], 0.0).retired(),
    ParamSpec::choice(
        "attack_shape",
        "Attack Shape",
        &["Follow", "Sharp", "Ramp", "Soft"],
        0.0,
    ),
    ParamSpec::new(
        "attack_time",
        "Attack Time",
        Unit::Milliseconds,
        0.5,
        500.0,
        20.0,
        Taper::Logarithmic,
        1,
    ),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): it marked auditory events in the input
    // (a transient frame, or an armed onset) and moved the gain on them — Dolby's 2006 family (US 8,428,270 B2,
    // US 12,218,642 B2 …, `docs/legal-review.md`). Its place is kept (`ParamSpec::retired`).
    ParamSpec::choice(
        "sustain_shape",
        "Sustain Shape",
        &["Follow", "Linear", "Curve", "Soft"],
        0.0,
    )
    .retired(),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): it marked auditory events in the input
    // (a transient frame, or an armed onset) and moved the gain on them — Dolby's 2006 family (US 8,428,270 B2,
    // US 12,218,642 B2 …, `docs/legal-review.md`). Its place is kept (`ParamSpec::retired`).
    ParamSpec::new(
        "sustain_time",
        "Sustain Time",
        Unit::Milliseconds,
        30.0,
        1_000.0,
        200.0,
        Taper::Logarithmic,
        0,
    )
    .retired(),
    ParamSpec::new(
        "attack_sensitivity",
        "Attack Sensitivity",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "sustain_sensitivity",
        "Sustain Sensitivity",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "guard_mode",
        "Guard Mode",
        &["Before Output", "Clip", "Limit"],
        0.0,
    ),
    ParamSpec::choice("auto_pad", "Auto Pad", &["Off", "On"], 0.0),
    ParamSpec::new(
        "bands",
        "Bands",
        Unit::Count,
        1.0,
        4.0,
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "crossover_1",
        "Crossover 1",
        Unit::Hertz,
        30.0,
        1_000.0,
        120.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "crossover_2",
        "Crossover 2",
        Unit::Hertz,
        150.0,
        6_000.0,
        1_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "crossover_3",
        "Crossover 3",
        Unit::Hertz,
        1_000.0,
        16_000.0,
        5_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "band1_attack",
        "Band 1 Attack",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band2_attack",
        "Band 2 Attack",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band3_attack",
        "Band 3 Attack",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band4_attack",
        "Band 4 Attack",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band1_sensitivity",
        "Band 1 Sensitivity",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "band2_sensitivity",
        "Band 2 Sensitivity",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "band3_sensitivity",
        "Band 3 Sensitivity",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "band4_sensitivity",
        "Band 4 Sensitivity",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("band1_active", "Band 1 Active", &["Off", "On"], 1.0),
    ParamSpec::choice("band2_active", "Band 2 Active", &["Off", "On"], 1.0),
    ParamSpec::choice("band3_active", "Band 3 Active", &["Off", "On"], 1.0),
    ParamSpec::choice("band4_active", "Band 4 Active", &["Off", "On"], 1.0),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): it marked auditory events in the input
    // (a transient frame, or an armed onset) and moved the gain on them — Dolby's 2006 family (US 8,428,270 B2,
    // US 12,218,642 B2 …, `docs/legal-review.md`). Its place is kept (`ParamSpec::retired`).
    ParamSpec::new(
        "precision",
        "Precision",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    )
    .retired(),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): it marked auditory events in the input
    // (a transient frame, or an armed onset) and moved the gain on them — Dolby's 2006 family (US 8,428,270 B2,
    // US 12,218,642 B2 …, `docs/legal-review.md`). Its place is kept (`ParamSpec::retired`).
    ParamSpec::new(
        "recovery_tilt",
        "Recovery Tilt",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    )
    .retired(),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): it marked auditory events in the input
    // (a transient frame, or an armed onset) and moved the gain on them — Dolby's 2006 family (US 8,428,270 B2,
    // US 12,218,642 B2 …, `docs/legal-review.md`). Its place is kept (`ParamSpec::retired`).
    ParamSpec::choice(
        "window_size",
        "Window Size",
        &["Short", "Medium", "Long"],
        1.0,
    )
    .retired(),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): it marked auditory events in the input
    // (a transient frame, or an armed onset) and moved the gain on them — Dolby's 2006 family (US 8,428,270 B2,
    // US 12,218,642 B2 …, `docs/legal-review.md`). Its place is kept (`ParamSpec::retired`).
    ParamSpec::choice(
        "update_rate",
        "Update Rate",
        &["Normal", "Fine", "Finest"],
        0.0,
    )
    .retired(),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): it marked auditory events in the input
    // (a transient frame, or an armed onset) and moved the gain on them — Dolby's 2006 family (US 8,428,270 B2,
    // US 12,218,642 B2 …, `docs/legal-review.md`). Its place is kept (`ParamSpec::retired`).
    ParamSpec::new(
        "detect_low_cut",
        "Detect Low Cut",
        Unit::Hertz,
        20.0,
        2_000.0,
        20.0,
        Taper::Logarithmic,
        0,
    )
    .retired(),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): it marked auditory events in the input
    // (a transient frame, or an armed onset) and moved the gain on them — Dolby's 2006 family (US 8,428,270 B2,
    // US 12,218,642 B2 …, `docs/legal-review.md`). Its place is kept (`ParamSpec::retired`).
    ParamSpec::new(
        "detect_high_cut",
        "Detect High Cut",
        Unit::Hertz,
        1_000.0,
        20_000.0,
        20_000.0,
        Taper::Logarithmic,
        0,
    )
    .retired(),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): it marked auditory events in the input
    // (a transient frame, or an armed onset) and moved the gain on them — Dolby's 2006 family (US 8,428,270 B2,
    // US 12,218,642 B2 …, `docs/legal-review.md`). Its place is kept (`ParamSpec::retired`).
    ParamSpec::new(
        "detector_tilt",
        "Detector Tilt",
        Unit::Decibels,
        -6.0,
        6.0,
        0.0,
        Taper::Linear,
        1,
    )
    .retired(),
    ParamSpec::choice("channel_mode", "Channels", &["Left/Right", "Mid/Side"], 0.0),
    ParamSpec::new(
        "stereo_link",
        "Stereo Link",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "stereo_lean",
        "Stereo Lean",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("delta", "Delta", &["Off", "On"], 0.0),
];

/// `Wavelyne De-Esser`'s controls, in panel order.
///
/// ⛔ **TASK-626**: Mode gained Highs (appended; an old project's Split and Wide are what they
/// were), `shape_sense` became Voice Sense (its id kept: the detector it tuned is gone — the
/// patents file's D4 — and the voice detection's strictness took its place), and nine controls
/// were appended after Mix, each defaulting to what the device did before (Level detection, no
/// lookahead, linked, stereo, the input, a band-pass, no full band, no oversampling, the
/// minimum-phase split).
const DE_ESSER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "threshold",
        "Threshold",
        Unit::Decibels,
        -60.0,
        0.0,
        -24.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "range",
        "Range",
        Unit::Decibels,
        0.0,
        24.0,
        12.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "frequency",
        "Frequency",
        Unit::Hertz,
        2000.0,
        16000.0,
        7000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "width",
        "Width",
        Unit::Octaves,
        0.2,
        4.0,
        1.5,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice("mode", "Mode", &["Split", "Wide", "Highs"], 0.0),
    ParamSpec::new(
        "shape_sense",
        "Voice Sense",
        Unit::Percent,
        0.0,
        100.0,
        60.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.1,
        20.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "release",
        "Release",
        Unit::Milliseconds,
        5.0,
        500.0,
        60.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("listen", "Listen", &["Off", "Sibilance", "Delta"], 0.0),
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
    // ── TASK-626, appended ────────────────────────────────────────────────
    ParamSpec::choice("detection", "Detection", &["Level", "Voice"], 0.0),
    ParamSpec::new(
        "lookahead",
        "Lookahead",
        Unit::Milliseconds,
        0.0,
        15.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "stereo_link",
        "Stereo Link",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("channels", "Channels", &["Stereo", "Mid", "Side"], 0.0),
    ParamSpec::choice("trigger", "Trigger", &["Input", "Key"], 0.0),
    ParamSpec::choice(
        "detect_shape",
        "Detect Shape",
        &["Band-Pass", "High-Pass"],
        0.0,
    ),
    ParamSpec::new(
        "full_band",
        "Full Band",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("oversampling", "Oversampling", &["Off", "2x", "4x"], 0.0),
    ParamSpec::choice("split_phase", "Split Phase", &["Minimum", "Linear"], 0.0),
];

/// `Wavelyne Tube Saturator`'s controls, in panel order.
const TUBE_SATURATOR_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "drive",
        "Drive",
        Unit::Decibels,
        -12.0,
        36.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new("bias", "Bias", Unit::None, -1.0, 1.0, 0.0, Taper::Linear, 2),
    ParamSpec::new(
        "tone_tilt",
        "Tone Tilt",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "sag",
        "Sag",
        Unit::Percent,
        0.0,
        100.0,
        25.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("oversample", "Oversampling", &["4x", "8x", "16x"], 1.0),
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
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ⛔ TASK-641, appended — the seven above never move (a project stores them by position).
    ParamSpec::choice("stages", "Stages", &["One", "Two"], 1.0),
    ParamSpec::new(
        "second_stage",
        "Second Stage",
        Unit::Decibels,
        -12.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("input_type", "Input Type", &["Line", "Mic"], 0.0),
    ParamSpec::choice("circuit_noise", "Circuit Noise", &["Off", "Hiss"], 0.0),
    ParamSpec::new(
        "bass",
        "Bass",
        Unit::Decibels,
        -10.0,
        10.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "treble",
        "Treble",
        Unit::Decibels,
        -10.0,
        10.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ⛔ 2026-11-15, appended: the output held at the input's loudness — off, so an old
    // project and every preset sound as they did.
    ParamSpec::choice("auto_gain", "Auto Gain", &["Off", "On"], 0.0),
];

/// `Wavelyne Drive`'s controls, in panel order.
const DRIVE_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "drive",
        "Drive",
        Unit::Decibels,
        -12.0,
        36.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new("bias", "Bias", Unit::None, -1.0, 1.0, 0.0, Taper::Linear, 2),
    ParamSpec::choice(
        "diode",
        "Diode",
        &["Silicon", "Germanium", "LED", "None"],
        0.0,
    ),
    ParamSpec::new(
        "crossover",
        "Crossover",
        Unit::Percent,
        0.0,
        100.0,
        20.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "sag",
        "Sag",
        Unit::Percent,
        0.0,
        100.0,
        20.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "tilt",
        "Tilt",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "low_cut",
        "Low Cut",
        Unit::Hertz,
        20.0,
        1000.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("oversample", "Oversampling", &["4x", "8x", "16x"], 1.0),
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
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ⛔ TASK-641, appended — the ten above never move (a project stores them by position).
    ParamSpec::choice(
        "circuit",
        "Circuit",
        &[
            "Transistor Pair",
            "Valve Preamp",
            "Console Iron",
            "Germanium Channel",
            "Valve Warm",
            "Valve Edge",
            "Fatten",
        ],
        0.0,
    ),
    ParamSpec::choice("boost", "Boost", &["Off", "On"], 0.0),
    ParamSpec::choice("low_bump", "Low Bump", &["Off", "On"], 0.0),
    ParamSpec::new(
        "high_cut",
        "High Cut",
        Unit::Hertz,
        1_000.0,
        20_000.0,
        20_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("steep", "Steep", &["Off", "On"], 0.0),
    ParamSpec::choice("auto_gain", "Auto Gain", &["Off", "On"], 0.0),
];

/// fold's controls, in panel order.
const WAVEFOLDER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "folds",
        "Folds",
        Unit::Count,
        1.0,
        6.0,
        2.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "drive",
        "Drive",
        Unit::Decibels,
        -12.0,
        36.0,
        6.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "symmetry",
        "Symmetry",
        Unit::None,
        -1.0,
        1.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "offset",
        "Offset",
        Unit::None,
        -1.0,
        1.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "stage_gain",
        "Stage Gain",
        Unit::Decibels,
        -6.0,
        12.0,
        4.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "post_filter",
        "Post Filter",
        Unit::Hertz,
        200.0,
        20000.0,
        20000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("oversample", "Oversampling", &["4x", "8x", "16x"], 2.0),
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
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
];

/// ⛔ **`Wavelyne Delay`'s Sync choices (TASK-642)**: its own eight first, unchanged (a project
/// stores the index; its whole note is "1/1"), then 1/64 to 1/2 dotted and triplet, appended —
/// `devices::echo_kit::NOTE_BEATS`' order.
pub(crate) const DELAY_SYNC: &[&str] = &[
    "Free", "1/16", "1/8T", "1/8", "1/4T", "1/4", "1/2", "1/1", "1/64T", "1/64", "1/32T", "1/64D",
    "1/32", "1/16T", "1/32D", "1/16D", "1/8D", "1/2T", "1/4D", "1/2D",
];

/// ⛔ `Wavelyne Delay`'s Feedback Routing choices: the echoes' kit's five, then ping-pong from
/// either side.
const DELAY_ROUTINGS: &[&str] = &[
    "Own",
    "Crossed",
    "Mixed",
    "Mixed Stable",
    "Series",
    "Ping-Pong Left",
    "Ping-Pong Right",
];

/// How many of `Wavelyne Delay`'s own controls a modulation slot can move.
const DELAY_OWN_TARGETS: usize = 55;

/// ⛔ **What `Wavelyne Delay`'s Mod Target choices move**: its continuous controls by index, then
/// the fifty slots' amounts. ⚠ Each one's name is the control's own label
/// (`the_targets_name_the_controls_they_move` holds the two together).
pub(crate) const DELAY_TARGETS: [Target; DELAY_OWN_TARGETS + mod_matrix::SLOTS] = {
    let own: [Target; DELAY_OWN_TARGETS] = [
        Target::Control(0),
        Target::Control(2),
        Target::Control(3),
        Target::Control(4),
        Target::Control(5),
        Target::Control(6),
        Target::Control(7),
        Target::Control(9),
        Target::Control(10),
        Target::Control(12),
        Target::Control(13),
        Target::Control(18),
        Target::Control(19),
        Target::Control(26),
        Target::Control(27),
        Target::Control(28),
        Target::Control(30),
        Target::Control(33),
        Target::Control(34),
        Target::Control(35),
        Target::Control(37),
        Target::Control(40),
        Target::Control(41),
        Target::Control(42),
        Target::Control(44),
        Target::Control(47),
        Target::Control(48),
        Target::Control(49),
        Target::Control(51),
        Target::Control(54),
        Target::Control(55),
        Target::Control(56),
        Target::Control(58),
        Target::Control(61),
        Target::Control(62),
        Target::Control(63),
        Target::Control(65),
        Target::Control(66),
        Target::Control(67),
        Target::Control(68),
        Target::Control(69),
        Target::Control(70),
        Target::Control(73),
        Target::Control(74),
        Target::Control(75),
        Target::Control(76),
        Target::Control(77),
        Target::Control(79),
        Target::Control(80),
        Target::Control(81),
        Target::Control(82),
        Target::Control(84),
        Target::Control(86),
        Target::Control(87),
        Target::Control(88),
    ];
    let mut all = [Target::SlotAmount(0); DELAY_OWN_TARGETS + mod_matrix::SLOTS];
    let mut at = 0;
    while at < DELAY_OWN_TARGETS {
        all[at] = own[at];
        at += 1;
    }
    while at < DELAY_OWN_TARGETS + mod_matrix::SLOTS {
        all[at] = Target::SlotAmount(at - DELAY_OWN_TARGETS);
        at += 1;
    }
    all
};

/// The Mod Target choices' names, [`DELAY_TARGETS`]' order.
pub(crate) const DELAY_TARGET_NAMES: [&str; DELAY_OWN_TARGETS + mod_matrix::SLOTS] = {
    let own: [&str; DELAY_OWN_TARGETS] = [
        "Time",
        "Feedback",
        "Diffusion",
        "Duck",
        "Duck Release",
        "Low Cut",
        "High Cut",
        "Mix",
        "Sync Offset",
        "Time Offset",
        "Line 2 Time",
        "Cross Feedback",
        "Feedback Balance",
        "Filter 1 Cutoff",
        "Filter 1 Gain",
        "Filter 1 Q",
        "Filter 1 Stereo",
        "Filter 2 Cutoff",
        "Filter 2 Gain",
        "Filter 2 Q",
        "Filter 2 Stereo",
        "Filter 3 Cutoff",
        "Filter 3 Gain",
        "Filter 3 Q",
        "Filter 3 Stereo",
        "Filter 4 Cutoff",
        "Filter 4 Gain",
        "Filter 4 Q",
        "Filter 4 Stereo",
        "Filter 5 Cutoff",
        "Filter 5 Gain",
        "Filter 5 Q",
        "Filter 5 Stereo",
        "Filter 6 Cutoff",
        "Filter 6 Gain",
        "Filter 6 Q",
        "Filter 6 Stereo",
        "Drive",
        "Lo-Fi",
        "Diffusion Size",
        "Dynamics",
        "Pitch",
        "Width",
        "Balance",
        "Input",
        "Input Pan",
        "Output",
        "Pre-Delay",
        "Spread",
        "Taper",
        "Chop",
        "Chop Rate",
        "Smear",
        "Tone",
        "Tap Width",
    ];
    let mut all = [""; DELAY_OWN_TARGETS + mod_matrix::SLOTS];
    let mut at = 0;
    while at < DELAY_OWN_TARGETS {
        all[at] = own[at];
        at += 1;
    }
    while at < DELAY_OWN_TARGETS + mod_matrix::SLOTS {
        all[at] = mod_matrix::SLOT_AMOUNT_NAMES[at - DELAY_OWN_TARGETS];
        at += 1;
    }
    all
};

/// How many of `Wavelyne Delay`'s controls are its own (the matrix's block follows).
const DELAY_OWN: usize = 90;

/// ⛔ **`Wavelyne Delay`'s own controls, in panel order** — the ten it always had (its Feedback
/// widened from 110 to 200 %, TASK-642), then TASK-642's, appended.
const DELAY_OWN_PARAMS: [ParamSpec; DELAY_OWN] = [
    ParamSpec::new(
        "time",
        "Time",
        Unit::Milliseconds,
        1.0,
        4000.0,
        375.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::choice("sync", "Sync", DELAY_SYNC, 0.0),
    ParamSpec::new(
        "feedback",
        "Feedback",
        Unit::Percent,
        0.0,
        200.0,
        35.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "diffusion",
        "Diffusion",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "duck",
        "Duck",
        Unit::Decibels,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "duck_release",
        "Duck Release",
        Unit::Milliseconds,
        10.0,
        1000.0,
        150.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "low_cut",
        "Low Cut",
        Unit::Hertz,
        20.0,
        2000.0,
        120.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "high_cut",
        "High Cut",
        Unit::Hertz,
        500.0,
        20000.0,
        8000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("freeze", "Freeze", &["Off", "On"], 0.0),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        30.0,
        Taper::Linear,
        0,
    ),
    // ⛔ TASK-642, appended: two lines, the feedback routings, six filters, the effects,
    // the taps, then the modulation matrix's block.
    ParamSpec::new(
        "sync_offset",
        "Sync Offset",
        Unit::Percent,
        50.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("link", "Link", &["Off", "On"], 1.0),
    ParamSpec::new(
        "time_offset",
        "Time Offset",
        Unit::Percent,
        25.0,
        400.0,
        100.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "time2",
        "Line 2 Time",
        Unit::Milliseconds,
        1.0,
        4000.0,
        375.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::choice("sync2", "Line 2 Sync", DELAY_SYNC, 0.0),
    ParamSpec::choice("time_change", "Time Change", TIME_CHANGES, 0.0),
    ParamSpec::choice("channels", "Channels", &["Stereo", "Mid/Side", "Mono"], 0.0),
    ParamSpec::choice("routing", "Feedback Routing", DELAY_ROUTINGS, 0.0),
    ParamSpec::new(
        "cross_feedback",
        "Cross Feedback",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "feedback_balance",
        "Feedback Balance",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("polarity", "Polarity", ECHO_POLARITY, 0.0),
    ParamSpec::choice(
        "filter_place",
        "Filter Placement",
        &["Echoes", "Feedback Only"],
        0.0,
    ),
    ParamSpec::choice(
        "filter_routing",
        "Filter Routing",
        crate::devices::delay_controls::FILTER_ROUTINGS,
        0.0,
    ),
    ParamSpec::choice("oscillation_mute", "Oscillation Mute", &["Off", "On"], 1.0),
    ParamSpec::choice(
        "filter1_type",
        "Filter 1 Type",
        crate::devices::delay_controls::FILTER_TYPES,
        0.0,
    ),
    ParamSpec::choice(
        "filter1_style",
        "Filter 1 Style",
        crate::devices::delay_controls::FILTER_STYLES,
        0.0,
    ),
    ParamSpec::new(
        "filter1_cutoff",
        "Filter 1 Cutoff",
        Unit::Hertz,
        20.0,
        20_000.0,
        200.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "filter1_gain",
        "Filter 1 Gain",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "filter1_q",
        "Filter 1 Q",
        Unit::None,
        0.1,
        40.0,
        0.707,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice(
        "filter1_slope",
        "Filter 1 Slope",
        crate::devices::delay_controls::FILTER_SLOPES,
        1.0,
    ),
    ParamSpec::new(
        "filter1_stereo",
        "Filter 1 Stereo",
        Unit::Semitones,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "filter2_type",
        "Filter 2 Type",
        crate::devices::delay_controls::FILTER_TYPES,
        0.0,
    ),
    ParamSpec::choice(
        "filter2_style",
        "Filter 2 Style",
        crate::devices::delay_controls::FILTER_STYLES,
        0.0,
    ),
    ParamSpec::new(
        "filter2_cutoff",
        "Filter 2 Cutoff",
        Unit::Hertz,
        20.0,
        20_000.0,
        500.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "filter2_gain",
        "Filter 2 Gain",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "filter2_q",
        "Filter 2 Q",
        Unit::None,
        0.1,
        40.0,
        0.707,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice(
        "filter2_slope",
        "Filter 2 Slope",
        crate::devices::delay_controls::FILTER_SLOPES,
        1.0,
    ),
    ParamSpec::new(
        "filter2_stereo",
        "Filter 2 Stereo",
        Unit::Semitones,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "filter3_type",
        "Filter 3 Type",
        crate::devices::delay_controls::FILTER_TYPES,
        0.0,
    ),
    ParamSpec::choice(
        "filter3_style",
        "Filter 3 Style",
        crate::devices::delay_controls::FILTER_STYLES,
        0.0,
    ),
    ParamSpec::new(
        "filter3_cutoff",
        "Filter 3 Cutoff",
        Unit::Hertz,
        20.0,
        20_000.0,
        1_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "filter3_gain",
        "Filter 3 Gain",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "filter3_q",
        "Filter 3 Q",
        Unit::None,
        0.1,
        40.0,
        0.707,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice(
        "filter3_slope",
        "Filter 3 Slope",
        crate::devices::delay_controls::FILTER_SLOPES,
        1.0,
    ),
    ParamSpec::new(
        "filter3_stereo",
        "Filter 3 Stereo",
        Unit::Semitones,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "filter4_type",
        "Filter 4 Type",
        crate::devices::delay_controls::FILTER_TYPES,
        0.0,
    ),
    ParamSpec::choice(
        "filter4_style",
        "Filter 4 Style",
        crate::devices::delay_controls::FILTER_STYLES,
        0.0,
    ),
    ParamSpec::new(
        "filter4_cutoff",
        "Filter 4 Cutoff",
        Unit::Hertz,
        20.0,
        20_000.0,
        2_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "filter4_gain",
        "Filter 4 Gain",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "filter4_q",
        "Filter 4 Q",
        Unit::None,
        0.1,
        40.0,
        0.707,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice(
        "filter4_slope",
        "Filter 4 Slope",
        crate::devices::delay_controls::FILTER_SLOPES,
        1.0,
    ),
    ParamSpec::new(
        "filter4_stereo",
        "Filter 4 Stereo",
        Unit::Semitones,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "filter5_type",
        "Filter 5 Type",
        crate::devices::delay_controls::FILTER_TYPES,
        0.0,
    ),
    ParamSpec::choice(
        "filter5_style",
        "Filter 5 Style",
        crate::devices::delay_controls::FILTER_STYLES,
        0.0,
    ),
    ParamSpec::new(
        "filter5_cutoff",
        "Filter 5 Cutoff",
        Unit::Hertz,
        20.0,
        20_000.0,
        5_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "filter5_gain",
        "Filter 5 Gain",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "filter5_q",
        "Filter 5 Q",
        Unit::None,
        0.1,
        40.0,
        0.707,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice(
        "filter5_slope",
        "Filter 5 Slope",
        crate::devices::delay_controls::FILTER_SLOPES,
        1.0,
    ),
    ParamSpec::new(
        "filter5_stereo",
        "Filter 5 Stereo",
        Unit::Semitones,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "filter6_type",
        "Filter 6 Type",
        crate::devices::delay_controls::FILTER_TYPES,
        0.0,
    ),
    ParamSpec::choice(
        "filter6_style",
        "Filter 6 Style",
        crate::devices::delay_controls::FILTER_STYLES,
        0.0,
    ),
    ParamSpec::new(
        "filter6_cutoff",
        "Filter 6 Cutoff",
        Unit::Hertz,
        20.0,
        20_000.0,
        10_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "filter6_gain",
        "Filter 6 Gain",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "filter6_q",
        "Filter 6 Q",
        Unit::None,
        0.1,
        40.0,
        0.707,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice(
        "filter6_slope",
        "Filter 6 Slope",
        crate::devices::delay_controls::FILTER_SLOPES,
        1.0,
    ),
    ParamSpec::new(
        "filter6_stereo",
        "Filter 6 Stereo",
        Unit::Semitones,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "drive",
        "Drive",
        Unit::Decibels,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "lo_fi",
        "Lo-Fi",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "diffusion_size",
        "Diffusion Size",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "dynamics",
        "Dynamics",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "pitch",
        "Pitch",
        Unit::Semitones,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("pitch_place", "Pitch Placement", &["Loop", "After"], 0.0),
    ParamSpec::choice("mirror", "Mirror", &["Off", "On"], 0.0),
    ParamSpec::new(
        "width",
        "Width",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "balance",
        "Balance",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "input",
        "Input",
        Unit::Decibels,
        -36.0,
        36.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "input_pan",
        "Input Pan",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -36.0,
        36.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "taps",
        "Taps",
        Unit::Count,
        1.0,
        64.0,
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "pre_delay",
        "Pre-Delay",
        Unit::Milliseconds,
        0.0,
        1_000.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "spread",
        "Spread",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "taper",
        "Taper",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "chop",
        "Chop",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "chop_shape",
        "Chop Shape",
        crate::devices::delay_controls::CHOP_SHAPES,
        0.0,
    ),
    ParamSpec::new(
        "chop_rate",
        "Chop Rate",
        Unit::Hertz,
        0.1,
        20.0,
        2.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("chop_sync", "Chop Sync", DELAY_SYNC, 0.0),
    ParamSpec::new(
        "smear",
        "Smear",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "tone",
        "Tone",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "tap_width",
        "Tap Width",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "tap_feedback",
        "Tap Feedback",
        crate::devices::delay_controls::TAP_FEEDBACK,
        0.0,
    ),
];

/// ⛔ **`Wavelyne Delay`'s modulation block** — the shared matrix's controls.
#[allow(clippy::large_const_arrays)]
const DELAY_MOD_PARAMS: [ParamSpec; mod_matrix::BLOCK] = mod_matrix::mod_matrix_params!(
    &["Input", "Echoes", "MIDI"],
    &["Input", "Echoes"],
    &DELAY_TARGET_NAMES
);

/// `Wavelyne Delay`'s controls, in panel order: its own, then the matrix's.
const DELAY_PARAMS: &[ParamSpec] = &joined::<
    DELAY_OWN,
    { mod_matrix::BLOCK },
    { DELAY_OWN + mod_matrix::BLOCK },
>(DELAY_OWN_PARAMS, DELAY_MOD_PARAMS);

/// ⛔ **Two control lists as one**, in a constant — a device's own list and a shared block. ⚠
/// The lengths are checked where it is built: a wrong one fails to compile.
const fn joined<const A: usize, const B: usize, const C: usize>(
    first: [ParamSpec; A],
    second: [ParamSpec; B],
) -> [ParamSpec; C] {
    assert!(A + B == C && A > 0, "the joined length is the two lengths");
    let mut out = [first[0]; C];
    let mut at = 0;
    while at < A {
        out[at] = first[at];
        at += 1;
    }
    while at < C {
        out[at] = second[at - A];
        at += 1;
    }
    out
}

/// ⛔ TASK-644: `Wavelyne Phaser`'s styles — `Custom` (the phaser as it was) and the 69,
/// named by family and voiced in `devices::time::phaser::circuit`. ⚠ The reference's list is
/// not public, so these are ours to its count.
const PHASER_STYLES: &[&str] = &[
    "Custom",
    "Pedal 1",
    "Pedal 2",
    "Pedal 3",
    "Pedal 4",
    "Pedal 5",
    "Pedal 6",
    "Pedal 7",
    "Pedal 8",
    "Pedal 9",
    "Pedal 10",
    "Pedal 11",
    "Pedal 12",
    "Pedal 13",
    "Pedal 14",
    "Pedal 15",
    "Pedal 16",
    "Vibe 1",
    "Vibe 2",
    "Vibe 3",
    "Vibe 4",
    "Vibe 5",
    "Vibe 6",
    "Rack 1",
    "Rack 2",
    "Rack 3",
    "Rack 4",
    "Rack 5",
    "Rack 6",
    "Rack 7",
    "Rack 8",
    "Rack 9",
    "Rack 10",
    "Rack 11",
    "Rack 12",
    "Dual 1",
    "Dual 2",
    "Dual 3",
    "Dual 4",
    "Dual 5",
    "Dual 6",
    "Dual 7",
    "Dual 8",
    "Odd 1",
    "Odd 2",
    "Odd 3",
    "Odd 4",
    "Odd 5",
    "Odd 6",
    "Odd 7",
    "Odd 8",
    "Odd 9",
    "Odd 10",
    "Modern 1",
    "Modern 2",
    "Modern 3",
    "Modern 4",
    "Modern 5",
    "Modern 6",
    "Modern 7",
    "Modern 8",
    "Modern 9",
    "Modern 10",
    "Modern 11",
    "Modern 12",
    "Modern 13",
    "Modern 14",
    "Modern 15",
    "Modern 16",
    "Modern 17",
];

/// `Wavelyne Phaser`'s controls, in panel order.
const PHASER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "stages",
        "Stages",
        Unit::Count,
        4.0,
        24.0,
        8.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "rate",
        "Rate",
        Unit::Hertz,
        0.01,
        10.0,
        0.4,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "depth",
        "Depth",
        Unit::Percent,
        0.0,
        100.0,
        70.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "centre",
        "Centre",
        Unit::Hertz,
        100.0,
        8000.0,
        900.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "spread",
        "Spread",
        Unit::Octaves,
        0.5,
        5.0,
        2.5,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "feedback",
        "Feedback",
        Unit::Percent,
        -95.0,
        95.0,
        40.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "envelope",
        "Envelope Amount",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ⛔⛔ TASK-644, appended (a project keeps its controls by position): the
    // styles and their editor, the drive stages, and the shared modulation
    // source. ⚠ Style 0, `Custom`, with every editor control at `Style`, is the
    // phaser as it always was.
    ParamSpec::choice("style", "Style", PHASER_STYLES, 0.0),
    ParamSpec::new(
        "peaks",
        "Peaks",
        Unit::Count,
        0.0,
        12.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "resonance_offset",
        "Resonance Offset",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "notch_colour",
        "Notch Colour",
        &["Style", "Filled", "Deep"],
        0.0,
    ),
    ParamSpec::choice("intensity", "Intensity", &["Style", "Normal", "High"], 0.0),
    ParamSpec::choice(
        "circuit_polarity",
        "Circuit Polarity",
        &["Style", "Positive", "Negative"],
        0.0,
    ),
    ParamSpec::choice(
        "resonance_polarity",
        "Resonance Polarity",
        &["Style", "Positive", "Negative"],
        0.0,
    ),
    ParamSpec::choice(
        "character",
        "Character",
        crate::devices::drive_character::Character::NAMES,
        0.0,
    ),
    ParamSpec::new(
        "input_drive",
        "Input Drive",
        Unit::Decibels,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "output_drive",
        "Output Drive",
        Unit::Decibels,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "mod_source",
        "Mod Source",
        crate::devices::motion::Source::NAMES,
        0.0,
    ),
    ParamSpec::new(
        "mod_depth",
        "Mod Depth",
        Unit::Octaves,
        -10.0,
        10.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice(
        "lfo_shape",
        "LFO Shape",
        crate::devices::motion::Wave::NAMES,
        0.0,
    ),
    ParamSpec::choice("grid", "Grid", crate::devices::motion::GRID_NAMES, 1.0),
    ParamSpec::new(
        "bars",
        "Bars",
        Unit::Count,
        1.0,
        8.0,
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "swing",
        "Swing",
        Unit::Percent,
        -75.0,
        75.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "threshold",
        "Threshold",
        Unit::Decibels,
        -60.0,
        0.0,
        -30.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "sensitivity",
        "Sensitivity",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.1,
        5_000.0,
        10.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "decay",
        "Decay",
        Unit::Milliseconds,
        1.0,
        5_000.0,
        200.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "sustain",
        "Sustain",
        Unit::Percent,
        0.0,
        100.0,
        60.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "release",
        "Release",
        Unit::Milliseconds,
        0.1,
        5_000.0,
        100.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "smoothing",
        "Smoothing",
        Unit::Milliseconds,
        0.0,
        2_000.0,
        0.0,
        Taper::Squared,
        0,
    ),
    ParamSpec::choice(
        "trigger_source",
        "Trigger Source",
        crate::devices::motion::TriggerFrom::NAMES,
        0.0,
    ),
    ParamSpec::choice(
        "midi_source",
        "MIDI Source",
        crate::devices::motion::MidiValue::NAMES,
        0.0,
    ),
    ParamSpec::new(
        "cc_number",
        "CC Number",
        Unit::Count,
        0.0,
        127.0,
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "response_curve",
        "Response Curve",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "steps",
        "Steps",
        Unit::Count,
        1.0,
        16.0,
        8.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "step_glide",
        "Step Glide",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "follower_mode",
        "Follower Mode",
        &["Level", "Transient"],
        0.0,
    ),
    ParamSpec::new(
        "resonance_mod",
        "Resonance Mod",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "offset_mod",
        "Offset Mod",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "frequency_offset",
        "Frequency Offset",
        Unit::Octaves,
        -2.0,
        2.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice("mod_phase", "Mod Phase", &["Same", "Inverted"], 0.0),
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
    ParamSpec::choice("lfo_range", "LFO Range", LFO_RANGES, 0.0),
];

/// ⛔ TASK-644/645: the LFO's rate as it reads, or ten times faster — the
/// references' audio-rate LFOs without re-ranging a Rate a project keeps.
const LFO_RANGES: &[&str] = &["x1", "x10"];

/// ⛔⛔ TASK-645, appended to `Wavelyne Filter`'s controls (a project keeps
/// its controls by position): filters 2–4, each its own block.
macro_rules! filter_block {
    ($n:literal) => {
        [
            ParamSpec::new(
                concat!("filter", $n, "_frequency"),
                concat!("Filter ", $n, " Frequency"),
                Unit::Hertz,
                20.0,
                20_000.0,
                2_000.0,
                Taper::Logarithmic,
                0,
            ),
            ParamSpec::new(
                concat!("filter", $n, "_resonance"),
                concat!("Filter ", $n, " Resonance"),
                Unit::Percent,
                0.0,
                100.0,
                20.0,
                Taper::Linear,
                0,
            ),
            ParamSpec::choice(
                concat!("filter", $n, "_style"),
                concat!("Filter ", $n, " Style"),
                crate::devices::resonant_lists::STYLES,
                0.0,
            ),
            ParamSpec::choice(
                concat!("filter", $n, "_shape"),
                concat!("Filter ", $n, " Shape"),
                crate::devices::resonant_lists::SHAPES,
                0.0,
            ),
            ParamSpec::choice(
                concat!("filter", $n, "_slope"),
                concat!("Filter ", $n, " Slope"),
                crate::devices::resonant_lists::SLOPES,
                3.0,
            ),
            ParamSpec::new(
                concat!("filter", $n, "_drive"),
                concat!("Filter ", $n, " Drive"),
                Unit::Decibels,
                -12.0,
                24.0,
                0.0,
                Taper::Linear,
                1,
            ),
            ParamSpec::choice(
                concat!("filter", $n, "_character"),
                concat!("Filter ", $n, " Character"),
                crate::devices::drive_character::Character::NAMES,
                0.0,
            ),
            ParamSpec::new(
                concat!("filter", $n, "_mod_depth"),
                concat!("Filter ", $n, " Mod Depth"),
                Unit::Octaves,
                -10.0,
                10.0,
                2.0,
                Taper::Linear,
                2,
            ),
            ParamSpec::new(
                concat!("filter", $n, "_offset"),
                concat!("Filter ", $n, " Offset"),
                Unit::Octaves,
                -2.0,
                2.0,
                0.0,
                Taper::Linear,
                2,
            ),
            ParamSpec::new(
                concat!("filter", $n, "_delay"),
                concat!("Filter ", $n, " Delay"),
                Unit::Milliseconds,
                0.0,
                50.0,
                0.0,
                Taper::Squared,
                1,
            ),
            ParamSpec::new(
                concat!("filter", $n, "_level"),
                concat!("Filter ", $n, " Level"),
                Unit::Decibels,
                -36.0,
                12.0,
                0.0,
                Taper::Linear,
                1,
            ),
            ParamSpec::new(
                concat!("filter", $n, "_pan"),
                concat!("Filter ", $n, " Pan"),
                Unit::Percent,
                -100.0,
                100.0,
                0.0,
                Taper::Linear,
                0,
            ),
        ]
    };
}

/// `Wavelyne Filter`'s controls, as one array, so the appended blocks can be
/// built by [`filter_block`]. ⚠ Read through [`FILTER_PARAMS`].
const FILTER_ALL: [ParamSpec; 85] = {
    let own = FILTER_OWN;
    let blocks = [filter_block!(2), filter_block!(3), filter_block!(4)];
    let mut all = [own[0]; 85];
    let mut at = 0;
    while at < own.len() {
        all[at] = own[at];
        at += 1;
    }
    let mut block = 0;
    while block < 3 {
        let mut inner = 0;
        while inner < 12 {
            all[own.len() + block * 12 + inner] = blocks[block][inner];
            inner += 1;
        }
        block += 1;
    }
    all
};

/// `Wavelyne Filter`'s controls, in panel order.
const FILTER_PARAMS: &[ParamSpec] = &FILTER_ALL;

/// `Wavelyne Filter`'s own controls: filter 1 (the old one), the routing and
/// the shared modulation; filters 2–4 follow in [`FILTER_ALL`].
const FILTER_OWN: [ParamSpec; 49] = [
    ParamSpec::new(
        "cutoff",
        "Cutoff",
        Unit::Hertz,
        20.0,
        20000.0,
        1200.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "resonance",
        "Resonance",
        Unit::Percent,
        0.0,
        100.0,
        20.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "topology",
        "Topology",
        &["Ladder", "Diode", "State variable"],
        0.0,
    ),
    ParamSpec::choice(
        "slope",
        "Slope",
        &["12 dB/oct", "18 dB/oct", "24 dB/oct"],
        2.0,
    ),
    ParamSpec::choice(
        "mode",
        "Mode",
        &["Low pass", "Band pass", "High pass", "Notch"],
        0.0,
    ),
    ParamSpec::new(
        "drive",
        "Drive",
        Unit::Decibels,
        -12.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "envelope",
        "Envelope Amount",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.1,
        500.0,
        5.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "release",
        "Release",
        Unit::Milliseconds,
        5.0,
        2000.0,
        120.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "lfo_rate",
        "LFO Rate",
        Unit::Hertz,
        0.01,
        20.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice(
        "lfo_shape",
        "LFO Shape",
        &["Sine", "Triangle", "Ramp", "Square"],
        0.0,
    ),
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
    // ⛔⛔ TASK-645, appended (a project keeps its controls by position): up to
    // four filters, their routing, filter 1's new styles, shapes and slopes
    // (each opening with "what the old control says"), and the shared
    // modulation. ⚠ At these defaults the filter is the one it always was.
    ParamSpec::choice("filter_count", "Filter Count", &["1", "2", "3", "4"], 0.0),
    ParamSpec::choice(
        "routing",
        "Routing",
        crate::devices::resonant_lists::ROUTINGS,
        0.0,
    ),
    ParamSpec::choice(
        "channel_split",
        "Channel Split",
        crate::devices::resonant_lists::SPLITS,
        0.0,
    ),
    ParamSpec::new(
        "input",
        "Input",
        Unit::Decibels,
        -36.0,
        36.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -36.0,
        36.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "filter1_style",
        "Filter 1 Style",
        crate::devices::resonant_lists::FILTER1_STYLES,
        0.0,
    ),
    ParamSpec::choice(
        "filter1_shape",
        "Filter 1 Shape",
        crate::devices::resonant_lists::FILTER1_SHAPES,
        0.0,
    ),
    ParamSpec::choice(
        "filter1_slope",
        "Filter 1 Slope",
        crate::devices::resonant_lists::FILTER1_SLOPES,
        0.0,
    ),
    ParamSpec::choice(
        "filter1_character",
        "Filter 1 Character",
        crate::devices::drive_character::Character::NAMES,
        0.0,
    ),
    ParamSpec::new(
        "filter1_mod_depth",
        "Filter 1 Mod Depth",
        Unit::Octaves,
        -10.0,
        10.0,
        2.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "filter1_offset",
        "Filter 1 Offset",
        Unit::Octaves,
        -2.0,
        2.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "filter1_delay",
        "Filter 1 Delay",
        Unit::Milliseconds,
        0.0,
        50.0,
        0.0,
        Taper::Squared,
        1,
    ),
    ParamSpec::new(
        "filter1_level",
        "Filter 1 Level",
        Unit::Decibels,
        -36.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "filter1_pan",
        "Filter 1 Pan",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "mod_source",
        "Mod Source",
        crate::devices::motion::Source::NAMES,
        0.0,
    ),
    ParamSpec::new(
        "mod_amount",
        "Mod Amount",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("grid", "Grid", crate::devices::motion::GRID_NAMES, 1.0),
    ParamSpec::new(
        "bars",
        "Bars",
        Unit::Count,
        1.0,
        8.0,
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "swing",
        "Swing",
        Unit::Percent,
        -75.0,
        75.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "threshold",
        "Threshold",
        Unit::Decibels,
        -60.0,
        0.0,
        -30.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "sensitivity",
        "Sensitivity",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "decay",
        "Decay",
        Unit::Milliseconds,
        1.0,
        5_000.0,
        200.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "sustain",
        "Sustain",
        Unit::Percent,
        0.0,
        100.0,
        60.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "smoothing",
        "Smoothing",
        Unit::Milliseconds,
        0.0,
        2_000.0,
        0.0,
        Taper::Squared,
        0,
    ),
    ParamSpec::choice(
        "trigger_source",
        "Trigger Source",
        crate::devices::motion::TriggerFrom::NAMES,
        0.0,
    ),
    ParamSpec::choice(
        "midi_source",
        "MIDI Source",
        crate::devices::motion::MidiValue::NAMES,
        0.0,
    ),
    ParamSpec::new(
        "cc_number",
        "CC Number",
        Unit::Count,
        0.0,
        127.0,
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "response_curve",
        "Response Curve",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "steps",
        "Steps",
        Unit::Count,
        1.0,
        16.0,
        8.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "step_glide",
        "Step Glide",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "follower_mode",
        "Follower Mode",
        &["Level", "Transient"],
        0.0,
    ),
    ParamSpec::new(
        "resonance_mod",
        "Resonance Mod",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "level_mod",
        "Level Mod",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("mod_phase", "Mod Phase", &["Same", "Inverted"], 0.0),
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
    ParamSpec::choice("key_source", "Key Source", &["Input", "Side-chain"], 0.0),
    ParamSpec::choice("lfo_range", "LFO Range", LFO_RANGES, 0.0),
];

/// crucible's controls, in panel order.
/// ⛔⛔ **THE MACRO ROW** — four knobs above the virtual keyboard.
///
/// ▶ **Owner's design, 2026-08-29:** *"one Pitch Mod knob in the row that
/// scales depth, driving the mod matrix for wavetable sounds and vibrato_depth
/// for modelled ones — so a violin gets more violin vibrato and a synth gets
/// more LFO. That honours both your 'any instrument' requirement and the
/// realism lock."* The other three are `Reverb`, `Delay` and `Drive`, named
/// plainly at the owner's instruction after Scorch's words were ruled out by
/// § 1's own *"no name shipped by another product"*.
///
/// ⛔ **They are MACROS: one control surface over each engine's OWN
/// parameters**, not four effects bolted after the instrument.
/// `src/bowed.rs` in MIDI Master's shared `synth` (pinned at `shared-v25`)
/// makes the argument itself — *"real vibrato sounds alive
/// and LFO-on-pitch does [not]"* — so `Pitch Mod` widens a violin's own vibrato
/// rather than wobbling its output.
///
/// ## ⚠ Why this is a macro and not a shared `const`
///
/// Rust cannot concatenate two `const` slices, and an instrument's own controls
/// have to come **before** the row so the panel draws them in that order. ⛔ The
/// alternative — writing the four out again per instrument — is four devices'
/// worth of duplication and four places for a range to drift. This expands the
/// one definition into each array, and [`MACRO_PARAMS`] is that same expansion
/// with no owner controls in front of it.
///
/// ⚠ **And a `; then` arm for controls that come AFTER the row** — TASK-378's
/// envelopes on `Wavelyne Modelled Synth`. ⛔ A saved project stores a control by its index, so
/// a control added to an instrument that already shipped goes after everything
/// it had, and the row is part of what it had.
macro_rules! with_macro_row {
    ($($own:expr),* ; then $($after:expr),* $(,)?) => {
        &[
            $($own,)*
            ParamSpec::new(
                "macro_reverb",
                "Reverb",
                Unit::Percent,
                0.0,
                100.0,
                0.0,
                Taper::Linear,
                0,
            ),
            ParamSpec::new(
                "macro_delay",
                "Delay",
                Unit::Percent,
                0.0,
                100.0,
                0.0,
                Taper::Linear,
                0,
            ),
            ParamSpec::new(
                "macro_drive",
                "Drive",
                Unit::Percent,
                0.0,
                100.0,
                0.0,
                Taper::Linear,
                0,
            ),
            ParamSpec::new(
                "macro_pitch",
                "Pitch Mod",
                Unit::Percent,
                0.0,
                100.0,
                0.0,
                Taper::Linear,
                0,
            ),
            $($after,)*
        ]
    };
    // ⚠ Nothing after the row: the arm above with an empty tail, so the row
    // is written once.
    ($($own:expr),* $(,)?) => {
        with_macro_row![$($own),* ; then]
    };
}

/// ⛔ **The row on its own** — what the panel above the keyboard draws.
///
/// ⚠ The same expansion every instrument gets, with nothing in front of it, so
/// the row and the devices cannot disagree about a range or a name.
pub const MACRO_PARAMS: &[ParamSpec] = with_macro_row![];

/// ⛔ **How many controls the row adds**, so a device's index constants cannot
/// drift from its length.
pub const MACRO_COUNT: usize = MACRO_PARAMS.len();

/// ⛔ **The thirteen engines the imported synth has**, in `EngineKind::ALL`'s
/// order.
///
/// ⚠ **One list, two devices.** `Wavelyne Modelled Synth` and `Wavelyne Section Player` both select an engine,
/// and two copies of these names would be two chances for the selectors to
/// disagree about what index `9` is — which is a device that plays the wrong
/// instrument and no test that could tell.
const ENGINE_NAMES: &[&str] = &[
    "Wavetable",
    "Modal",
    "String",
    "Bowed",
    "Wind",
    "Piano",
    "Reed",
    "Vocal",
    "Percussion",
    "World Perc",
    "Impact",
    "Drum Machine",
    "Signature",
];

/// ⛔ **What a `Shape` selector offers** — `contour::Starting::NAMES`, the
/// starting shapes of Handscore's envelope editor, then **Drawn**: the shape
/// drawn by hand in the editor, kept beside the controls in the device's own
/// block (`StockDevice::load_state`). ⚠ Its own `const` because a `ParamSpec`
/// needs a `&'static [&str]`; `devices::instrument`'s tests hold it to the
/// runtime's list so the two cannot drift.
const SHAPE_CHOICES: &[&str] = &["Init", "Pluck", "Pad", "Swell", "Gate", "Bounce", "Drawn"];

/// ⛔ **One of `Wavelyne Modelled Synth`'s envelope controls** — TASK-378. `$field` picks
/// which of the ten; `$key` and `$name` say which envelope.
///
/// ⚠ A macro because each of the four envelopes has the same ten controls,
/// and forty hand-written specs would be forty chances for one range to drift
/// from its siblings. The ids are `env_<key>_<field>`, stable for ever.
macro_rules! envelope_param {
    (on, $key:literal, $name:literal) => {
        ParamSpec::choice(
            concat!("env_", $key, "_on"),
            concat!($name, " Envelope"),
            &["Off", "On"],
            0.0,
        )
    };
    (depth, $key:literal, $name:literal) => {
        ParamSpec::new(
            concat!("env_", $key, "_depth"),
            concat!($name, " Depth"),
            Unit::Percent,
            -100.0,
            100.0,
            100.0,
            Taper::Linear,
            0,
        )
    };
    (shape_a, $key:literal, $name:literal) => {
        ParamSpec::choice(
            concat!("env_", $key, "_shape_a"),
            concat!($name, " Shape A"),
            SHAPE_CHOICES,
            0.0,
        )
    };
    (shape_b, $key:literal, $name:literal) => {
        ParamSpec::choice(
            concat!("env_", $key, "_shape_b"),
            concat!($name, " Shape B"),
            SHAPE_CHOICES,
            0.0,
        )
    };
    (morph, $key:literal, $name:literal) => {
        ParamSpec::new(
            concat!("env_", $key, "_morph"),
            concat!($name, " Morph"),
            Unit::Percent,
            0.0,
            100.0,
            0.0,
            Taper::Linear,
            0,
        )
    };
    (scale, $key:literal, $name:literal) => {
        ParamSpec::new(
            concat!("env_", $key, "_scale"),
            concat!($name, " Time Scale"),
            Unit::None,
            0.25,
            4.0,
            1.0,
            Taper::Logarithmic,
            2,
        )
    };
    (velocity, $key:literal, $name:literal) => {
        ParamSpec::new(
            concat!("env_", $key, "_velocity"),
            concat!($name, " Velocity"),
            Unit::Percent,
            0.0,
            100.0,
            0.0,
            Taper::Linear,
            0,
        )
    };
    (key, $key:literal, $name:literal) => {
        ParamSpec::new(
            concat!("env_", $key, "_key"),
            concat!($name, " Key Tracking"),
            Unit::Percent,
            -100.0,
            100.0,
            0.0,
            Taper::Linear,
            0,
        )
    };
    (sync, $key:literal, $name:literal) => {
        ParamSpec::choice(
            concat!("env_", $key, "_sync"),
            concat!($name, " Tempo Lock"),
            &["Off", "On"],
            0.0,
        )
    };
    (trigger, $key:literal, $name:literal) => {
        ParamSpec::choice(
            concat!("env_", $key, "_trigger"),
            concat!($name, " Trigger"),
            &["Retrigger", "Legato", "Each Bar"],
            0.0,
        )
    };
}

/// ⛔⛔ **`Wavelyne Modelled Synth`'s controls**: its own three, the macro row, then — since
/// TASK-378 — Freally Handscore's envelopes: Volume, Filter, Pitch and Pan,
/// ten controls each, in `devices::instrument::crucible`'s order.
///
/// ▶ **The envelopes are what Handscore's voice layer and envelope editor
/// became** (owner, 2026-10-31: keep the better, measured). Each envelope's
/// shapes are a choice of the editor's starting shapes; its depth, morph, time
/// scale, tracking, tempo lock and trigger are knobs a lane can automate.
///
/// ⚠ **Every envelope is off by default**, and off is the engine exactly as it
/// was — the 4,983 factory renders of `the_factory_sounds_the_same` cannot move.
const MODELLED_SYNTH_PARAMS: &[ParamSpec] = with_macro_row![
    ParamSpec::choice("engine", "Engine", ENGINE_NAMES, 0.0),
    ParamSpec::new(
        "glide",
        "Glide",
        Unit::Milliseconds,
        0.0,
        2000.0,
        0.0,
        Taper::Squared,
        0,
    ),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    );
    then
    envelope_param!(on, "amp", "Volume"),
    envelope_param!(depth, "amp", "Volume"),
    envelope_param!(shape_a, "amp", "Volume"),
    envelope_param!(shape_b, "amp", "Volume"),
    envelope_param!(morph, "amp", "Volume"),
    envelope_param!(scale, "amp", "Volume"),
    envelope_param!(velocity, "amp", "Volume"),
    envelope_param!(key, "amp", "Volume"),
    envelope_param!(sync, "amp", "Volume"),
    envelope_param!(trigger, "amp", "Volume"),
    envelope_param!(on, "filter", "Filter"),
    envelope_param!(depth, "filter", "Filter"),
    envelope_param!(shape_a, "filter", "Filter"),
    envelope_param!(shape_b, "filter", "Filter"),
    envelope_param!(morph, "filter", "Filter"),
    envelope_param!(scale, "filter", "Filter"),
    envelope_param!(velocity, "filter", "Filter"),
    envelope_param!(key, "filter", "Filter"),
    envelope_param!(sync, "filter", "Filter"),
    envelope_param!(trigger, "filter", "Filter"),
    envelope_param!(on, "pitch", "Pitch"),
    envelope_param!(depth, "pitch", "Pitch"),
    envelope_param!(shape_a, "pitch", "Pitch"),
    envelope_param!(shape_b, "pitch", "Pitch"),
    envelope_param!(morph, "pitch", "Pitch"),
    envelope_param!(scale, "pitch", "Pitch"),
    envelope_param!(velocity, "pitch", "Pitch"),
    envelope_param!(key, "pitch", "Pitch"),
    envelope_param!(sync, "pitch", "Pitch"),
    envelope_param!(trigger, "pitch", "Pitch"),
    envelope_param!(on, "pan", "Pan"),
    envelope_param!(depth, "pan", "Pan"),
    envelope_param!(shape_a, "pan", "Pan"),
    envelope_param!(shape_b, "pan", "Pan"),
    envelope_param!(morph, "pan", "Pan"),
    envelope_param!(scale, "pan", "Pan"),
    envelope_param!(velocity, "pan", "Pan"),
    envelope_param!(key, "pan", "Pan"),
    envelope_param!(sync, "pan", "Pan"),
    envelope_param!(trigger, "pan", "Pan"),
];

/// ⛔ **`Wavelyne Multiband`'s controls, its appended per-band blocks generated** — TASK-625.
///
/// ▶ Six bands' seventeen appended controls and bands 5 and 6's first blocks, written out by
/// hand, are a hundred and sixteen chances to point band 4's link at band 5's; one definition
/// expanded per band is none. `late` lists the bands whose first block comes after the globals
/// (5 and 6); `extra` each band and where its floating centre sits by default.
macro_rules! multiband_params {
    ([$($head:expr),* $(,)?]; late: $($late:literal),+; extra: $($band:literal => $centre:expr),+ $(,)?) => {
        &[
            $($head,)*
            $(
                ParamSpec::new(
                    concat!("band", $late, "_threshold"),
                    concat!("Band ", $late, " Threshold"),
                    Unit::Decibels,
                    -60.0,
                    0.0,
                    -18.0,
                    Taper::Linear,
                    1,
                ),
                ParamSpec::new(
                    concat!("band", $late, "_ratio_down"),
                    concat!("Band ", $late, " Ratio Down"),
                    Unit::Ratio,
                    1.0,
                    20.0,
                    2.0,
                    Taper::Logarithmic,
                    2,
                ),
                ParamSpec::new(
                    concat!("band", $late, "_ratio_up"),
                    concat!("Band ", $late, " Ratio Up"),
                    Unit::Ratio,
                    1.0,
                    10.0,
                    1.0,
                    Taper::Logarithmic,
                    2,
                ),
                ParamSpec::new(
                    concat!("band", $late, "_attack"),
                    concat!("Band ", $late, " Attack"),
                    Unit::Milliseconds,
                    0.1,
                    300.0,
                    10.0,
                    Taper::Logarithmic,
                    2,
                ),
                ParamSpec::new(
                    concat!("band", $late, "_release"),
                    concat!("Band ", $late, " Release"),
                    Unit::Milliseconds,
                    5.0,
                    2_000.0,
                    150.0,
                    Taper::Logarithmic,
                    0,
                ),
                ParamSpec::new(
                    concat!("band", $late, "_gain"),
                    concat!("Band ", $late, " Gain"),
                    Unit::Decibels,
                    -24.0,
                    24.0,
                    0.0,
                    Taper::Linear,
                    1,
                ),
                ParamSpec::choice(
                    concat!("band", $late, "_state"),
                    concat!("Band ", $late),
                    MULTIBAND_STATES,
                    0.0,
                ),
            )+
            $(
                ParamSpec::new(
                    concat!("band", $band, "_knee"),
                    concat!("Band ", $band, " Knee"),
                    Unit::Decibels,
                    0.0,
                    24.0,
                    6.0,
                    Taper::Linear,
                    1,
                ),
                ParamSpec::new(
                    concat!("band", $band, "_range"),
                    concat!("Band ", $band, " Range"),
                    Unit::Decibels,
                    0.0,
                    60.0,
                    60.0,
                    Taper::Linear,
                    1,
                ),
                ParamSpec::choice(
                    concat!("band", $band, "_mode"),
                    concat!("Band ", $band, " Mode"),
                    &["Compress", "Expand"],
                    0.0,
                ),
                ParamSpec::new(
                    concat!("band", $band, "_gap"),
                    concat!("Band ", $band, " Gap"),
                    Unit::Decibels,
                    0.0,
                    48.0,
                    0.0,
                    Taper::Linear,
                    1,
                ),
                ParamSpec::choice(
                    concat!("band", $band, "_down"),
                    concat!("Band ", $band, " Down"),
                    &["Off", "On"],
                    1.0,
                ),
                ParamSpec::choice(
                    concat!("band", $band, "_up"),
                    concat!("Band ", $band, " Up"),
                    &["Off", "On"],
                    1.0,
                ),
                ParamSpec::new(
                    concat!("band", $band, "_lookahead"),
                    concat!("Band ", $band, " Lookahead"),
                    Unit::Percent,
                    0.0,
                    100.0,
                    100.0,
                    Taper::Linear,
                    0,
                ),
                ParamSpec::choice(
                    concat!("band", $band, "_floating"),
                    concat!("Band ", $band, " Floating"),
                    &["Off", "On"],
                    0.0,
                ),
                ParamSpec::new(
                    concat!("band", $band, "_frequency"),
                    concat!("Band ", $band, " Frequency"),
                    Unit::Hertz,
                    20.0,
                    20_000.0,
                    $centre,
                    Taper::Logarithmic,
                    0,
                ),
                ParamSpec::new(
                    concat!("band", $band, "_q"),
                    concat!("Band ", $band, " Q"),
                    Unit::None,
                    0.3,
                    40.0,
                    1.0,
                    Taper::Logarithmic,
                    2,
                ),
                ParamSpec::choice(
                    concat!("band", $band, "_trigger"),
                    concat!("Band ", $band, " Trigger"),
                    &["Input", "Key"],
                    0.0,
                ),
                ParamSpec::choice(
                    concat!("band", $band, "_detect"),
                    concat!("Band ", $band, " Detect"),
                    &["Band", "Wide", "Free"],
                    0.0,
                ),
                ParamSpec::new(
                    concat!("band", $band, "_detect_low"),
                    concat!("Band ", $band, " Detect Low"),
                    Unit::Hertz,
                    20.0,
                    20_000.0,
                    200.0,
                    Taper::Logarithmic,
                    0,
                ),
                ParamSpec::new(
                    concat!("band", $band, "_detect_high"),
                    concat!("Band ", $band, " Detect High"),
                    Unit::Hertz,
                    20.0,
                    20_000.0,
                    5_000.0,
                    Taper::Logarithmic,
                    0,
                ),
                ParamSpec::new(
                    concat!("band", $band, "_link"),
                    concat!("Band ", $band, " Link"),
                    Unit::Percent,
                    0.0,
                    100.0,
                    100.0,
                    Taper::Linear,
                    0,
                ),
                ParamSpec::choice(
                    concat!("band", $band, "_channels"),
                    concat!("Band ", $band, " Channels"),
                    &["Stereo", "Mid", "Side"],
                    0.0,
                ),
                ParamSpec::new(
                    concat!("band", $band, "_mid_side"),
                    concat!("Band ", $band, " Mid/Side"),
                    Unit::Percent,
                    -100.0,
                    100.0,
                    0.0,
                    Taper::Linear,
                    0,
                ),
            )+
        ]
    };
}

/// `Wavelyne Multiband`'s controls: three crossovers, then a block of seven per band, then
/// the two global ones.
///
/// ⛔ **The per-band blocks are seven wide and `devices::multiband::band_base`
/// is the only place that arithmetic lives.** Thirty-three controls indexed by
/// hand is thirty-three chances to point the third band's threshold at the
/// second band's release, which is a device that works and is wrong.
///
/// ⚠ **Ratio Up defaults to 1:1**, which is off. Upward compression is the half
/// of this device that flatters a mix and ruins one, and a producer who opens it
/// should hear their own signal until they ask for something else.
///
/// ⛔ **TASK-625 appended, never reordered**: the globals after Output, then bands 5 and 6's
/// first blocks (the seven bands 1–4 have), then a block of seventeen per band for all six
/// (`devices::multiband::extra_base`). Every appended default is what the device did before, so an
/// old project opens sounding as it did.
const MULTIBAND_PARAMS: &[ParamSpec] = multiband_params!([
    ParamSpec::new(
        "crossover_1",
        "Crossover 1",
        Unit::Hertz,
        30.0,
        500.0,
        120.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "crossover_2",
        "Crossover 2",
        Unit::Hertz,
        200.0,
        3_000.0,
        800.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "crossover_3",
        "Crossover 3",
        Unit::Hertz,
        1_500.0,
        16_000.0,
        5_000.0,
        Taper::Logarithmic,
        0,
    ),
    // ── Band 1, Low ───────────────────────────────────────────
    ParamSpec::new(
        "band1_threshold",
        "Low Threshold",
        Unit::Decibels,
        -60.0,
        0.0,
        -18.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band1_ratio_down",
        "Low Ratio Down",
        Unit::Ratio,
        1.0,
        20.0,
        2.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "band1_ratio_up",
        "Low Ratio Up",
        Unit::Ratio,
        1.0,
        10.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "band1_attack",
        "Low Attack",
        Unit::Milliseconds,
        0.1,
        300.0,
        10.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "band1_release",
        "Low Release",
        Unit::Milliseconds,
        5.0,
        2_000.0,
        150.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "band1_gain",
        "Low Gain",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("band1_state", "Low", MULTIBAND_STATES, 0.0),
    // ── Band 2, Low Mid ───────────────────────────────────────────
    ParamSpec::new(
        "band2_threshold",
        "Low Mid Threshold",
        Unit::Decibels,
        -60.0,
        0.0,
        -18.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band2_ratio_down",
        "Low Mid Ratio Down",
        Unit::Ratio,
        1.0,
        20.0,
        2.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "band2_ratio_up",
        "Low Mid Ratio Up",
        Unit::Ratio,
        1.0,
        10.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "band2_attack",
        "Low Mid Attack",
        Unit::Milliseconds,
        0.1,
        300.0,
        10.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "band2_release",
        "Low Mid Release",
        Unit::Milliseconds,
        5.0,
        2_000.0,
        150.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "band2_gain",
        "Low Mid Gain",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("band2_state", "Low Mid", MULTIBAND_STATES, 0.0),
    // ── Band 3, High Mid ───────────────────────────────────────────
    ParamSpec::new(
        "band3_threshold",
        "High Mid Threshold",
        Unit::Decibels,
        -60.0,
        0.0,
        -18.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band3_ratio_down",
        "High Mid Ratio Down",
        Unit::Ratio,
        1.0,
        20.0,
        2.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "band3_ratio_up",
        "High Mid Ratio Up",
        Unit::Ratio,
        1.0,
        10.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "band3_attack",
        "High Mid Attack",
        Unit::Milliseconds,
        0.1,
        300.0,
        10.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "band3_release",
        "High Mid Release",
        Unit::Milliseconds,
        5.0,
        2_000.0,
        150.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "band3_gain",
        "High Mid Gain",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("band3_state", "High Mid", MULTIBAND_STATES, 0.0),
    // ── Band 4, High ───────────────────────────────────────────
    ParamSpec::new(
        "band4_threshold",
        "High Threshold",
        Unit::Decibels,
        -60.0,
        0.0,
        -18.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band4_ratio_down",
        "High Ratio Down",
        Unit::Ratio,
        1.0,
        20.0,
        2.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "band4_ratio_up",
        "High Ratio Up",
        Unit::Ratio,
        1.0,
        10.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "band4_attack",
        "High Attack",
        Unit::Milliseconds,
        0.1,
        300.0,
        10.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "band4_release",
        "High Release",
        Unit::Milliseconds,
        5.0,
        2_000.0,
        150.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "band4_gain",
        "High Gain",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("band4_state", "High", MULTIBAND_STATES, 0.0),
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
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ── TASK-625: the globals ─────────────────────────────────────────────
    ParamSpec::new("bands", "Bands", Unit::Count, 1.0, 6.0, 4.0, Taper::Linear, 0),
    ParamSpec::new(
        "crossover_4",
        "Crossover 4",
        Unit::Hertz,
        1_000.0,
        18_000.0,
        9_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "crossover_5",
        "Crossover 5",
        Unit::Hertz,
        2_000.0,
        20_000.0,
        14_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice(
        "crossover_phase",
        "Crossover Phase",
        &["Minimum", "Linear", "Adaptive"],
        0.0,
    ),
    ParamSpec::choice(
        "slope",
        "Slope",
        &["6 dB/oct", "12 dB/oct", "24 dB/oct", "36 dB/oct", "48 dB/oct"],
        2.0,
    ),
    ParamSpec::choice("oversampling", "Oversampling", &["Off", "2x", "4x"], 0.0),
    ParamSpec::new(
        "lookahead",
        "Lookahead",
        Unit::Milliseconds,
        0.0,
        20.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("listen", "Listen", &["Off", "Trigger", "Delta"], 0.0),
    ParamSpec::choice("mode", "Mode", &["Multiband", "Up and Down"], 0.0),
    ParamSpec::new(
        "depth",
        "Depth",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "time",
        "Time",
        Unit::Percent,
        10.0,
        1_000.0,
        100.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "input",
        "Input",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "upward",
        "Upward",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "downward",
        "Downward",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "threshold_offset",
        "Threshold Offset",
        Unit::Decibels,
        -30.0,
        30.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "range_offset",
        "Range Offset",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "release_mode",
        "Release Mode",
        &["Manual", "Auto", "Dense", "Smooth"],
        0.0,
    ),
]; late: 5, 6; extra: 1 => 100.0, 2 => 400.0, 3 => 1_600.0, 4 => 5_000.0, 5 => 8_000.0, 6 => 12_000.0);

/// What an `Wavelyne Multiband` band's state selector offers.
///
/// ⚠ **Not a switch**, so `Params::on` is not what reads it — and "Off" is not
/// one of them, because a band is never off: it is heard, silenced, the only
/// one heard, or heard untouched. ⚠ "Bypass" appended by TASK-625 (an old
/// project's 0, 1 and 2 mean what they did).
const MULTIBAND_STATES: &[&str] = &["Normal", "Mute", "Solo", "Bypass"];

/// ⛔ **The sync divisions every tempo-locked device in the crate offers.**
///
/// ⚠ **One table, so a dotted eighth is a dotted eighth.** `Wavelyne Delay`, `Wavelyne Tape Echo`,
/// `Wavelyne Pitch Delay`, `Wavelyne Flanger` and `Wavelyne Phaser` all read it; two copies would be two delays on
/// the same division drifting apart, which a producer finds by ear and cannot
/// explain. `devices::echo::DIVISIONS` holds the numbers these labels name.
pub(crate) const SYNC_DIVISIONS: &[&str] =
    &["Free", "1/16", "1/8T", "1/8", "1/4T", "1/4", "1/2", "1 bar"];

/// ⛔ **`Wavelyne Tape Echo`'s Sync choices (TASK-642)**: [`SYNC_DIVISIONS`] first, unchanged
/// (a project stores the index), then 1/64 to 1/2 dotted and triplet, appended. The numbers are
/// `devices::echo_kit::NOTE_BEATS`; a test holds the two together.
pub(crate) const NOTE_SYNC: &[&str] = &[
    "Free", "1/16", "1/8T", "1/8", "1/4T", "1/4", "1/2", "1 bar", "1/64T", "1/64", "1/32T",
    "1/64D", "1/32", "1/16T", "1/32D", "1/16D", "1/8D", "1/2T", "1/4D", "1/2D",
];

/// ⛔ **`Wavelyne Tape Echo`'s styles (TASK-642)**: its own machine (the Medium selector's),
/// then thirty-one tone models of kinds of echo device — the primary reference's count — then
/// thirteen voicings the other references' delay modes add, every name ours; described by
/// behaviour in `tape_echo/styles.rs`.
pub(crate) const TAPE_ECHO_STYLES: &[&str] = &[
    "Machine",
    "Studio Fast",
    "Studio Slow",
    "Loop Box",
    "Three Head",
    "Valve Loop",
    "Pocket Tape",
    "Bucket Chorus",
    "Bucket Pedal",
    "Wet Can",
    "Spinning Drum",
    "Phone Line",
    "Medium Wave",
    "Broadcast Squash",
    "Distant Signal",
    "Handheld Radio",
    "Pristine",
    "Rack Analog",
    "First Digital",
    "Warm Swirl",
    "Lush Swirl",
    "Pitch Waver",
    "Tape Crunch",
    "Thick Bed",
    "Squashed",
    "Loop Limiter",
    "Full Fuzz",
    "Split Squash",
    "Smeared Drive",
    "Blur",
    "Glass Splash",
    "Echo Room",
    "Quiet Tape",
    "Drift Tape",
    "Squeezed Tape",
    "Bright Bucket",
    "Middle Analog",
    "Bright Digital",
    "Limited Digital",
    "Phase Echo",
    "Climbing Echo",
    "Octave Echo",
    "Backward Echo",
    "Rich Octave",
    "Ducked Fifth",
];

/// ⛔ The Polarity choices both echoes offer (TASK-642).
pub(crate) const ECHO_POLARITY: &[&str] = &[
    "Normal",
    "Line 1 Inverted",
    "Line 2 Inverted",
    "Both Inverted",
];

/// ⛔ The time-change choices both echoes offer (TASK-642): bent, faded or jumped.
pub(crate) const TIME_CHANGES: &[&str] = &["Bend", "Fade", "Jump"];

/// ⛔ The Sway Shape choices (TASK-642), `devices::echo_kit::WobbleShape`'s order.
pub(crate) const WOBBLE_SHAPES: &[&str] = &[
    "Triangle",
    "Sine",
    "Square",
    "Ramp",
    "Gliding Random",
    "Stepped Random",
];

/// `Wavelyne Tape Echo`'s controls, in panel order.
///
/// ⚠ **Stages is only meaningful when Medium is BBD**, and it stays on the panel
/// on tape rather than vanishing: a control that appears and disappears as
/// another moves is a panel a producer cannot learn.
const TAPE_ECHO_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "time",
        "Time",
        Unit::Milliseconds,
        10.0,
        4_000.0,
        375.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("sync", "Sync", NOTE_SYNC, 0.0),
    ParamSpec::new(
        "feedback",
        "Feedback",
        Unit::Percent,
        0.0,
        110.0,
        35.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("medium", "Medium", &["Tape", "BBD"], 0.0),
    ParamSpec::choice("stages", "Stages", &["1024", "2048", "4096"], 0.0),
    ParamSpec::choice("heads", "Heads", &["1", "2", "3", "4"], 0.0),
    ParamSpec::new(
        "wow",
        "Wow",
        Unit::Percent,
        0.0,
        100.0,
        20.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "flutter",
        "Flutter",
        Unit::Percent,
        0.0,
        100.0,
        25.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new("age", "Age", Unit::None, 0.0, 1.0, 0.4, Taper::Linear, 2),
    ParamSpec::new(
        "saturation",
        "Saturation",
        Unit::Decibels,
        0.0,
        18.0,
        4.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "noise",
        "Noise",
        Unit::Decibels,
        -96.0,
        -40.0,
        -84.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        30.0,
        Taper::Linear,
        0,
    ),
    // ⛔ TASK-642, appended: the styles, the modes, the rhythm, the style editor.
    ParamSpec::choice("style", "Style", TAPE_ECHO_STYLES, 0.0),
    ParamSpec::choice(
        "mode",
        "Mode",
        &["Single", "Dual", "Ping-Pong", "Rhythm", "Ratio"],
        0.0,
    ),
    ParamSpec::new(
        "time2",
        "Line 2 Time",
        Unit::Milliseconds,
        10.0,
        4_000.0,
        375.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("sync2", "Line 2 Sync", NOTE_SYNC, 0.0),
    ParamSpec::new(
        "ratio",
        "Time Ratio",
        Unit::None,
        0.25,
        4.0,
        1.5,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "balance",
        "Balance",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "cross_feedback",
        "Cross Feedback",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "feedback_balance",
        "Feedback Balance",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "routing",
        "Feedback Routing",
        &["Own", "Crossed", "Mixed", "Mixed Stable", "Series"],
        0.0,
    ),
    ParamSpec::choice("link", "Link", &["Off", "On"], 0.0),
    ParamSpec::new(
        "width",
        "Width",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "echo_offset",
        "Echo Offset",
        Unit::Milliseconds,
        0.0,
        25.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "groove",
        "Groove",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "feel",
        "Feel",
        Unit::Milliseconds,
        -50.0,
        50.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "accent",
        "Accent",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "accent2",
        "Line 2 Accent",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "repeats",
        "Repeats",
        Unit::Count,
        1.0,
        16.0,
        4.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice(
        "grid",
        "Grid",
        &["1/4", "1/8", "1/16", "1/32", "1/8T", "1/16T"],
        1.0,
    ),
    ParamSpec::new(
        "pattern_length",
        "Pattern Length",
        Unit::Count,
        1.0,
        8.0,
        4.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice(
        "tap_shape",
        "Tap Shape",
        &["Flat", "Decay", "Rise", "Swell", "Dip", "Cluster"],
        0.0,
    ),
    ParamSpec::new(
        "shape_amount",
        "Shape Amount",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "tap_pan",
        "Tap Pan",
        &[
            "Centre",
            "Stereo Pairs",
            "Left Right",
            "Right Left",
            "Narrow Alternate",
            "Sweep Left",
            "Sweep Right",
            "Spread",
        ],
        0.0,
    ),
    ParamSpec::new(
        "low_cut",
        "Low Cut",
        Unit::Hertz,
        10.0,
        2_000.0,
        10.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "high_cut",
        "High Cut",
        Unit::Hertz,
        500.0,
        20_000.0,
        20_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("cut_place", "Cut Placement", &["Loop", "Output"], 0.0),
    ParamSpec::new(
        "low_shelf",
        "Low Shelf",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "low_decay",
        "Low Decay",
        Unit::Decibels,
        -6.0,
        6.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "mid_gain",
        "Mid Gain",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "mid_frequency",
        "Mid Frequency",
        Unit::Hertz,
        200.0,
        8_000.0,
        1_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "mid_decay",
        "Mid Decay",
        Unit::Decibels,
        -6.0,
        6.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "high_shelf",
        "High Shelf",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "high_decay",
        "High Decay",
        Unit::Decibels,
        -6.0,
        6.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "diffusion",
        "Diffusion",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "diffusion_size",
        "Diffusion Size",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "diffusion_place",
        "Diffusion Placement",
        &["After", "Loop"],
        0.0,
    ),
    ParamSpec::new(
        "wobble",
        "Sway",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "wobble_rate",
        "Sway Rate",
        Unit::Hertz,
        0.1,
        256.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("wobble_shape", "Sway Shape", WOBBLE_SHAPES, 1.0),
    ParamSpec::choice(
        "wobble_target",
        "Sway Target",
        &["Both", "Feedback", "Output"],
        0.0,
    ),
    ParamSpec::new(
        "wobble_sync",
        "Sway Sync",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "wobble_balance",
        "Sway Balance",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "saturation_type",
        "Saturation Type",
        &[
            "Style",
            "Clean",
            "Tape",
            "Warm",
            "Pumping",
            "Dirty",
            "Hard Limit",
            "Soft Limit",
            "Warm Limit",
            "Bright Limit",
        ],
        0.0,
    ),
    ParamSpec::new(
        "output_saturation",
        "Output Saturation",
        Unit::Decibels,
        0.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "input",
        "Input",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("prime", "Prime Spacing", &["Off", "On"], 0.0),
    ParamSpec::choice("time_change", "Time Change", TIME_CHANGES, 0.0),
    ParamSpec::choice("multiplier", "Multiplier", &["1x", "2x", "4x", "8x"], 0.0),
    ParamSpec::new(
        "adjust",
        "Adjust",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("freeze", "Freeze", &["Off", "On"], 0.0),
    ParamSpec::choice("auto_gain", "Auto Gain", &["Off", "On"], 0.0),
    ParamSpec::choice("polarity", "Polarity", ECHO_POLARITY, 0.0),
    ParamSpec::new(
        "pan1",
        "Line 1 Pan",
        Unit::Percent,
        -100.0,
        100.0,
        -100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "pan2",
        "Line 2 Pan",
        Unit::Percent,
        -100.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "duck",
        "Duck",
        Unit::Decibels,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "duck_release",
        "Duck Release",
        Unit::Milliseconds,
        10.0,
        1000.0,
        150.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("midi_control", "MIDI Control", &["Off", "On"], 0.0),
];

/// `Wavelyne Pitch Delay`'s controls, in panel order.
///
/// ⚠ **Pitch is in semitones and Spread is in cents**, which is not an
/// inconsistency: one is a musical interval a producer chooses and the other is
/// a scatter they do not want to think about in twelfths.
const PITCH_DELAY_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "time",
        "Time",
        Unit::Milliseconds,
        10.0,
        2_000.0,
        300.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("sync", "Sync", SYNC_DIVISIONS, 0.0),
    ParamSpec::new(
        "grain_size",
        "Grain Size",
        Unit::Milliseconds,
        5.0,
        500.0,
        80.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "density",
        "Density",
        Unit::None,
        0.5,
        80.0,
        12.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "pitch",
        "Pitch",
        Unit::Semitones,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "spread",
        "Spread",
        Unit::Cents,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "spray",
        "Spray",
        Unit::Milliseconds,
        0.0,
        500.0,
        20.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "reverse",
        "Reverse",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "feedback",
        "Feedback",
        Unit::Percent,
        0.0,
        100.0,
        30.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "pan_width",
        "Pan Width",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "filter",
        "Filter",
        Unit::Hertz,
        500.0,
        20_000.0,
        9_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        40.0,
        Taper::Linear,
        0,
    ),
    // ⛔⛔ **TASK-646 (Phase M13): the flagship pitch delay — every control below is appended**,
    // so a project saved before it loads its twelve as it left them, and each new one starts
    // where the device sounded as it did. The splice engine, its stereo offsets, the feedback
    // routings, the wet path's cuts, gate/duck and levels; the grains' scale, count, offset,
    // shape and stretch; the X/Y morph, the two drawn shapes, the two effect slots, the
    // compressor and the seed.
    ParamSpec::choice("engine", "Engine", PITCH_DELAY_ENGINES, 0.0),
    ParamSpec::new(
        "splice",
        "Splice",
        Unit::Milliseconds,
        1.0,
        2_050.0,
        500.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("splice_sync", "Splice Sync", SYNC_DIVISIONS, 0.0),
    ParamSpec::new(
        "splice_fade",
        "Splice Fade",
        Unit::Milliseconds,
        2.0,
        1_000.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "pitch_offset",
        "Pitch Offset",
        Unit::Cents,
        -4_800.0,
        4_800.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "splice_offset",
        "Splice Offset",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "delay_offset",
        "Delay Offset",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "feedback_mode",
        "Feedback Mode",
        PITCH_DELAY_FEEDBACK_ROUTES,
        0.0,
    ),
    ParamSpec::new(
        "low_cut",
        "Low Cut",
        Unit::Hertz,
        1.0,
        5_000.0,
        1.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "threshold",
        "Threshold",
        Unit::Decibels,
        -60.0,
        0.0,
        -24.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "gate_duck",
        "Gate / Duck",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "gate_attack",
        "Attack",
        Unit::Milliseconds,
        0.1,
        500.0,
        10.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "gate_release",
        "Release",
        Unit::Milliseconds,
        5.0,
        2_000.0,
        200.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("gate_target", "Gate Target", PITCH_DELAY_GATE_TARGETS, 0.0),
    ParamSpec::new(
        "input",
        "Input",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("scale", "Scale", PITCH_DELAY_SCALES, 0.0),
    ParamSpec::new(
        "pitch_spray",
        "Pitch Spray",
        Unit::Semitones,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "grain_count",
        "Grain Count",
        Unit::Count,
        1.0,
        8.0,
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "grain_offset",
        "Grain Offset",
        Unit::Milliseconds,
        0.0,
        500.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "grain_shape",
        "Grain Shape",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "stretch",
        "Stretch",
        Unit::None,
        1.0,
        8.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("retrigger", "Retrigger", RETRIGGER_DIVISIONS, 0.0),
    ParamSpec::new(
        "morph_x",
        "Morph X",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "morph_y",
        "Morph Y",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "lfo1_rate",
        "LFO 1 Rate",
        Unit::Hertz,
        0.01,
        20.0,
        0.5,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("lfo1_sync", "LFO 1 Sync", SHAPE_SYNC_DIVISIONS, 0.0),
    ParamSpec::new(
        "lfo2_rate",
        "LFO 2 Rate",
        Unit::Hertz,
        0.01,
        20.0,
        0.25,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("lfo2_sync", "LFO 2 Sync", SHAPE_SYNC_DIVISIONS, 0.0),
    ParamSpec::new(
        "shape_humanise",
        "LFO Humanise",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("effect1", "Effect 1", PITCH_DELAY_EFFECTS, 0.0),
    ParamSpec::new(
        "effect1_mix",
        "Effect 1 Mix",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("effect2", "Effect 2", PITCH_DELAY_EFFECTS, 0.0),
    ParamSpec::new(
        "effect2_mix",
        "Effect 2 Mix",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "compressor",
        "Compressor",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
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
        "octave",
        "Octave",
        Unit::Octaves,
        -2.0,
        2.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "density_spray",
        "Density Spray",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "size_spray",
        "Size Spray",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("size_lock", "Size Lock", OFF_ON, 0.0),
    ParamSpec::new(
        "grain_mix",
        "Grain Mix",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("offset_lock", "Offset Lock", OFF_ON, 0.0),
];

/// `Wavelyne Pitch Delay`'s two engines (TASK-646): the grain cloud it had, and the splice.
const PITCH_DELAY_ENGINES: &[&str] = &["Grains", "Splice"];

/// ⛔ Where `Wavelyne Pitch Delay`'s feedback returns (TASK-646): each side to itself (as it
/// always did), both sides blended into each, or each side into the other. Our own words.
const PITCH_DELAY_FEEDBACK_ROUTES: &[&str] = &["Each Side", "Blended", "Crossed"];

/// What `Wavelyne Pitch Delay`'s gate/duck acts on (TASK-646).
const PITCH_DELAY_GATE_TARGETS: &[&str] = &["Output", "Feedback", "Both"];

/// ⛔ The scales, intervals and chords `Wavelyne Pitch Delay`'s grains are held to (TASK-646).
/// ⚠ Chromatic first: the pitch moves freely, as it always did.
const PITCH_DELAY_SCALES: &[&str] = &[
    "Chromatic",
    "Major",
    "Minor",
    "Major Pentatonic",
    "Minor Pentatonic",
    "Octaves",
    "Fifths",
    "Major Triad",
    "Minor Triad",
];

/// A retrigger's divisions: Off, then `SYNC_DIVISIONS`' notes in the same order.
const RETRIGGER_DIVISIONS: &[&str] = &["Off", "1/16", "1/8T", "1/8", "1/4T", "1/4", "1/2", "1 bar"];

/// ⛔ A drawn shape's cycle when synced: Free, or one cycle per note value, up to four bars.
const SHAPE_SYNC_DIVISIONS: &[&str] = &[
    "Free", "1/16", "1/8", "1/4", "1/2", "1 bar", "2 bars", "4 bars",
];

/// ⛔ The kinds an `Wavelyne Pitch Delay` effect slot hosts (TASK-646) — each Wavelyne's own
/// device (the lo-fi's crusher, `Wavelyne Chorus`, `Wavelyne Drive`, `Wavelyne Filter`,
/// `Wavelyne Phaser`, `Wavelyne Reverb`, `Wavelyne Delay`), never a second copy.
const PITCH_DELAY_EFFECTS: &[&str] = &[
    "Off",
    "Bit Reducer",
    "Chorus",
    "Distortion",
    "Filter",
    "Phaser",
    "Reverb",
    "Stereo Delay",
];

/// `Wavelyne Granular Wash`'s one control — TASK-378.
///
/// ⛔ **One knob, because that is what Handscore's Granular IS** (its FR-089:
/// *"One knob … turning it raises, together, a grain cloud … feedback echoes,
/// a diffusing wash and stereo width"*). The cloud's size, density, reach and
/// shimmer move together on one curve by design; splitting them onto knobs of
/// their own would be `Wavelyne Pitch Delay` again.
///
/// ⚠ **50 % by default, where Handscore's was 0.** A knob on every strip has
/// to start out of the way; a device a producer has just added should already
/// sound like what they added.
const GRANULAR_WASH_PARAMS: &[ParamSpec] = &[ParamSpec::new(
    "amount",
    "Amount",
    Unit::Percent,
    0.0,
    100.0,
    50.0,
    Taper::Linear,
    0,
)];

/// `Wavelyne Flanger`'s controls, in panel order.
///
/// ⚠ **Feedback is signed.** A flanger's notches move to the odd harmonics when
/// the feedback is inverted, which is a different sound rather than the same
/// sound backwards — so the control runs through zero rather than from it.
const FLANGER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "delay",
        "Delay",
        Unit::Milliseconds,
        0.1,
        25.0,
        5.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("through_zero", "Through Zero", &["Off", "On"], 1.0),
    ParamSpec::new(
        "rate",
        "Rate",
        Unit::Hertz,
        0.01,
        10.0,
        0.25,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("sync", "Sync", SYNC_DIVISIONS, 0.0),
    ParamSpec::new(
        "depth",
        "Depth",
        Unit::Percent,
        0.0,
        100.0,
        60.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "feedback",
        "Feedback",
        Unit::Percent,
        -95.0,
        95.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "manual",
        "Manual",
        Unit::None,
        0.0,
        2.0,
        1.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "stereo_offset",
        "Stereo Offset",
        Unit::Degrees,
        0.0,
        180.0,
        90.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "envelope",
        "Envelope Amount",
        Unit::None,
        0.0,
        2.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "low_cut",
        "Low Cut",
        Unit::Hertz,
        20.0,
        1_000.0,
        40.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    // ⛔⛔ TASK-644, appended (a project keeps its controls by position): the
    // barber poles, the random walks through zero and the opposed triangle.
    // ⚠ Mode 0 is the flanger as it always was.
    ParamSpec::choice(
        "mode",
        "Mode",
        &[
            "Sweep",
            "Barber Pole",
            "Barber Steps",
            "Barber Split",
            "Barber Split Steps",
            "Barber Eight",
            "Random Zero",
            "Random Zero Inverted",
            "Triangle Wide",
        ],
        0.0,
    ),
    ParamSpec::choice("direction", "Direction", &["Up", "Down"], 0.0),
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
        "pre_delay",
        "Pre-Delay",
        Unit::Milliseconds,
        0.0,
        250.0,
        0.0,
        Taper::Squared,
        1,
    ),
];

/// `Wavelyne Chorus`'s controls, in panel order.
const CHORUS_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("voices", "Voices", &["1", "2", "3", "4", "5", "6"], 2.0),
    ParamSpec::new(
        "rate",
        "Rate",
        Unit::Hertz,
        0.02,
        8.0,
        0.6,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "depth",
        "Depth",
        Unit::Milliseconds,
        0.1,
        8.0,
        2.5,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "spread",
        "Spread",
        Unit::Degrees,
        0.0,
        180.0,
        90.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("stages", "Stages", &["1024", "2048", "4096"], 0.0),
    ParamSpec::choice("companding", "Companding", &["Off", "On"], 1.0),
    ParamSpec::new(
        "clock_noise",
        "Clock Noise",
        Unit::Decibels,
        -120.0,
        -50.0,
        -96.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "feedback",
        "Feedback",
        Unit::Percent,
        0.0,
        90.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "width",
        "Width",
        Unit::Percent,
        0.0,
        200.0,
        120.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "low_cut",
        "Low Cut",
        Unit::Hertz,
        20.0,
        1_000.0,
        120.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        40.0,
        Taper::Linear,
        0,
    ),
    // ⛔⛔ TASK-644, appended (a project keeps its controls by position): the
    // micro-pitch-shift doubler, the four-button ensemble and the diffuse
    // modes. ⚠ Mode 0 is the chorus as it always was.
    ParamSpec::choice(
        "mode",
        "Mode",
        &["Chorus", "Doubler", "Ensemble", "Diffuse", "Lush"],
        0.0,
    ),
    ParamSpec::choice(
        "doubler_style",
        "Doubler Style",
        &["Warm", "Clear", "Loose"],
        0.0,
    ),
    ParamSpec::new(
        "detune",
        "Detune",
        Unit::Cents,
        0.0,
        50.0,
        9.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "drift",
        "Drift",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    // ⚠ "Low Keep", not "Focus": the crossover under which the doubler leaves the
    // lows unshifted — `Wavelyne Resonance`'s Focus is another thing.
    // ⛔⛔ **Never above 150 Hz** (the owner, 2026-12-05: no live patent in any app). The chorus spreads above this split and keeps what is under it. A live
    // patent (US 8,391,498 B2) claims widening by decorrelating only above a split between 300 Hz
    // and 3 kHz with the lows under it left alone; 150 Hz is a full octave clear of it.
    ParamSpec::new(
        "low_keep",
        "Low Keep",
        Unit::Hertz,
        20.0,
        150.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "up_delay",
        "Up Delay",
        Unit::Milliseconds,
        0.0,
        2_000.0,
        0.0,
        Taper::Squared,
        1,
    ),
    ParamSpec::new(
        "down_delay",
        "Down Delay",
        Unit::Milliseconds,
        0.0,
        2_000.0,
        0.0,
        Taper::Squared,
        1,
    ),
    ParamSpec::choice("up_sync", "Up Sync", SYNC_DIVISIONS, 0.0),
    ParamSpec::choice("down_sync", "Down Sync", SYNC_DIVISIONS, 0.0),
    ParamSpec::new(
        "voice_balance",
        "Voice Balance",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "tone",
        "Tone",
        Unit::Hertz,
        500.0,
        20_000.0,
        20_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("ensemble_1", "Ensemble 1", &["Off", "On"], 1.0),
    ParamSpec::choice("ensemble_2", "Ensemble 2", &["Off", "On"], 0.0),
    ParamSpec::choice("ensemble_3", "Ensemble 3", &["Off", "On"], 0.0),
    ParamSpec::choice("ensemble_4", "Ensemble 4", &["Off", "On"], 0.0),
];

/// ⛔ **The note-length divisions every note device offers.**
///
/// ⚠ **One table, and `devices::note::NOTE_DIVISIONS` holds the beats these
/// labels name.** A producer who sets an arpeggiator to a sixteenth and a note
/// echo to a sixteenth expects them to line up, and
/// `the_division_labels_name_the_beats_the_dsp_uses` asserts they do.
const NOTE_LENGTHS: &[&str] = &[
    "1/1", "1/2", "1/4", "1/4T", "1/8", "1/8T", "1/16", "1/16T", "1/32",
];

/// The counts a control offering 1 to 6 shows.
const ONE_TO_SIX: &[&str] = &["1", "2", "3", "4", "5", "6"];

/// The counts a control offering 1 to 16 shows.
///
/// ⚠ A selector rather than a knob: a step count is a whole number a producer
/// counts on their fingers, and a continuous control that could sit at 7.4 is
/// one nobody can set to seven.
const ONE_TO_SIXTEEN: &[&str] = &[
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
];

/// `Wavelyne Arpeggiator`'s controls, in panel order.
const ARPEGGIATOR_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("rate", "Rate", NOTE_LENGTHS, 6.0),
    ParamSpec::choice(
        "mode",
        "Mode",
        &["Up", "Down", "Converge", "Order", "Scatter"],
        0.0,
    ),
    ParamSpec::choice("octaves", "Octaves", ONE_TO_SIX, 0.0),
    ParamSpec::new(
        "gate",
        "Gate",
        Unit::Percent,
        5.0,
        400.0,
        80.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "swing",
        "Swing",
        Unit::Percent,
        -75.0,
        75.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("steps", "Steps", ONE_TO_SIXTEEN, 15.0),
    ParamSpec::new(
        "velocity",
        "Velocity",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    // ⚠ **Latch lets the held chord sound UNDER the pattern.** Without it an
    // arpeggiator consumes what it is given, which is what an arpeggiator is —
    // so this is the control that makes it an addition instead.
    ParamSpec::choice("latch", "Latch", &["Off", "On"], 0.0),
];

/// `Wavelyne Velocity`'s controls, in panel order.
///
/// ⚠ **Everything is in VELOCITY UNITS, not decibels.** A producer shaping a
/// part thinks in the numbers the piano roll shows them; converting to decibels
/// and back would put a threshold of "64" somewhere nobody can find.
const VELOCITY_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "gain",
        "Gain",
        Unit::None,
        -64.0,
        64.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "threshold",
        "Threshold",
        Unit::None,
        1.0,
        127.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "ratio",
        "Ratio",
        Unit::Ratio,
        1.0,
        20.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "knee",
        "Knee",
        Unit::None,
        0.0,
        40.0,
        12.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "curve",
        "Curve",
        Unit::None,
        0.25,
        4.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "jitter",
        "Jitter",
        Unit::None,
        0.0,
        40.0,
        0.0,
        Taper::Linear,
        0,
    ),
];

/// `Wavelyne Note Length`'s controls, in panel order.
const NOTE_LENGTH_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("mode", "Mode", &["Fixed", "Beats", "Scale"], 0.0),
    ParamSpec::new(
        "length",
        "Length",
        Unit::Milliseconds,
        1.0,
        8_000.0,
        250.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("beats", "Beats", NOTE_LENGTHS, 4.0),
    ParamSpec::new(
        "scale",
        "Scale",
        Unit::Percent,
        10.0,
        400.0,
        100.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "min",
        "Min",
        Unit::Milliseconds,
        1.0,
        4_000.0,
        10.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "max",
        "Max",
        Unit::Milliseconds,
        1.0,
        16_000.0,
        8_000.0,
        Taper::Logarithmic,
        0,
    ),
];

/// `Wavelyne Randomizer`'s controls, in panel order.
///
/// ⛔ **Each axis draws from its own stream** — see `devices::note`. Re-rolling
/// the pitch leaves the timing byte-identical, which is what makes this usable
/// to fix one thing.
const RANDOMIZER_PARAMS: &[ParamSpec] = &[
    // ⛔ Retired 2026-12-06 (the owner's "Retire its pitch axis"; Mixed In Key US 11,640,815 B2):
    // no pitch is drawn. The places are kept; an old project's value is read past.
    ParamSpec::new(
        "pitch",
        "Pitch Amount",
        Unit::Semitones,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    )
    .retired(),
    ParamSpec::new(
        "pitch_bias",
        "Pitch Bias",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    )
    .retired(),
    ParamSpec::new(
        "velocity",
        "Velocity Amount",
        Unit::None,
        0.0,
        64.0,
        8.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "timing",
        "Timing",
        Unit::Milliseconds,
        0.0,
        120.0,
        6.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "thin",
        "Thin",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
];

/// `Wavelyne Note Echo`'s controls, in panel order.
const NOTE_ECHO_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("time", "Time", NOTE_LENGTHS, 6.0),
    ParamSpec::choice("repeats", "Repeats", ONE_TO_SIXTEEN, 3.0),
    ParamSpec::new(
        "feedback",
        "Feedback",
        Unit::Percent,
        0.0,
        99.0,
        60.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "interval",
        "Interval",
        Unit::Semitones,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "length",
        "Length",
        Unit::Milliseconds,
        10.0,
        4_000.0,
        200.0,
        Taper::Logarithmic,
        0,
    ),
];

/// ⛔ **The twelve roots, and the scales `Wavelyne Scale` and `Wavelyne Chord Builder` share.**
///
/// ⚠ **One list, because two devices that disagreed about what Dorian is would
/// correct a part into a scale the piano roll does not draw.**
/// `devices::note::SCALES` holds the degrees these labels name, and
/// `the_scale_labels_name_the_degrees_the_dsp_uses` asserts they agree.
const ROOTS: &[&str] = &[
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// The scales those two offer.
const SCALE_NAMES: &[&str] = &[
    "Major",
    "Natural Minor",
    "Harmonic Minor",
    "Dorian",
    "Phrygian",
    "Major Pentatonic",
    "Minor Pentatonic",
    "Chromatic",
];

/// `Wavelyne Scale`'s controls, in panel order.
///
/// ⚠ **The key comes from THIS DEVICE**, not from the project. § 2 offers a
/// project-key and a chord-track source as well; neither is built, because a
/// device cannot see the project — see `devices::note`.
const SCALE_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("root", "Root", ROOTS, 0.0),
    ParamSpec::choice("scale", "Scale", SCALE_NAMES, 0.0),
    ParamSpec::choice("direction", "Direction", &["Nearest", "Up", "Down"], 0.0),
    ParamSpec::choice("tie_break", "Tie Break", &["Up", "Down"], 0.0),
    ParamSpec::new(
        "strength",
        "Strength",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
];

/// `Wavelyne Chord Builder`'s controls, in panel order.
const CHORD_BUILDER_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("root", "Root", ROOTS, 0.0),
    ParamSpec::choice("scale", "Scale", SCALE_NAMES, 0.0),
    // ⚠ **Degrees, not intervals.** A third above C in C major is E and above D
    // is F — four semitones and three. See `devices::note::ChordBuilder::voices`.
    ParamSpec::choice(
        "degrees",
        "Degrees",
        &["Root", "Root + 3rd", "Triad", "7th", "9th", "11th", "13th"],
        2.0,
    ),
    ParamSpec::choice(
        "inversion",
        "Inversion",
        &["Root", "1st", "2nd", "3rd"],
        0.0,
    ),
    ParamSpec::choice("spread", "Spread", &["Closed", "Open", "Wide"], 0.0),
    ParamSpec::new(
        "voice_level",
        "Voice Level",
        Unit::Percent,
        40.0,
        100.0,
        85.0,
        Taper::Linear,
        0,
    ),
];

/// `Wavelyne Humanizer`'s controls, in panel order.
///
/// ⚠ **The timing mean defaults NEGATIVE**, because a player commits before the
/// beat rather than after it — § 2 names −4 ms — and because a note device
/// declares no latency, so early is the only direction it can move within a
/// block.
const HUMANIZER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "amount",
        "Amount",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "timing_mean",
        "Timing Mean",
        Unit::Milliseconds,
        -20.0,
        20.0,
        -4.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "timing_sigma",
        "Timing Spread",
        Unit::Milliseconds,
        0.0,
        40.0,
        9.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "skew",
        "Skew",
        Unit::None,
        -1.0,
        1.0,
        -0.3,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "velocity_sigma",
        "Velocity Spread",
        Unit::None,
        0.0,
        32.0,
        8.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "downbeat",
        "Downbeat",
        Unit::None,
        0.0,
        32.0,
        6.0,
        Taper::Linear,
        0,
    ),
];

/// `Wavelyne Strummer`'s controls, in panel order.
const STRUMMER_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("stroke", "Stroke", &["Down", "Up", "Alternate"], 0.0),
    ParamSpec::new(
        "spread",
        "Spread",
        Unit::Milliseconds,
        0.0,
        200.0,
        22.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "curve",
        "Curve",
        &["Even", "Accelerating", "Decelerating"],
        0.0,
    ),
    ParamSpec::new(
        "velocity_tilt",
        "Velocity Tilt",
        Unit::None,
        0.0,
        64.0,
        10.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "grace",
        "Grace",
        Unit::Milliseconds,
        0.0,
        120.0,
        0.0,
        Taper::Linear,
        0,
    ),
];

/// `Wavelyne Phrase Mutate`'s controls, in panel order.
///
/// ⛔ **The same seed and the same phrase give the same result** — § 2 asks for
/// it by name. A mutator a producer cannot get back to is one nobody will touch.
const PHRASE_MUTATE_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("folds", "Folds", ONE_TO_SIX, 0.0),
    ParamSpec::new(
        "strength",
        "Strength",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "swap",
        "Swap",
        Unit::Percent,
        0.0,
        100.0,
        20.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "displace",
        "Displace",
        Unit::Milliseconds,
        0.0,
        250.0,
        30.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("invert", "Invert", &["Off", "On"], 0.0),
    ParamSpec::new(
        "thin",
        "Thin",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
];

/// `Wavelyne Fill Builder`'s controls, in panel order.
///
/// ⚠ **The pitches come from what is HELD**, not from the incoming section's
/// chord — see `devices::note::FillBuilder` for why. The boundary itself is real:
/// it comes from `Lookahead::next_section_ticks`, which the engine computes.
const FILL_BUILDER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "length",
        "Length",
        Unit::None,
        0.5,
        4.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "density_start",
        "Density Start",
        Unit::Percent,
        0.0,
        100.0,
        20.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "density_end",
        "Density End",
        Unit::Percent,
        0.0,
        100.0,
        90.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("subdivision", "Subdivision", NOTE_LENGTHS, 6.0),
    ParamSpec::new(
        "velocity",
        "Velocity",
        Unit::Percent,
        0.0,
        150.0,
        90.0,
        Taper::Linear,
        0,
    ),
];

/// `Wavelyne Voice Leading`'s controls, in panel order.
///
/// ⛔ **No `Lookahead` control, and the spec asks for one.** § 2.3 gives `Wavelyne Voice Leading`
/// *"Lookahead (1-4 chords)"*, which reads the project's **chord track** two
/// changes ahead. [`crate::device::Context`] carries the tempo, the playhead and
/// four look-ahead figures; it does not carry a chord track, and a knob that
/// moved a number reaching nothing is the control-less feature this project has
/// now found five of. ⚠ It arrives with the chord track, not before it.
const VOICE_LEADING_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "voices",
        "Voices",
        Unit::Count,
        2.0,
        8.0,
        4.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("rules", "Rules", &["Strict", "Loose", "Free"], 0.0),
    ParamSpec::choice(
        "parallels",
        "Parallel Check",
        &["Off", "Fifths", "Octaves", "Both"],
        3.0,
    ),
    ParamSpec::choice("leading", "Leading Tone", &["Resolve", "Free"], 0.0),
    ParamSpec::new(
        "range_low",
        "Range Low",
        Unit::None,
        0.0,
        127.0,
        36.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "range_high",
        "Range High",
        Unit::None,
        0.0,
        127.0,
        84.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "motion",
        "Motion Cost",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "common_tone",
        "Common Tone Hold",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("doubling", "Doubling", &["Root", "Third", "Fifth"], 0.0),
    ParamSpec::choice("bass", "Bass Independent", &["Off", "On"], 1.0),
];

/// `Wavelyne Groove Extract`'s controls, in panel order.
///
/// ⛔ **No `Source Clip` picker, and the spec asks for one.** § 2.3 has `Wavelyne Groove Extract`
/// measure a take *"in a source clip on any track"*; a device is handed a note
/// stream and a [`crate::device::Context`], neither of which can reach another
/// track's clip. ⚠ **`Capture` is what survives, and it is the better half
/// anyway**: the spec lists it as a control in its own right, and capturing what
/// is actually playing through the device needs no picker at all.
const GROOVE_EXTRACT_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice(
        "grid",
        "Grid",
        &["1/4", "1/8", "1/16", "1/32", "1/8T", "1/16T"],
        2.0,
    ),
    ParamSpec::choice("capture", "Capture", &["Off", "On"], 0.0),
    ParamSpec::new(
        "timing",
        "Timing Amount",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "velocity",
        "Velocity Amount",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "length",
        "Length Amount",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "quantise",
        "Quantise First",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "slots",
        "Slots",
        Unit::Count,
        8.0,
        32.0,
        16.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "max_shift",
        "Max Shift",
        Unit::Milliseconds,
        0.0,
        250.0,
        60.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("invert", "Invert", &["Off", "On"], 0.0),
];

/// `Wavelyne Auto Comp`'s controls, in panel order.
///
/// ⛔ **No `Follow Chord Track`, and the spec asks for one** — the same absence
/// `Wavelyne Voice Leading` has and for the same reason. ⚠ What `Wavelyne Auto Comp` needs to do its job is
/// **the chord that is held**, which it is given; following a written chord
/// track is the part that waits.
const AUTO_COMP_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice(
        "family",
        "Family",
        &["Guitar", "Piano", "Strings", "Organ", "Harp", "Mallet"],
        0.0,
    ),
    ParamSpec::new(
        "pattern",
        "Pattern",
        Unit::Count,
        1.0,
        24.0,
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice(
        "shape",
        "Shape",
        &["Open", "Closed", "Drop 2", "Barre"],
        0.0,
    ),
    ParamSpec::new(
        "density",
        "Density",
        Unit::Percent,
        0.0,
        100.0,
        60.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "swing",
        "Swing",
        Unit::Percent,
        -75.0,
        75.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "register",
        "Register",
        Unit::None,
        24.0,
        96.0,
        48.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "voices",
        "Voices",
        Unit::Count,
        2.0,
        8.0,
        4.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "humanise",
        "Humanise",
        Unit::Milliseconds,
        0.0,
        60.0,
        8.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "accent",
        "Accent",
        Unit::None,
        -64.0,
        64.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("sustain", "Sustain Pedal", &["Off", "On"], 0.0),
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
];

/// ⛔ **The sample slot every one-sample player declares**, shared so the panel
/// draws one drop target the same way everywhere.
const ONE_SAMPLE: &[SampleSlot] = &[SampleSlot::new("sample", "Sample")];

/// `Wavelyne Sampler`'s controls, in panel order.
///
/// ⛔ **Start and End are PERCENTAGES, and § 2 says milliseconds.** A control's
/// range is fixed when the device is compiled and a sample's length is not known
/// until one is dropped on it — so a millisecond control would need a maximum
/// that fits the longest sample anybody ever loads, and nine tenths of its
/// travel would be past the end of a one-shot. ⚠ Percent is the control a
/// producer can actually use, and it is what the readout converts *from* when a
/// sample is loaded.
///
/// ⚠ **No `Warp Mode` and no `Slice to Pads`, and both are absences rather than
/// omissions.** Warp is § 2's *"preallocated phase vocoder"* — real work, and a
/// two-entry selector whose second entry did nothing would be the control-less
/// feature this project has found five of. Slice to Pads is a gesture that
/// writes into `Wavelyne Drum Machine`, not a number this device holds.
const SAMPLER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "start",
        "Start",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "end",
        "End",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "loop_mode",
        "Loop Mode",
        &["Off", "Forward", "Ping-Pong"],
        0.0,
    ),
    ParamSpec::new(
        "transpose",
        "Transpose",
        Unit::Semitones,
        -24.0,
        24.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "detune",
        "Detune",
        Unit::Cents,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "cutoff",
        "Filter",
        Unit::Hertz,
        20.0,
        20_000.0,
        20_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "resonance",
        "Resonance",
        Unit::Percent,
        0.0,
        100.0,
        10.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.0,
        2_000.0,
        1.0,
        Taper::Squared,
        1,
    ),
    ParamSpec::new(
        "release",
        "Release",
        Unit::Milliseconds,
        1.0,
        10_000.0,
        200.0,
        Taper::Logarithmic,
        0,
    ),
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
    ParamSpec::new(
        "level",
        "Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
];

/// `Wavelyne Drum Sampler`'s controls, in panel order.
///
/// ⚠ **One sample, one voice, retriggered** — § 2. Everything here is about the
/// single hit rather than about polyphony, which is what makes it a drum
/// sampler rather than a small `Wavelyne Sampler`.
const DRUM_SAMPLER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "start",
        "Start",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "pitch",
        "Pitch",
        Unit::Semitones,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "pitch_env",
        "Pitch Env",
        Unit::Semitones,
        -48.0,
        48.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "pitch_time",
        "Pitch Env Time",
        Unit::Milliseconds,
        1.0,
        500.0,
        30.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice(
        "filter_type",
        "Filter Type",
        &["Low cut", "Low pass", "Band pass", "High pass"],
        1.0,
    ),
    ParamSpec::new(
        "cutoff",
        "Cutoff",
        Unit::Hertz,
        20.0,
        20_000.0,
        20_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "resonance",
        "Resonance",
        Unit::Percent,
        0.0,
        100.0,
        10.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "drive",
        "Drive",
        Unit::Decibels,
        0.0,
        36.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.0,
        200.0,
        0.5,
        Taper::Squared,
        1,
    ),
    // ⛔ **Squared, not logarithmic, and the registry's own gate said so.** A
    // hold of ZERO is meaningful — a drum with no plateau, straight from the
    // attack into the decay — and a logarithmic taper has no value at zero.
    // ⚠ `Attack` above takes the same shape for the same reason: resolution at
    // the bottom, without the ratio law's need for a positive minimum.
    ParamSpec::new(
        "hold",
        "Hold",
        Unit::Milliseconds,
        0.0,
        2_000.0,
        50.0,
        Taper::Squared,
        0,
    ),
    ParamSpec::new(
        "decay",
        "Decay",
        Unit::Milliseconds,
        1.0,
        8_000.0,
        400.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "pan",
        "Pan",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "level",
        "Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
];

/// ⛔ **`Wavelyne Drum Machine`'s sixteen pads**, one drop target each.
const DRUM_MACHINE_SLOTS: &[SampleSlot] = &[
    SampleSlot::new("pad1", "Pad 1"),
    SampleSlot::new("pad2", "Pad 2"),
    SampleSlot::new("pad3", "Pad 3"),
    SampleSlot::new("pad4", "Pad 4"),
    SampleSlot::new("pad5", "Pad 5"),
    SampleSlot::new("pad6", "Pad 6"),
    SampleSlot::new("pad7", "Pad 7"),
    SampleSlot::new("pad8", "Pad 8"),
    SampleSlot::new("pad9", "Pad 9"),
    SampleSlot::new("pad10", "Pad 10"),
    SampleSlot::new("pad11", "Pad 11"),
    SampleSlot::new("pad12", "Pad 12"),
    SampleSlot::new("pad13", "Pad 13"),
    SampleSlot::new("pad14", "Pad 14"),
    SampleSlot::new("pad15", "Pad 15"),
    SampleSlot::new("pad16", "Pad 16"),
];

/// `Wavelyne Drum Machine`'s controls, in panel order.
///
/// ⛔⛔ **THE PER-PAD CONTROLS ARE REAL PARAMETERS, AND THAT IS FORCED.**
///
/// ▶ A selected-pad panel — one row of knobs editing whichever pad is lit — is
/// what a drum rack looks like, and it cannot work here: `Device::params` is a
/// flat `Vec<f64>` and it is **what gets saved**, what a chain preset carries
/// and what [`crate::preset`] turns into a pasteable recipe string. Per-pad
/// state kept anywhere else would not survive a save, and the failure would be
/// a producer's kit levels resetting when they reopened the project.
///
/// ⚠ **So thirty-two of these are sixteen pads by two controls**, and the panel
/// draws them as a grid rather than as a row. § 3.4 says the Controls column is
/// the layout; a 4x4 grid is what that means here.
///
/// ⚠ **What is NOT per-pad as a control**: § 2 also lists Pad Pan, Send A,
/// Send B, Voices per Pad, Mute and Solo per pad. Sixteen more of each is
/// ninety-six further controls, which makes the gate suite's
/// every-parameter-at-every-extreme sweep minutes longer for one device.
///
/// ▶ **TASK-380 (the drum machine) answered most of it**: a pad's sound — its
/// layers, envelope, tune, filter and pan — is the device's own data
/// (`StockDevice::load_state`, `devices::drums::PadsJson`), which the project
/// keeps and the rack hands over, and a pad's mute and solo are the drum grid's
/// lanes. ⛔ The sends still belong on a pad's own mixer strip once a pad can
/// have one; they are named here rather than quietly dropped.
const DRUM_MACHINE_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "root",
        "Root Note",
        Unit::None,
        0.0,
        112.0,
        36.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "choke_fade",
        "Choke Fade",
        Unit::Milliseconds,
        1.0,
        200.0,
        5.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "level",
        "Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level1",
        "Pad 1 Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level2",
        "Pad 2 Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level3",
        "Pad 3 Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level4",
        "Pad 4 Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level5",
        "Pad 5 Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level6",
        "Pad 6 Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level7",
        "Pad 7 Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level8",
        "Pad 8 Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level9",
        "Pad 9 Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level10",
        "Pad 10 Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level11",
        "Pad 11 Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level12",
        "Pad 12 Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level13",
        "Pad 13 Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level14",
        "Pad 14 Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level15",
        "Pad 15 Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level16",
        "Pad 16 Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "choke1",
        "Pad 1 Choke",
        Unit::Count,
        0.0,
        15.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "choke2",
        "Pad 2 Choke",
        Unit::Count,
        0.0,
        15.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "choke3",
        "Pad 3 Choke",
        Unit::Count,
        0.0,
        15.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "choke4",
        "Pad 4 Choke",
        Unit::Count,
        0.0,
        15.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "choke5",
        "Pad 5 Choke",
        Unit::Count,
        0.0,
        15.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "choke6",
        "Pad 6 Choke",
        Unit::Count,
        0.0,
        15.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "choke7",
        "Pad 7 Choke",
        Unit::Count,
        0.0,
        15.0,
        // ⛔ F#1, the closed hat at the default root: the hats choke each other, as the
        // kits' do (TASK-380).
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "choke8",
        "Pad 8 Choke",
        Unit::Count,
        0.0,
        15.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "choke9",
        "Pad 9 Choke",
        Unit::Count,
        0.0,
        15.0,
        // ⛔ G#1, the pedal hat at the default root: the hats choke each other, as the
        // kits' do (TASK-380).
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "choke10",
        "Pad 10 Choke",
        Unit::Count,
        0.0,
        15.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "choke11",
        "Pad 11 Choke",
        Unit::Count,
        0.0,
        15.0,
        // ⛔ A#1, the open hat at the default root: the hats choke each other, as the
        // kits' do (TASK-380).
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "choke12",
        "Pad 12 Choke",
        Unit::Count,
        0.0,
        15.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "choke13",
        "Pad 13 Choke",
        Unit::Count,
        0.0,
        15.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "choke14",
        "Pad 14 Choke",
        Unit::Count,
        0.0,
        15.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "choke15",
        "Pad 15 Choke",
        Unit::Count,
        0.0,
        15.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "choke16",
        "Pad 16 Choke",
        Unit::Count,
        0.0,
        15.0,
        0.0,
        Taper::Stepped,
        0,
    ),
];

/// `Wavelyne MIDI Modulator`'s controls, in panel order.
///
/// ⛔⛔ **§ 2 LISTS A `Pressure Depth %` AND THIS DOES NOT HAVE ONE.**
///
/// ▶ **There is no per-note pressure in a Wavelyne project to read.**
/// `wavelyne_project::source::Note` carries a pitch, a velocity, a release
/// velocity and a channel — poly pressure is not recorded, so a `Pressure
/// Depth` control would be a knob with nothing behind it. That is this
/// project's most-found defect and shipping a seventh instance of it
/// deliberately would be worse than shipping one control fewer.
///
/// ⚠ **It comes back when the model does.** `NoteMessage::Pressure` exists as
/// of `Wavelyne MPE Shaper`, so the DSP seam is there; what is missing is the *stored* note.
/// When the project model records pressure, this control is one entry and one
/// term in `MidiModulator::asked_for`.
const MIDI_MODULATOR_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "source",
        "Source Track",
        Unit::Count,
        0.0,
        64.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "lookahead",
        "Lookahead",
        Unit::Count,
        0.0,
        2.0,
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "velocity_depth",
        "Velocity Depth",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "pitch_track",
        "Pitch Track",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "density_depth",
        "Density Depth",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "glide",
        "Glide",
        Unit::Milliseconds,
        0.0,
        500.0,
        10.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "curve",
        "Curve",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    // ⚠ **`Off` first**, which `Params::on` requires of every control that
    // offers it — see `MidiModulatorTarget::of`. ⛔ The defaults move with it: `Target A`
    // is the cutoff, `Target B` is off.
    ParamSpec::choice(
        "target_a",
        "Target A",
        &["Off", "Cutoff", "Drive", "Delay Time"],
        1.0,
    ),
    ParamSpec::choice(
        "target_b",
        "Target B",
        &["Off", "Cutoff", "Drive", "Delay Time"],
        0.0,
    ),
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

/// `Wavelyne Harmony`'s controls, in panel order.
///
/// ⚠ **`Source Track` is a channel number, not a picker.** Same reason
/// `Wavelyne Range Avoid`'s watch slots are: a device's parameters are a flat `Vec<f64>` and a
/// track reference has to survive being saved, pasted into a chain preset and
/// automated. `0` is "no track", which is the setting a producer starts from.
const HARMONY_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "source",
        "Source Track",
        Unit::Count,
        0.0,
        64.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "voices",
        "Voices",
        Unit::Count,
        1.0,
        4.0,
        2.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice(
        "intervals",
        "Interval Set",
        &["Chord Tones", "Octaves", "Thirds"],
        0.0,
    ),
    // ⚠ **`Lookahead`, one word**, because `Wavelyne Range Avoid` already spells it that way
    // and `two_labels_that_mean_the_same_thing_are_spelled_the_same` is right
    // to refuse two spellings of one idea — they would be two catalog keys and
    // a translator would have no way to know they were the same control.
    ParamSpec::new(
        "lookahead",
        "Lookahead",
        Unit::Count,
        0.0,
        2.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "formant",
        "Formant",
        Unit::Cents,
        -1_200.0,
        1_200.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "spread",
        "Spread",
        Unit::Cents,
        0.0,
        50.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "humanize",
        "Humanize",
        Unit::Milliseconds,
        0.0,
        50.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "low_cut",
        "Low Cut",
        Unit::Hertz,
        20.0,
        2_000.0,
        80.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "voice_pan",
        "Voice Pan",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
];

/// `Wavelyne MPE Shaper`'s controls, in panel order.
///
/// ⛔⛔ **A "BREAKPOINT CURVE" IS FOUR NUMBERED CONTROLS.**
///
/// ▶ § 2 lists *"Pressure Curve (breakpoints)"*, and a device's parameters are
/// a flat `Vec<f64>` — which is what a `.wavelyne` file saves, what a chain preset
/// carries and what an automation lane addresses by index. A list of dragged
/// points has no place in it. ⚠ Four numbered levels do, they draw every shape
/// a producer reaches for — a swell, a fall, a hump, a dip — and each one can
/// be automated on its own, which a dragged curve could not be.
///
/// ⚠ **The defaults are flat**, so an `Wavelyne MPE Shaper` dropped into a chain passes the
/// performance through at the level the curve names rather than shaping it
/// before anybody has touched it.
const MPE_SHAPER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "pressure1",
        "Pressure 1",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "pressure2",
        "Pressure 2",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "pressure3",
        "Pressure 3",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "pressure4",
        "Pressure 4",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "timbre1",
        "Timbre 1",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "timbre2",
        "Timbre 2",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "timbre3",
        "Timbre 3",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "timbre4",
        "Timbre 4",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "bend1",
        "Bend 1",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "bend2",
        "Bend 2",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "bend3",
        "Bend 3",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "bend4",
        "Bend 4",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "bend_range",
        "Bend Range",
        Unit::Semitones,
        1.0,
        96.0,
        48.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice(
        "slide_quantise",
        "Slide Quantise",
        &["Off", "Chromatic", "Scale"],
        0.0,
    ),
    ParamSpec::new(
        "rate",
        "Rate",
        Unit::Hertz,
        20.0,
        400.0,
        200.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "smoothing",
        "Smoothing",
        Unit::Milliseconds,
        0.0,
        200.0,
        20.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("zone", "Zone", &["Lower", "Upper"], 0.0),
    // ⚠ **Fifteen, and the maximum is not a coincidence.** An MPE zone has a
    // master channel and fifteen members; a control that went to sixteen would
    // be offering the zone master, which § 2 forbids by name.
    ParamSpec::new(
        "members",
        "Member Channels",
        Unit::Count,
        1.0,
        15.0,
        15.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "release",
        "Release Shape",
        Unit::Milliseconds,
        0.0,
        2_000.0,
        500.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "amount",
        "Amount",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
];

/// `Wavelyne Range Avoid`'s controls, in panel order.
///
/// ⛔⛔ **`Watch Tracks` IS EIGHT SLOTS, NOT A MULTI-SELECT.**
///
/// ▶ § 2 lists *"Watch Tracks (multi-select)"*, and a device's parameters are a
/// flat `Vec<f64>` — that vector is what a `.wavelyne` file saves, what a chain
/// preset carries and what an automation lane addresses by index. A set of
/// track ids has no place in it. ⚠ Eight numbered slots do: each holds a
/// channel number, `0` means empty, and a panel renders them as eight pickers
/// which is what a producer sees anyway.
///
/// ⚠ **Eight, because that is a full arrangement's worth of things to dodge.**
/// A part that has to stay clear of nine other tracks has a mix problem no
/// note device can solve.
const RANGE_AVOID_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "watch1",
        "Watch 1",
        Unit::Count,
        0.0,
        64.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "watch2",
        "Watch 2",
        Unit::Count,
        0.0,
        64.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "watch3",
        "Watch 3",
        Unit::Count,
        0.0,
        64.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "watch4",
        "Watch 4",
        Unit::Count,
        0.0,
        64.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "watch5",
        "Watch 5",
        Unit::Count,
        0.0,
        64.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "watch6",
        "Watch 6",
        Unit::Count,
        0.0,
        64.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "watch7",
        "Watch 7",
        Unit::Count,
        0.0,
        64.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "watch8",
        "Watch 8",
        Unit::Count,
        0.0,
        64.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "margin",
        "Band Margin",
        Unit::Semitones,
        0.0,
        12.0,
        2.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice(
        "action",
        "Action",
        &["Octave Up", "Octave Down", "Nearest", "Drop"],
        2.0,
    ),
    ParamSpec::choice("priority", "Priority", &["Yield", "Hold"], 0.0),
    // ⚠ **`All` by default**, because it is the setting that does what the
    // device is for. See `RangeAvoid::process_notes` for what the three mean.
    ParamSpec::choice(
        "protected",
        "Voices Protected",
        &["Root", "Top", "All"],
        2.0,
    ),
    ParamSpec::new(
        "lookahead",
        "Lookahead",
        Unit::None,
        0.0,
        2.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice("update", "Update Rate", &["Per Block", "Per Bar"], 0.0),
    ParamSpec::new(
        "hysteresis",
        "Hysteresis",
        Unit::Milliseconds,
        0.0,
        500.0,
        120.0,
        Taper::Linear,
        0,
    ),
    // ⚠ **A pitch, and the default is the top of the keyboard** — nothing is
    // exempt until a producer says so, which is the setting that does what the
    // device is for.
    ParamSpec::new(
        "bypass",
        "Bypass Above",
        Unit::None,
        0.0,
        127.0,
        127.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("report", "Report", &["Off", "On"], 0.0),
];

/// `Wavelyne Noise Reduction`'s controls, in panel order.
///
/// ⚠ **`Learn` is a toggle, not a button.** § 2 describes it as *"marks
/// region"*, and in a DAW the region a producer marks is the one that plays
/// while the control is armed: arm it, run the transport over the silence
/// between takes, disarm it. A momentary button would have to name a region in
/// a parameter list that is a flat `Vec<f64>`, and a region is not a number.
const NOISE_REDUCTION_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("learn", "Learn", &["Off", "On"], 0.0),
    ParamSpec::new(
        "reduction",
        "Reduction",
        Unit::Decibels,
        0.0,
        48.0,
        12.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "oversubtract",
        "Oversubtract",
        Unit::None,
        1.0,
        4.0,
        1.5,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "floor",
        "Spectral Floor",
        Unit::Decibels,
        -60.0,
        0.0,
        -20.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "smoothing",
        "Smoothing",
        Unit::Count,
        1.0,
        7.0,
        3.0,
        Taper::Stepped,
        0,
    ),
    // ⛔ **Neutral at its minimum**, which is where it starts: a denoiser
    // should subtract what it measured until a producer tells it not to. See
    // `NoiseReduction::process` for why a control with no off position was wrong.
    ParamSpec::new(
        "bias",
        "Bias",
        Unit::Hertz,
        20.0,
        2_000.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        1.0,
        200.0,
        5.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "release",
        "Release",
        Unit::Milliseconds,
        1.0,
        500.0,
        50.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::choice("delta", "Delta Listen", &["Off", "On"], 0.0),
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

/// ⛔⛔ **`Wavelyne Multisampler`'s SIXTY-FOUR SLOTS** — eight zones of eight alternates.
///
/// ▶ **Eight, because `Round Robin` goes to eight.** A control whose top value
/// has no slot behind it is a control that does nothing at its own maximum,
/// which is this project's most-found defect wearing a different hat.
///
/// ⚠ **A producer fills what they have.** Eight zones of eight is what a real
/// multisample library looks like, and a kit with one sample in `Zone 1 RR 1`
/// and nothing else still plays — every empty slot is silent rather than an
/// error, because `SampleRack` answers `None` and `strike` declines.
const MULTISAMPLER_SLOTS: &[SampleSlot] = &[
    SampleSlot::new("z1r1", "Zone 1 RR 1"),
    SampleSlot::new("z1r2", "Zone 1 RR 2"),
    SampleSlot::new("z1r3", "Zone 1 RR 3"),
    SampleSlot::new("z1r4", "Zone 1 RR 4"),
    SampleSlot::new("z1r5", "Zone 1 RR 5"),
    SampleSlot::new("z1r6", "Zone 1 RR 6"),
    SampleSlot::new("z1r7", "Zone 1 RR 7"),
    SampleSlot::new("z1r8", "Zone 1 RR 8"),
    SampleSlot::new("z2r1", "Zone 2 RR 1"),
    SampleSlot::new("z2r2", "Zone 2 RR 2"),
    SampleSlot::new("z2r3", "Zone 2 RR 3"),
    SampleSlot::new("z2r4", "Zone 2 RR 4"),
    SampleSlot::new("z2r5", "Zone 2 RR 5"),
    SampleSlot::new("z2r6", "Zone 2 RR 6"),
    SampleSlot::new("z2r7", "Zone 2 RR 7"),
    SampleSlot::new("z2r8", "Zone 2 RR 8"),
    SampleSlot::new("z3r1", "Zone 3 RR 1"),
    SampleSlot::new("z3r2", "Zone 3 RR 2"),
    SampleSlot::new("z3r3", "Zone 3 RR 3"),
    SampleSlot::new("z3r4", "Zone 3 RR 4"),
    SampleSlot::new("z3r5", "Zone 3 RR 5"),
    SampleSlot::new("z3r6", "Zone 3 RR 6"),
    SampleSlot::new("z3r7", "Zone 3 RR 7"),
    SampleSlot::new("z3r8", "Zone 3 RR 8"),
    SampleSlot::new("z4r1", "Zone 4 RR 1"),
    SampleSlot::new("z4r2", "Zone 4 RR 2"),
    SampleSlot::new("z4r3", "Zone 4 RR 3"),
    SampleSlot::new("z4r4", "Zone 4 RR 4"),
    SampleSlot::new("z4r5", "Zone 4 RR 5"),
    SampleSlot::new("z4r6", "Zone 4 RR 6"),
    SampleSlot::new("z4r7", "Zone 4 RR 7"),
    SampleSlot::new("z4r8", "Zone 4 RR 8"),
    SampleSlot::new("z5r1", "Zone 5 RR 1"),
    SampleSlot::new("z5r2", "Zone 5 RR 2"),
    SampleSlot::new("z5r3", "Zone 5 RR 3"),
    SampleSlot::new("z5r4", "Zone 5 RR 4"),
    SampleSlot::new("z5r5", "Zone 5 RR 5"),
    SampleSlot::new("z5r6", "Zone 5 RR 6"),
    SampleSlot::new("z5r7", "Zone 5 RR 7"),
    SampleSlot::new("z5r8", "Zone 5 RR 8"),
    SampleSlot::new("z6r1", "Zone 6 RR 1"),
    SampleSlot::new("z6r2", "Zone 6 RR 2"),
    SampleSlot::new("z6r3", "Zone 6 RR 3"),
    SampleSlot::new("z6r4", "Zone 6 RR 4"),
    SampleSlot::new("z6r5", "Zone 6 RR 5"),
    SampleSlot::new("z6r6", "Zone 6 RR 6"),
    SampleSlot::new("z6r7", "Zone 6 RR 7"),
    SampleSlot::new("z6r8", "Zone 6 RR 8"),
    SampleSlot::new("z7r1", "Zone 7 RR 1"),
    SampleSlot::new("z7r2", "Zone 7 RR 2"),
    SampleSlot::new("z7r3", "Zone 7 RR 3"),
    SampleSlot::new("z7r4", "Zone 7 RR 4"),
    SampleSlot::new("z7r5", "Zone 7 RR 5"),
    SampleSlot::new("z7r6", "Zone 7 RR 6"),
    SampleSlot::new("z7r7", "Zone 7 RR 7"),
    SampleSlot::new("z7r8", "Zone 7 RR 8"),
    SampleSlot::new("z8r1", "Zone 8 RR 1"),
    SampleSlot::new("z8r2", "Zone 8 RR 2"),
    SampleSlot::new("z8r3", "Zone 8 RR 3"),
    SampleSlot::new("z8r4", "Zone 8 RR 4"),
    SampleSlot::new("z8r5", "Zone 8 RR 5"),
    SampleSlot::new("z8r6", "Zone 8 RR 6"),
    SampleSlot::new("z8r7", "Zone 8 RR 7"),
    SampleSlot::new("z8r8", "Zone 8 RR 8"),
];

/// `Wavelyne Multisampler`'s controls, in panel order.
///
/// ⚠ **`Zone Map`, `Key Range` and `Velocity Range` are three controls, not
/// twenty-four.** § 2 names them in the singular, and that is the right shape
/// for a `Vec<f64>` of parameters: a per-zone editor would need four numbers a
/// zone, they would be what a preset carried, and reordering the zones would
/// silently repoint every one of them. The layout picks how the eight zones
/// divide the range; the range says how far they reach.
const MULTISAMPLER_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice(
        "zone_map",
        "Zone Map",
        &["Keys", "Velocity", "Keys \u{d7} Velocity"],
        0.0,
    ),
    ParamSpec::new(
        "key_low",
        "Key Low",
        Unit::None,
        0.0,
        127.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "key_high",
        "Key High",
        Unit::None,
        0.0,
        127.0,
        127.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "vel_low",
        "Velocity Low",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "vel_high",
        "Velocity High",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "round_robin",
        "Round Robin",
        Unit::Count,
        1.0,
        8.0,
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "zone_xfade",
        "Zone Crossfade",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "sample_start",
        "Sample Start",
        Unit::Milliseconds,
        0.0,
        500.0,
        0.0,
        Taper::Squared,
        1,
    ),
    ParamSpec::new(
        "start_mod",
        "Start Mod",
        Unit::Milliseconds,
        -200.0,
        200.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "cutoff",
        "Cutoff",
        Unit::Hertz,
        20.0,
        20_000.0,
        20_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "resonance",
        "Resonance",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "filter_env",
        "Filter Env",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.0,
        2_000.0,
        1.0,
        Taper::Squared,
        1,
    ),
    ParamSpec::new(
        "decay",
        "Decay",
        Unit::Milliseconds,
        1.0,
        10_000.0,
        400.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "sustain",
        "Sustain",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "release",
        "Release",
        Unit::Milliseconds,
        1.0,
        10_000.0,
        200.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "pitch_env",
        "Pitch Env",
        Unit::Semitones,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "voices",
        "Voices",
        Unit::Count,
        1.0,
        64.0,
        32.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "level",
        "Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
];

/// `Wavelyne Instrument Rack`'s controls, in panel order.
///
/// ⛔⛔ **A CHAIN HOSTS AN ENGINE, NOT AN ARBITRARY DEVICE.**
///
/// ▶ § 2 asks for *"instruments in one rack"*, and a chain that could hold any
/// device on the roster brings two problems this shape does not have: a rack
/// that can hold a rack recurses, and a device's parameters are a flat
/// `Vec<f64>` — a nested chain's controls would have to live somewhere, and
/// there is nowhere. ⚠ A chain holds one of the thirteen engines the imported
/// synth has, which is what `Wavelyne Modelled Synth` and `Wavelyne Section Player` also mean by "instrument".
///
/// ⚠ **Only chain 1 is audible at its defaults**, spanning the whole keyboard
/// at unity; the other seven are at −60 dB with an empty zone. A rack that
/// opened with eight instruments stacked would be a device nobody could hear
/// their way out of.
const INSTRUMENT_RACK_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("chain1_engine", "Chain 1 Engine", ENGINE_NAMES, 0.0),
    ParamSpec::new(
        "chain1_key_low",
        "Chain 1 Key Low",
        Unit::None,
        0.0,
        127.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    // ⚠ **128, not 127, and that is the half-open interval.** A zone is
    // `[low, high)`, so the only way to include note 127 is an upper bound one
    // past it. A maximum of 127 would make the top key unreachable on every
    // chain, which is the off-by-one every split ships once.
    ParamSpec::new(
        "chain1_key_high",
        "Chain 1 Key High",
        Unit::None,
        0.0,
        128.0,
        128.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "chain1_gain",
        "Chain 1 Gain",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("chain2_engine", "Chain 2 Engine", ENGINE_NAMES, 0.0),
    ParamSpec::new(
        "chain2_key_low",
        "Chain 2 Key Low",
        Unit::None,
        0.0,
        127.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    // ⚠ **128, not 127, and that is the half-open interval.** A zone is
    // `[low, high)`, so the only way to include note 127 is an upper bound one
    // past it. A maximum of 127 would make the top key unreachable on every
    // chain, which is the off-by-one every split ships once.
    ParamSpec::new(
        "chain2_key_high",
        "Chain 2 Key High",
        Unit::None,
        0.0,
        128.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "chain2_gain",
        "Chain 2 Gain",
        Unit::Decibels,
        -60.0,
        12.0,
        -60.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("chain3_engine", "Chain 3 Engine", ENGINE_NAMES, 0.0),
    ParamSpec::new(
        "chain3_key_low",
        "Chain 3 Key Low",
        Unit::None,
        0.0,
        127.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    // ⚠ **128, not 127, and that is the half-open interval.** A zone is
    // `[low, high)`, so the only way to include note 127 is an upper bound one
    // past it. A maximum of 127 would make the top key unreachable on every
    // chain, which is the off-by-one every split ships once.
    ParamSpec::new(
        "chain3_key_high",
        "Chain 3 Key High",
        Unit::None,
        0.0,
        128.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "chain3_gain",
        "Chain 3 Gain",
        Unit::Decibels,
        -60.0,
        12.0,
        -60.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("chain4_engine", "Chain 4 Engine", ENGINE_NAMES, 0.0),
    ParamSpec::new(
        "chain4_key_low",
        "Chain 4 Key Low",
        Unit::None,
        0.0,
        127.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    // ⚠ **128, not 127, and that is the half-open interval.** A zone is
    // `[low, high)`, so the only way to include note 127 is an upper bound one
    // past it. A maximum of 127 would make the top key unreachable on every
    // chain, which is the off-by-one every split ships once.
    ParamSpec::new(
        "chain4_key_high",
        "Chain 4 Key High",
        Unit::None,
        0.0,
        128.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "chain4_gain",
        "Chain 4 Gain",
        Unit::Decibels,
        -60.0,
        12.0,
        -60.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("chain5_engine", "Chain 5 Engine", ENGINE_NAMES, 0.0),
    ParamSpec::new(
        "chain5_key_low",
        "Chain 5 Key Low",
        Unit::None,
        0.0,
        127.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    // ⚠ **128, not 127, and that is the half-open interval.** A zone is
    // `[low, high)`, so the only way to include note 127 is an upper bound one
    // past it. A maximum of 127 would make the top key unreachable on every
    // chain, which is the off-by-one every split ships once.
    ParamSpec::new(
        "chain5_key_high",
        "Chain 5 Key High",
        Unit::None,
        0.0,
        128.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "chain5_gain",
        "Chain 5 Gain",
        Unit::Decibels,
        -60.0,
        12.0,
        -60.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("chain6_engine", "Chain 6 Engine", ENGINE_NAMES, 0.0),
    ParamSpec::new(
        "chain6_key_low",
        "Chain 6 Key Low",
        Unit::None,
        0.0,
        127.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    // ⚠ **128, not 127, and that is the half-open interval.** A zone is
    // `[low, high)`, so the only way to include note 127 is an upper bound one
    // past it. A maximum of 127 would make the top key unreachable on every
    // chain, which is the off-by-one every split ships once.
    ParamSpec::new(
        "chain6_key_high",
        "Chain 6 Key High",
        Unit::None,
        0.0,
        128.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "chain6_gain",
        "Chain 6 Gain",
        Unit::Decibels,
        -60.0,
        12.0,
        -60.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("chain7_engine", "Chain 7 Engine", ENGINE_NAMES, 0.0),
    ParamSpec::new(
        "chain7_key_low",
        "Chain 7 Key Low",
        Unit::None,
        0.0,
        127.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    // ⚠ **128, not 127, and that is the half-open interval.** A zone is
    // `[low, high)`, so the only way to include note 127 is an upper bound one
    // past it. A maximum of 127 would make the top key unreachable on every
    // chain, which is the off-by-one every split ships once.
    ParamSpec::new(
        "chain7_key_high",
        "Chain 7 Key High",
        Unit::None,
        0.0,
        128.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "chain7_gain",
        "Chain 7 Gain",
        Unit::Decibels,
        -60.0,
        12.0,
        -60.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("chain8_engine", "Chain 8 Engine", ENGINE_NAMES, 0.0),
    ParamSpec::new(
        "chain8_key_low",
        "Chain 8 Key Low",
        Unit::None,
        0.0,
        127.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    // ⚠ **128, not 127, and that is the half-open interval.** A zone is
    // `[low, high)`, so the only way to include note 127 is an upper bound one
    // past it. A maximum of 127 would make the top key unreachable on every
    // chain, which is the off-by-one every split ships once.
    ParamSpec::new(
        "chain8_key_high",
        "Chain 8 Key High",
        Unit::None,
        0.0,
        128.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "chain8_gain",
        "Chain 8 Gain",
        Unit::Decibels,
        -60.0,
        12.0,
        -60.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "zone_fade",
        "Zone Fade",
        Unit::Semitones,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "voices",
        "Voices",
        Unit::Count,
        1.0,
        64.0,
        16.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "level",
        "Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
];

/// `Wavelyne Section Player`'s controls, in panel order.
///
/// ⚠ **No `Re-roll` button**, for the reason `Wavelyne Granular Player` gives: a re-roll is a
/// seed change, `Seed` is that control, and moving it is the re-roll — which is
/// also what makes it one undoable operation rather than a render nobody can
/// get back.
const SECTION_PLAYER_PARAMS: &[ParamSpec] = &[
    // ⚠ The same selector `Wavelyne Modelled Synth` has, over the same thirteen engines.
    ParamSpec::choice("engine", "Engine", ENGINE_NAMES, 0.0),
    ParamSpec::new(
        "players",
        "Players",
        Unit::Count,
        2.0,
        12.0,
        4.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "timing",
        "Timing Spread",
        Unit::Milliseconds,
        0.0,
        60.0,
        12.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "tune",
        "Tune Spread",
        Unit::Cents,
        0.0,
        50.0,
        8.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "level_spread",
        "Level Spread",
        Unit::Decibels,
        0.0,
        12.0,
        2.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "attack_spread",
        "Attack Spread",
        Unit::Milliseconds,
        0.0,
        200.0,
        20.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "width",
        "Width",
        Unit::Percent,
        0.0,
        100.0,
        70.0,
        Taper::Linear,
        0,
    ),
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
        "spread_curve",
        "Spread Curve",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "voices",
        "Voices",
        Unit::Count,
        1.0,
        64.0,
        8.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "level",
        "Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
];

/// ⛔ **`Wavelyne Granular Player`'s source** — one clip, rate-converted by the read head.
const GRANULAR_PLAYER_SLOT: &[SampleSlot] = &[SampleSlot::new("source", "Source")];

/// `Wavelyne Granular Player`'s controls, in panel order.
///
/// ⚠ **No `Re-roll` button.** § 2 lists one, and a re-roll is a *seed change* —
/// `Seed` is the control and moving it is the re-roll, which is also what makes
/// it one undoable operation rather than a render nobody can get back. A button
/// that set a random seed would need a generator this crate deliberately does
/// not have.
const GRANULAR_PLAYER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "position",
        "Position",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "spray",
        "Spray",
        Unit::Milliseconds,
        0.0,
        2_000.0,
        50.0,
        Taper::Squared,
        0,
    ),
    ParamSpec::new(
        "size",
        "Grain Size",
        Unit::Milliseconds,
        5.0,
        500.0,
        80.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "density",
        "Density",
        Unit::Count,
        1.0,
        200.0,
        40.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "pitch",
        "Pitch",
        Unit::Semitones,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "pitch_spray",
        "Pitch Spray",
        Unit::Cents,
        0.0,
        1_200.0,
        0.0,
        Taper::Squared,
        0,
    ),
    ParamSpec::new(
        "pan_spray",
        "Pan Spray",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "window",
        "Window Shape",
        &["Hann", "Triangle", "Tukey"],
        0.0,
    ),
    ParamSpec::new(
        "cutoff",
        "Cutoff",
        Unit::Hertz,
        20.0,
        20_000.0,
        20_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("freeze", "Freeze", &["Off", "On"], 0.0),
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
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
];

/// `Wavelyne Drums`'s controls, in panel order.
///
/// ⚠ **One device, four voices**, because a kick and a tom are the same
/// membrane with different numbers — see `devices::percussion`. The Wire control
/// does nothing on a kick and the panel says which model is selected, which is
/// the honest way round: a control that is inert in one mode is better than four
/// devices that share nine-tenths of their code.
const DRUMS_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("model", "Model", &["Kick", "Snare", "Tom", "Clap"], 0.0),
    ParamSpec::new(
        "tune",
        "Tune",
        Unit::Hertz,
        25.0,
        400.0,
        55.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "hardness",
        "Beater Hardness",
        Unit::Percent,
        0.0,
        100.0,
        55.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "strike",
        "Strike Position",
        Unit::Percent,
        0.0,
        100.0,
        30.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "decay",
        "Decay",
        Unit::Seconds,
        0.06,
        2.0,
        0.45,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "shell",
        "Air Coupling",
        Unit::Percent,
        0.0,
        100.0,
        30.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "wire",
        "Wire Tension",
        Unit::Percent,
        0.0,
        100.0,
        60.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "noise",
        "Noise Mix",
        Unit::Decibels,
        -60.0,
        0.0,
        -24.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "bend",
        "Pitch Bend",
        Unit::Semitones,
        0.0,
        36.0,
        12.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "bend_time",
        "Bend Time",
        Unit::Milliseconds,
        1.0,
        500.0,
        35.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "drive",
        "Drive",
        Unit::Decibels,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level",
        "Level",
        Unit::Decibels,
        -24.0,
        12.0,
        -6.0,
        Taper::Linear,
        1,
    ),
];

/// `Wavelyne Cymbals`'s controls, in panel order.
const CYMBALS_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("model", "Model", &["Hi-Hat", "Cymbal", "Clang"], 0.0),
    ParamSpec::new(
        "size",
        "Size",
        Unit::None,
        8.0,
        60.0,
        36.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("alloy", "Alloy", &["B8", "B20", "Steel"], 1.0),
    ParamSpec::new(
        "spread",
        "Partial Spread",
        Unit::Percent,
        40.0,
        160.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "strike",
        "Strike Position",
        Unit::Percent,
        0.0,
        100.0,
        70.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "stick",
        "Stick Hardness",
        Unit::Percent,
        0.0,
        100.0,
        70.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "decay",
        "Decay",
        Unit::Seconds,
        0.05,
        8.0,
        1.6,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "pedal",
        "Pedal Depth",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "closure",
        "Closure",
        Unit::Milliseconds,
        1.0,
        60.0,
        6.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "coupling",
        "Coupling",
        Unit::Percent,
        0.0,
        100.0,
        35.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "high_pass",
        "High Pass",
        Unit::Hertz,
        20.0,
        2_000.0,
        200.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "tilt",
        "Tone Tilt",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level",
        "Level",
        Unit::Decibels,
        -24.0,
        12.0,
        -9.0,
        Taper::Linear,
        1,
    ),
];

/// `Wavelyne FM Percussion`'s controls, in panel order.
///
/// ⚠ **Feedback is capped below unity in the DSP as well as here.** A
/// self-modulating operator at 1.0 is a noise generator that never comes back,
/// and a control that could reach it is a control that can break the session.
const FM_PERCUSSION_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice(
        "algorithm",
        "Algorithm",
        &["1", "2", "3", "4", "5", "6", "7", "8"],
        0.0,
    ),
    ParamSpec::new(
        "ratio_a",
        "Ratio A",
        Unit::None,
        0.25,
        16.0,
        1.0,
        Taper::Logarithmic,
        3,
    ),
    ParamSpec::new(
        "ratio_b",
        "Ratio B",
        Unit::None,
        0.25,
        16.0,
        3.5,
        Taper::Logarithmic,
        3,
    ),
    ParamSpec::new(
        "ratio_c",
        "Ratio C",
        Unit::None,
        0.25,
        16.0,
        7.0,
        Taper::Logarithmic,
        3,
    ),
    ParamSpec::new(
        "ratio_d",
        "Ratio D",
        Unit::None,
        0.25,
        16.0,
        11.0,
        Taper::Logarithmic,
        3,
    ),
    ParamSpec::new(
        "level_a",
        "Op A Level",
        Unit::Decibels,
        -60.0,
        0.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level_b",
        "Op B Level",
        Unit::Decibels,
        -60.0,
        0.0,
        -6.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level_c",
        "Op C Level",
        Unit::Decibels,
        -60.0,
        0.0,
        -12.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "level_d",
        "Op D Level",
        Unit::Decibels,
        -60.0,
        0.0,
        -18.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "feedback",
        "Feedback",
        Unit::Percent,
        0.0,
        95.0,
        20.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "bend",
        "Pitch Env",
        Unit::Semitones,
        -48.0,
        48.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "bend_time",
        "Pitch Env Time",
        Unit::Milliseconds,
        1.0,
        500.0,
        30.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.1,
        200.0,
        0.5,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "decay",
        "Decay",
        Unit::Milliseconds,
        5.0,
        8_000.0,
        600.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "noise",
        "Noise Blend",
        Unit::Decibels,
        -90.0,
        0.0,
        -90.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "level",
        "Level",
        Unit::Decibels,
        -24.0,
        12.0,
        -6.0,
        Taper::Linear,
        1,
    ),
];

/// `Wavelyne Section Compressor`'s controls, in panel order.
///
/// ⛔ **Look Ahead is in BARS and costs nothing.** It reads the arrangement's
/// structure, not its audio — see `devices::timeline`, which is explicit that
/// the difference between those two is the difference between an advantage and
/// a latency.
const SECTION_COMPRESSOR_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "threshold",
        "Threshold",
        Unit::Decibels,
        -60.0,
        0.0,
        -18.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "ratio",
        "Ratio",
        Unit::Ratio,
        1.0,
        20.0,
        3.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.1,
        200.0,
        10.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "release",
        "Release",
        Unit::Milliseconds,
        10.0,
        2_000.0,
        150.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "look_ahead",
        "Lookahead",
        Unit::None,
        0.25,
        8.0,
        2.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "approach",
        "Approach",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "landing",
        "Landing",
        Unit::Decibels,
        -60.0,
        0.0,
        -26.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "knee",
        "Knee",
        Unit::Decibels,
        0.0,
        24.0,
        6.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "makeup",
        "Makeup",
        Unit::Decibels,
        -12.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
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

/// `Wavelyne Smart Gate`'s controls, in panel order.
///
/// ▶ **The Key Source the specification names is here since TASK-627** (`Trigger`): a device
/// takes another track's audio through its side-chain input since TASK-416, so the gate keyed
/// from one is offered, chosen on the card's *Sidechain from* like `Wavelyne Ducker`'s.
const SMART_GATE_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "threshold",
        "Threshold",
        Unit::Decibels,
        -80.0,
        0.0,
        -40.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "grid_bias",
        "Grid Bias",
        Unit::Milliseconds,
        0.0,
        200.0,
        20.0,
        Taper::Linear,
        0,
    ),
    // ⚠ **Linear, because zero is a real setting.** A gate with no hold is a
    // gate that closes the moment the level drops, which is what a producer
    // reaches for on a tight snare — and a logarithmic taper cannot start at
    // zero, so the choice is between offering zero and offering a smooth
    // sweep. Zero wins.
    ParamSpec::new(
        "hold",
        "Hold",
        Unit::Milliseconds,
        0.0,
        1_000.0,
        40.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.05,
        100.0,
        0.5,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "release",
        "Release",
        Unit::Milliseconds,
        5.0,
        2_000.0,
        120.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "look_ahead",
        "Lookahead",
        Unit::None,
        0.25,
        4.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "floor",
        "Floor",
        Unit::Decibels,
        -90.0,
        0.0,
        -60.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "range_low",
        "Range Low",
        Unit::Hertz,
        20.0,
        2_000.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "range_high",
        "Range High",
        Unit::Hertz,
        500.0,
        20_000.0,
        20_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "hysteresis",
        "Hysteresis",
        Unit::Decibels,
        0.0,
        24.0,
        6.0,
        Taper::Linear,
        1,
    ),
    // ⛔⛔ TASK-627 from here, APPENDED. ⚠ The gate engine's downward styles; *Smooth* is this
    // device as it was, and its default.
    ParamSpec::choice(
        "style",
        "Style",
        &["Gate", "Smooth", "Voice", "Expander"],
        1.0,
    ),
    ParamSpec::new(
        "ratio",
        "Ratio",
        Unit::Ratio,
        1.0,
        50.0,
        4.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "knee",
        "Knee",
        Unit::Decibels,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("trigger", "Trigger", &["Input", "Key"], 0.0),
    ParamSpec::choice(
        "sidechain_slope",
        "Sidechain Slope",
        &["12 dB/oct", "24 dB/oct", "48 dB/oct"],
        0.0,
    ),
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

/// `Wavelyne Ducking Delay`'s controls, in panel order.
const DUCKING_DELAY_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice(
        "time",
        "Time",
        &["1/16", "1/8T", "1/8", "1/4T", "1/4", "1/2"],
        2.0,
    ),
    ParamSpec::new(
        "feedback",
        "Feedback",
        Unit::Percent,
        0.0,
        99.0,
        60.0,
        Taper::Linear,
        0,
    ),
    // ⛔ **What happens AT the boundary**, scheduled onto it rather than
    // reacted to after it — see `devices::timeline`.
    ParamSpec::choice(
        "action",
        "Boundary Action",
        &["Duck", "Halve", "Flush"],
        0.0,
    ),
    ParamSpec::new(
        "approach",
        "Approach",
        Unit::None,
        0.25,
        8.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "duck",
        "Duck",
        Unit::Decibels,
        -40.0,
        0.0,
        -12.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "filter_low",
        "Filter Low",
        Unit::Hertz,
        20.0,
        2_000.0,
        120.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "filter_high",
        "Filter High",
        Unit::Hertz,
        500.0,
        20_000.0,
        6_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "spread",
        "Spread",
        Unit::Milliseconds,
        0.0,
        50.0,
        12.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        30.0,
        Taper::Linear,
        0,
    ),
];

/// `Wavelyne Saturator`'s controls, in panel order (TASK-641).
///
/// ⛔ **The first ten are the device before it had bands**, where they always were; the
/// globals, the six bands, the modulation sources and the fifty matrix slots are appended after
/// them. Written once, as macros over their numbers, in `devices::character::saturator`.
const SATURATOR_PARAMS: &[ParamSpec] = crate::devices::SATURATOR_PARAMS;

/// `Wavelyne Lo-Fi`'s controls, in panel order.
const LO_FI_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice(
        "medium",
        "Medium",
        &["Tape", "Phonograph", "Converter"],
        0.0,
    ),
    ParamSpec::new("age", "Age", Unit::None, 0.0, 40.0, 12.0, Taper::Linear, 0),
    ParamSpec::new(
        "dropouts",
        "Dropouts",
        Unit::None,
        0.0,
        120.0,
        6.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "wow",
        "Wow",
        Unit::Percent,
        0.0,
        100.0,
        18.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "flutter",
        "Flutter",
        Unit::Percent,
        0.0,
        100.0,
        22.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "wear_khz",
        "Wear",
        Unit::None,
        2.0,
        20.0,
        14.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "bits",
        "Bit Depth",
        Unit::None,
        6.0,
        24.0,
        24.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("dither", "Dither", &["Off", "On"], 1.0),
    ParamSpec::new(
        "crackle",
        "Crackle",
        Unit::Decibels,
        -90.0,
        -20.0,
        -90.0,
        Taper::Linear,
        0,
    ),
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
    // ⛔⛔ **TASK-647 (Phase M13): six modules, a global amount, the finishing section, an echo
    // with the modules in its loop** — every control appended, each starting where the device
    // sounded as it always did. The modules are named ours: Surface, Drift, Grit, Crush,
    // Ambience, Loss.
    lo_fi_percent("amount", "Amount", 100.0),
    lo_fi_db("input", "Input", -24.0, 24.0, 0.0),
    lo_fi_db("output", "Output", -24.0, 12.0, 0.0),
    ParamSpec::choice("surface", "Surface", OFF_ON, 1.0),
    lo_fi_percent("surface_amount", "Surface Amount", 100.0),
    ParamSpec::choice("noise_bed", "Noise Bed", LO_FI_NOISE_BEDS, 0.0),
    lo_fi_db("noise_level", "Noise Level", -90.0, 0.0, -36.0),
    lo_fi_signed("noise_tone", "Noise Tone"),
    lo_fi_percent("noise_follow", "Noise Follow", 0.0),
    lo_fi_percent("noise_duck", "Noise Duck", 0.0),
    ParamSpec::new(
        "noise_cut",
        "Noise Cut",
        Unit::Hertz,
        20.0,
        2_000.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("noise_routing", "Noise Routing", &["After", "Before"], 0.0),
    ParamSpec::new(
        "scratches",
        "Scratches",
        Unit::None,
        0.0,
        120.0,
        0.0,
        Taper::Linear,
        0,
    ),
    lo_fi_db("hum", "Hum", -90.0, -20.0, -90.0),
    ParamSpec::choice("mains", "Mains", &["50 Hz", "60 Hz"], 0.0),
    lo_fi_db("motor_rumble", "Motor Rumble", -90.0, -20.0, -90.0),
    lo_fi_percent("surface_movement", "Surface Movement", 0.0),
    ParamSpec::choice("drift", "Drift", OFF_ON, 1.0),
    lo_fi_percent("drift_amount", "Drift Amount", 100.0),
    ParamSpec::choice(
        "drift_range",
        "Drift Range",
        &["1 ms", "8 ms", "25 ms"],
        0.0,
    ),
    lo_fi_percent("drift_stereo", "Drift Stereo", 0.0),
    lo_fi_percent("drift_mix", "Drift Mix", 100.0),
    ParamSpec::choice(
        "drift_sync",
        "Drift Sync",
        &["Free", "1/4", "1/2", "1 bar", "2 bars", "4 bars"],
        0.0,
    ),
    lo_fi_percent("drift_shape", "Drift Shape", 0.0),
    lo_fi_signed("drift_warp", "Drift Warp"),
    lo_fi_percent("drift_spread", "Drift Spread", 0.0),
    ParamSpec::choice(
        "record_speed",
        "Record Speed",
        &["33 rpm", "45 rpm", "78 rpm"],
        0.0,
    ),
    lo_fi_percent("drift_movement", "Drift Movement", 0.0),
    ParamSpec::choice("grit", "Grit", OFF_ON, 1.0),
    lo_fi_percent("grit_amount", "Grit Amount", 100.0),
    ParamSpec::choice("grit_type", "Grit Type", LO_FI_GRIT_TYPES, 0.0),
    lo_fi_db("grit_drive", "Grit Drive", 0.0, 36.0, 0.0),
    lo_fi_percent("overload", "Overload", 0.0),
    lo_fi_hz("grit_low", "Grit Focus Low", 20.0),
    lo_fi_hz("grit_high", "Grit Focus High", 20_000.0),
    ParamSpec::choice("grit_cut", "Grit Cut", OFF_ON, 0.0),
    lo_fi_percent("grit_movement", "Grit Movement", 0.0),
    ParamSpec::choice("crush", "Crush", OFF_ON, 1.0),
    lo_fi_percent("crush_amount", "Crush Amount", 100.0),
    ParamSpec::new(
        "sample_rate",
        "Sample Rate",
        Unit::Hertz,
        250.0,
        48_000.0,
        48_000.0,
        Taper::Logarithmic,
        0,
    ),
    lo_fi_percent("crush_smooth", "Crush Smooth", 0.0),
    lo_fi_hz("crush_low", "Crush Focus Low", 20.0),
    lo_fi_hz("crush_high", "Crush Focus High", 20_000.0),
    ParamSpec::choice("crush_cut", "Crush Cut", OFF_ON, 0.0),
    lo_fi_percent("cut_out", "Cut-Out", 0.0),
    lo_fi_db("crush_drive", "Crush Drive", 0.0, 24.0, 0.0),
    lo_fi_percent("crush_movement", "Crush Movement", 0.0),
    ParamSpec::choice("ambience", "Ambience", OFF_ON, 0.0),
    lo_fi_percent("ambience_amount", "Ambience Amount", 30.0),
    ParamSpec::choice("ambience_type", "Ambience Type", LO_FI_AMBIENCES, 0.0),
    ParamSpec::new(
        "decay",
        "Decay",
        Unit::Seconds,
        0.1,
        10.0,
        0.8,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "pre_delay",
        "Pre-Delay",
        Unit::Milliseconds,
        0.0,
        200.0,
        0.0,
        Taper::Linear,
        0,
    ),
    lo_fi_percent("ambience_focus", "Ambience Focus", 50.0),
    ParamSpec::new(
        "ambience_width",
        "Ambience Width",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    lo_fi_signed("ambience_pan", "Ambience Pan"),
    lo_fi_signed("tail_stretch", "Tail Stretch"),
    lo_fi_percent("ambience_duck", "Ambience Duck", 0.0),
    lo_fi_percent("ambience_movement", "Ambience Movement", 0.0),
    ParamSpec::choice("loss", "Loss", OFF_ON, 1.0),
    lo_fi_percent("loss_amount", "Loss Amount", 100.0),
    lo_fi_percent("wander", "Wander", 0.0),
    lo_fi_percent("level_flutter", "Level Flutter", 0.0),
    ParamSpec::choice(
        "loss_stereo",
        "Loss Stereo",
        &["Linked", "Independent"],
        0.0,
    ),
    lo_fi_percent("codec", "Codec", 0.0),
    lo_fi_percent("loss_movement", "Loss Movement", 0.0),
    ParamSpec::choice("finish_eq", "Finish EQ", OFF_ON, 1.0),
    ParamSpec::new(
        "low_cut",
        "Low Cut",
        Unit::Hertz,
        10.0,
        1_000.0,
        10.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "high_cut",
        "High Cut",
        Unit::Hertz,
        1_000.0,
        22_000.0,
        22_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("cut_slope", "Cut Slope", &["Soft", "Hard"], 0.0),
    lo_fi_signed("tone", "Tone"),
    ParamSpec::choice(
        "tone_voicing",
        "Tone Voicing",
        &["Tilt", "Mid", "Small Speaker", "Old Microphone"],
        0.0,
    ),
    ParamSpec::choice("era", "Era", LO_FI_ERAS, 0.0),
    lo_fi_percent("glue", "Glue", 0.0),
    ParamSpec::choice("soft_clip", "Soft Clip", OFF_ON, 0.0),
    ParamSpec::new(
        "width",
        "Width",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("varispeed", "Varispeed", &["Off", "1/2", "1/4", "1/8"], 0.0),
    ParamSpec::choice("level_match", "Level Match", OFF_ON, 0.0),
    ParamSpec::new(
        "spin_down",
        "Spin-Down",
        Unit::Seconds,
        0.2,
        12.0,
        2.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("record_stop", "Record Stop", OFF_ON, 0.0),
    lo_fi_percent("echo_mix", "Echo Mix", 0.0),
    ParamSpec::new(
        "echo_time",
        "Echo Time",
        Unit::Milliseconds,
        10.0,
        2_000.0,
        375.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("echo_sync", "Echo Sync", SYNC_DIVISIONS, 0.0),
    ParamSpec::new(
        "echo_feedback",
        "Echo Feedback",
        Unit::Percent,
        0.0,
        110.0,
        40.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "echo_pitch",
        "Echo Pitch",
        Unit::Semitones,
        -12.0,
        12.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("echo_reverse", "Echo Reverse", OFF_ON, 0.0),
    ParamSpec::new(
        "echo_loop",
        "Echo Loop",
        Unit::Count,
        0.0,
        31.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("oversampling", "Oversampling", &["Off", "2x", "4x"], 0.0),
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
];

/// ⛔ A switch, off then on (`Params::on` reads index 1 as on).
const OFF_ON: &[&str] = &["Off", "On"];

/// An `Wavelyne Lo-Fi` percentage, `0 ..= 100`.
const fn lo_fi_percent(id: &'static str, name: &'static str, default: f64) -> ParamSpec {
    ParamSpec::new(
        id,
        name,
        Unit::Percent,
        0.0,
        100.0,
        default,
        Taper::Linear,
        0,
    )
}

/// An `Wavelyne Lo-Fi` signed percentage, `-100 ..= 100`, centred.
const fn lo_fi_signed(id: &'static str, name: &'static str) -> ParamSpec {
    ParamSpec::new(
        id,
        name,
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    )
}

/// An `Wavelyne Lo-Fi` level in decibels.
const fn lo_fi_db(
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

/// An `Wavelyne Lo-Fi` focus edge, `20 Hz ..= 20 kHz`.
const fn lo_fi_hz(id: &'static str, name: &'static str, default: f64) -> ParamSpec {
    ParamSpec::new(
        id,
        name,
        Unit::Hertz,
        20.0,
        20_000.0,
        default,
        Taper::Logarithmic,
        0,
    )
}

/// ⛔ `Wavelyne Lo-Fi`'s noise beds — every one made in code (rule 5), named ours.
const LO_FI_NOISE_BEDS: &[&str] = &[
    "Off",
    "Tape Hiss",
    "Cassette Hiss",
    "Video Hiss",
    "Record Surface",
    "Radio Static",
    "Modem Chatter",
    "Crowd Murmur",
];

/// ⛔ `Wavelyne Lo-Fi`'s Grit characters, named ours.
const LO_FI_GRIT_TYPES: &[&str] = &[
    "Soft",
    "Hard",
    "Fuzz",
    "Tape",
    "Preamp",
    "Four-Track",
    "Broken",
];

/// ⛔ `Wavelyne Lo-Fi`'s 34 ambience types, named ours.
const LO_FI_AMBIENCES: &[&str] = &[
    "Small Room",
    "Bedroom",
    "Studio Room",
    "Live Room",
    "Wood Room",
    "Tiled Room",
    "Bathroom",
    "Kitchen",
    "Garage",
    "Basement",
    "Stairwell",
    "Corridor",
    "Closet",
    "Vocal Booth",
    "Car Interior",
    "Classroom",
    "Gym",
    "Warehouse",
    "Church",
    "Cathedral",
    "Concert Hall",
    "Small Hall",
    "Arena",
    "Tunnel",
    "Cave",
    "Silo",
    "Water Tank",
    "Metal Box",
    "Spring Tank",
    "Bright Sheet",
    "Dark Sheet",
    "Tape Room",
    "Dream Wash",
    "Endless Space",
];

/// ⛔ The record player's decades.
const LO_FI_ERAS: &[&str] = &[
    "Off", "1930s", "1940s", "1950s", "1960s", "1970s", "1980s", "1990s",
];

/// `Wavelyne Stutter`'s controls, in panel order.
///
/// ⛔ **The Seed control (TASK-652).** This used to say the seed was the project's and that a
/// Seed control was deliberately absent — while the device drew from fixed streams and never
/// read `Context::seed` at all. The reference keeps a seed per scene so its randomness repeats;
/// the Seed control is that number, and at zero the streams are the ones the device always drew,
/// so a project saved before it renders as it did. A re-roll is one undoable control move.
const STUTTER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "density",
        "Density",
        Unit::Percent,
        0.0,
        100.0,
        30.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "slice",
        "Slice",
        &["1/4", "1/8", "1/16", "1/32", "1/8T", "1/16T"],
        2.0,
    ),
    ParamSpec::new(
        "reverse",
        "Reverse",
        Unit::Percent,
        0.0,
        100.0,
        20.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "pitch",
        "Pitch Jump",
        Unit::Semitones,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "gate",
        "Gate",
        Unit::Percent,
        10.0,
        100.0,
        90.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("repeat", "Repeat Depth", &["1", "2", "3", "4"], 1.0),
    ParamSpec::new(
        "filter",
        "Filter",
        Unit::Hertz,
        500.0,
        20_000.0,
        18_000.0,
        Taper::Logarithmic,
        0,
    ),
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
    // ⛔⛔ **TASK-652 (Phase M13): the step lanes** — the sequencer, then each of the nineteen
    // lanes' own controls, appended so a saved project's eight load as they were. The patterns,
    // the lanes' order and mixers and the per-step locks are the device's own data.
    ParamSpec::new(
        "steps",
        "Steps",
        Unit::Count,
        1.0,
        32.0,
        16.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("step_length", "Step Length", STUTTER_DIVISIONS, 5.0),
    lo_fi_percent("swing", "Swing", 0.0),
    ParamSpec::choice("pattern_slot", "Pattern Slot", ONE_TO_TWELVE, 0.0),
    ParamSpec::choice(
        "trigger",
        "Trigger Mode",
        &["Host", "Held", "Latched", "Free"],
        0.0,
    ),
    ParamSpec::new(
        "pattern_octave",
        "Pattern Octave",
        Unit::Octaves,
        0.0,
        8.0,
        3.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice(
        "mix_law",
        "Mix Law",
        &["Linear", "Equal Power", "Dry + Wet", "Wet Only"],
        0.0,
    ),
    lo_fi_signed("pan", "Pan"),
    lo_fi_db("output", "Output", -24.0, 6.0, 0.0),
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
    // — Repeat —
    ParamSpec::choice("repeat_size", "Repeat Size", STUTTER_DIVISIONS, 5.0),
    ParamSpec::choice("repeat_end", "Repeat End", STUTTER_END_DIVISIONS, 0.0),
    lo_fi_percent("repeat_decay", "Repeat Decay", 0.0),
    ParamSpec::new(
        "repeat_pitch",
        "Repeat Pitch",
        Unit::Semitones,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "repeat_speed",
        "Repeat Speed",
        Unit::None,
        0.0,
        2.0,
        1.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice(
        "repeat_pattern",
        "Repeat Pattern",
        STUTTER_REPEAT_PATTERNS,
        0.0,
    ),
    lo_fi_percent("repeat_scatter", "Repeat Scatter", 0.0),
    ParamSpec::choice(
        "repeat_capture",
        "Repeat Capture",
        &["Each Block", "Endless", "Previous"],
        0.0,
    ),
    // — Reverse —
    ParamSpec::choice("reverse_size", "Reverse Size", STUTTER_DIVISIONS, 3.0),
    ParamSpec::choice(
        "reverse_mode",
        "Reverse Mode",
        &["Backward", "Back and Forth"],
        0.0,
    ),
    // — Gate —
    ParamSpec::new(
        "gate_pattern",
        "Gate Pattern",
        Unit::Count,
        0.0,
        65_535.0,
        21_845.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("gate_rate", "Gate Rate", STUTTER_DIVISIONS, 7.0),
    ParamSpec::new(
        "gate_smooth",
        "Gate Smooth",
        Unit::Milliseconds,
        0.0,
        20.0,
        1.0,
        Taper::Linear,
        1,
    ),
    // — Tape Stop —
    ParamSpec::new(
        "stop_time",
        "Stop Time",
        Unit::Percent,
        1.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "start_time",
        "Start Time",
        Unit::Percent,
        1.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "stop_order",
        "Stop Order",
        &["Stop", "Start", "Stop Then Start", "Start Then Stop"],
        0.0,
    ),
    lo_fi_signed("stop_curve", "Stop Curve"),
    // — Half Time —
    ParamSpec::new(
        "stretch_speed",
        "Stretch Speed",
        Unit::None,
        0.25,
        1.0,
        0.5,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "stretch_grain",
        "Stretch Grain",
        Unit::Milliseconds,
        10.0,
        200.0,
        60.0,
        Taper::Logarithmic,
        0,
    ),
    lo_fi_percent("stretch_jitter", "Stretch Jitter", 0.0),
    ParamSpec::choice(
        "stretch_window",
        "Stretch Window",
        &[
            "Hann",
            "Triangle",
            "Tukey",
            "Gaussian",
            "Blackman",
            "Sine",
            "Trapezoid",
        ],
        0.0,
    ),
    // — Scratch —
    ParamSpec::new(
        "scratch_amount",
        "Scratch Amount",
        Unit::Milliseconds,
        10.0,
        500.0,
        120.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "scratch_speed",
        "Scratch Speed",
        Unit::None,
        0.5,
        8.0,
        2.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "scratch_curve",
        "Scratch Curve",
        &["Sine", "Triangle", "Drag", "Hand", "Manual"],
        0.0,
    ),
    ParamSpec::choice(
        "scratch_fader",
        "Scratch Fader",
        &["Abrupt", "Smooth", "Very Smooth"],
        1.0,
    ),
    // — Pitch —
    ParamSpec::new(
        "pitch_shift",
        "Pitch Shift",
        Unit::Semitones,
        -24.0,
        24.0,
        12.0,
        Taper::Linear,
        1,
    ),
    lo_fi_percent("pitch_glide", "Pitch Glide", 0.0),
    // — Shuffle —
    ParamSpec::new(
        "shuffle_min",
        "Shuffle Min",
        Unit::Milliseconds,
        10.0,
        1_000.0,
        60.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "shuffle_max",
        "Shuffle Max",
        Unit::Milliseconds,
        10.0,
        2_000.0,
        250.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "shuffle_range",
        "Shuffle Range",
        Unit::None,
        1.0,
        8.0,
        4.0,
        Taper::Linear,
        1,
    ),
    lo_fi_percent("shuffle_chance", "Shuffle Chance", 50.0),
    lo_fi_percent("shuffle_repeat", "Shuffle Repeat", 20.0),
    lo_fi_percent("shuffle_reverse", "Shuffle Reverse", 20.0),
    // — Ring —
    ParamSpec::new(
        "ring_frequency",
        "Ring Frequency",
        Unit::Hertz,
        1.0,
        5_000.0,
        220.0,
        Taper::Logarithmic,
        1,
    ),
    lo_fi_percent("ring_depth", "Ring Depth", 100.0),
    ParamSpec::choice(
        "ring_shape",
        "Ring Shape",
        &["Sine", "Triangle", "Saw", "Square"],
        0.0,
    ),
    ParamSpec::new(
        "ring_spread",
        "Ring Spread",
        Unit::Degrees,
        0.0,
        180.0,
        0.0,
        Taper::Linear,
        0,
    ),
    lo_fi_percent("ring_follow", "Ring Follow", 0.0),
    ParamSpec::new(
        "ring_lfo_rate",
        "Ring LFO Rate",
        Unit::Hertz,
        0.01,
        20.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    lo_fi_percent("ring_lfo_amount", "Ring LFO Amount", 0.0),
    // — Crush —
    ParamSpec::new(
        "crush_bits",
        "Crush Bits",
        Unit::None,
        1.0,
        16.0,
        6.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "crush_rate",
        "Crush Rate",
        Unit::Hertz,
        250.0,
        48_000.0,
        8_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice(
        "crush_bit_mode",
        "Crush Bit Mode",
        &[
            "Plain",
            "Quiet Steps",
            "Loud Steps",
            "Clipped",
            "Difference",
        ],
        0.0,
    ),
    ParamSpec::choice(
        "crush_rate_mode",
        "Crush Rate Mode",
        &["Hold", "By Level", "Fading", "Smooth"],
        0.0,
    ),
    lo_fi_db("crush_drive", "Crush Drive", 0.0, 24.0, 0.0),
    // — Distortion —
    ParamSpec::choice(
        "distortion_mode",
        "Distortion Mode",
        &["Sharp Clip", "Shaper", "Folder", "Shifter"],
        0.0,
    ),
    lo_fi_db("distortion_drive", "Distortion Drive", 0.0, 36.0, 12.0),
    ParamSpec::new(
        "distortion_tone",
        "Distortion Tone",
        Unit::Hertz,
        500.0,
        20_000.0,
        8_000.0,
        Taper::Logarithmic,
        0,
    ),
    // — Filter —
    ParamSpec::new(
        "lane_filter_type",
        "Lane Filter Type",
        Unit::Count,
        0.0,
        15.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "lane_cutoff",
        "Lane Cutoff",
        Unit::Hertz,
        20.0,
        20_000.0,
        1_000.0,
        Taper::Logarithmic,
        0,
    ),
    lo_fi_percent("lane_resonance", "Lane Resonance", 30.0),
    ParamSpec::choice("vowel", "Vowel", STUTTER_VOWELS, 0.0),
    lo_fi_percent("vowel_blend", "Vowel Blend", 0.0),
    // — Phaser —
    ParamSpec::new(
        "phaser_rate",
        "Phaser Rate",
        Unit::Hertz,
        0.01,
        10.0,
        0.5,
        Taper::Logarithmic,
        2,
    ),
    lo_fi_percent("phaser_depth", "Phaser Depth", 70.0),
    // — Modulation —
    ParamSpec::choice("mod_mode", "Mod Mode", &["Chorus", "Flanger"], 0.0),
    ParamSpec::new(
        "mod_rate",
        "Mod Rate",
        Unit::Hertz,
        0.02,
        8.0,
        0.8,
        Taper::Logarithmic,
        2,
    ),
    lo_fi_percent("mod_depth", "Mod Depth", 50.0),
    // — Delay —
    ParamSpec::new(
        "delay_time",
        "Delay Time",
        Unit::Milliseconds,
        10.0,
        2_000.0,
        250.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "delay_feedback",
        "Delay Feedback",
        Unit::Percent,
        0.0,
        100.0,
        40.0,
        Taper::Linear,
        0,
    ),
    // — Reverb —
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): its reverb's size (US 10,559,295 B1, claim 10). Its place is
    // kept so a saved project's later controls stay theirs (`ParamSpec::retired`).
    ParamSpec::new(
        "reverb_size",
        "Reverb Size",
        Unit::None,
        2.0,
        60.0,
        20.0,
        Taper::Logarithmic,
        1,
    )
    .retired(),
    ParamSpec::new(
        "reverb_decay",
        "Reverb Decay",
        Unit::Seconds,
        0.2,
        12.0,
        2.0,
        Taper::Logarithmic,
        2,
    ),
    // — Tuned —
    ParamSpec::new(
        "tuned_note",
        "Tuned Note",
        Unit::None,
        24.0,
        96.0,
        48.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("tuned_chord", "Tuned Chord", STUTTER_CHORDS, 3.0),
    ParamSpec::new(
        "tuned_feedback",
        "Tuned Feedback",
        Unit::Percent,
        -98.0,
        98.0,
        80.0,
        Taper::Linear,
        0,
    ),
    // — Spectral —
    ParamSpec::new(
        "spectral_lines",
        "Spectral Lines",
        Unit::Count,
        1.0,
        32.0,
        8.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "spectral_time",
        "Spectral Time",
        Unit::Milliseconds,
        20.0,
        2_000.0,
        500.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "spectral_feedback",
        "Spectral Feedback",
        Unit::Percent,
        0.0,
        95.0,
        30.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "spectral_spread",
        "Spectral Spread",
        &["Rising", "Falling", "Scattered"],
        0.0,
    ),
    // — Level —
    lo_fi_percent("level_volume", "Level Volume", 100.0),
    lo_fi_db("level_gain", "Level Gain", 0.0, 12.0, 0.0),
    lo_fi_signed("level_pan", "Level Pan"),
    ParamSpec::new(
        "level_width",
        "Level Width",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "level_limiter",
        "Level Limiter",
        &["Off", "Fast", "Normal", "Slow"],
        0.0,
    ),
    // — Scratch, by hand (appended): where the record is pulled to when the curve is Manual, a
    // control a controller or a step lock moves. —
    lo_fi_percent("scratch_position", "Scratch Position", 0.0),
];

/// ⛔ `Wavelyne Stutter`'s note divisions, longest first — its step length and its lanes'
/// sizes (`devices::character::stutter`'s `DIVISIONS` holds their beats, pinned by a test).
const STUTTER_DIVISIONS: &[&str] = &[
    "1 bar", "1/2", "1/4", "1/8", "1/8T", "1/16", "1/16T", "1/32", "1/32T", "1/64",
];

/// The repeat's end size: the same as its start, or a division.
const STUTTER_END_DIVISIONS: &[&str] = &[
    "Same", "1 bar", "1/2", "1/4", "1/8", "1/8T", "1/16", "1/16T", "1/32", "1/32T", "1/64",
];

/// One to twelve, the pattern slots.
const ONE_TO_TWELVE: &[&str] = &[
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12",
];

/// ⛔ The repeat's nine direction patterns, named ours.
const STUTTER_REPEAT_PATTERNS: &[&str] = &[
    "Forward",
    "Alternate",
    "Two and Two",
    "Back Runs",
    "Slowing",
    "Quickening",
    "Scattered",
    "Lopsided",
    "Backward",
];

/// The tuned lane's chords.
const STUTTER_CHORDS: &[&str] = &[
    "Unison",
    "Octaves",
    "Fifths",
    "Major",
    "Minor",
    "Suspended 2",
    "Suspended 4",
    "Major 7",
    "Minor 7",
    "Dominant 7",
    "Diminished",
];

/// The formant's nine vowels.
const STUTTER_VOWELS: &[&str] = &["Ah", "Eh", "Ee", "Oh", "Oo", "Uh", "Aw", "Ae", "Er"];

/// `Wavelyne Radio`'s controls, in panel order.
///
/// ⚠ **The Band selector § 2 names is not here.** A band is a carrier frequency
/// and a propagation model, and what changes between them is the numbers these
/// controls already carry — a selector that only moved them would be a preset
/// with a different shape.
const RADIO_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "bandwidth",
        "Bandwidth",
        Unit::Hertz,
        1_000.0,
        8_000.0,
        3_400.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "fade_rate",
        "Fade Rate",
        Unit::Hertz,
        0.02,
        2.0,
        0.3,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "fade_depth",
        "Fade Depth",
        Unit::Decibels,
        0.0,
        24.0,
        9.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "path_delay",
        "Path Delay",
        Unit::Milliseconds,
        0.1,
        30.0,
        3.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "compander",
        "Compander",
        Unit::Percent,
        0.0,
        100.0,
        60.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "carrier",
        "Carrier",
        Unit::Hertz,
        0.0,
        4_000.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "static_db",
        "Static",
        Unit::Decibels,
        -90.0,
        -12.0,
        -48.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "squelch",
        "Squelch",
        Unit::Decibels,
        -90.0,
        -20.0,
        -90.0,
        Taper::Linear,
        0,
    ),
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

/// `Wavelyne Resonator`'s controls, in panel order.
///
/// ⛔ **Five objects, five modal series.** A bar, a plate, a tube, a membrane and
/// a bell ring at genuinely different ratios — see `devices::space`, which has
/// the series and says where each comes from. A device that used one series for
/// all five would be one object with a selector on it.
const RESONATOR_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice(
        "object",
        "Object",
        &["Bar", "Plate", "Tube", "Membrane", "Bell"],
        4.0,
    ),
    ParamSpec::new(
        "size",
        "Size",
        Unit::None,
        2.0,
        200.0,
        30.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice(
        "material",
        "Material",
        &["Brass", "Steel", "Wood", "Glass"],
        0.0,
    ),
    ParamSpec::new(
        "strike",
        "Strike Position",
        Unit::Percent,
        0.0,
        100.0,
        35.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "modes",
        "Modes",
        &["8", "16", "24", "32", "40", "48", "56", "64"],
        2.0,
    ),
    ParamSpec::new(
        "decay",
        "Decay",
        Unit::Seconds,
        0.03,
        12.0,
        2.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "damping",
        "Damping",
        Unit::Percent,
        0.0,
        100.0,
        40.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "inharmonicity",
        "Inharmonicity",
        Unit::Percent,
        0.0,
        100.0,
        20.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "tune",
        "Tune",
        Unit::Hertz,
        40.0,
        2_000.0,
        220.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "low_cut",
        "Low Cut",
        Unit::Hertz,
        20.0,
        1_000.0,
        60.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
];

/// `Wavelyne Room`'s controls, in panel order.
///
/// ⛔ **`Wavelyne Room`'s chamber echo syncs** — TASK-643: the short notes a
/// tape's record-to-play gap is set to before a chamber, from a sixty-fourth
/// triplet to a dotted eighth, `Free` first.
const ROOM_ECHO_SYNC: &[&str] = &[
    "Free", "1/64T", "1/64", "1/32T", "1/32", "1/16T", "1/16", "1/8T", "1/16D", "1/8", "1/8D",
];

/// ⛔ **A room in METRES, not a preset name.** The three dimensions decide the
/// early reflections' delays and gains, the tank's line lengths and the decay
/// the surfaces allow — change the ceiling and the sound changes, because the
/// ceiling is in the arithmetic. See `devices::space`.
///
/// ⛔ TASK-643: the modelled chambers, their speaker and microphones, the tape
/// echo and filters before them and the trims are appended after Mix.
const ROOM_PARAMS: &[ParamSpec] = &[
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): the room's dimensions were its size: they moved its lines and its reflections (US 10,559,295 B1, claims 8 and 10). Its place is
    // kept so a saved project's later controls stay theirs (`ParamSpec::retired`).
    ParamSpec::new(
        "length",
        "Length",
        Unit::None,
        1.0,
        60.0,
        9.0,
        Taper::Logarithmic,
        1,
    )
    .retired(),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): one of the room's dimensions, retired with Length. Its place is
    // kept so a saved project's later controls stay theirs (`ParamSpec::retired`).
    ParamSpec::new(
        "width",
        "Width",
        Unit::None,
        1.0,
        40.0,
        6.0,
        Taper::Logarithmic,
        1,
    )
    .retired(),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): one of the room's dimensions, retired with Length. Its place is
    // kept so a saved project's later controls stay theirs (`ParamSpec::retired`).
    ParamSpec::new(
        "height",
        "Height",
        Unit::None,
        1.5,
        20.0,
        3.5,
        Taper::Logarithmic,
        1,
    )
    .retired(),
    ParamSpec::choice("shape", "Shape", &["Box", "Vault", "Corridor"], 0.0),
    ParamSpec::new(
        "absorption",
        "Absorption",
        Unit::Percent,
        0.0,
        95.0,
        35.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "air",
        "Air",
        Unit::None,
        1.0,
        20.0,
        8.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "predelay",
        "Pre-Delay",
        Unit::Milliseconds,
        0.0,
        250.0,
        12.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "early_late",
        "Early / Late",
        Unit::Percent,
        0.0,
        100.0,
        60.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "decay",
        "Decay",
        Unit::Seconds,
        0.2,
        12.0,
        2.2,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "diffusion",
        "Diffusion",
        Unit::Percent,
        0.0,
        100.0,
        70.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "width_percent",
        "Width",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        25.0,
        Taper::Linear,
        0,
    ),
    // ⛔ TASK-643: appended, so every saved project keeps its controls in place.
    ParamSpec::choice(
        "chamber",
        "Chamber",
        &["Your Room", "Large Tiled", "Small Bright", "Small Dark"],
        0.0,
    ),
    ParamSpec::choice("speaker", "Speaker", &["Old Monitor", "Flat Monitor"], 0.0),
    ParamSpec::choice(
        "speaker_facing",
        "Speaker Facing",
        &["Into Room", "At Wall"],
        0.0,
    ),
    ParamSpec::choice("mic_type", "Mic Type", &["Bright", "Flat"], 0.0),
    ParamSpec::choice(
        "mic_position",
        "Mic Position",
        &["Facing Speaker", "Rear Wall", "Behind Pillar"],
        0.0,
    ),
    ParamSpec::choice("mics", "Mics", &["Three", "Centre"], 0.0),
    ParamSpec::new(
        "decay_scale",
        "Decay Scale",
        Unit::Percent,
        50.0,
        150.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("echo", "Echo", &["Off", "On"], 0.0),
    ParamSpec::new(
        "echo_time",
        "Echo Time",
        Unit::Milliseconds,
        1.0,
        500.0,
        110.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("sync", "Sync", ROOM_ECHO_SYNC, 0.0),
    ParamSpec::new(
        "echo_offset",
        "Echo Offset",
        Unit::Milliseconds,
        -50.0,
        50.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "echo_feedback",
        "Echo Feedback",
        Unit::Percent,
        0.0,
        120.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "loop_high_cut",
        "Loop High Cut",
        Unit::Hertz,
        3500.0,
        20_000.0,
        20_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "loop_low_cut",
        "Loop Low Cut",
        Unit::Hertz,
        20.0,
        6400.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "loop_bell",
        "Loop Bell",
        Unit::Decibels,
        -6.0,
        6.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "loop_drive",
        "Loop Drive",
        Unit::Decibels,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "amp_mod",
        "Amp Mod",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "pitch_mod",
        "Pitch Mod",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "rate",
        "Rate",
        Unit::Hertz,
        0.1,
        10.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("room_eq", "Room EQ", &["Off", "On"], 0.0),
    ParamSpec::new(
        "low_cut",
        "Low Cut",
        Unit::Hertz,
        20.0,
        2000.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "high_cut",
        "High Cut",
        Unit::Hertz,
        1000.0,
        20_000.0,
        20_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "bell",
        "Bell",
        Unit::Decibels,
        -10.0,
        10.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "bell_frequency",
        "Bell Frequency",
        &["400 Hz", "1.2 kHz", "3 kHz"],
        1.0,
    ),
    ParamSpec::new(
        "echo_blend",
        "Echo Blend",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "input",
        "Input",
        Unit::Decibels,
        -48.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -48.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
];

/// `Wavelyne Transient Split`'s controls, in panel order.
///
/// ⚠ **The two median windows are not controls.** § 2 names 9 frames and 17
/// bins, and a median over a window a producer could move would need a sort per
/// bin per frame. What the controls scale is how the score is *used*.
const TRANSIENT_SPLIT_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "split",
        "Split",
        Unit::Percent,
        5.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "transient_gain",
        "Transient Gain",
        Unit::Decibels,
        -40.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "tonal_gain",
        "Tonal Gain",
        Unit::Decibels,
        -40.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "transient_drive",
        "Transient Drive",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "tonal_drive",
        "Tonal Drive",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("listen", "Listen", &["Both", "Transient", "Tonal"], 0.0),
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

/// `Wavelyne Resynth`'s controls, in panel order.
const RESYNTH_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice(
        "partials",
        "Partials",
        &["16", "32", "48", "64", "80", "96", "112", "128"],
        3.0,
    ),
    ParamSpec::new(
        "threshold",
        "Threshold",
        Unit::Decibels,
        -90.0,
        -20.0,
        -60.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "stretch",
        "Freq Stretch",
        Unit::Percent,
        -50.0,
        50.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "odd_even",
        "Odd / Even",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "residue",
        "Residue",
        Unit::Decibels,
        -90.0,
        0.0,
        -12.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "pitch",
        "Pitch",
        Unit::Semitones,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "blur",
        "Blur",
        Unit::Percent,
        0.0,
        95.0,
        0.0,
        Taper::Linear,
        0,
    ),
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

/// `Wavelyne Tape`'s controls, in panel order.
///
/// ⚠ **Speed is a selector and not a knob**, because a transport has three
/// capstan speeds and not a continuum. It moves the head bump and the gap loss
/// together — see `devices::amp`, where both are derived from it.
const TAPE_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "input",
        "Input",
        Unit::Decibels,
        -12.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new("bias", "Bias", Unit::None, 0.0, 1.0, 0.5, Taper::Linear, 2),
    ParamSpec::choice("speed", "Speed", &["7.5 ips", "15 ips", "30 ips"], 1.0),
    // ⚠ `Aged` appended (TASK-641): the first three keep their positions.
    ParamSpec::choice(
        "formulation",
        "Formulation",
        &["Type I", "Type II", "Type IV", "Aged"],
        0.0,
    ),
    ParamSpec::new(
        "head_bump",
        "Head Bump",
        Unit::Decibels,
        0.0,
        8.0,
        2.5,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "hf_loss",
        "HF Loss",
        Unit::None,
        2.0,
        20.0,
        16.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "wow",
        "Wow",
        Unit::Percent,
        0.0,
        100.0,
        15.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "flutter",
        "Flutter",
        Unit::Percent,
        0.0,
        100.0,
        20.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "hiss",
        "Hiss",
        Unit::Decibels,
        -120.0,
        -50.0,
        -90.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new("wear", "Wear", Unit::None, 0.0, 1.0, 0.2, Taper::Linear, 2),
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
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -18.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ⛔ TASK-641 — the machine raised to its references, appended. ⚠ Every
    // default below is the machine as it was: Flat curves, no pre-emphasis,
    // 24 dB of headroom, no echo — so an old project sounds as it did.
    // The flux at 0 VU, in nWb/m: tape drive at constant output.
    ParamSpec::new(
        "calibration",
        "Calibration",
        Unit::None,
        150.0,
        1_020.0,
        250.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("auto_gain", "Auto Gain", &["Off", "On"], 0.0),
    ParamSpec::new(
        "saturation",
        "Saturation",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "headroom",
        "Headroom",
        Unit::Decibels,
        0.0,
        24.0,
        24.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("path", "Path", &["Tape", "Circuits Only", "Full Band"], 0.0),
    ParamSpec::choice(
        "record_eq",
        "Record EQ",
        &[
            "Flat",
            "International Slow",
            "International Fast",
            "American",
            "Mastering",
        ],
        0.0,
    ),
    ParamSpec::choice(
        "playback_eq",
        "Playback EQ",
        &[
            "Same as Record",
            "Flat",
            "International Slow",
            "International Fast",
            "American",
            "Mastering",
        ],
        0.0,
    ),
    ParamSpec::new(
        "pre_emphasis",
        "Pre-Emphasis",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "modulation_noise",
        "Modulation Noise",
        Unit::Decibels,
        -120.0,
        -50.0,
        -120.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("auto_mute", "Auto Mute", &["Off", "On"], 1.0),
    ParamSpec::new(
        "wow_rate",
        "Wow Rate",
        Unit::Percent,
        25.0,
        400.0,
        100.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "flutter_rate",
        "Flutter Rate",
        Unit::Percent,
        25.0,
        400.0,
        100.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "crosstalk",
        "Crosstalk",
        Unit::Decibels,
        -100.0,
        -20.0,
        -100.0,
        Taper::Linear,
        0,
    ),
    // The playback gap, in microns; 2.54 is the 100 microinches it always had.
    ParamSpec::new(
        "gap_width",
        "Gap Width",
        Unit::None,
        1.0,
        5.0,
        2.54,
        Taper::Linear,
        2,
    ),
    // Each track's gap tilt, in arc-minutes.
    ParamSpec::new(
        "left_azimuth",
        "Left Azimuth",
        Unit::None,
        -2.0,
        2.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "right_azimuth",
        "Right Azimuth",
        Unit::None,
        -2.0,
        2.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice(
        "stereo_tracks",
        "Stereo Tracks",
        &["Matched", "Per Side"],
        0.0,
    ),
    ParamSpec::new(
        "varispeed",
        "Varispeed",
        Unit::Percent,
        -75.0,
        100.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("soft_clip", "Soft Clip", &["Off", "On"], 0.0),
    ParamSpec::choice(
        "encoder",
        "Encoder",
        &[
            "Off",
            "Four Band",
            "Treble Bands",
            "Sliding Band",
            "Wide Studio",
            "Wide Home",
        ],
        0.0,
    ),
    // ⚠ Off at 0, as every switch's (`Params::on`); the default is the encoder's own.
    ParamSpec::choice(
        "decoder",
        "Decoder",
        &[
            "Off",
            "Same as Encoder",
            "Four Band",
            "Treble Bands",
            "Sliding Band",
            "Wide Studio",
            "Wide Home",
        ],
        1.0,
    ),
    ParamSpec::new(
        "compander_mix",
        "Compander Mix",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "echo",
        "Echo",
        &["Off", "Slap", "Feedback", "Ping-Pong"],
        0.0,
    ),
    ParamSpec::new(
        "echo_time",
        "Echo Time",
        Unit::Milliseconds,
        1.0,
        2_000.0,
        120.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::choice("echo_sync", "Sync", SYNC_DIVISIONS, 0.0),
    ParamSpec::new(
        "echo_mix",
        "Echo Mix",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "echo_feedback",
        "Echo Feedback",
        Unit::Percent,
        0.0,
        100.0,
        35.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "echo_low_cut",
        "Echo Low Cut",
        Unit::Hertz,
        20.0,
        2_000.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "echo_high_cut",
        "Echo High Cut",
        Unit::Hertz,
        200.0,
        20_000.0,
        16_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice(
        "echo_routing",
        "Echo Routing",
        &["Insert", "Echo Only"],
        0.0,
    ),
    ParamSpec::new(
        "echo_offset",
        "Echo Offset",
        Unit::Milliseconds,
        0.0,
        50.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("transport", "Transport", &["Play", "Stop"], 0.0),
    ParamSpec::new(
        "stop_time",
        "Stop Time",
        Unit::Milliseconds,
        50.0,
        4_000.0,
        800.0,
        Taper::Logarithmic,
        0,
    ),
];

// ⛔⛔ TASK-648 — the amp line's lists, one place each, read by `Wavelyne Amp Head`,
// `Wavelyne Cabinet` and `Wavelyne Guitar Amp` (and their tests hold them to the DSP's
// own tables: `wavelyne_amp::head_model_name` and `devices::amp`'s `CABINETS` and
// `MICROPHONES`). Every name generic: never a maker's or a model's.
/// `Wavelyne Amp Head`'s models: its own circuit first, then the twenty-five.
const AMP_HEAD_MODELS: &[&str] = &[
    "Classic Head",
    "Fifties Small Combo",
    "Fifties Big Combo",
    "Sixties Clean",
    "Sixties Big Clean",
    "Chime Class A",
    "Chime Bright",
    "British Crunch",
    "British Lead",
    "British Hot Lead",
    "Low Voltage Crunch",
    "Blues Combo",
    "Smooth Overdrive",
    "Studio Lead",
    "Modern High Gain",
    "Modern Metal",
    "Saturated Lead",
    "Tight Modern",
    "Dark Jazz Clean",
    "Small Studio Combo",
    "Garage Combo",
    "Bright Blues Combo",
    "Vintage Bright Lead",
    "Valve Bass",
    "Big Bass Stack",
    "Overdriven Bass",
];
/// `Wavelyne Guitar Amp`'s models: Handscore's two voicings first (their places are
/// a saved project's), then the twenty-five heads.
const GUITAR_AMP_MODELS: &[&str] = &[
    "Crunch",
    "High Gain",
    "Fifties Small Combo",
    "Fifties Big Combo",
    "Sixties Clean",
    "Sixties Big Clean",
    "Chime Class A",
    "Chime Bright",
    "British Crunch",
    "British Lead",
    "British Hot Lead",
    "Low Voltage Crunch",
    "Blues Combo",
    "Smooth Overdrive",
    "Studio Lead",
    "Modern High Gain",
    "Modern Metal",
    "Saturated Lead",
    "Tight Modern",
    "Dark Jazz Clean",
    "Small Studio Combo",
    "Garage Combo",
    "Bright Blues Combo",
    "Vintage Bright Lead",
    "Valve Bass",
    "Big Bass Stack",
    "Overdriven Bass",
];
/// `Wavelyne Cabinet`'s cabinets: the panel's own first, then the twenty-six.
const CABINET_CHOICES: &[&str] = &[
    "Custom",
    "1x8 Open",
    "1x10 Open",
    "1x12 Open",
    "1x12 Closed",
    "2x10 Open",
    "2x12 Open",
    "2x12 Closed",
    "4x10 Open",
    "4x10 Closed",
    "4x12 Closed",
    "4x12 Slant",
    "4x12 Vintage",
    "4x12 Modern",
    "1x15 Open",
    "2x12 Alnico",
    "1x12 Alnico",
    "Small Practice",
    "2x12 Ported",
    "1x15 Bass",
    "2x10 Bass",
    "4x10 Bass",
    "8x10 Bass",
    "2x15 Bass",
    "1x18 Bass",
    "4x10 Bass Ported",
    "1x12 Bass Ported",
];
/// An extra microphone's cabinet: the first microphone's, or one of its own.
const MIC_CABINET_CHOICES: &[&str] = &[
    "Same",
    "1x8 Open",
    "1x10 Open",
    "1x12 Open",
    "1x12 Closed",
    "2x10 Open",
    "2x12 Open",
    "2x12 Closed",
    "4x10 Open",
    "4x10 Closed",
    "4x12 Closed",
    "4x12 Slant",
    "4x12 Vintage",
    "4x12 Modern",
    "1x15 Open",
    "2x12 Alnico",
    "1x12 Alnico",
    "Small Practice",
    "2x12 Ported",
    "1x15 Bass",
    "2x10 Bass",
    "4x10 Bass",
    "8x10 Bass",
    "2x15 Bass",
    "1x18 Bass",
    "4x10 Bass Ported",
    "1x12 Bass Ported",
];
/// `Wavelyne Guitar Amp`'s cabinet: the model's own, none, or any of the twenty-six.
const SUITE_CABINET_CHOICES: &[&str] = &[
    "Paired",
    "No Cabinet",
    "1x8 Open",
    "1x10 Open",
    "1x12 Open",
    "1x12 Closed",
    "2x10 Open",
    "2x12 Open",
    "2x12 Closed",
    "4x10 Open",
    "4x10 Closed",
    "4x12 Closed",
    "4x12 Slant",
    "4x12 Vintage",
    "4x12 Modern",
    "1x15 Open",
    "2x12 Alnico",
    "1x12 Alnico",
    "Small Practice",
    "2x12 Ported",
    "1x15 Bass",
    "2x10 Bass",
    "4x10 Bass",
    "8x10 Bass",
    "2x15 Bass",
    "1x18 Bass",
    "4x10 Bass Ported",
    "1x12 Bass Ported",
];
/// The sixteen microphones, the original three first.
const MIC_TYPES: &[&str] = &[
    "Dynamic",
    "Condenser",
    "Ribbon",
    "Dynamic Bright",
    "Dynamic Wide",
    "Dynamic Broadcast",
    "Dynamic Kick",
    "Small Condenser",
    "Large Condenser",
    "Tube Condenser",
    "Omni Condenser",
    "Ribbon Bright",
    "Ribbon Dark",
    "Boundary",
    "Measurement",
    "Dynamic Vintage",
];
/// An extra microphone: off, or one of the sixteen.
const MIC_OR_OFF: &[&str] = &[
    "Off",
    "Dynamic",
    "Condenser",
    "Ribbon",
    "Dynamic Bright",
    "Dynamic Wide",
    "Dynamic Broadcast",
    "Dynamic Kick",
    "Small Condenser",
    "Large Condenser",
    "Tube Condenser",
    "Omni Condenser",
    "Ribbon Bright",
    "Ribbon Dark",
    "Boundary",
    "Measurement",
    "Dynamic Vintage",
];
/// Where a microphone points on the speaker.
const MIC_POSITIONS: &[&str] = &["Cap", "Cap Edge", "Cone"];
/// A microphone's polarity.
const MIC_POLARITY: &[&str] = &["Normal", "Inverted"];
/// Two states.
const AMP_OFF_ON: &[&str] = &["Off", "On"];
/// The supply's rectifier.
const RECTIFIERS: &[&str] = &["As Designed", "Tube", "Diode"];
/// The mains frequency.
const MAINS: &[&str] = &["50 Hz", "60 Hz"];

/// `Wavelyne Amp Head`'s controls, in panel order.
///
/// ⚠ **The tone controls run 0 to 1, not in decibels**, because that is what a
/// passive stack's pots are: positions on a network, not gains. A stack at noon
/// is not flat — see `STACK_SCOOP_DB` in `devices::amp`.
const AMP_HEAD_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "gain",
        "Gain",
        Unit::Decibels,
        0.0,
        48.0,
        18.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "bright",
        "Bright",
        Unit::None,
        0.0,
        1.0,
        0.3,
        Taper::Linear,
        2,
    ),
    ParamSpec::new("bass", "Bass", Unit::None, 0.0, 1.0, 0.5, Taper::Linear, 2),
    ParamSpec::new("mid", "Mid", Unit::None, 0.0, 1.0, 0.5, Taper::Linear, 2),
    ParamSpec::new(
        "treble",
        "Treble",
        Unit::None,
        0.0,
        1.0,
        0.5,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "presence",
        "Presence",
        Unit::None,
        0.0,
        1.0,
        0.5,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "master",
        "Master",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("power", "Power", &["Pentode", "Triode"], 0.0),
    ParamSpec::choice("class", "Class", &["A", "AB"], 1.0),
    ParamSpec::new("sag", "Sag", Unit::None, 0.0, 1.0, 0.4, Taper::Linear, 2),
    ParamSpec::new("bias", "Bias", Unit::None, 0.0, 1.0, 0.5, Taper::Linear, 2),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -36.0,
        12.0,
        -12.0,
        Taper::Linear,
        1,
    ),
    // ⛔⛔ TASK-648, appended so every saved head keeps its place: which amplifier (its own
    // circuit, *Classic Head*, is the default and sounds as it always did) and the expert
    // panel on its power section.
    ParamSpec::choice("model", "Model", AMP_HEAD_MODELS, 0.0),
    ParamSpec::new(
        "voltage",
        "Voltage",
        Unit::Percent,
        75.0,
        115.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("rectifier", "Rectifier", RECTIFIERS, 0.0),
    ParamSpec::new(
        "supply",
        "Supply Response",
        Unit::None,
        0.0,
        1.0,
        0.5,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice("mains", "Mains", MAINS, 1.0),
    ParamSpec::new(
        "ripple",
        "Ripple",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "tremolo_depth",
        "Tremolo Depth",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "tremolo_rate",
        "Tremolo Rate",
        Unit::Hertz,
        0.5,
        12.0,
        5.0,
        Taper::Logarithmic,
        2,
    ),
];

/// `Wavelyne Cabinet`'s controls, in panel order.
///
/// ⛔ **There is not an impulse response anywhere in it**, which is the claim on
/// the roster and is literally true — see `devices::amp`. Every control here
/// moves a coefficient rather than picking a file.
const CABINET_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "driver_size",
        "Driver Size",
        Unit::None,
        6.0,
        18.0,
        12.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "break_up",
        "Cone Break-up",
        Unit::None,
        1.5,
        8.0,
        3.5,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("enclosure", "Enclosure", &["Open", "Closed", "Ported"], 1.0),
    ParamSpec::new(
        "port_tune",
        "Port Tune",
        Unit::Hertz,
        20.0,
        200.0,
        60.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "damping",
        "Damping",
        Unit::None,
        0.0,
        1.0,
        0.5,
        Taper::Linear,
        2,
    ),
    // ⚠ TASK-648: sixteen now, the original three first, so a saved index is the microphone
    // it was.
    ParamSpec::choice("mic_type", "Mic Type", MIC_TYPES, 0.0),
    ParamSpec::new(
        "mic_distance",
        "Mic Distance",
        Unit::None,
        1.0,
        120.0,
        5.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "mic_axis",
        "Mic Axis",
        Unit::Degrees,
        -90.0,
        90.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "room_blend",
        "Room Blend",
        Unit::Percent,
        0.0,
        100.0,
        10.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "low_cut",
        "Low Cut",
        Unit::Hertz,
        20.0,
        400.0,
        60.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -18.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ⛔⛔ TASK-648, appended: the cabinet (the panel's own is *Custom*, the default), the
    // first microphone's place and part in the mix, the room, the bass and treble after
    // it all, then seven more microphones of nine controls each — every one off at its
    // default, so a saved cabinet sounds as it did.
    ParamSpec::choice("cabinet", "Cabinet", CABINET_CHOICES, 0.0),
    ParamSpec::choice("mic_position", "Mic Position", MIC_POSITIONS, 0.0),
    ParamSpec::new(
        "mic_level",
        "Mic Level",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "mic_pan",
        "Mic Pan",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("mic_polarity", "Mic Polarity", MIC_POLARITY, 0.0),
    ParamSpec::choice("mic_solo", "Mic Solo", AMP_OFF_ON, 0.0),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): Small Room / Large Room chose a size for its room's network (US 10,559,295 B1, claim 10). Its place is
    // kept so a saved project's later controls stay theirs (`ParamSpec::retired`).
    ParamSpec::choice("room", "Room", &["Small Room", "Large Room"], 0.0).retired(),
    ParamSpec::new(
        "bass",
        "Bass",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "treble",
        "Treble",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("mic2", "Mic 2", MIC_OR_OFF, 0.0),
    ParamSpec::choice("mic2_cabinet", "Mic 2 Cabinet", MIC_CABINET_CHOICES, 0.0),
    ParamSpec::choice("mic2_position", "Mic 2 Position", MIC_POSITIONS, 0.0),
    ParamSpec::new(
        "mic2_distance",
        "Mic 2 Distance",
        Unit::None,
        1.0,
        120.0,
        5.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "mic2_level",
        "Mic 2 Level",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "mic2_pan",
        "Mic 2 Pan",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "mic2_delay",
        "Mic 2 Delay",
        Unit::Milliseconds,
        0.0,
        10.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice("mic2_polarity", "Mic 2 Polarity", MIC_POLARITY, 0.0),
    ParamSpec::choice("mic2_solo", "Mic 2 Solo", AMP_OFF_ON, 0.0),
    ParamSpec::choice("mic3", "Mic 3", MIC_OR_OFF, 0.0),
    ParamSpec::choice("mic3_cabinet", "Mic 3 Cabinet", MIC_CABINET_CHOICES, 0.0),
    ParamSpec::choice("mic3_position", "Mic 3 Position", MIC_POSITIONS, 0.0),
    ParamSpec::new(
        "mic3_distance",
        "Mic 3 Distance",
        Unit::None,
        1.0,
        120.0,
        5.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "mic3_level",
        "Mic 3 Level",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "mic3_pan",
        "Mic 3 Pan",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "mic3_delay",
        "Mic 3 Delay",
        Unit::Milliseconds,
        0.0,
        10.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice("mic3_polarity", "Mic 3 Polarity", MIC_POLARITY, 0.0),
    ParamSpec::choice("mic3_solo", "Mic 3 Solo", AMP_OFF_ON, 0.0),
    ParamSpec::choice("mic4", "Mic 4", MIC_OR_OFF, 0.0),
    ParamSpec::choice("mic4_cabinet", "Mic 4 Cabinet", MIC_CABINET_CHOICES, 0.0),
    ParamSpec::choice("mic4_position", "Mic 4 Position", MIC_POSITIONS, 0.0),
    ParamSpec::new(
        "mic4_distance",
        "Mic 4 Distance",
        Unit::None,
        1.0,
        120.0,
        5.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "mic4_level",
        "Mic 4 Level",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "mic4_pan",
        "Mic 4 Pan",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "mic4_delay",
        "Mic 4 Delay",
        Unit::Milliseconds,
        0.0,
        10.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice("mic4_polarity", "Mic 4 Polarity", MIC_POLARITY, 0.0),
    ParamSpec::choice("mic4_solo", "Mic 4 Solo", AMP_OFF_ON, 0.0),
    ParamSpec::choice("mic5", "Mic 5", MIC_OR_OFF, 0.0),
    ParamSpec::choice("mic5_cabinet", "Mic 5 Cabinet", MIC_CABINET_CHOICES, 0.0),
    ParamSpec::choice("mic5_position", "Mic 5 Position", MIC_POSITIONS, 0.0),
    ParamSpec::new(
        "mic5_distance",
        "Mic 5 Distance",
        Unit::None,
        1.0,
        120.0,
        5.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "mic5_level",
        "Mic 5 Level",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "mic5_pan",
        "Mic 5 Pan",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "mic5_delay",
        "Mic 5 Delay",
        Unit::Milliseconds,
        0.0,
        10.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice("mic5_polarity", "Mic 5 Polarity", MIC_POLARITY, 0.0),
    ParamSpec::choice("mic5_solo", "Mic 5 Solo", AMP_OFF_ON, 0.0),
    ParamSpec::choice("mic6", "Mic 6", MIC_OR_OFF, 0.0),
    ParamSpec::choice("mic6_cabinet", "Mic 6 Cabinet", MIC_CABINET_CHOICES, 0.0),
    ParamSpec::choice("mic6_position", "Mic 6 Position", MIC_POSITIONS, 0.0),
    ParamSpec::new(
        "mic6_distance",
        "Mic 6 Distance",
        Unit::None,
        1.0,
        120.0,
        5.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "mic6_level",
        "Mic 6 Level",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "mic6_pan",
        "Mic 6 Pan",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "mic6_delay",
        "Mic 6 Delay",
        Unit::Milliseconds,
        0.0,
        10.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice("mic6_polarity", "Mic 6 Polarity", MIC_POLARITY, 0.0),
    ParamSpec::choice("mic6_solo", "Mic 6 Solo", AMP_OFF_ON, 0.0),
    ParamSpec::choice("mic7", "Mic 7", MIC_OR_OFF, 0.0),
    ParamSpec::choice("mic7_cabinet", "Mic 7 Cabinet", MIC_CABINET_CHOICES, 0.0),
    ParamSpec::choice("mic7_position", "Mic 7 Position", MIC_POSITIONS, 0.0),
    ParamSpec::new(
        "mic7_distance",
        "Mic 7 Distance",
        Unit::None,
        1.0,
        120.0,
        5.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "mic7_level",
        "Mic 7 Level",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "mic7_pan",
        "Mic 7 Pan",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "mic7_delay",
        "Mic 7 Delay",
        Unit::Milliseconds,
        0.0,
        10.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice("mic7_polarity", "Mic 7 Polarity", MIC_POLARITY, 0.0),
    ParamSpec::choice("mic7_solo", "Mic 7 Solo", AMP_OFF_ON, 0.0),
    ParamSpec::choice("mic8", "Mic 8", MIC_OR_OFF, 0.0),
    ParamSpec::choice("mic8_cabinet", "Mic 8 Cabinet", MIC_CABINET_CHOICES, 0.0),
    ParamSpec::choice("mic8_position", "Mic 8 Position", MIC_POSITIONS, 0.0),
    ParamSpec::new(
        "mic8_distance",
        "Mic 8 Distance",
        Unit::None,
        1.0,
        120.0,
        5.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "mic8_level",
        "Mic 8 Level",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "mic8_pan",
        "Mic 8 Pan",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "mic8_delay",
        "Mic 8 Delay",
        Unit::Milliseconds,
        0.0,
        10.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice("mic8_polarity", "Mic 8 Polarity", MIC_POLARITY, 0.0),
    ParamSpec::choice("mic8_solo", "Mic 8 Solo", AMP_OFF_ON, 0.0),
];

/// `Wavelyne Guitar Amp`'s controls, in panel order — TASK-379.
///
/// ⛔ **What Freally Handscore's amp has, and nothing it does not.** Its two
/// voicings ARE its two settings — the Overdriven Guitar's crunch and the
/// Distortion Guitar's high gain — so `Model` picks one and does not pretend
/// to be a gain knob. `Input` and `Output` are trims either side of it: how
/// hard it is hit, and how loud it leaves. ⚠ Labels the eighteen catalogs
/// already translate, so the panel reads in every language on day one.
///
/// ⛔ **Output reaches +24 dB, as far as Input reaches either way** — TASK-374A,
/// measured. The amp and its 4×12 leave a factory Electric Guitar 11–13 LU
/// quieter than it went in at 0 dB trims, and Crunch keeps its touch only with
/// the Input cut by about 17 dB — 16–17 LU down in all, which a +12 dB Output
/// could not make up (`wavelyne-app`'s `the_rock_guitars_are_a_ready_chain.rs`). ⚠
/// The default stays 0 dB, so the amp still sounds as it did until it is turned.
const GUITAR_AMP_PARAMS: &[ParamSpec] = &[
    // ⚠ TASK-648: Handscore's two first, as they always were, then the twenty-five heads.
    ParamSpec::choice("model", "Model", GUITAR_AMP_MODELS, 0.0),
    ParamSpec::new(
        "input",
        "Input",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ⛔⛔ TASK-648, appended — the amp suite, every part off or neutral at its default so
    // a saved Guitar Amp sounds as it did: the amp's knobs and expert panel, the input,
    // the tuner, the pedals (compressor, wah, octave, boost, drive, fuzz, EQ), the effects
    // after the cabinet (chorus, the doubler, delay, reverb), the cabinet and microphone,
    // the side-chain, the limiter and the mix.
    ParamSpec::new("gain", "Gain", Unit::None, 0.0, 1.0, 0.5, Taper::Linear, 2),
    ParamSpec::new("bass", "Bass", Unit::None, 0.0, 1.0, 0.5, Taper::Linear, 2),
    ParamSpec::new("mid", "Mid", Unit::None, 0.0, 1.0, 0.5, Taper::Linear, 2),
    ParamSpec::new(
        "treble",
        "Treble",
        Unit::None,
        0.0,
        1.0,
        0.5,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "presence",
        "Presence",
        Unit::None,
        0.0,
        1.0,
        0.5,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "master",
        "Master",
        Unit::None,
        0.0,
        1.0,
        0.5,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "bright",
        "Bright",
        Unit::None,
        0.0,
        1.0,
        0.5,
        Taper::Linear,
        2,
    ),
    ParamSpec::new("sag", "Sag", Unit::None, 0.0, 1.0, 0.5, Taper::Linear, 2),
    ParamSpec::new("bias", "Bias", Unit::None, 0.0, 1.0, 0.5, Taper::Linear, 2),
    ParamSpec::new(
        "voltage",
        "Voltage",
        Unit::Percent,
        75.0,
        115.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("rectifier", "Rectifier", RECTIFIERS, 0.0),
    ParamSpec::new(
        "supply",
        "Supply Response",
        Unit::None,
        0.0,
        1.0,
        0.5,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice("mains", "Mains", MAINS, 1.0),
    ParamSpec::new(
        "ripple",
        "Ripple",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "tremolo_depth",
        "Tremolo Depth",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "tremolo_rate",
        "Tremolo Rate",
        Unit::Hertz,
        0.5,
        12.0,
        5.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice(
        "input_channel",
        "Input Channel",
        &["Both", "Left", "Right"],
        0.0,
    ),
    ParamSpec::choice("noise_gate", "Noise Gate", AMP_OFF_ON, 0.0),
    ParamSpec::new(
        "gate_threshold",
        "Gate Threshold",
        Unit::Decibels,
        -90.0,
        -20.0,
        -60.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("tuner", "Tuner", &["Off", "On", "Mute"], 0.0),
    ParamSpec::choice(
        "tuning",
        "Tuning",
        &[
            "Chromatic",
            "Standard",
            "Drop D",
            "Open G",
            "Open D",
            "DADGAD",
            "Bass 4",
            "Bass 5",
        ],
        0.0,
    ),
    ParamSpec::new(
        "reference_pitch",
        "Reference Pitch",
        Unit::Hertz,
        425.0,
        455.0,
        440.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "tuner_transpose",
        "Tuner Transpose",
        Unit::Semitones,
        -7.0,
        7.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("reference_tone", "Reference Tone", AMP_OFF_ON, 0.0),
    ParamSpec::choice("compressor", "Compressor", AMP_OFF_ON, 0.0),
    ParamSpec::new(
        "compression",
        "Compression",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "compressor_level",
        "Compressor Level",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("wah", "Wah", &["Off", "Pedal", "Auto"], 0.0),
    ParamSpec::new(
        "wah_pedal",
        "Wah Pedal",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "wah_sensitivity",
        "Wah Sensitivity",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("octave", "Octave", &["Off", "Down", "Up", "Down + Up"], 0.0),
    ParamSpec::new(
        "octave_mix",
        "Octave Mix",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("boost", "Boost", &["Off", "Clean", "Treble", "Mid"], 0.0),
    ParamSpec::new(
        "boost_level",
        "Boost Level",
        Unit::Decibels,
        0.0,
        20.0,
        10.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("drive_pedal", "Drive Pedal", AMP_OFF_ON, 0.0),
    ParamSpec::choice(
        "drive_type",
        "Drive Type",
        &[
            "Mid Hump",
            "Transparent",
            "Hard Clip",
            "Metal",
            "Preamp",
            "Tape",
        ],
        0.0,
    ),
    ParamSpec::new(
        "drive",
        "Drive",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "drive_tone",
        "Drive Tone",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "drive_level",
        "Drive Level",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("fuzz_pedal", "Fuzz Pedal", AMP_OFF_ON, 0.0),
    ParamSpec::choice(
        "fuzz_type",
        "Fuzz Type",
        &["Germanium", "Silicon", "Gated", "Octave"],
        0.0,
    ),
    ParamSpec::new(
        "fuzz",
        "Fuzz",
        Unit::Percent,
        0.0,
        100.0,
        70.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "fuzz_tone",
        "Fuzz Tone",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "fuzz_level",
        "Fuzz Level",
        Unit::Decibels,
        -36.0,
        12.0,
        -12.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("eq_pedal", "EQ Pedal", AMP_OFF_ON, 0.0),
    ParamSpec::new(
        "eq_100",
        "EQ 100 Hz",
        Unit::Decibels,
        -15.0,
        15.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "eq_200",
        "EQ 200 Hz",
        Unit::Decibels,
        -15.0,
        15.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "eq_400",
        "EQ 400 Hz",
        Unit::Decibels,
        -15.0,
        15.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "eq_800",
        "EQ 800 Hz",
        Unit::Decibels,
        -15.0,
        15.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "eq_1600",
        "EQ 1.6 kHz",
        Unit::Decibels,
        -15.0,
        15.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "eq_3200",
        "EQ 3.2 kHz",
        Unit::Decibels,
        -15.0,
        15.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "eq_6400",
        "EQ 6.4 kHz",
        Unit::Decibels,
        -15.0,
        15.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("chorus_pedal", "Chorus Pedal", AMP_OFF_ON, 0.0),
    ParamSpec::new(
        "chorus_rate",
        "Chorus Rate",
        Unit::Hertz,
        0.05,
        8.0,
        0.6,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "chorus_depth",
        "Chorus Depth",
        Unit::Milliseconds,
        0.1,
        8.0,
        2.5,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "chorus_mix",
        "Chorus Mix",
        Unit::Percent,
        0.0,
        100.0,
        40.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("doubler", "Doubler", AMP_OFF_ON, 0.0),
    ParamSpec::new(
        "doubler_width",
        "Doubler Width",
        Unit::Percent,
        0.0,
        100.0,
        80.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "doubler_mix",
        "Doubler Mix",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("delay_pedal", "Delay Pedal", AMP_OFF_ON, 0.0),
    ParamSpec::new(
        "delay_time",
        "Delay Time",
        Unit::Milliseconds,
        20.0,
        2000.0,
        380.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "delay_feedback",
        "Delay Feedback",
        Unit::Percent,
        0.0,
        95.0,
        35.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "delay_mix",
        "Delay Mix",
        Unit::Percent,
        0.0,
        100.0,
        25.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("reverb_pedal", "Reverb Pedal", AMP_OFF_ON, 0.0),
    ParamSpec::new(
        "reverb_decay",
        "Reverb Decay",
        Unit::Seconds,
        0.3,
        6.0,
        1.6,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "reverb_mix",
        "Reverb Mix",
        Unit::Percent,
        0.0,
        100.0,
        25.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("cabinet", "Cabinet", SUITE_CABINET_CHOICES, 0.0),
    ParamSpec::choice("mic_type", "Mic Type", MIC_TYPES, 0.0),
    ParamSpec::choice("mic_position", "Mic Position", MIC_POSITIONS, 0.0),
    ParamSpec::new(
        "mic_distance",
        "Mic Distance",
        Unit::None,
        1.0,
        120.0,
        5.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "room_blend",
        "Room Blend",
        Unit::Percent,
        0.0,
        100.0,
        10.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "sidechain",
        "Sidechain",
        &["Off", "Compressor", "Wah", "Both"],
        0.0,
    ),
    ParamSpec::choice("limiter", "Limiter", AMP_OFF_ON, 0.0),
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

/// ⛔ **`Wavelyne Reverb`'s twenty-two modes, ours** — TASK-643, one per
/// behaviour of the register's reference, in `devices::reverb::voicing`'s
/// order (a test pins the two together).
const REVERB_MODES: &[&str] = &[
    "Grand Hall",
    "Brilliant Hall",
    "Studio Plate",
    "Live Room",
    "Clear Chamber",
    "Drifting Space",
    "Swirling Space",
    "Halo",
    "Open Air",
    "Rough Hall",
    "Rough Plate",
    "Silk Plate",
    "Silk Room",
    "Drift Room",
    "Shaped Tail",
    "Warped Hall",
    "Warped Chamber",
    "Warped Glass",
    "Great Church",
    "Room Machine",
    "Machine Chamber",
    "Machine Hall",
];

/// ⛔ **`Wavelyne Reverb`'s three colour eras, ours** — newest first.
const REVERB_ERAS: &[&str] = &["Modern", "Classic Digital", "Early Digital"];

/// `Wavelyne Reverb`'s ten early-reflection patterns.
const REVERB_EARLY_PATTERNS: &[&str] = &[
    "Small Room",
    "Medium Room",
    "Large Room",
    "Hall Front",
    "Church",
    "Slap",
    "Dense",
    "Sparse",
    "Corridor",
    "Scatter",
];

/// `Wavelyne Reverb`'s input-echo patterns, Off first.
const REVERB_ECHO_PATTERNS: &[&str] = &[
    "Off",
    "Pair",
    "Triplet",
    "Gallop",
    "Even Four",
    "Spread Six",
    "Rising",
    "Falling",
];

/// What a band of `Wavelyne Reverb`'s decay-rate EQ does.
const REVERB_DECAY_SHAPES: &[&str] = &["Off", "Bell", "Low Shelf", "High Shelf", "Notch"];

/// What a band of `Wavelyne Reverb`'s post EQ does.
const REVERB_POST_SHAPES: &[&str] = &[
    "Off",
    "Bell",
    "Low Shelf",
    "High Shelf",
    "Low Cut",
    "High Cut",
    "Notch",
];

/// A post-EQ cut's slopes.
const REVERB_POST_SLOPES: &[&str] = &[
    "6 dB/oct",
    "12 dB/oct",
    "24 dB/oct",
    "36 dB/oct",
    "48 dB/oct",
    "72 dB/oct",
    "96 dB/oct",
];

/// Where a post-EQ band acts.
const REVERB_POST_PLACEMENTS: &[&str] = &["Stereo", "Left", "Right", "Mid", "Side"];

/// `Wavelyne Reverb`'s controls, in panel order.
///
/// ⚠ **Size is in metres and Decay is in seconds, and they are not the same
/// control.** A big room with a short decay is a treated live room; a small one
/// with a long decay is a plate. Reverbs that fold the two into one knob can
/// only make the diagonal.
///
/// ⛔⛔ **TASK-643: two ranges WIDENED, at the top only** — Decay to 100 s (the
/// register's references reach 70 and 100) and Pre-Delay to 500 ms. ⚠ A control
/// is stored as its value, never as a fraction of its travel, so every value an
/// old project holds is inside the new range and loads as it was saved
/// (`an_old_projects_values_load_as_they_were_saved`); the defaults did not move.
/// Everything else is appended after Mix.
const REVERB_PARAMS: &[ParamSpec] = &[
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): a room-size control, which US 10,559,295 B1 claims (claim 10: a reverberation network's lines moved from their nominal lengths). Its place is
    // kept so a saved project's later controls stay theirs (`ParamSpec::retired`).
    ParamSpec::new(
        "size",
        "Size",
        Unit::None,
        2.0,
        60.0,
        20.0,
        Taper::Logarithmic,
        1,
    )
    .retired(),
    ParamSpec::new(
        "decay",
        "Decay",
        Unit::Seconds,
        0.2,
        100.0,
        1.8,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "predelay",
        "Pre-Delay",
        Unit::Milliseconds,
        0.0,
        500.0,
        20.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "diffusion",
        "Diffusion",
        Unit::Percent,
        0.0,
        100.0,
        80.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "damping",
        "Damping",
        Unit::None,
        1.0,
        20.0,
        8.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "low_decay",
        "Low Decay",
        Unit::None,
        0.2,
        3.0,
        1.2,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "modulation",
        "Modulation",
        Unit::Percent,
        0.0,
        100.0,
        25.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "width",
        "Width",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "low_cut",
        "Low Cut",
        Unit::Hertz,
        20.0,
        1_000.0,
        80.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "high_cut",
        "High Cut",
        Unit::Hertz,
        1_000.0,
        20_000.0,
        12_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("freeze", "Freeze", &["Off", "On"], 0.0),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        25.0,
        Taper::Linear,
        0,
    ),
    // ⛔ TASK-643: appended, so every saved project keeps its controls in place.
    ParamSpec::choice("mode", "Mode", REVERB_MODES, 0.0),
    ParamSpec::choice("era", "Era", REVERB_ERAS, 0.0),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): its Follow Size read the decay from the retired Size, so it has nothing left to follow. Its place is
    // kept so a saved project's later controls stay theirs (`ParamSpec::retired`).
    ParamSpec::choice("decay_mode", "Decay Mode", &["Seconds", "Follow Size"], 0.0).retired(),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): it scaled Follow Size's decay, retired with it. Its place is
    // kept so a saved project's later controls stay theirs (`ParamSpec::retired`).
    ParamSpec::new(
        "decay_scale",
        "Decay Scale",
        Unit::Percent,
        25.0,
        400.0,
        100.0,
        Taper::Logarithmic,
        0,
    )
    .retired(),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.0,
        2000.0,
        0.0,
        Taper::Squared,
        0,
    ),
    ParamSpec::new(
        "late_diffusion",
        "Late Diffusion",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "rate",
        "Rate",
        Unit::Hertz,
        0.05,
        5.0,
        0.7,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "bass_crossover",
        "Bass Crossover",
        Unit::Hertz,
        50.0,
        10_000.0,
        250.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "early_level",
        "Early Level",
        Unit::Decibels,
        -40.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "late_level",
        "Late Level",
        Unit::Decibels,
        -40.0,
        6.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("early_pattern", "Early Pattern", REVERB_EARLY_PATTERNS, 0.0),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): the early reflections' size, the same claim on the early field's lines. Its place is
    // kept so a saved project's later controls stay theirs (`ParamSpec::retired`).
    ParamSpec::new(
        "early_size",
        "Early Size",
        Unit::Percent,
        25.0,
        400.0,
        100.0,
        Taper::Logarithmic,
        0,
    )
    .retired(),
    ParamSpec::new(
        "early_feedback",
        "Early Feedback",
        Unit::Percent,
        0.0,
        95.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "reflection_spread",
        "Reflection Spread",
        Unit::Count,
        1.0,
        7.0,
        4.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "early_tone",
        "Early Tone",
        Unit::Decibels,
        // ⚠ Down to −80 dB: the walls' material, from hard to all but dead.
        -80.0,
        6.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("predelay_sync", "Pre-Delay Sync", SYNC_DIVISIONS, 0.0),
    ParamSpec::new(
        "predelay_offset",
        "Pre-Delay Offset",
        Unit::Percent,
        50.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "dry_delay",
        "Dry Delay",
        Unit::Milliseconds,
        0.0,
        160.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "distance",
        "Distance",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "character",
        "Character",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "thickness",
        "Thickness",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "brightness",
        "Brightness",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "cross_feed",
        "Cross-Feed",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "duck",
        "Duck",
        Unit::Decibels,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "duck_release",
        "Duck Release",
        Unit::Milliseconds,
        10.0,
        1000.0,
        150.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "compression",
        "Compression",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "de_ess",
        "De-Ess",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): the Auto Gate marked a hit's end where the
    // input fell from its own recent peak and cut the tail on it — Dolby's 2006 family (US 8,428,270 B2 …,
    // `docs/legal-review.md`). Its place is kept (`ParamSpec::retired`).
    ParamSpec::choice("auto_gate", "Auto Gate", &["Off", "On"], 0.0).retired(),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): the Auto Gate marked a hit's end where the
    // input fell from its own recent peak and cut the tail on it — Dolby's 2006 family (US 8,428,270 B2 …,
    // `docs/legal-review.md`). Its place is kept (`ParamSpec::retired`).
    ParamSpec::new(
        "gate_hold",
        "Gate Hold",
        Unit::Milliseconds,
        10.0,
        2000.0,
        250.0,
        Taper::Logarithmic,
        0,
    )
    .retired(),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): the Auto Gate marked a hit's end where the
    // input fell from its own recent peak and cut the tail on it — Dolby's 2006 family (US 8,428,270 B2 …,
    // `docs/legal-review.md`). Its place is kept (`ParamSpec::retired`).
    ParamSpec::choice("gate_sync", "Gate Sync", SYNC_DIVISIONS, 0.0).retired(),
    ParamSpec::new(
        "tail_shape",
        "Tail Shape",
        Unit::Percent,
        -100.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "break_time",
        "Break Time",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "break_level",
        "Break Level",
        Unit::Decibels,
        -60.0,
        0.0,
        -20.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("input_echoes", "Input Echoes", REVERB_ECHO_PATTERNS, 0.0),
    ParamSpec::new(
        "echo_time",
        "Echo Time",
        Unit::Milliseconds,
        10.0,
        1000.0,
        120.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "echo_level",
        "Echo Level",
        Unit::Decibels,
        -40.0,
        0.0,
        -12.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("echo_route", "Echo Route", &["Out", "Into Reverb"], 0.0),
    ParamSpec::new(
        "output_echoes",
        "Output Echoes",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "echo_spacing",
        "Echo Spacing",
        Unit::Milliseconds,
        10.0,
        500.0,
        150.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "echo_tone",
        "Echo Tone",
        Unit::Hertz,
        500.0,
        20_000.0,
        6000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "drive",
        "Drive",
        Unit::Decibels,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("analog", "Analog", &["Off", "On"], 0.0),
    ParamSpec::new(
        "bit_depth",
        "Bit Depth",
        Unit::None,
        8.0,
        24.0,
        24.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "input_motion",
        "Input Motion",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "output_chorus",
        "Output Chorus",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("sweep", "Sweep", &["Off", "Envelope", "LFO"], 0.0),
    ParamSpec::new(
        "sweep_frequency",
        "Sweep Frequency",
        Unit::Hertz,
        100.0,
        10_000.0,
        1500.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "resonance",
        "Resonance",
        Unit::Percent,
        0.0,
        100.0,
        30.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "sweep_depth",
        "Sweep Depth",
        Unit::Percent,
        -100.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "sweep_rate",
        "Sweep Rate",
        Unit::Hertz,
        0.05,
        10.0,
        0.5,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "input",
        "Input",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "pan",
        "Pan",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "balance",
        "Balance",
        Unit::None,
        -1.0,
        1.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice("bypass", "Bypass", &["Off", "On"], 0.0),
    ParamSpec::choice(
        "decay_eq1_shape",
        "Decay EQ 1 Shape",
        REVERB_DECAY_SHAPES,
        0.0,
    ),
    ParamSpec::new(
        "decay_eq1_frequency",
        "Decay EQ 1 Frequency",
        Unit::Hertz,
        20.0,
        20_000.0,
        100.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "decay_eq1_time",
        "Decay EQ 1 Time",
        Unit::None,
        0.1,
        4.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "decay_eq1_q",
        "Decay EQ 1 Q",
        Unit::None,
        0.1,
        10.0,
        0.7,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice(
        "decay_eq2_shape",
        "Decay EQ 2 Shape",
        REVERB_DECAY_SHAPES,
        0.0,
    ),
    ParamSpec::new(
        "decay_eq2_frequency",
        "Decay EQ 2 Frequency",
        Unit::Hertz,
        20.0,
        20_000.0,
        300.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "decay_eq2_time",
        "Decay EQ 2 Time",
        Unit::None,
        0.1,
        4.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "decay_eq2_q",
        "Decay EQ 2 Q",
        Unit::None,
        0.1,
        10.0,
        0.7,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice(
        "decay_eq3_shape",
        "Decay EQ 3 Shape",
        REVERB_DECAY_SHAPES,
        0.0,
    ),
    ParamSpec::new(
        "decay_eq3_frequency",
        "Decay EQ 3 Frequency",
        Unit::Hertz,
        20.0,
        20_000.0,
        1000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "decay_eq3_time",
        "Decay EQ 3 Time",
        Unit::None,
        0.1,
        4.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "decay_eq3_q",
        "Decay EQ 3 Q",
        Unit::None,
        0.1,
        10.0,
        0.7,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice(
        "decay_eq4_shape",
        "Decay EQ 4 Shape",
        REVERB_DECAY_SHAPES,
        0.0,
    ),
    ParamSpec::new(
        "decay_eq4_frequency",
        "Decay EQ 4 Frequency",
        Unit::Hertz,
        20.0,
        20_000.0,
        3000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "decay_eq4_time",
        "Decay EQ 4 Time",
        Unit::None,
        0.1,
        4.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "decay_eq4_q",
        "Decay EQ 4 Q",
        Unit::None,
        0.1,
        10.0,
        0.7,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice(
        "decay_eq5_shape",
        "Decay EQ 5 Shape",
        REVERB_DECAY_SHAPES,
        0.0,
    ),
    ParamSpec::new(
        "decay_eq5_frequency",
        "Decay EQ 5 Frequency",
        Unit::Hertz,
        20.0,
        20_000.0,
        6000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "decay_eq5_time",
        "Decay EQ 5 Time",
        Unit::None,
        0.1,
        4.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "decay_eq5_q",
        "Decay EQ 5 Q",
        Unit::None,
        0.1,
        10.0,
        0.7,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice(
        "decay_eq6_shape",
        "Decay EQ 6 Shape",
        REVERB_DECAY_SHAPES,
        0.0,
    ),
    ParamSpec::new(
        "decay_eq6_frequency",
        "Decay EQ 6 Frequency",
        Unit::Hertz,
        20.0,
        20_000.0,
        12_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "decay_eq6_time",
        "Decay EQ 6 Time",
        Unit::None,
        0.1,
        4.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "decay_eq6_q",
        "Decay EQ 6 Q",
        Unit::None,
        0.1,
        10.0,
        0.7,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("band1_shape", "Band 1 Shape", REVERB_POST_SHAPES, 0.0),
    ParamSpec::new(
        "band1_frequency",
        "Band 1 Frequency",
        Unit::Hertz,
        10.0,
        30_000.0,
        80.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "band1_gain",
        "Band 1 Gain",
        Unit::Decibels,
        -30.0,
        30.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band1_q",
        "Band 1 Q",
        Unit::None,
        0.1,
        40.0,
        0.7,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("band1_slope", "Band 1 Slope", REVERB_POST_SLOPES, 1.0),
    ParamSpec::choice(
        "band1_placement",
        "Band 1 Placement",
        REVERB_POST_PLACEMENTS,
        0.0,
    ),
    ParamSpec::choice("band2_shape", "Band 2 Shape", REVERB_POST_SHAPES, 0.0),
    ParamSpec::new(
        "band2_frequency",
        "Band 2 Frequency",
        Unit::Hertz,
        10.0,
        30_000.0,
        250.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "band2_gain",
        "Band 2 Gain",
        Unit::Decibels,
        -30.0,
        30.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band2_q",
        "Band 2 Q",
        Unit::None,
        0.1,
        40.0,
        0.7,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("band2_slope", "Band 2 Slope", REVERB_POST_SLOPES, 1.0),
    ParamSpec::choice(
        "band2_placement",
        "Band 2 Placement",
        REVERB_POST_PLACEMENTS,
        0.0,
    ),
    ParamSpec::choice("band3_shape", "Band 3 Shape", REVERB_POST_SHAPES, 0.0),
    ParamSpec::new(
        "band3_frequency",
        "Band 3 Frequency",
        Unit::Hertz,
        10.0,
        30_000.0,
        800.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "band3_gain",
        "Band 3 Gain",
        Unit::Decibels,
        -30.0,
        30.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band3_q",
        "Band 3 Q",
        Unit::None,
        0.1,
        40.0,
        0.7,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("band3_slope", "Band 3 Slope", REVERB_POST_SLOPES, 1.0),
    ParamSpec::choice(
        "band3_placement",
        "Band 3 Placement",
        REVERB_POST_PLACEMENTS,
        0.0,
    ),
    ParamSpec::choice("band4_shape", "Band 4 Shape", REVERB_POST_SHAPES, 0.0),
    ParamSpec::new(
        "band4_frequency",
        "Band 4 Frequency",
        Unit::Hertz,
        10.0,
        30_000.0,
        2500.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "band4_gain",
        "Band 4 Gain",
        Unit::Decibels,
        -30.0,
        30.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band4_q",
        "Band 4 Q",
        Unit::None,
        0.1,
        40.0,
        0.7,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("band4_slope", "Band 4 Slope", REVERB_POST_SLOPES, 1.0),
    ParamSpec::choice(
        "band4_placement",
        "Band 4 Placement",
        REVERB_POST_PLACEMENTS,
        0.0,
    ),
    ParamSpec::choice("band5_shape", "Band 5 Shape", REVERB_POST_SHAPES, 0.0),
    ParamSpec::new(
        "band5_frequency",
        "Band 5 Frequency",
        Unit::Hertz,
        10.0,
        30_000.0,
        6000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "band5_gain",
        "Band 5 Gain",
        Unit::Decibels,
        -30.0,
        30.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band5_q",
        "Band 5 Q",
        Unit::None,
        0.1,
        40.0,
        0.7,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("band5_slope", "Band 5 Slope", REVERB_POST_SLOPES, 1.0),
    ParamSpec::choice(
        "band5_placement",
        "Band 5 Placement",
        REVERB_POST_PLACEMENTS,
        0.0,
    ),
    ParamSpec::choice("band6_shape", "Band 6 Shape", REVERB_POST_SHAPES, 0.0),
    ParamSpec::new(
        "band6_frequency",
        "Band 6 Frequency",
        Unit::Hertz,
        10.0,
        30_000.0,
        12_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "band6_gain",
        "Band 6 Gain",
        Unit::Decibels,
        -30.0,
        30.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band6_q",
        "Band 6 Q",
        Unit::None,
        0.1,
        40.0,
        0.7,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("band6_slope", "Band 6 Slope", REVERB_POST_SLOPES, 1.0),
    ParamSpec::choice(
        "band6_placement",
        "Band 6 Placement",
        REVERB_POST_PLACEMENTS,
        0.0,
    ),
    ParamSpec::choice("auto_gain", "Auto Gain", &["Off", "On"], 0.0),
    // ⚠ The sweep's LFO, free (its Sweep Rate) or locked to the tempo.
    ParamSpec::choice("sweep_sync", "Sweep Sync", SYNC_DIVISIONS, 0.0),
];

/// ⛔ **`Wavelyne Plate`'s plate types, ours** — TASK-643, in
/// `devices::reverb::plate`'s order (a test pins the two together).
const PLATE_TYPES: &[&str] = &[
    "Steel",
    "Thin Sheet",
    "Punchy Steel",
    "Bright Alloy",
    "Stainless",
    "Dark Steel",
    "Distant Steel",
    "Sharp Steel",
    "Dense Sheet",
    "Deep Sheet",
    "Long Air",
    "Light Sheet",
    "Dark Sheet",
    "Boom Sheet",
    "Plate Chamber",
];

/// `Wavelyne Plate`'s controls, in panel order.
///
/// ⚠ **No Low Decay control**, and that is deliberate rather than an omission:
/// a plate's bass does not ring longer than its top. See `devices::reverb`.
///
/// ⛔⛔ **TASK-643: two ranges WIDENED, at the top only** — Decay to 60 s and
/// Pre-Delay to 500 ms, the register's references' reach. ⚠ Stored as values,
/// so an old project's every value is inside the new range and loads as saved
/// (`an_old_projects_values_load_as_they_were_saved`). Everything else is
/// appended after Mix.
const PLATE_PARAMS: &[ParamSpec] = &[
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): it only ever scaled the
    // plate's network with Size, which is retired; its place is kept (`ParamSpec::retired`).
    ParamSpec::new(
        "tension",
        "Tension",
        Unit::None,
        0.0,
        1.0,
        0.5,
        Taper::Linear,
        2,
    )
    .retired(),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): the plate's size moved its network's lines (US 10,559,295 B1, claim 10). Its place is
    // kept so a saved project's later controls stay theirs (`ParamSpec::retired`).
    ParamSpec::new(
        "size",
        "Size",
        Unit::None,
        1.0,
        8.0,
        4.0,
        Taper::Logarithmic,
        1,
    )
    .retired(),
    ParamSpec::new(
        "decay",
        "Decay",
        Unit::Seconds,
        0.3,
        60.0,
        2.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "damping",
        "Damping",
        Unit::None,
        2.0,
        20.0,
        10.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "predelay",
        "Pre-Delay",
        Unit::Milliseconds,
        0.0,
        500.0,
        5.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "driver",
        "Driver Position",
        Unit::None,
        -1.0,
        1.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "pickup_spread",
        "Pickup Spread",
        Unit::Percent,
        0.0,
        100.0,
        60.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "modulation",
        "Modulation",
        Unit::Percent,
        0.0,
        100.0,
        20.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "low_cut",
        "Low Cut",
        Unit::Hertz,
        20.0,
        1_000.0,
        150.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "high_cut",
        "High Cut",
        Unit::Hertz,
        1_000.0,
        20_000.0,
        10_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        25.0,
        Taper::Linear,
        0,
    ),
    // ⛔ TASK-643: appended, so every saved project keeps its controls in place.
    ParamSpec::choice("plate", "Plate", PLATE_TYPES, 0.0),
    ParamSpec::choice(
        "damper",
        "Damper",
        &[
            "Off", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11",
        ],
        0.0,
    ),
    ParamSpec::choice("infinite", "Infinite", &["Off", "On"], 0.0),
    ParamSpec::choice(
        "preamp",
        "Preamp",
        &["Clean", "Tube", "Solid State", "Hybrid"],
        0.0,
    ),
    ParamSpec::new(
        "input",
        "Input",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "drive",
        "Drive",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "noise",
        "Noise",
        Unit::Decibels,
        -100.0,
        -40.0,
        -100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("bass_cut", "Bass Cut", &["Off", "Low", "Mid", "High"], 0.0),
    ParamSpec::new(
        "treble",
        "Treble",
        Unit::Decibels,
        -20.0,
        20.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "low_cut_slope",
        "Low Cut Slope",
        &["6 dB/oct", "12 dB/oct", "24 dB/oct"],
        1.0,
    ),
    ParamSpec::choice(
        "high_cut_slope",
        "High Cut Slope",
        &["6 dB/oct", "12 dB/oct", "24 dB/oct"],
        1.0,
    ),
    ParamSpec::new(
        "rate",
        "Rate",
        Unit::Hertz,
        0.2,
        8.0,
        1.1,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "warble",
        "Warble",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("inputs", "Inputs", &["Mono", "Stereo", "Twin"], 0.0),
    ParamSpec::new(
        "cross_feed",
        "Cross-Feed",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "balance",
        "Balance",
        Unit::None,
        -1.0,
        1.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::choice("mix_law", "Mix Law", &["Linear", "Return"], 0.0),
    ParamSpec::choice("decay_ducking", "Decay Ducking", &["Off", "On"], 0.0),
    ParamSpec::new(
        "threshold",
        "Threshold",
        Unit::Decibels,
        -60.0,
        0.0,
        -24.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "target_decay",
        "Target Decay",
        Unit::Seconds,
        0.1,
        5.0,
        0.5,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "recovery",
        "Recovery",
        Unit::Milliseconds,
        1.0,
        500.0,
        100.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("post_eq", "Post EQ", &["Off", "On"], 0.0),
    ParamSpec::new(
        "band1_frequency",
        "Band 1 Frequency",
        Unit::Hertz,
        20.0,
        20_000.0,
        300.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "band1_gain",
        "Band 1 Gain",
        Unit::Decibels,
        -18.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band1_q",
        "Band 1 Q",
        Unit::None,
        0.2,
        10.0,
        0.7,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "band2_frequency",
        "Band 2 Frequency",
        Unit::Hertz,
        20.0,
        20_000.0,
        3000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "band2_gain",
        "Band 2 Gain",
        Unit::Decibels,
        -18.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band2_q",
        "Band 2 Q",
        Unit::None,
        0.2,
        10.0,
        0.7,
        Taper::Logarithmic,
        2,
    ),
    // ⚠ A third post-EQ band, so the plate's output EQ reaches three.
    ParamSpec::new(
        "band3_frequency",
        "Band 3 Frequency",
        Unit::Hertz,
        20.0,
        20_000.0,
        8000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "band3_gain",
        "Band 3 Gain",
        Unit::Decibels,
        -18.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "band3_q",
        "Band 3 Q",
        Unit::None,
        0.2,
        10.0,
        0.7,
        Taper::Logarithmic,
        2,
    ),
    // ⚠ A chorus before the sheet or after it; at 0 % it is out.
    ParamSpec::new(
        "chorus",
        "Chorus",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "chorus_position",
        "Chorus Position",
        &["Before", "After"],
        1.0,
    ),
];

/// `Wavelyne Spring`'s controls, in panel order.
const SPRING_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("springs", "Springs", &["1", "2", "3"], 2.0),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): it only ever moved the
    // springs' tank lines (US 10,559,295 B1, claim 10); its place is kept (`ParamSpec::retired`).
    ParamSpec::new(
        "tension",
        "Tension",
        Unit::None,
        0.0,
        1.0,
        0.5,
        Taper::Linear,
        2,
    )
    .retired(),
    ParamSpec::new(
        "decay",
        "Decay",
        Unit::Seconds,
        0.3,
        6.0,
        1.6,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "drip",
        "Drip",
        Unit::Percent,
        0.0,
        100.0,
        70.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "dispersion",
        "Dispersion",
        Unit::None,
        0.0,
        1.0,
        0.8,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "drive",
        "Transducer Drive",
        Unit::Decibels,
        0.0,
        24.0,
        6.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "resonance",
        "Tank Resonance",
        Unit::Hertz,
        200.0,
        4_000.0,
        1_200.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "low_cut",
        "Low Cut",
        Unit::Hertz,
        20.0,
        1_000.0,
        180.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "high_cut",
        "High Cut",
        Unit::Hertz,
        1_000.0,
        20_000.0,
        6_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "width",
        "Width",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        25.0,
        Taper::Linear,
        0,
    ),
];

/// `Wavelyne Program EQ`'s controls, in panel order.
///
/// ⛔ **Boost and Cut are both positive numbers**, and that is the panel a
/// passive program equaliser has: you turn the boost up and you turn the cut up,
/// and what you get is not their difference. See `TEMPER_CUT_SPREAD` for why.
/// ⚠ A cut control that went negative would read as a boost with a minus sign,
/// which is the one thing this device is not.
const PROGRAM_EQ_PARAMS: &[ParamSpec] = &[
    // ⛔ M12 (TASK-628): the boost and the cuts to about 18 dB, as the passive program EQ's
    // knobs reach (14 before M12: a value saved then loads as it was; a lane moves).
    ParamSpec::new(
        "low_boost",
        "Low Boost",
        Unit::Decibels,
        0.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "low_cut",
        "Low Cut",
        Unit::Decibels,
        0.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("low_freq", "Low Frequency", PROGRAM_EQ_LOW_LABELS, 3.0),
    ParamSpec::new(
        "bandwidth",
        "Bandwidth",
        Unit::None,
        0.3,
        3.0,
        0.7,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "high_boost",
        "High Boost",
        Unit::Decibels,
        0.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("boost_band", "Boost Band", PROGRAM_EQ_BOOST_LABELS, 4.0),
    ParamSpec::new(
        "high_cut",
        "High Cut",
        Unit::Decibels,
        0.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "high_cut_freq",
        "High Cut Frequency",
        PROGRAM_EQ_CUT_LABELS,
        1.0,
    ),
    ParamSpec::new(
        "drive",
        "Drive",
        Unit::Decibels,
        0.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ⚠ **Not a switch**, so `Params::on` is not what reads it — it is a
    // genuine either/or over two bases, like `Wavelyne Compressor`'s topology.
    ParamSpec::choice("mid_side", "Processing", &["Left/Right", "Mid/Side"], 0.0),
    ParamSpec::new(
        "output",
        "Output Trim",
        Unit::Decibels,
        -18.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ── M12's TASK-628, appended (a project stores controls by position) ──
    // ⛔ The hardware's in switch: the curves out, the make-up stage left in.
    ParamSpec::choice("eq_in", "EQ In", &["Off", "On"], 1.0),
    // ⚠ **Clean is today's stage** (a tanh, only while Drive is up); every other colour is in
    // the path at any Drive, as a valve stage is.
    ParamSpec::choice(
        "stage",
        "Make-Up Stage",
        &[
            "Clean",
            "Tube",
            "Transistor",
            "Open",
            "Warm",
            "Edge",
            "Shine",
            "Transformer",
            "Iron",
            "Transient",
        ],
        0.0,
    ),
    ParamSpec::choice("hum", "Hum", &["Off", "50 Hz", "60 Hz"], 0.0),
    ParamSpec::new(
        "low_peak",
        "Low Peak",
        Unit::Decibels,
        0.0,
        10.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "low_peak_freq",
        "Low Peak Frequency",
        PROGRAM_EQ_LOW_PEAK_LABELS,
        2.0,
    ),
    ParamSpec::new(
        "dip",
        "Dip",
        Unit::Decibels,
        0.0,
        10.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("dip_freq", "Dip Frequency", PROGRAM_EQ_DIP_LABELS, 4.0),
    ParamSpec::new(
        "high_peak",
        "High Peak",
        Unit::Decibels,
        0.0,
        10.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "high_peak_freq",
        "High Peak Frequency",
        PROGRAM_EQ_HIGH_PEAK_LABELS,
        2.0,
    ),
    ParamSpec::new(
        "tone_low",
        "Tone Low",
        Unit::Decibels,
        -15.0,
        15.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "tone_low_freq",
        "Tone Low Frequency",
        Unit::Hertz,
        20.0,
        500.0,
        80.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice(
        "tone_low_shape",
        "Tone Low Shape",
        &["Auto", "Shelf", "Bell"],
        0.0,
    ),
    ParamSpec::choice("tone_low_phase", "Tone Low Phase", &["Off", "On"], 0.0),
    ParamSpec::new(
        "tone_mid",
        "Tone Mid",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "tone_mid_freq",
        "Tone Mid Frequency",
        PROGRAM_EQ_TONE_MID_LABELS,
        1.0,
    ),
    ParamSpec::choice("tone_mid_width", "Tone Mid Width", &["Wide", "Narrow"], 0.0),
    ParamSpec::new(
        "tone_high",
        "Tone High",
        Unit::Decibels,
        -15.0,
        15.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "tone_high_freq",
        "Tone High Frequency",
        Unit::Hertz,
        2_000.0,
        40_000.0,
        12_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice(
        "tone_high_shape",
        "Tone High Shape",
        &["Auto", "Shelf", "Bell"],
        0.0,
    ),
    // ⚠ Six curve families, each named for how it behaves (described in `devices::eq`'s
    // program EQ): the broadcast module's, and five of a tone EQ's.
    ParamSpec::choice(
        "tone_curve",
        "Tone Curve",
        &[
            "Broadcast",
            "Proportional",
            "Asymmetric",
            "Gentle",
            "Inverse",
            "Surgical",
        ],
        0.0,
    ),
    ParamSpec::choice("tone_steps", "Tone Steps", &["Continuous", "Stepped"], 0.0),
    ParamSpec::new(
        "air",
        "Air",
        Unit::Decibels,
        0.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("air_freq", "Air Frequency", PROGRAM_EQ_AIR_LABELS, 1.0),
    // ⚠ Decibels per decade, turning about 1 kHz.
    ParamSpec::new(
        "tilt",
        "Tilt",
        Unit::Decibels,
        -6.0,
        6.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("tilt_mode", "Tilt Mode", &["Tilt", "V"], 0.0),
    // ⛔ Off at their end stops: the high-pass at its minimum, the low-pass at its maximum.
    ParamSpec::new(
        "high_pass",
        "High Pass",
        Unit::Hertz,
        10.0,
        1_000.0,
        10.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice(
        "high_pass_slope",
        "High Pass Slope",
        &["18 dB/oct", "12 dB/oct Bump"],
        0.0,
    ),
    ParamSpec::new(
        "low_pass",
        "Low Pass",
        Unit::Hertz,
        2_000.0,
        30_000.0,
        30_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice(
        "low_pass_slope",
        "Low Pass Slope",
        &["12 dB/oct", "6 dB/oct"],
        0.0,
    ),
    ParamSpec::choice("boost_saturation", "Boost Saturation", &["Off", "On"], 0.0),
    ParamSpec::choice("auto_gain", "Auto Gain", &["Off", "On"], 0.0),
    // ⛔ D5: seeded offsets on the device's own settings, per channel (never component values).
    ParamSpec::choice("variation", "Variation", &["Off", "Dual Mono"], 0.0),
    // ⛔ 0 is Auto (the default): the instance's own seed, from its identity
    // (`StockDevice::set_identity`), so two in Dual Mono differ; 1–9999 a seed chosen.
    ParamSpec::new(
        "seed",
        "Seed",
        Unit::None,
        0.0,
        9_999.0,
        0.0,
        Taper::Linear,
        0,
    ),
];

/// The labels on the mid program section's low peak selector.
const PROGRAM_EQ_LOW_PEAK_LABELS: &[&str] = &["200 Hz", "300 Hz", "500 Hz", "700 Hz", "1 kHz"];
/// The labels on its dip selector.
const PROGRAM_EQ_DIP_LABELS: &[&str] = &[
    "200 Hz", "300 Hz", "500 Hz", "700 Hz", "1 kHz", "1.5 kHz", "2 kHz", "3 kHz", "4 kHz", "5 kHz",
    "7 kHz",
];
/// The labels on its high peak selector.
const PROGRAM_EQ_HIGH_PEAK_LABELS: &[&str] = &["1.5 kHz", "2 kHz", "3 kHz", "4 kHz", "5 kHz"];
/// The labels on the tone section's mid selector.
const PROGRAM_EQ_TONE_MID_LABELS: &[&str] = &[
    "700 Hz", "1 kHz", "1.5 kHz", "2.3 kHz", "3.5 kHz", "5.6 kHz",
];
/// The labels on the air shelf's selector.
const PROGRAM_EQ_AIR_LABELS: &[&str] = &["10 kHz", "20 kHz", "40 kHz"];

/// The labels on `Wavelyne Program EQ`'s low-frequency selector.
///
/// ⚠ **The labels and the frequencies they name are two lists**, and
/// `the_selector_labels_name_the_frequencies_the_dsp_uses` asserts they agree.
/// A device whose panel says 60 Hz and whose filter sits at 100 is one nobody
/// can find by ear.
const PROGRAM_EQ_LOW_LABELS: &[&str] = &["20 Hz", "30 Hz", "60 Hz", "100 Hz"];
/// The labels on its high-boost selector.
const PROGRAM_EQ_BOOST_LABELS: &[&str] = &[
    "3 kHz", "4 kHz", "5 kHz", "8 kHz", "10 kHz", "12 kHz", "16 kHz",
];
/// The labels on its high-cut selector.
const PROGRAM_EQ_CUT_LABELS: &[&str] = &["5 kHz", "10 kHz", "20 kHz"];

/// `Wavelyne Utility`'s controls, in panel order.
///
/// ⚠ **Balance is not a pan and Width is not a balance**, and the three sit
/// beside each other on the panel because a producer reaches for whichever one
/// matches the problem. See `crate::level::balance_gains`.
const UTILITY_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "gain",
        "Gain",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "balance",
        "Balance",
        Unit::None,
        -1.0,
        1.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "width",
        "Width",
        Unit::Percent,
        0.0,
        400.0,
        100.0,
        Taper::Linear,
        0,
    ),
    // ⛔ **The minimum IS off**, and the panel says so by saying 20 Hz: there
    // is nothing on a record below it to fold. See `Utility::folding`, which
    // skips the crossover there rather than running an all-pass for nothing.
    ParamSpec::new(
        "mono_below",
        "Mono Below",
        Unit::Hertz,
        20.0,
        22_000.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "mid_trim",
        "Mid Trim",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "side_trim",
        "Side Trim",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("invert_l", "Invert L", &["Off", "On"], 0.0),
    ParamSpec::choice("invert_r", "Invert R", &["Off", "On"], 0.0),
    ParamSpec::new(
        "rotate",
        "Phase Rotate",
        Unit::Degrees,
        -180.0,
        180.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("swap", "Swap L/R", &["Off", "On"], 0.0),
    // ⚠ **Off by default**, which is not taste: a utility that is not
    // bit-transparent at its defaults is a utility a producer cannot trust to
    // do only the one thing they reached for.
    ParamSpec::choice("dc_filter", "DC Filter", &["Off", "On"], 0.0),
    ParamSpec::new(
        "meter_time",
        "Meter Time",
        Unit::Milliseconds,
        10.0,
        1_000.0,
        300.0,
        Taper::Logarithmic,
        0,
    ),
    // ── M12's TASK-633, appended (a project stores controls by position) ──
    // ⛔ **Spread is `Wavelyne Width`'s mono-safe copy**, shared (`wavelyne_studio::widen`):
    // it widens what has no side, which Width (the side scaled) cannot. 100 % is the widener's
    // 200 %: on a mono source, two channels that share nothing.
    ParamSpec::new(
        "spread",
        "Spread",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("spread_style", "Spread Style", &["Subtle", "Coloured"], 0.0),
    // ⚠ After the width: left- and right-leaning sounds moved against each other, the centre
    // left where it is, and heard in mono too.
    ParamSpec::new(
        "asymmetry",
        "Asymmetry",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    // ⚠ **Not `Phase Rotate`** (the all-pass, kept): the whole image turned toward one side,
    // its power and its own balance kept — a stereo source panned as one.
    ParamSpec::new(
        "image_rotation",
        "Image Rotation",
        Unit::Degrees,
        -45.0,
        45.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ⚠ A fixed matrix for mid/side work around other devices: Encode is the last thing this
    // device does, Decode the first; halved on the way in so it cannot clip, and exact back.
    ParamSpec::choice("ms_matrix", "M/S Matrix", &["Off", "Encode", "Decode"], 0.0),
    // ⚠ The mid and the side each placed on their own (the balance law, unity at centre),
    // after the width.
    ParamSpec::new(
        "mid_pan",
        "Mid Pan",
        Unit::None,
        -1.0,
        1.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "side_pan",
        "Side Pan",
        Unit::None,
        -1.0,
        1.0,
        0.0,
        Taper::Linear,
        2,
    ),
];

/// ⛔ `Wavelyne Doubler`'s controls, in panel order — TASK-415, FR-123.
///
/// ⚠ **The ranges and defaults are `wavelyne_studio::doubler::DoublerSettings`'**
/// (its `clamped` and its `Default`), so the panel's readout is the number the
/// DSP runs; `devices::doubler`'s tests hold the two together. ⚠ `Seed` is
/// Wavelyne's: the drift is drawn from the project's seed and this, so two
/// doublers in one project can drift apart and each still prints the same bytes
/// every time.
const DOUBLER_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("voices", "Voices", &["1", "2", "3", "4"], 1.0),
    ParamSpec::new(
        "detune",
        "Detune",
        Unit::Cents,
        0.0,
        30.0,
        8.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "delay",
        "Delay",
        Unit::Milliseconds,
        5.0,
        40.0,
        15.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "spread",
        "Spread",
        Unit::Percent,
        0.0,
        100.0,
        80.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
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
    // ⛔⛔ TASK-648: the Voices mode (`devices::doubler`), appended so an old project's six
    // controls keep their places; Mode's default is the seeded doubler above, bit for bit.
    ParamSpec::choice("mode", "Mode", &["Seeded", "Voices"], 0.0),
    ParamSpec::choice(
        "stereo_mode",
        "Stereo Mode",
        &["Mono", "Mono to Stereo", "Stereo"],
        1.0,
    ),
    ParamSpec::choice("latency", "Latency", &["Low Latency", "Full Range"], 1.0),
    ParamSpec::choice("align_direct", "Align Direct", &["Off", "On"], 0.0),
    ParamSpec::choice("direct", "Direct", &["Off", "On"], 1.0),
    ParamSpec::new(
        "direct_gain",
        "Direct Gain",
        Unit::Decibels,
        -48.0,
        6.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "direct_pan",
        "Direct Pan",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "low_shelf_frequency",
        "Low Shelf Frequency",
        Unit::Hertz,
        16.0,
        21_000.0,
        100.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "low_shelf_gain",
        "Low Shelf Gain",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "high_shelf_frequency",
        "High Shelf Frequency",
        Unit::Hertz,
        16.0,
        21_000.0,
        8_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "high_shelf_gain",
        "High Shelf Gain",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("mod_reset", "Mod Reset", &["Off", "On"], 0.0),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("voice1", "Voice 1", &["Off", "On"], 1.0),
    ParamSpec::new(
        "voice1_gain",
        "Voice 1 Gain",
        Unit::Decibels,
        -48.0,
        0.0,
        -3.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "voice1_pan",
        "Voice 1 Pan",
        Unit::Percent,
        -100.0,
        100.0,
        -60.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "voice1_delay",
        "Voice 1 Delay",
        Unit::Milliseconds,
        0.0,
        100.0,
        12.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "voice1_detune",
        "Voice 1 Detune",
        Unit::Cents,
        -100.0,
        100.0,
        -9.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "voice1_mod_depth",
        "Voice 1 Mod Depth",
        Unit::Cents,
        -200.0,
        200.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "voice1_mod_rate",
        "Voice 1 Mod Rate",
        Unit::Hertz,
        0.1,
        200.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "voice1_feedback",
        "Voice 1 Feedback",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "voice1_feedback_cut",
        "Voice 1 Feedback Cut",
        Unit::Hertz,
        16.0,
        12_000.0,
        200.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("voice1_octave", "Voice 1 Octave Down", &["Off", "On"], 0.0),
    ParamSpec::choice("voice2", "Voice 2", &["Off", "On"], 1.0),
    ParamSpec::new(
        "voice2_gain",
        "Voice 2 Gain",
        Unit::Decibels,
        -48.0,
        0.0,
        -3.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "voice2_pan",
        "Voice 2 Pan",
        Unit::Percent,
        -100.0,
        100.0,
        60.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "voice2_delay",
        "Voice 2 Delay",
        Unit::Milliseconds,
        0.0,
        100.0,
        18.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "voice2_detune",
        "Voice 2 Detune",
        Unit::Cents,
        -100.0,
        100.0,
        9.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "voice2_mod_depth",
        "Voice 2 Mod Depth",
        Unit::Cents,
        -200.0,
        200.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "voice2_mod_rate",
        "Voice 2 Mod Rate",
        Unit::Hertz,
        0.1,
        200.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "voice2_feedback",
        "Voice 2 Feedback",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "voice2_feedback_cut",
        "Voice 2 Feedback Cut",
        Unit::Hertz,
        16.0,
        12_000.0,
        200.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("voice2_octave", "Voice 2 Octave Down", &["Off", "On"], 0.0),
    ParamSpec::choice("voice3", "Voice 3", &["Off", "On"], 0.0),
    ParamSpec::new(
        "voice3_gain",
        "Voice 3 Gain",
        Unit::Decibels,
        -48.0,
        0.0,
        -3.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "voice3_pan",
        "Voice 3 Pan",
        Unit::Percent,
        -100.0,
        100.0,
        -100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "voice3_delay",
        "Voice 3 Delay",
        Unit::Milliseconds,
        0.0,
        100.0,
        25.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "voice3_detune",
        "Voice 3 Detune",
        Unit::Cents,
        -100.0,
        100.0,
        -16.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "voice3_mod_depth",
        "Voice 3 Mod Depth",
        Unit::Cents,
        -200.0,
        200.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "voice3_mod_rate",
        "Voice 3 Mod Rate",
        Unit::Hertz,
        0.1,
        200.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "voice3_feedback",
        "Voice 3 Feedback",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "voice3_feedback_cut",
        "Voice 3 Feedback Cut",
        Unit::Hertz,
        16.0,
        12_000.0,
        200.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("voice3_octave", "Voice 3 Octave Down", &["Off", "On"], 0.0),
    ParamSpec::choice("voice4", "Voice 4", &["Off", "On"], 0.0),
    ParamSpec::new(
        "voice4_gain",
        "Voice 4 Gain",
        Unit::Decibels,
        -48.0,
        0.0,
        -3.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "voice4_pan",
        "Voice 4 Pan",
        Unit::Percent,
        -100.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "voice4_delay",
        "Voice 4 Delay",
        Unit::Milliseconds,
        0.0,
        100.0,
        32.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "voice4_detune",
        "Voice 4 Detune",
        Unit::Cents,
        -100.0,
        100.0,
        16.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "voice4_mod_depth",
        "Voice 4 Mod Depth",
        Unit::Cents,
        -200.0,
        200.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "voice4_mod_rate",
        "Voice 4 Mod Rate",
        Unit::Hertz,
        0.1,
        200.0,
        1.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "voice4_feedback",
        "Voice 4 Feedback",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "voice4_feedback_cut",
        "Voice 4 Feedback Cut",
        Unit::Hertz,
        16.0,
        12_000.0,
        200.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("voice4_octave", "Voice 4 Octave Down", &["Off", "On"], 0.0),
];

/// ⛔ `Wavelyne Ducker`'s controls, in panel order — TASK-416, FR-124.
///
/// ⚠ **The ranges and defaults are `wavelyne_studio::ducker::DuckerSettings`'**,
/// held together by `devices::ducker`'s tests. ⚠ Release before Hold, so the
/// card's four knobs (the headline) are the four a producer reaches for.
/// ⛔ TASK-1340.8: `Wavelyne Tune`'s controls, in panel order (`devices::tune::controls`). ⚠ The
/// ranges and defaults are `wavelyne_tune::correct::Settings`': a retune of 20 ms, no humanize, no
/// flex. ⛔ The key is the producer's choice, every semitone until one is chosen: no key is heard
/// from audio (2026-12-05).
const TUNE_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice(
        "key",
        "Key",
        &[
            "Chromatic",
            "C",
            "C#",
            "D",
            "D#",
            "E",
            "F",
            "F#",
            "G",
            "G#",
            "A",
            "A#",
            "B",
        ],
        0.0,
    ),
    ParamSpec::choice("scale", "Scale", &["Major", "Minor"], 0.0),
    ParamSpec::new(
        "retune",
        "Retune Speed",
        Unit::Milliseconds,
        0.0,
        400.0,
        20.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "humanize",
        "Humanize",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "flex",
        "Flex",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("mode", "Mode", &["Mix", "Tracking"], 0.0),
];

const DUCKER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "depth",
        "Depth",
        Unit::Decibels,
        0.0,
        48.0,
        12.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "threshold",
        "Threshold",
        Unit::Decibels,
        -60.0,
        0.0,
        -30.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.1,
        50.0,
        2.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "release",
        "Release",
        Unit::Milliseconds,
        10.0,
        2_000.0,
        180.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "hold",
        "Hold",
        Unit::Milliseconds,
        0.0,
        500.0,
        30.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "key_hpf",
        "Sidechain HPF",
        Unit::Hertz,
        20.0,
        500.0,
        60.0,
        Taper::Logarithmic,
        0,
    ),
];

/// ⛔ `Wavelyne Kick Carve`'s controls, in panel order — TASK-442, FR-133 (Freally Lowend's
/// plan's controls under plain names). ⚠ The four the card leads with are the four a producer
/// reaches for: how deep, where (sub to punch), how long, and the hold.
const KICK_CARVE_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "depth",
        "Depth",
        Unit::Decibels,
        0.0,
        24.0,
        9.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "tune",
        "Tune-In",
        Unit::Percent,
        0.0,
        100.0,
        30.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "follow",
        "Follow",
        Unit::Percent,
        25.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "hold",
        "Hold",
        Unit::Milliseconds,
        0.0,
        20.0,
        5.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("mode", "Mode", &["Spectrum", "Bell"], 0.0),
    ParamSpec::new(
        "width",
        "Width Q",
        Unit::None,
        0.7,
        8.0,
        3.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "range_low",
        "Range Low",
        Unit::Hertz,
        20.0,
        400.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "range_high",
        "Range High",
        Unit::Hertz,
        20.0,
        400.0,
        400.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "lookahead",
        "Lookahead",
        Unit::Milliseconds,
        0.0,
        5.0,
        1.5,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("mid_only", "Mid Only", &["Off", "On"], 0.0),
];

/// ⛔ `Wavelyne Bass Unison`'s controls, in panel order — TASK-443, FR-134 (Freally
/// Lowend's plan's controls under plain names). ⚠ Sync's divisions are bars and beats, not a
/// delay's: a rotation is slow.
const BASS_UNISON_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "voices",
        "Voices",
        Unit::Count,
        2.0,
        8.0,
        4.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "detune",
        "Detune",
        Unit::Cents,
        0.0,
        35.0,
        18.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "rate",
        "Rate",
        Unit::Hertz,
        0.02,
        10.0,
        0.25,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice(
        "sync",
        "Sync",
        &[
            "Free", "1/4", "1/2", "1 bar", "2 bars", "4 bars", "8 bars", "16 bars",
        ],
        0.0,
    ),
    ParamSpec::new(
        "stages",
        "Stages",
        Unit::Count,
        4.0,
        12.0,
        8.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "rotation",
        "Rotation Depth",
        Unit::Percent,
        0.0,
        100.0,
        60.0,
        Taper::Linear,
        0,
    ),
    // ⛔⛔ **Never above 150 Hz** (the owner, 2026-12-05: no live patent in any app). The unison spreads above this split and keeps the bass under it. A live
    // patent (US 8,391,498 B2) claims widening by decorrelating only above a split between 300 Hz
    // and 3 kHz with the lows under it left alone; 150 Hz is a full octave clear of it.
    ParamSpec::new(
        "crossover",
        "Crossover",
        Unit::Hertz,
        40.0,
        150.0,
        120.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "width",
        "Width",
        Unit::Percent,
        0.0,
        150.0,
        100.0,
        Taper::Linear,
        0,
    ),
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
    ParamSpec::new(
        "weight",
        "Weight",
        Unit::Decibels,
        0.0,
        18.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("low_detune", "Low Detune", &["Off", "On"], 0.0),
    ParamSpec::choice("guard", "Mono Guard", &["Off", "On"], 1.0),
];

/// ⛔⛔ **THE FORTY FEELS, AND CUSTOM** — Wavelyne Groove's and the Groove Kit's Feel A and
/// Feel B (TASK-445). ⚠ In the factory library's order (`crate::groove::FACTORY`), held to it
/// by `groove`'s tests; `Custom` is the device's own feel, edited on its face and kept with it.
pub(crate) const FEEL_CHOICES: &[&str] = &[
    "Grid Tight",
    "Laid-Back Backbeat",
    "Pushed Backbeat",
    "Pocket Eighths",
    "Driving Eighths",
    "Half-Time Heavy",
    "Sixteenth Funk Pocket",
    "Behind-the-Beat Soul",
    "Ahead Funk Push",
    "Dragged Clap Soul",
    "Gospel Sway",
    "Loose Neo",
    "Lazy Boom Bap",
    "Lo-Fi Stagger",
    "Trap Roll Rush",
    "Late Clap Trap",
    "Dusty 16th Swing",
    "Half-Swing Boom",
    "Steady Four",
    "Rolling Drift",
    "Deep House Swing",
    "Breakbeat Rush",
    "Two-Step Skip",
    "Machine Sway",
    "Medium Swing",
    "Loose Triplet Swing",
    "Fast Swing",
    "Blues Shuffle",
    "Half-Time Shuffle",
    "Brush Ballad Drift",
    "Tresillo Lean",
    "Late One Drop",
    "Skank Lean",
    "Triplet Roll 12/8",
    "Punk Rush",
    "Gallop Double Kick",
    "Doom Drag",
    "Slow Ballad Sway",
    "Heavy Dub Drag",
    "Loose Drummer",
    "Custom",
];

/// A lane's offset, `-60 ..= 60` ms.
const fn lane_offset(id: &'static str, name: &'static str) -> ParamSpec {
    ParamSpec::new(
        id,
        name,
        Unit::Milliseconds,
        -60.0,
        60.0,
        0.0,
        Taper::Linear,
        1,
    )
}

/// A lane's depth, `0 ..= 200` %.
const fn lane_depth(id: &'static str, name: &'static str) -> ParamSpec {
    ParamSpec::new(id, name, Unit::Percent, 0.0, 200.0, 100.0, Taper::Linear, 0)
}

/// ⛔ `Wavelyne Groove`'s controls, in panel order — TASK-446 (Freally Feel's plan, its
/// FR-004–FR-007). ⚠ The lanes' offsets and depths are controls, so each is automated and
/// carried by a recipe line like any knob; the twelve lanes are `crate::groove::LANES`' order.
const GROOVE_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("feel_a", "Feel A", FEEL_CHOICES, 1.0),
    ParamSpec::choice("feel_b", "Feel B", FEEL_CHOICES, 0.0),
    ParamSpec::new(
        "blend",
        "Blend",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "depth",
        "Depth",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("between", "Between Steps", &["Snap", "Interpolate"], 1.0),
    ParamSpec::choice(
        "lookahead",
        "Lookahead",
        &["0 ms", "5 ms", "10 ms", "20 ms", "40 ms", "80 ms"],
        3.0,
    ),
    lane_offset("kick_offset", "Kick Offset"),
    lane_offset("snare_offset", "Snare Offset"),
    lane_offset("clap_offset", "Clap Offset"),
    lane_offset("rim_offset", "Rim Offset"),
    lane_offset("closed_hat_offset", "Closed Hat Offset"),
    lane_offset("open_hat_offset", "Open Hat Offset"),
    lane_offset("ride_offset", "Ride Offset"),
    lane_offset("crash_offset", "Crash Offset"),
    lane_offset("low_tom_offset", "Low Tom Offset"),
    lane_offset("mid_tom_offset", "Mid Tom Offset"),
    lane_offset("high_tom_offset", "High Tom Offset"),
    lane_offset("percussion_offset", "Percussion Offset"),
    lane_depth("kick_depth", "Kick Depth"),
    lane_depth("snare_depth", "Snare Depth"),
    lane_depth("clap_depth", "Clap Depth"),
    lane_depth("rim_depth", "Rim Depth"),
    lane_depth("closed_hat_depth", "Closed Hat Depth"),
    lane_depth("open_hat_depth", "Open Hat Depth"),
    lane_depth("ride_depth", "Ride Depth"),
    lane_depth("crash_depth", "Crash Depth"),
    lane_depth("low_tom_depth", "Low Tom Depth"),
    lane_depth("mid_tom_depth", "Mid Tom Depth"),
    lane_depth("high_tom_depth", "High Tom Depth"),
    lane_depth("percussion_depth", "Percussion Depth"),
];

/// ⛔ `Wavelyne Groove Kit`'s controls — TASK-446: its own pattern played in a feel, and its
/// level. ⚠ Its pattern is its own, so it reads ahead of the playhead and plays a feel's early
/// notes early with no latency at all.
const GROOVE_KIT_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice(
        "pattern",
        "Pattern",
        &[
            "Off",
            "Backbeat",
            "Half-Time",
            "Four on the Floor",
            "Boom Bap",
            "Shuffle",
            "Two-Step",
            "Sixteenths",
        ],
        0.0,
    ),
    ParamSpec::choice("feel_a", "Feel A", FEEL_CHOICES, 1.0),
    ParamSpec::choice("feel_b", "Feel B", FEEL_CHOICES, 0.0),
    ParamSpec::new(
        "blend",
        "Blend",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "depth",
        "Depth",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "level",
        "Level",
        Unit::Decibels,
        -24.0,
        6.0,
        0.0,
        Taper::Linear,
        1,
    ),
];

/// ⛔ `Wavelyne Chord Trigger`'s controls — TASK-448 (Freally Playmaker's plan, its
/// FR-001–FR-006). ⚠ The shapes are `chord_trigger::SHAPES`' order, then the eight of the
/// device's own library.
const CHORD_TRIGGER_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice(
        "map",
        "Chord Map",
        &["Chromatic", "Major Key", "Minor Key"],
        1.0,
    ),
    ParamSpec::choice("root", "Root", ROOTS, 0.0),
    ParamSpec::choice(
        "shape",
        "Shape",
        &[
            "Major",
            "Minor",
            "Diminished",
            "Augmented",
            "Sus2",
            "Sus4",
            "Power",
            "Major 6",
            "Minor 6",
            "Major 7",
            "Minor 7",
            "Dominant 7",
            "Half-Diminished",
            "Diminished 7",
            "Minor-Major 7",
            "Add 9",
            "Major 9",
            "Minor 9",
            "Dominant 9",
            "Spread Major",
            "Spread Minor",
            "Major 7 Drop 2",
            "Minor 7 Drop 2",
            "Dominant 7 Drop 2",
            "Major 7 Drop 3",
            "Minor 7 Drop 3",
            "Dominant 7 Drop 3",
            "User 1",
            "User 2",
            "User 3",
            "User 4",
            "User 5",
            "User 6",
            "User 7",
            "User 8",
        ],
        0.0,
    ),
    ParamSpec::choice(
        "inversion",
        "Inversion",
        &["Voice-Led", "Root Position", "1st", "2nd", "3rd"],
        0.0,
    ),
    ParamSpec::new(
        "register",
        "Register",
        Unit::None,
        36.0,
        84.0,
        60.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("bass", "Bass Note", &["Off", "On"], 1.0),
    ParamSpec::new(
        "bass_octave",
        "Bass Octave",
        Unit::Count,
        0.0,
        4.0,
        2.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("latch", "Latch", &["Off", "On"], 0.0),
    ParamSpec::new(
        "strum",
        "Strum",
        Unit::Milliseconds,
        0.0,
        60.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("direction", "Direction", &["Up", "Down", "Alternate"], 0.0),
    ParamSpec::new(
        "bass_split",
        "Bass Split",
        Unit::None,
        0.0,
        127.0,
        48.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "control_split",
        "Control Split",
        Unit::None,
        0.0,
        127.0,
        96.0,
        Taper::Stepped,
        0,
    ),
];

/// ⛔ `Wavelyne Glide`'s controls — TASK-449 (Freally Playmaker's plan, its FR-010–FR-016).
const GLIDE_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice(
        "rule",
        "Slide On",
        &[
            "Every Note",
            "Every Offbeat Note",
            "Every Nth Note",
            "Notes Shorter Than",
            "Leaps Of",
            "Marked In The Lane",
            "Never",
        ],
        1.0,
    ),
    ParamSpec::new(
        "every",
        "Every",
        Unit::Count,
        2.0,
        8.0,
        2.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "shorter",
        "Shorter Than",
        Unit::Milliseconds,
        20.0,
        1_000.0,
        250.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "leap",
        "Leap",
        Unit::Semitones,
        1.0,
        24.0,
        3.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "time",
        "Slide Time",
        Unit::Milliseconds,
        5.0,
        2_000.0,
        120.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice(
        "sync",
        "Sync",
        &["Free", "1/64", "1/32", "1/16", "1/8", "1/4", "1/2", "1 bar"],
        0.0,
    ),
    ParamSpec::choice(
        "curve",
        "Curve",
        &[
            "Linear",
            "Ease In",
            "Ease Out",
            "S-Curve",
            "Exponential",
            "Bézier",
        ],
        3.0,
    ),
    ParamSpec::new(
        "bend_range",
        "Bend Range",
        Unit::Semitones,
        1.0,
        48.0,
        12.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("handshake", "Handshake", &["RPN", "Manual"], 0.0),
    ParamSpec::choice("legato", "Legato", &["Off", "On"], 1.0),
    ParamSpec::choice("past", "Past the Range", &["Clamp", "Split"], 0.0),
    ParamSpec::new(
        "lane_bars",
        "Lane Bars",
        Unit::Count,
        1.0,
        4.0,
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("lane_grid", "Lane Grid", &["1/16", "1/8", "1/4"], 0.0),
    // ⚠ Notes under the split are the line that slides; those at or above it pass — so a
    // chord from Wavelyne Chord Trigger keeps its voices while its bass glides.
    ParamSpec::new(
        "split",
        "Split",
        Unit::None,
        0.0,
        127.0,
        60.0,
        Taper::Stepped,
        0,
    ),
];

/// A Storm control in `0 ..= 100` %.
const fn storm_percent(id: &'static str, name: &'static str, default: f64) -> ParamSpec {
    ParamSpec::new(
        id,
        name,
        Unit::Percent,
        0.0,
        100.0,
        default,
        Taper::Linear,
        0,
    )
}

/// ⛔⛔ `Wavelyne Storm`'s controls — Phase M9, TASK-467–469 (Freally Downpour's plan, its
/// FR-001–FR-025), in panel order; `devices::storm::controls` names each index and a test holds
/// the two together. ⚠ **Rain** and **Storm** are the two macros (the plan's Downpour and Storm);
/// **Output** is the render option (the full storm, or its rain, thunder or wind alone, TASK-460's
/// answer); **Quality** is Draft, Normal or Ultra.
const STORM_PARAMS: &[ParamSpec] = &[
    storm_percent("rain", "Rain", 40.0),
    storm_percent("storm", "Storm", 0.0),
    ParamSpec::choice(
        "storm_curve",
        "Storm Curve",
        &["Even", "Slow Build", "Fast Build", "S-Curve"],
        0.0,
    ),
    ParamSpec::new(
        "drop_size",
        "Drop Size",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    storm_percent("bubbles", "Bubbles", 50.0),
    ParamSpec::choice("root", "Root", ROOTS, 0.0),
    ParamSpec::choice(
        "scale",
        "Scale",
        &[
            "Chromatic",
            "Major",
            "Minor",
            "Major Pentatonic",
            "Minor Pentatonic",
            "Dorian",
            "Whole Tone",
        ],
        1.0,
    ),
    storm_percent("key_snap", "Key Snap", 0.0),
    storm_percent("wind", "Wind", 20.0),
    ParamSpec::new(
        "direction",
        "Direction",
        Unit::Degrees,
        0.0,
        359.0,
        270.0,
        Taper::Linear,
        0,
    ),
    storm_percent("gust", "Gust", 40.0),
    storm_percent("whistle", "Whistle", 20.0),
    ParamSpec::new(
        "flash_rate",
        "Flash Rate",
        Unit::Count,
        0.0,
        30.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "distance",
        "Distance",
        Unit::Percent,
        10.0,
        400.0,
        100.0,
        Taper::Logarithmic,
        0,
    ),
    storm_percent("rumble", "Rumble", 70.0),
    storm_percent("crackle", "Crackle", 60.0),
    ParamSpec::new(
        "strokes",
        "Return Strokes",
        Unit::Count,
        1.0,
        6.0,
        2.0,
        Taper::Stepped,
        0,
    ),
    storm_percent("echo", "Terrain Echo", 40.0),
    ParamSpec::new(
        "temperature",
        "Temperature",
        Unit::Degrees,
        -20.0,
        40.0,
        15.0,
        Taper::Linear,
        0,
    ),
    storm_percent("humidity", "Humidity", 70.0),
    ParamSpec::new(
        "split",
        "Split",
        Unit::None,
        0.0,
        127.0,
        48.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice(
        "layer",
        "Output",
        &["Full Storm", "Rain", "Thunder", "Wind"],
        0.0,
    ),
    ParamSpec::choice("quality", "Quality", &["Draft", "Normal", "Ultra"], 1.0),
    ParamSpec::new(
        "release",
        "Release",
        Unit::Seconds,
        0.05,
        10.0,
        0.4,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "width",
        "Width",
        Unit::Percent,
        0.0,
        150.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "seed",
        "Seed",
        Unit::Count,
        0.0,
        9_999.0,
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "level",
        "Level",
        Unit::Decibels,
        -24.0,
        6.0,
        0.0,
        Taper::Linear,
        1,
    ),
];

/// ⛔⛔ `Wavelyne Siren`'s controls — Phase M9, TASK-461 (Freally Klaxon's plan, its FR-001–FR-014),
/// in panel order; `devices::siren::controls` names each index and a test holds the two together.
/// ⚠ The six the card leads with are the siren: its type, its shape, how far and how fast it
/// sweeps, its rotor and how long that rotor takes to spin down. The pattern, the sequence and the
/// matrix are the device's own block (`devices::siren::state`), edited on its face.
const SIREN_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("type", "Siren Type", &crate::devices::siren::TYPES, 0.0),
    ParamSpec::choice("shape", "Shape", &crate::devices::siren::SHAPES, 1.0),
    ParamSpec::new(
        "range",
        "Range",
        Unit::Semitones,
        0.0,
        48.0,
        12.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "rate",
        "LFO Rate",
        Unit::Hertz,
        0.01,
        40.0,
        0.4,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("rotor", "Rotor", &crate::devices::siren::ROTOR_CHOICES, 1.0),
    ParamSpec::new(
        "spin_down",
        "Spin-Down",
        Unit::Seconds,
        0.2,
        12.0,
        2.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice("mode", "Mode", &crate::devices::siren::MODES, 0.0),
    ParamSpec::new(
        "glide",
        "Glide",
        Unit::Milliseconds,
        0.0,
        5_000.0,
        60.0,
        Taper::Squared,
        0,
    ),
    ParamSpec::choice(
        "glide_mode",
        "Glide Mode",
        &crate::devices::siren::GLIDE_MODES,
        0.0,
    ),
    ParamSpec::choice(
        "lfo_shape",
        "LFO Shape",
        &crate::devices::siren::LFO_SHAPES,
        1.0,
    ),
    ParamSpec::choice("sync", "Sync", &crate::devices::siren::LFO_SYNCS, 0.0),
    ParamSpec::new(
        "interval",
        "Interval",
        Unit::Semitones,
        1.0,
        12.0,
        5.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "pitch_env",
        "Pitch Env",
        Unit::Semitones,
        -48.0,
        48.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "pitch_env_time",
        "Pitch Env Time",
        Unit::Milliseconds,
        0.1,
        10_000.0,
        150.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.5,
        5_000.0,
        5.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "decay",
        "Decay",
        Unit::Milliseconds,
        1.0,
        10_000.0,
        400.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "sustain",
        "Sustain",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "release",
        "Release",
        Unit::Milliseconds,
        5.0,
        10_000.0,
        600.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "env2_attack",
        "Envelope 2 Attack",
        Unit::Milliseconds,
        0.5,
        5_000.0,
        200.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "env2_decay",
        "Envelope 2 Decay",
        Unit::Milliseconds,
        1.0,
        10_000.0,
        800.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "env2_sustain",
        "Envelope 2 Sustain",
        Unit::Percent,
        0.0,
        100.0,
        40.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "env2_release",
        "Envelope 2 Release",
        Unit::Milliseconds,
        5.0,
        10_000.0,
        800.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "lfo2_rate",
        "LFO 2 Rate",
        Unit::Hertz,
        0.01,
        40.0,
        0.2,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice(
        "lfo2_shape",
        "LFO 2 Shape",
        &crate::devices::siren::LFO_SHAPES,
        0.0,
    ),
    ParamSpec::new(
        "lfo3_rate",
        "LFO 3 Rate",
        Unit::Hertz,
        0.01,
        40.0,
        6.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::choice(
        "lfo3_shape",
        "LFO 3 Shape",
        &crate::devices::siren::LFO_SHAPES,
        5.0,
    ),
    ParamSpec::choice(
        "mod_seq_rate",
        "Mod Seq Rate",
        &crate::devices::siren::MOD_SEQ_RATES,
        1.0,
    ),
    ParamSpec::choice("pattern", "Pattern", &["Off", "On"], 0.0),
    ParamSpec::new(
        "steps",
        "Steps",
        Unit::Count,
        16.0,
        32.0,
        16.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice(
        "pattern_rate",
        "Pattern Rate",
        &crate::devices::siren::PATTERN_RATES,
        3.0,
    ),
    ParamSpec::new(
        "swing",
        "Swing",
        Unit::Percent,
        0.0,
        75.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "tone",
        "Tone",
        Unit::Hertz,
        200.0,
        20_000.0,
        12_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "velocity",
        "Velocity",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "oversampling",
        "Oversampling",
        &crate::devices::siren::OVERSAMPLINGS,
        2.0,
    ),
    ParamSpec::new(
        "level",
        "Level",
        Unit::Decibels,
        -60.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
];

/// ⛔⛔ `Wavelyne Sub`'s controls — Phase M11, TASK-605–607 and TASK-610 (PRD FR-195), in panel
/// order; `devices::sub::controls` names each index. ⚠ The six a producer reaches for first (the
/// two subs' levels, Tone, Steady, Blend, Output), then Sub 1's, Sub 2's, Tone's, the detector's,
/// the pair's crossover and the levels.
const SUB_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "sub1_gain",
        "Sub 1",
        Unit::Decibels,
        -60.0,
        12.0,
        -6.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "sub2_gain",
        "Sub 2",
        Unit::Decibels,
        -60.0,
        12.0,
        -6.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "tone",
        "Tone",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "steady",
        "Steady",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "blend",
        "Blend",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("sub1_on", "Sub 1 On", &["Off", "On"], 1.0),
    ParamSpec::choice("sub1_mode", "Sub 1 Mode", &["Track", "Fixed"], 0.0),
    ParamSpec::new(
        "sub1_freq",
        "Sub 1 Freq",
        Unit::Hertz,
        20.0,
        200.0,
        45.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.1,
        200.0,
        1.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "decay",
        "Decay",
        Unit::Milliseconds,
        20.0,
        4_000.0,
        400.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("align", "Align", &["Off", "On"], 1.0),
    ParamSpec::choice("low_mute", "Low Mute", &["Off", "On"], 0.0),
    ParamSpec::choice("sub1_solo", "Sub 1 Solo", &["Off", "On"], 0.0),
    ParamSpec::choice("readout", "Readout", &["Hz", "Note"], 0.0),
    ParamSpec::choice("sub2_on", "Sub 2 On", &["Off", "On"], 0.0),
    ParamSpec::new(
        "sub2_freq",
        "Sub 2 Freq",
        Unit::Hertz,
        20.0,
        200.0,
        50.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "sub2_width",
        "Sub 2 Width",
        Unit::Octaves,
        0.25,
        3.0,
        1.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "smooth",
        "Smooth",
        Unit::Percent,
        0.0,
        100.0,
        30.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "shift",
        "Shift",
        Unit::Semitones,
        -24.0,
        -1.0,
        -12.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("polarity", "Polarity", &["Normal", "Inverted"], 0.0),
    ParamSpec::choice("sub2_solo", "Sub 2 Solo", &["Off", "On"], 0.0),
    ParamSpec::choice("stereo", "Stereo", &["Off", "On"], 0.0),
    ParamSpec::choice("quality", "Quality", &["Best", "Balanced"], 1.0),
    ParamSpec::choice(
        "character",
        "Character",
        &["Tube", "Tape", "Transistor", "Rectifier"],
        0.0,
    ),
    ParamSpec::choice("oversample", "Oversample", &["Off", "On"], 0.0),
    ParamSpec::new(
        "high_pass",
        "High Pass",
        Unit::Hertz,
        20.0,
        20_000.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "low_pass",
        "Low Pass",
        Unit::Hertz,
        20.0,
        20_000.0,
        400.0,
        Taper::Logarithmic,
        0,
    ),
    // ⛔⛔ **Never above 150 Hz** (the owner, 2026-12-05: no live patent in any app). It is the pair's shared crossover: linked, `Wavelyne Width` widens nothing under it. A live
    // patent (US 8,391,498 B2) claims widening by decorrelating only above a split between 300 Hz
    // and 3 kHz with the lows under it left alone; 150 Hz is a full octave clear of it.
    ParamSpec::new(
        "crossover",
        "Crossover",
        Unit::Hertz,
        40.0,
        150.0,
        120.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "input",
        "Input",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("resolution", "Resolution", &["Low", "Medium", "High"], 1.0),
    ParamSpec::choice("bypass", "Bypass", &["Off", "On"], 0.0),
];

/// ⛔⛔ `Wavelyne Width`'s controls — Phase M11, TASK-608–610 (PRD FR-196, FR-197), in panel
/// order; `devices::width::controls` names each index. ⚠ The three widths and Strength first —
/// what a producer reaches for — then the crossovers, the solos, monitoring and levels, and the
/// pair's link last.
const WIDTH_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "low_width",
        "Low Width",
        Unit::Percent,
        0.0,
        200.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "mid_width",
        "Mid Width",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "high_width",
        "High Width",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    // ⚠ Strength's and the crossovers' ranges and defaults are the widener's own
    // (`wavelyne_studio::widen`), one source for the face and the core.
    ParamSpec::new(
        "strength",
        "Strength",
        Unit::None,
        wavelyne_studio::widen::STRENGTH.0,
        wavelyne_studio::widen::STRENGTH.1,
        wavelyne_studio::widen::STRENGTH.2,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "crossover1",
        "Crossover 1",
        Unit::Hertz,
        wavelyne_studio::widen::LOW_CROSS.0,
        wavelyne_studio::widen::LOW_CROSS.1,
        wavelyne_studio::widen::LOW_CROSS.2,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "crossover2",
        "Crossover 2",
        Unit::Hertz,
        wavelyne_studio::widen::HIGH_CROSS.0,
        wavelyne_studio::widen::HIGH_CROSS.1,
        wavelyne_studio::widen::HIGH_CROSS.2,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("solo_low", "Solo Low", &["Off", "On"], 0.0),
    ParamSpec::choice("solo_mid", "Solo Mid", &["Off", "On"], 0.0),
    ParamSpec::choice("solo_high", "Solo High", &["Off", "On"], 0.0),
    ParamSpec::choice("monitor", "Monitor", &["Stereo", "Side", "Mid"], 0.0),
    ParamSpec::choice("level_match", "Level Match", &["Off", "On"], 0.0),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    // ⚠ Labelled *Active*, not *Power*: the roster's `power` label is an amp's power stage in
    // every other language (*Endstufe*, *Étage de puissance*), and this is an on/off.
    ParamSpec::choice("power", "Active", &["Off", "On"], 1.0),
    ParamSpec::choice("link", "Link", &["Off", "On"], 0.0),
];

/// ⛔⛔ `Wavelyne Dispersion Delay`'s controls — Phase M9, TASK-462 (Freally Klaxon's plan, its
/// FR-005–FR-008), in panel order; `devices::dispersion_delay::controls` names each index. ⚠ The
/// ladder first (its stages, its curve, its band and its feedback), then the tape.
const DISPERSION_DELAY_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "stages",
        "Stages",
        Unit::Count,
        1.0,
        512.0,
        64.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice(
        "curve",
        "Curve",
        &crate::devices::dispersion_delay::design::CURVES,
        0.0,
    ),
    ParamSpec::choice(
        "direction",
        "Direction",
        &crate::devices::dispersion_delay::design::DIRECTIONS,
        0.0,
    ),
    ParamSpec::new(
        "low",
        "Low Frequency",
        Unit::Hertz,
        20.0,
        2_000.0,
        80.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "high",
        "High Frequency",
        Unit::Hertz,
        200.0,
        20_000.0,
        6_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "feedback",
        "Feedback",
        Unit::Percent,
        0.0,
        98.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "damping",
        "Damping",
        Unit::Hertz,
        500.0,
        20_000.0,
        9_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "stereo_offset",
        "Stereo Offset",
        Unit::Percent,
        -100.0,
        100.0,
        15.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "time",
        "Time",
        Unit::Milliseconds,
        1.0,
        2_000.0,
        375.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("sync", "Sync", SYNC_DIVISIONS, 0.0),
    ParamSpec::new(
        "echo_feedback",
        "Echo Feedback",
        Unit::Percent,
        0.0,
        100.0,
        35.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "wow",
        "Wow",
        Unit::Percent,
        0.0,
        100.0,
        15.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "flutter",
        "Flutter",
        Unit::Percent,
        0.0,
        100.0,
        10.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "hf_loss",
        "HF Loss",
        Unit::Hertz,
        1_000.0,
        20_000.0,
        7_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "saturation",
        "Saturation",
        Unit::Decibels,
        0.0,
        18.0,
        3.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "head_bump",
        "Head Bump",
        Unit::Decibels,
        0.0,
        6.0,
        1.5,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "spread",
        "Spread",
        Unit::Milliseconds,
        0.0,
        50.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "echo_mix",
        "Echo Mix",
        Unit::Percent,
        0.0,
        100.0,
        35.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
];

/// ⛔⛔ `Wavelyne Resonance`'s controls — Phase M12, TASK-631 and TASK-632, in panel order;
/// `devices::resonance::controls` names each index. ⚠ The mode and each mode's own first (Smooth's
/// Amount, Precision and Prominence; Balance's Unmask and Subdue), then Mix and Makeup; Smooth's
/// times, range, focus, character and tilts; Balance's lean, listening level, share and range;
/// the stereo, the key, the quality and the levels. ⛔ Every label is ours, never the references'
/// own control set (`m12-builders.md` › *Labels of ours*).
const RESONANCE_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("mode", "Mode", &["Smooth", "Balance"], 0.0),
    ParamSpec::new(
        "amount",
        "Amount",
        Unit::Percent,
        0.0,
        200.0,
        60.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "precision",
        "Precision",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "prominence",
        "Prominence",
        Unit::Decibels,
        0.0,
        24.0,
        4.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "unmask",
        "Unmask",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "subdue",
        "Subdue",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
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
    ParamSpec::new(
        "makeup",
        "Makeup",
        Unit::Decibels,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.5,
        200.0,
        5.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "release",
        "Release",
        Unit::Milliseconds,
        5.0,
        1_000.0,
        80.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "range",
        "Range",
        Unit::Decibels,
        1.0,
        60.0,
        24.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "focus",
        "Focus",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("character", "Character", &["Gentle", "Firm"], 0.0),
    ParamSpec::new(
        "precision_tilt",
        "Precision Tilt",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "attack_tilt",
        "Attack Tilt",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "release_tilt",
        "Release Tilt",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "spectral_lean",
        "Spectral Lean",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "listening_level",
        "Listening Level",
        Unit::Decibels,
        -50.0,
        50.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "lift_share",
        "Lift Share",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "low_freq",
        "Low Frequency",
        Unit::Hertz,
        20.0,
        20_000.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "high_freq",
        "High Frequency",
        Unit::Hertz,
        20.0,
        20_000.0,
        20_000.0,
        Taper::Logarithmic,
        0,
    ),
    // ⚠ **Not a switch**: two bases, like `Wavelyne Utility`'s Processing, whose label it shares.
    ParamSpec::choice("processing", "Processing", &["Left/Right", "Mid/Side"], 0.0),
    ParamSpec::new(
        "stereo_link",
        "Stereo Link",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "stereo_lean",
        "Stereo Lean",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("sidechain", "Sidechain", &["Off", "On"], 1.0),
    ParamSpec::choice("listen", "Listen", &["Off", "Sidechain"], 0.0),
    ParamSpec::choice(
        "quality",
        "Quality",
        &["Low Latency", "Normal", "Precise"],
        1.0,
    ),
    ParamSpec::choice(
        "update_rate",
        "Update Rate",
        &["Eco", "Normal", "High", "Ultra"],
        1.0,
    ),
    ParamSpec::choice("delta", "Delta Listen", &["Off", "On"], 0.0),
    ParamSpec::new(
        "input",
        "Input",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("bypass", "Bypass", &["Off", "On"], 0.0),
];

/// ⛔⛔ `Wavelyne Voice Changer`'s controls — Phase M13, TASK-650 (FR-220), in panel order;
/// `devices::voice_changer::controls` names each index.
///
/// ⚠ **Pitch is ±24 semitones** (twice the reference class's octave). In Monotone it picks the
/// note sung instead: 0 is the C an octave above middle C. ⚠ **Root and Scale are `Wavelyne
/// Scale`'s** — the same labels and the same table (`devices::note::SCALES`), because a device
/// cannot see the project's scale (`Context` carries none): a producer sets them to the song's
/// key. Chromatic by default, so Snap to Scale snaps to the nearest semitone until told the key.
const VOICE_CHANGER_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("mode", "Mode", &["Shift", "Snap to Scale", "Monotone"], 0.0),
    ParamSpec::new(
        "pitch",
        "Pitch",
        Unit::Semitones,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "formant",
        "Formant",
        Unit::Semitones,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("formant_link", "Formant Link", &["Off", "On"], 0.0),
    ParamSpec::choice("root", "Root", ROOTS, 0.0),
    ParamSpec::choice("scale", "Scale", SCALE_NAMES, 7.0),
    ParamSpec::new(
        "drive",
        "Drive",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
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
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("low_latency", "Low Latency", &["Off", "On"], 0.0),
];

/// ⛔⛔ **`Wavelyne Echo Reverb`'s twenty-two modes** — Phase M13 (TASK-651): the reference's
/// mode count (its current version's twenty-two), each a different wiring of one network of
/// long lines, and ⛔ **every name ours** — plain words for what each does, never a star, a
/// constellation or any other name of the reference's (`data/clean-room-denylist.json`).
/// `devices::echo_reverb::modes` holds each one's wiring, in this order, and a test holds the
/// two lists to each other.
const ECHO_REVERB_MODES: &[&str] = &[
    "Quick Cloud",
    "Rising Cloud",
    "Wide Cloud",
    "Slow Wash",
    "Long Haze",
    "Endless Bloom",
    "Scatter",
    "Echo Cluster",
    "Long Repeats",
    "Longer Repeats",
    "Uneven Pattern",
    "Small Pattern",
    "Grow",
    "Grow Large",
    "Echo Into Space",
    "Echo Into Space Wide",
    "Ping-Pong Room",
    "Fourfold",
    "Deep Hall",
    "Grain Room",
    "Clear Space",
    "Clean Hall",
];

/// ⛔⛔ `Wavelyne Echo Reverb`'s controls — Phase M13 (TASK-651; `build-prompts-guide.md`
/// § F-43), in panel order; `devices::echo_reverb` names each index. ⚠ The network first (its
/// mode, mix and the four that shape it), then its timing, its tone, its motion, its shimmer,
/// its hold, and the pre-delay's echoes.
const ECHO_REVERB_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("mode", "Mode", ECHO_REVERB_MODES, 0.0),
    ParamSpec::new(
        "mix",
        "Mix",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    // ⚠ The LONGEST line, as the reference's Delay is; each line reaches two seconds.
    ParamSpec::new(
        "delay",
        "Delay",
        Unit::Milliseconds,
        10.0,
        2_000.0,
        250.0,
        Taper::Logarithmic,
        0,
    ),
    // ⛔⛔ **Retired** (the owner, 2026-12-07: "Fixed ratios, Warp out (Recommended)"): Warp
    // changed the delay lines' lengths, a room-size control (US 10,559,295 B1, claim 10, to
    // 2038-12-07). Each mode keeps its lines at `echo_reverb::modes::FIXED_SPREAD`; the slot is
    // kept so a saved project's later controls stay theirs (`ParamSpec::retired`).
    ParamSpec::new(
        "warp",
        "Warp",
        Unit::Percent,
        0.0,
        100.0,
        40.0,
        Taper::Linear,
        0,
    )
    .retired(),
    ParamSpec::new(
        "feedback",
        "Feedback",
        Unit::Percent,
        0.0,
        100.0,
        60.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "density",
        "Density",
        Unit::Percent,
        0.0,
        100.0,
        70.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("sync", "Sync", SYNC_DIVISIONS, 0.0),
    ParamSpec::choice("dotted", "Dotted", &["Off", "On"], 0.0),
    // ⚠ Below zero the sides swap, as the reference's Width does.
    ParamSpec::new(
        "width",
        "Width",
        Unit::Percent,
        -100.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "low_cut",
        "Low Cut",
        Unit::Hertz,
        10.0,
        2_000.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "high_cut",
        "High Cut",
        Unit::Hertz,
        200.0,
        20_000.0,
        10_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "resonance",
        "Resonance",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "colour",
        "Colour",
        &["Bright", "Neutral", "Dark", "Darkest"],
        0.0,
    ),
    ParamSpec::new(
        "mod_rate",
        "Mod Rate",
        Unit::Hertz,
        0.01,
        10.0,
        0.4,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "mod_depth",
        "Mod Depth",
        Unit::Percent,
        0.0,
        100.0,
        30.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "shimmer_mode",
        "Shimmer Mode",
        &[
            "Off",
            "One Way",
            "Both Ways",
            "One Way Smooth",
            "Both Ways Smooth",
        ],
        0.0,
    ),
    ParamSpec::new(
        "shimmer",
        "Shimmer",
        Unit::Percent,
        0.0,
        100.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "shimmer_pitch",
        "Shimmer Pitch",
        Unit::Semitones,
        -24.0,
        24.0,
        12.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("freeze", "Freeze", &["Off", "On"], 0.0),
    ParamSpec::choice("input_mute", "Input Mute", &["Off", "On"], 0.0),
    // ⚠ The inverted decay: the tail swells toward its end and stops, as if reversed.
    ParamSpec::new(
        "swell",
        "Swell",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "predelay",
        "Pre-Delay",
        Unit::Milliseconds,
        0.0,
        2_000.0,
        0.0,
        Taper::Squared,
        0,
    ),
    ParamSpec::choice("predelay_sync", "Pre-Delay Sync", SYNC_DIVISIONS, 0.0),
    ParamSpec::new(
        "predelay_feedback",
        "Pre-Delay Feedback",
        Unit::Percent,
        0.0,
        95.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice(
        "echo_path",
        "Echo Path",
        &["Pre-Delay", "Through Space"],
        0.0,
    ),
    ParamSpec::new(
        "space_level",
        "Space Level",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("mono_input", "Mono Input", &["Off", "On"], 0.0),
];

/// ⛔ **Every stock device Wavelyne ships.** § 5 gate 11 counts this.
///
/// ## ⛔⛔ WHAT A DEVICE IS CALLED — OWNER'S RULE, 2026-11-12
///
/// ▶ *"do not call my eq Whetstone...give it normal names like Wavelyne EQ or
/// whatever, the same with all my other plugins"*.
///
/// Every stock device is **`Wavelyne <plain name>`**: `Wavelyne EQ`,
/// `Wavelyne Compressor`, `Wavelyne Plate`, `Wavelyne Arpeggiator`. ▶ The
/// first rename (2026-09-05) gave the effects descriptive names (`Precision EQ`,
/// `Studio Compressor`) and left their codenames (`Whetstone`, `Vise`) in the
/// ids; this one names every device the way the newest ones already were
/// (`Wavelyne Sub`, `Wavelyne Width`), and its id the same plain words
/// (`eq`, `compressor`, `plate`, `arpeggiator`).
///
/// ⚠ **Two rules still hold.**
///
/// 1. **Say what it is.** A name a producer can search for beats a name with
///    character, because a rack of codenames is a rack nobody reads.
/// 2. ⛔ **Never the competitor's exact device name.** `Wavelyne` in front is
///    what makes a plain category word ours rather than somebody's product,
///    and `scripts/check-clean-room.mjs` holds every name against the
///    never-use marks (`Wavelyne Harmony`, not a harmonizer's trade name).
///
/// ⛔⛔ **THE IDS CHANGED TOO, AND EVERY OLD ONE STILL OPENS.** A `type_id` goes
/// into a `.wavelyne` file, a chain preset and a recipe line, so a project saved
/// with `whetstone` must open on `eq` with its automation, its settings and its
/// place in the chain intact. [`crate::renamed`] is the one table of old ids;
/// every reader that takes an id from outside the running app asks it, and
/// nothing on this roster keeps an old one (`no_old_id_is_still_on_the_roster`).
///
/// ⚠ In roster order: the 28 core effects, the 17 signature devices, the 16
/// note devices, then the 14 instrument devices — which is the order § 1's
/// table counts them in, so a reader can check one against the other.
pub const ALL: &[DeviceSpec] = &[
    DeviceSpec {
        type_id: "eq",
        name: "Wavelyne EQ",
        what_it_is: "surgical 24-band parametric EQ with dynamic and spectral bands and live analyser",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: EQ_PARAMS,
        face: Face::wide(Visual::EqCurve, 4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "channel_strip",
        name: "Wavelyne Channel Strip",
        what_it_is: "fast four-band channel-strip EQ",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: CHANNEL_STRIP_PARAMS,
        face: Face::showing(Visual::EqCurve, 4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "program_eq",
        name: "Wavelyne Program EQ",
        what_it_is: "passive-style program EQ",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: PROGRAM_EQ_PARAMS,
        face: Face::showing(Visual::EqCurve, 4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "compressor",
        name: "Wavelyne Compressor",
        what_it_is: "compressor in thirteen styles: VCA, opto, FET and tube circuits among them",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: COMPRESSOR_PARAMS,
        face: Face::showing(Visual::GainReduction, 4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "bus_compressor",
        name: "Wavelyne Bus Compressor",
        what_it_is: "bus glue compressor, with a peak and RMS mastering mode",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: BUS_COMPRESSOR_PARAMS,
        face: Face::showing(Visual::GainReduction, 4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "multiband",
        name: "Wavelyne Multiband",
        what_it_is: "multiband compressor and expander, up to six bands, floating bands, upward and downward",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: MULTIBAND_PARAMS,
        face: Face::wide(Visual::GainReduction, 4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "gate",
        name: "Wavelyne Gate",
        what_it_is: "expander and noise gate",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: GATE_PARAMS,
        face: Face::showing(Visual::GainReduction, 4),
        samples: &[],
        audition: None,
    },
    // ⛔⛔ **The seventy-ninth: Wavelyne Ducker** — Phase M6's TASK-416
    // (FR-124), Freally Handscore's sidechain ducker, and the first stock device
    // with a side-chain input ([`takes_key`]): another track, named on its card
    // (*Sidechain from*), turns this one down while it plays. ⚠ A device of its
    // own because nothing on the roster took an outside key — `Wavelyne
    // Compressor`, `Wavelyne Bus Compressor` and `Wavelyne Gate` listen to their own input
    // through a filter — and the flagship plan keeps it the keyed one
    // (`build-prompts-guide.md` § F-43: *"M6's sidechain ducker stays the keyed
    // compressor"*). ⛔ Named by *THE FLAGSHIP STANDARD*'s rule for a new device.
    DeviceSpec {
        type_id: "ducker",
        name: "Wavelyne Ducker",
        what_it_is: "sidechain ducker keyed by another track, the bass making room for the kick",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: DUCKER_PARAMS,
        face: Face::showing(Visual::GainReduction, 4),
        samples: &[],
        audition: None,
    },
    // ⛔ TASK-1340.8: Freally Takelight's tuner, remade in Wavelyne (the owner, 2026-12-04: *keep the
    // tuner*). Its patent search is the register's *Wavelyne Tune's correction* row (2026-12-06).
    DeviceSpec {
        type_id: "tune",
        name: "Wavelyne Tune",
        what_it_is: "pitch correction to the nearest note of the key you choose, retune speed, humanize, flex",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: TUNE_PARAMS,
        face: Face::showing(Visual::None, 4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "limiter",
        name: "Wavelyne Limiter",
        what_it_is: "true-peak limiter and loudness maximizer, eight algorithms, multiband, LUFS meter, dither",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: LIMITER_PARAMS,
        face: Face::showing(Visual::GainReduction, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "clipper",
        name: "Wavelyne Clipper",
        what_it_is: "oversampled clipper, selectable knee",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: CLIPPER_PARAMS,
        face: Face::showing(Visual::TransferCurve, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "transient_shaper",
        name: "Wavelyne Transient Shaper",
        what_it_is: "transient shaper, attack and sustain",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: TRANSIENT_SHAPER_PARAMS,
        face: Face::showing(Visual::GainReduction, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "de_esser",
        name: "Wavelyne De-Esser",
        what_it_is: "de-esser that finds each s by the voice around it, or by level",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: DE_ESSER_PARAMS,
        face: Face::showing(Visual::GainReduction, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "tube_saturator",
        name: "Wavelyne Tube Saturator",
        what_it_is: "valve saturation stage",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: TUBE_SATURATOR_PARAMS,
        face: Face::showing(Visual::TransferCurve, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "tape",
        name: "Wavelyne Tape",
        what_it_is: "tape saturation and machine model",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: TAPE_PARAMS,
        face: Face::showing(Visual::TransferCurve, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "drive",
        name: "Wavelyne Drive",
        what_it_is: "transistor and diode drive stage",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: DRIVE_PARAMS,
        face: Face::showing(Visual::TransferCurve, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "wavefolder",
        name: "Wavelyne Wavefolder",
        what_it_is: "wavefolder and harmonic multiplier",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: WAVEFOLDER_PARAMS,
        face: Face::showing(Visual::TransferCurve, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "amp_head",
        name: "Wavelyne Amp Head",
        what_it_is: "valve amplifier heads for guitar and bass",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: AMP_HEAD_PARAMS,
        // ⛔ **Its tone stack, not a transfer curve** — TASK-387's review: a
        // 50 Hz probe under its triodes' 28 Hz high-passes, through three
        // inverting stages and the stack's phase, drew a FALLING line spanning
        // 0.09 of an input spanning 2. Its curve is `curve_db_at`, held to the
        // device heard by `every_curve_a_device_draws_is_the_curve_it_applies`.
        face: Face::showing(Visual::EqCurve, 4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "cabinet",
        name: "Wavelyne Cabinet",
        what_it_is: "modelled speaker cabinets and microphones, no impulse responses",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: CABINET_PARAMS,
        face: Face::showing(Visual::EqCurve, 3),
        samples: &[],
        audition: None,
    },
    // ⛔ **The seventy-sixth, and the first to arrive with the merge** — Freally
    // Handscore's amp (`wavelyne-amp`), TASK-379. ⚠ Beside `Wavelyne Amp Head` and
    // `Wavelyne Cabinet` rather than instead of them: see `devices::amp::GuitarAmp` for
    // what each is for, measured.
    DeviceSpec {
        type_id: "guitar_amp",
        name: "Wavelyne Guitar Amp",
        what_it_is: "guitar amp suite: amps, pedals, cabinets, tuner and noise gate",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: GUITAR_AMP_PARAMS,
        // ⛔ **The amp's tone** — TASK-387's review (R2-4): its transfer curve,
        // measured under its own high-passes, was a flat line. See
        // `GuitarAmp::curve_db_at`.
        face: Face::showing(Visual::EqCurve, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "delay",
        name: "Wavelyne Delay",
        what_it_is: "clean tempo-synced digital delay",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: DELAY_PARAMS,
        face: Face::showing(Visual::Scope, 4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "tape_echo",
        name: "Wavelyne Tape Echo",
        what_it_is: "modelled tape and bucket-brigade echo",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: TAPE_ECHO_PARAMS,
        face: Face::showing(Visual::Scope, 4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "pitch_delay",
        name: "Wavelyne Pitch Delay",
        what_it_is: "granular pitched delay",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: PITCH_DELAY_PARAMS,
        face: Face::showing(Visual::Scope, 4),
        samples: &[],
        audition: None,
    },
    // ⛔ **The seventy-seventh, and the second to arrive with the merge** —
    // Freally Handscore's Granular knob (TASK-378). ⚠ Beside `Wavelyne Pitch Delay` and
    // the strip's `Pitch Mod` rather than instead of them: see `crate::granular`
    // for what each is for, measured.
    DeviceSpec {
        type_id: "granular_wash",
        name: "Wavelyne Granular Wash",
        what_it_is: "one-knob grain cloud with octave shimmer and echo wash",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: GRANULAR_WASH_PARAMS,
        face: Face::showing(Visual::StereoField, 1),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "reverb",
        name: "Wavelyne Reverb",
        what_it_is: "algorithmic room and hall reverb",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: REVERB_PARAMS,
        face: Face::showing(Visual::Scope, 4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "plate",
        name: "Wavelyne Plate",
        what_it_is: "modelled plate reverb",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: PLATE_PARAMS,
        face: Face::showing(Visual::Scope, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "spring",
        name: "Wavelyne Spring",
        what_it_is: "modelled spring reverb tank",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: SPRING_PARAMS,
        face: Face::showing(Visual::Scope, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "chorus",
        name: "Wavelyne Chorus",
        what_it_is: "bucket-brigade chorus and ensemble, micro pitch shift doubler and stereo widener, dimension-style ensemble, diffuse chorus",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: CHORUS_PARAMS,
        face: Face::showing(Visual::StereoField, 3),
        samples: &[],
        audition: None,
    },
    // ⛔⛔ **The seventy-eighth: Wavelyne Doubler** — Phase M6's TASK-415
    // (FR-123), Freally Handscore's doubler: a part sung again by up to four
    // voices just behind it, each drifting a few cents and milliseconds its own
    // seeded way, spread across the field. ⚠ **Beside `Wavelyne Chorus`, not
    // inside it, because they are different jobs**: the chorus cycles every voice
    // through a fixed 12 ms centre on a periodic LFO (0.02–8 Hz, its depth in
    // milliseconds, no pitch set in cents, no delay control); the doubler sets
    // each voice 5–40 ms behind and drifts it slowly (0.1–0.68 Hz) to an exact
    // detune in cents, from a seed — the double-tracked part, not the shimmer.
    // The flagship register keeps both (`build-prompts-guide.md` § F-40: *the
    // doubler (TASK-415), `Wavelyne Chorus`*). ⛔ Named by *THE FLAGSHIP STANDARD*'s rule
    // for a new device.
    DeviceSpec {
        type_id: "doubler",
        name: "Wavelyne Doubler",
        what_it_is: "doubler: up to four voices, seeded or set by hand, detuned, delayed and spread",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: DOUBLER_PARAMS,
        face: Face::showing(Visual::StereoField, 4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "phaser",
        name: "Wavelyne Phaser",
        what_it_is: "phaser on modelled all-pass stages, 2 to 24 stages, 69 circuit styles, vibe, dual phaser, rhythm-locked, envelope, MIDI and step modulation",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: PHASER_PARAMS,
        face: Face::showing(Visual::Scope, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "flanger",
        name: "Wavelyne Flanger",
        what_it_is: "through-zero flanger, barber pole endless flanger, random through-zero flanger, stereo triangle flanger",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: FLANGER_PARAMS,
        face: Face::showing(Visual::Scope, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "filter",
        name: "Wavelyne Filter",
        what_it_is: "self-oscillating multimode filter, up to four filters in series or parallel, eleven styles, ladder, diode, state variable, bell, shelf and all-pass, drive characters, LFO, rhythm, envelope follower, ADSR, step sequencer and MIDI modulation, side-chain",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: FILTER_PARAMS,
        face: Face::showing(Visual::EqCurve, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "utility",
        name: "Wavelyne Utility",
        what_it_is: "gain, width and mono-fold utility",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: UTILITY_PARAMS,
        face: Face::compact(3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "section_compressor",
        name: "Wavelyne Section Compressor",
        what_it_is: "compressor that moves before the section changes",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: SECTION_COMPRESSOR_PARAMS,
        face: Face::showing(Visual::GainReduction, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "frequency_carve",
        name: "Wavelyne Frequency Carve",
        what_it_is: "automatic frequency carving between tracks that collide",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Declared,
        params: &[],
        face: Face::wide(Visual::EqCurve, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "reverse_reverb",
        name: "Wavelyne Reverse Reverb",
        what_it_is: "reverse tail built from what plays next",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Declared,
        params: &[],
        face: Face::showing(Visual::Scope, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "smart_gate",
        name: "Wavelyne Smart Gate",
        what_it_is: "gate that knows when sound should exist",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: SMART_GATE_PARAMS,
        face: Face::showing(Visual::GainReduction, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "midi_modulator",
        name: "Wavelyne MIDI Modulator",
        what_it_is: "effect performed by a MIDI clip, not an LFO",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: MIDI_MODULATOR_PARAMS,
        face: Face::showing(Visual::Scope, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "harmony",
        name: "Wavelyne Harmony",
        what_it_is: "harmonizer that follows the song's actual chords",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: HARMONY_PARAMS,
        face: Face::PLAIN,
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "stutter",
        name: "Wavelyne Stutter",
        what_it_is: "stutter and glitch that re-rolls identically",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: STUTTER_PARAMS,
        face: Face::showing(Visual::Scope, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "lo_fi",
        name: "Wavelyne Lo-Fi",
        what_it_is: "tape, vinyl and converter aging, repeatably",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: LO_FI_PARAMS,
        face: Face::showing(Visual::TransferCurve, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "ducking_delay",
        name: "Wavelyne Ducking Delay",
        what_it_is: "delay that clears itself before the drop",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: DUCKING_DELAY_PARAMS,
        face: Face::showing(Visual::Scope, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "resonator",
        name: "Wavelyne Resonator",
        what_it_is: "any sound made to ring like a struck object",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: RESONATOR_PARAMS,
        face: Face::showing(Visual::Scope, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "transient_split",
        name: "Wavelyne Transient Split",
        what_it_is: "splits hits from tone, processes each apart",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: TRANSIENT_SPLIT_PARAMS,
        face: Face::showing(Visual::GainReduction, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "resynth",
        name: "Wavelyne Resynth",
        what_it_is: "rebuilds a sound from its tracked partials",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: RESYNTH_PARAMS,
        face: Face::wide(Visual::Spectrum, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "chain_morph",
        name: "Wavelyne Chain Morph",
        what_it_is: "morphs between two full effect chains",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Declared,
        params: &[],
        face: Face::PLAIN,
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "room",
        name: "Wavelyne Room",
        what_it_is: "reverb computed from a room you build",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: ROOM_PARAMS,
        face: Face::wide(Visual::Scope, 4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "noise_reduction",
        name: "Wavelyne Noise Reduction",
        what_it_is: "broadband noise removal profiled from your own timeline",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: NOISE_REDUCTION_PARAMS,
        face: Face::wide(Visual::Spectrum, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "saturator",
        name: "Wavelyne Saturator",
        what_it_is: "saturation where you choose the harmonics",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: SATURATOR_PARAMS,
        face: Face::wide(Visual::TransferCurve, 4),
        samples: crate::devices::SATURATOR_SAMPLES,
        audition: None,
    },
    DeviceSpec {
        type_id: "radio",
        name: "Wavelyne Radio",
        what_it_is: "shortwave transmission, fading and all",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: RADIO_PARAMS,
        face: Face::showing(Visual::Scope, 3),
        samples: &[],
        audition: None,
    },
    // ⛔⛔ **Device wave 1's low end** — Phase M8 (TASK-442, TASK-443): Freally Lowend's two
    // modules as Wavelyne's own, under the plain names the owner chose (2026-11-04). ⚠ Signature
    // devices: nothing else on the roster ducks by a kick's spectrum or keeps a reese's sub mono.
    DeviceSpec {
        type_id: "kick_carve",
        name: "Wavelyne Kick Carve",
        what_it_is: "sidechain spectral ducker: the bass cut only where and while the kick sounds",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: KICK_CARVE_PARAMS,
        face: Face::showing(Visual::GainReduction, 4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "bass_unison",
        name: "Wavelyne Bass Unison",
        what_it_is: "mono-safe reese maker: detuned rotating voices over a mono sub",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: BASS_UNISON_PARAMS,
        face: Face::showing(Visual::StereoField, 4),
        samples: &[],
        audition: None,
    },
    // ⛔⛔ **Device wave 2's dispersion delay** — Phase M9 (TASK-462): Freally Klaxon's LADDER and
    // its tape delay as one effect of Wavelyne's own, under the owner's plain name (2026-11-04).
    // ⚠ A signature device: nothing else on the roster smears a sound in time by frequency.
    DeviceSpec {
        type_id: "dispersion_delay",
        name: "Wavelyne Dispersion Delay",
        what_it_is: "dispersion and tape delay: up to 512 all-pass stages smear a hit into a laser zap, then echo it",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: DISPERSION_DELAY_PARAMS,
        face: Face::wide(Visual::StereoField, 6),
        samples: &[],
        audition: None,
    },
    // ⛔⛔ **The low-end pair** — Phase M11 (TASK-605–610), the first devices built under THE
    // FLAGSHIP STANDARD: two devices linked by one crossover (PRD FR-195–FR-197). ⚠ Signature
    // devices, as the waves' were: nothing on the roster generated a sub, and `Wavelyne Utility`
    // (Wavelyne Utility) is the utility while this is the band widener (TASK-600 (c) shares its algorithm).
    DeviceSpec {
        type_id: "sub",
        name: "Wavelyne Sub",
        what_it_is: "sub generator and bass enhancer: a sub that follows the bass's own pitch, an octave under a band, low end that reads on a phone",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: SUB_PARAMS,
        face: Face::wide(Visual::Spectrum, 6),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "width",
        name: "Wavelyne Width",
        what_it_is: "stereo widener and stereo imager: three bands made wider than the speakers, the mono sum untouched",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: WIDTH_PARAMS,
        face: Face::wide(Visual::StereoField, 4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "arpeggiator",
        name: "Wavelyne Arpeggiator",
        what_it_is: "arpeggiator with a step-sequenced pattern lane",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: ARPEGGIATOR_PARAMS,
        face: Face::compact(4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "chord_builder",
        name: "Wavelyne Chord Builder",
        what_it_is: "chord builder that stacks in the project key",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: CHORD_BUILDER_PARAMS,
        face: Face::compact(3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "scale",
        name: "Wavelyne Scale",
        what_it_is: "scale corrector sharing the piano roll's scale",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: SCALE_PARAMS,
        face: Face::compact(3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "velocity",
        name: "Wavelyne Velocity",
        what_it_is: "velocity shaper — scale, compress, curve, randomise",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: VELOCITY_PARAMS,
        face: Face::compact(3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "note_length",
        name: "Wavelyne Note Length",
        what_it_is: "note length device with legato and gate modes",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: NOTE_LENGTH_PARAMS,
        face: Face::compact(3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "randomizer",
        name: "Wavelyne Randomizer",
        what_it_is: "seeded randomiser over pitch, velocity and timing",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: RANDOMIZER_PARAMS,
        face: Face::compact(3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "note_echo",
        name: "Wavelyne Note Echo",
        what_it_is: "note delay and echo with decay",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: NOTE_ECHO_PARAMS,
        face: Face::compact(3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "humanizer",
        name: "Wavelyne Humanizer",
        what_it_is: "humaniser with real player timing distributions",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: HUMANIZER_PARAMS,
        face: Face::compact(3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "voice_leading",
        name: "Wavelyne Voice Leading",
        what_it_is: "voice leading between chords by part-writing rules",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: VOICE_LEADING_PARAMS,
        face: Face::compact(3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "range_avoid",
        name: "Wavelyne Range Avoid",
        what_it_is: "keeps a part clear of another track's register",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: RANGE_AVOID_PARAMS,
        face: Face::compact(3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "fill_builder",
        name: "Wavelyne Fill Builder",
        what_it_is: "builds a fill into the next section boundary",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: FILL_BUILDER_PARAMS,
        face: Face::compact(3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "groove_extract",
        name: "Wavelyne Groove Extract",
        what_it_is: "extracts groove from a played take, applies it",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: GROOVE_EXTRACT_PARAMS,
        face: Face::compact(3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "strummer",
        name: "Wavelyne Strummer",
        what_it_is: "strum and roll with real hand timing",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: STRUMMER_PARAMS,
        face: Face::compact(3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "auto_comp",
        name: "Wavelyne Auto Comp",
        what_it_is: "turns a held chord into an instrument's comping pattern",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: AUTO_COMP_PARAMS,
        face: Face::compact(3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "phrase_mutate",
        name: "Wavelyne Phrase Mutate",
        what_it_is: "mutates a phrase, re-rolls identically from seed",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: PHRASE_MUTATE_PARAMS,
        face: Face::compact(3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "mpe_shaper",
        name: "Wavelyne MPE Shaper",
        what_it_is: "MPE shaper for pressure, slide and glide",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: MPE_SHAPER_PARAMS,
        face: Face::compact(3),
        samples: &[],
        audition: None,
    },
    // ⛔⛔ **Device wave 1's groove and hand** — Phase M8 (TASK-446, TASK-448, TASK-449):
    // Freally Feel's named feels and Freally Playmaker's two stages as note devices, under the
    // owner's plain names.
    DeviceSpec {
        type_id: "groove",
        name: "Wavelyne Groove",
        what_it_is: "groove and feel: re-times drums into a named feel, blended and scaled",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: GROOVE_PARAMS,
        face: Face::wide(Visual::None, 4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "chord_trigger",
        name: "Wavelyne Chord Trigger",
        what_it_is: "one-finger chords: a key plays a voice-led chord with its bass",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: CHORD_TRIGGER_PARAMS,
        face: Face::wide(Visual::None, 4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "glide",
        name: "Wavelyne Glide",
        what_it_is: "slide for 808 bass lines: pitch-bend glides between notes by rule",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: GLIDE_PARAMS,
        face: Face::wide(Visual::None, 4),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "modelled_synth",
        name: "Wavelyne Modelled Synth",
        what_it_is: "front panel for the modelled synthesis engines",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: MODELLED_SYNTH_PARAMS,
        // ⛔ TASK-378: its envelopes, as the runtime that plays them runs them.
        face: Face::wide(Visual::Envelope, 4),
        samples: &[],
        // C3 on the Wavetable engine it opens on. ⚠ Four seconds because a
        // wavetable patch is still moving at two: the demonstration has to
        // outlast the filter envelope or it shows the attack and nothing else.
        audition: Some(Audition {
            note: 48,
            velocity: 100,
            hold_ms: 2200,
            tail_ms: 500,
        }),
    },
    DeviceSpec {
        type_id: "sampler",
        name: "Wavelyne Sampler",
        what_it_is: "fast one-shot and loop sampler for one sample",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: SAMPLER_PARAMS,
        face: Face::wide(Visual::None, 4),
        samples: ONE_SAMPLE,
        audition: None,
    },
    DeviceSpec {
        type_id: "multisampler",
        name: "Wavelyne Multisampler",
        what_it_is: "multisample instrument with key and velocity zones",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: MULTISAMPLER_PARAMS,
        face: Face::wide(Visual::None, 4),
        samples: MULTISAMPLER_SLOTS,
        audition: None,
    },
    DeviceSpec {
        // ⛔⛔ **THE DRUM MACHINE** — TASK-380: Freally Handscore's drum machine,
        // merged in place of the Pad Grid under the Pad Grid's `type_id` and
        // controls, so a project that saved one opens on this. See
        // `devices::drums`.
        type_id: "drum_machine",
        name: "Wavelyne Drum Machine",
        what_it_is: "sixteen-pad drum machine with its own layered kits",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: DRUM_MACHINE_PARAMS,
        face: Face::wide(Visual::None, 4),
        samples: DRUM_MACHINE_SLOTS,
        // ⚠ **It sounds with nothing loaded** — its kits are its own — so it
        // demonstrates itself, as the samplers cannot: C1 on Sub, the kick,
        // struck and let ring. ⚠ Two seconds, because Sub's kick is the 808's
        // character and rings for over one (`no_instrument_is_cut_off_while_it_
        // is_still_sounding` found 800 ms cut it off).
        audition: Some(Audition {
            note: 36,
            velocity: 112,
            hold_ms: 40,
            tail_ms: 1_960,
        }),
    },
    DeviceSpec {
        type_id: "drum_sampler",
        name: "Wavelyne Drum Sampler",
        what_it_is: "single-pad drum sampler with pitch, drive and envelopes",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: DRUM_SAMPLER_PARAMS,
        face: Face::showing(Visual::None, 4),
        samples: ONE_SAMPLE,
        audition: None,
    },
    DeviceSpec {
        type_id: "drums",
        name: "Wavelyne Drums",
        what_it_is: "modelled kick, snare, tom and clap voices",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: DRUMS_PARAMS,
        face: Face::showing(Visual::None, 4),
        samples: &[],
        // ⚠ C1 and hit hard, on the Kick model it opens on. The hold is 40 ms
        // because a kick is struck and released — what you are listening to is
        // all tail.
        audition: Some(Audition {
            note: 36,
            velocity: 112,
            hold_ms: 40,
            tail_ms: 760,
        }),
    },
    DeviceSpec {
        type_id: "cymbals",
        name: "Wavelyne Cymbals",
        what_it_is: "modelled hi-hat, cymbal and metallic clang voices",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: CYMBALS_PARAMS,
        face: Face::showing(Visual::None, 4),
        samples: &[],
        // ⚠ F#1 is where a closed hat sits on a GM map, and the Hi-Hat model is
        // what Wavelyne Cymbals opens on. Half a second is longer than the sound: the
        // point is to hear it stop cleanly.
        audition: Some(Audition {
            note: 42,
            velocity: 100,
            hold_ms: 30,
            tail_ms: 970,
        }),
    },
    DeviceSpec {
        type_id: "fm_percussion",
        name: "Wavelyne FM Percussion",
        what_it_is: "FM percussion voice for bells and metal hits",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: FM_PERCUSSION_PARAMS,
        face: Face::showing(Visual::None, 4),
        samples: &[],
        // ⚠ **Struck and let go, then left to ring for two and a half seconds.**
        // An FM bell's whole character is its inharmonic decay, and holding the
        // key down would demonstrate none of it.
        audition: Some(Audition {
            note: 60,
            velocity: 104,
            hold_ms: 60,
            tail_ms: 840,
        }),
    },
    DeviceSpec {
        type_id: "instrument_rack",
        name: "Wavelyne Instrument Rack",
        what_it_is: "layer, split and macro-map instruments in one rack",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: INSTRUMENT_RACK_PARAMS,
        face: Face::wide(Visual::None, 4),
        samples: &[],
        // C3, held. ⚠ Only chain one sounds at the defaults — the other seven
        // open with an empty zone — so this demonstrates one engine, which is
        // honest: the rack is what the producer builds, not what it ships as.
        audition: Some(Audition {
            note: 48,
            velocity: 100,
            hold_ms: 2200,
            tail_ms: 500,
        }),
    },
    DeviceSpec {
        type_id: "hardware",
        name: "Wavelyne Hardware",
        what_it_is: "plays external hardware over MIDI, latency aligned",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Declared,
        params: &[],
        face: Face::compact(3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "track_replay",
        name: "Wavelyne Track Replay",
        what_it_is: "plays back what this track just played",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Declared,
        params: &[],
        face: Face::showing(Visual::None, 3),
        samples: &[],
        audition: None,
    },
    DeviceSpec {
        type_id: "granular_player",
        name: "Wavelyne Granular Player",
        what_it_is: "granular player fed by any timeline clip",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: GRANULAR_PLAYER_PARAMS,
        face: Face::wide(Visual::None, 4),
        samples: GRANULAR_PLAYER_SLOT,
        audition: None,
    },
    DeviceSpec {
        type_id: "section_player",
        name: "Wavelyne Section Player",
        what_it_is: "turns one part into a section of players",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: SECTION_PLAYER_PARAMS,
        face: Face::wide(Visual::None, 4),
        samples: &[],
        // ⛔ **The longest in the table, and it has to be.** A section of
        // players IS the timing, tuning and level spread between them, and
        // that spread is not audible in a short note — a one-second one-shot
        // of twelve players sounds like one slightly wide player.
        audition: Some(Audition {
            note: 48,
            velocity: 96,
            hold_ms: 2500,
            tail_ms: 700,
        }),
    },
    DeviceSpec {
        type_id: "folder_kit",
        name: "Wavelyne Folder Kit",
        what_it_is: "builds a drum kit from your own folders",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Declared,
        params: &[],
        face: Face::wide(Visual::None, 4),
        samples: &[],
        audition: None,
    },
    // ⛔ **Wavelyne Groove's own kit** — TASK-446: twelve synthesized lanes (no sample), and
    // its own patterns played in a feel.
    DeviceSpec {
        type_id: "groove_kit",
        name: "Wavelyne Groove Kit",
        what_it_is: "twelve-lane synthesized drum kit that plays its patterns in a named feel",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: GROOVE_KIT_PARAMS,
        face: Face::showing(Visual::None, 4),
        samples: &[],
        // ⚠ The snare: what a feel moves first, and a sound with a body and a tail.
        audition: Some(Audition {
            note: 38,
            velocity: 104,
            hold_ms: 60,
            tail_ms: 640,
        }),
    },
    // ⛔⛔ **Device wave 2's grain layers** — Phase M9 (TASK-464–466): Freally Stratum's granular
    // column as Wavelyne's own instrument, under the owner's plain name. ⚠ Silent until a
    // factory preset or a file is on a layer, as a sampler is — so no audition.
    DeviceSpec {
        type_id: "grain_layers",
        name: "Wavelyne Grain Layers",
        what_it_is: "granular sampler that stacks your samples as rock layers and reads them with a drill",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: crate::devices::grain_layers::controls::PARAMS,
        face: Face::wide(Visual::None, 3),
        samples: crate::devices::grain_layers::controls::SAMPLE_SLOTS,
        audition: None,
    },
    // ⛔⛔ **Device wave 2's storm** — Phase M9 (TASK-467–469): Freally Downpour's procedural
    // weather as Wavelyne's own instrument, under the owner's plain name. ⚠ No sample: every drop,
    // bubble, crack and gust is synthesized from its physics, on the storm map it keeps as its own
    // data.
    DeviceSpec {
        type_id: "storm",
        name: "Wavelyne Storm",
        what_it_is: "procedural rain, thunder and wind from their physics, drawn on a storm map",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: STORM_PARAMS,
        face: Face::wide(Visual::None, 4),
        samples: &[],
        // ⚠ A weather key held: the rain and wind come in, one drop falls at E4's pitch, and the
        // storm goes out over its Release.
        audition: Some(Audition {
            note: 64,
            velocity: 100,
            hold_ms: 2_400,
            tail_ms: 1_100,
        }),
    },
    // ⛔⛔ **Device wave 2's siren** — Phase M9 (TASK-461, TASK-463): Freally Klaxon's siren as
    // Wavelyne's own instrument, under the owner's plain name (2026-11-04).
    DeviceSpec {
        type_id: "siren",
        name: "Wavelyne Siren",
        what_it_is: "siren and alarm synth: police wail, air-raid, two-tone and dub sirens on a spinning rotor",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: SIREN_PARAMS,
        face: Face::wide(Visual::Spectrum, 6),
        samples: &[],
        // ⚠ A police wail held two seconds: the rotor spins up under it, and falls when it is let go.
        audition: Some(Audition {
            note: 72,
            velocity: 100,
            hold_ms: 2_000,
            tail_ms: 1_000,
        }),
    },
    // ⛔⛔ **The flagship synth** — Phase M14 (TASK-661, TASK-662, TASK-667): Wavelyne's own
    // wavetable engine (`wavelyne_wavetable`), hosted by `devices::wavetable`. Its controls are the
    // engine's, in blocks a builder each (`wavelyne_wavetable::params`); its three slots each take
    // an oscillator's own table file.
    DeviceSpec {
        type_id: "wavetable",
        name: "Wavelyne Wavetable",
        what_it_is: "wavetable synth that is also a sampler, a granular synth and a spectral synth, with supersaw unison, warps and deep modulation",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: crate::devices::wavetable::params::PARAMS,
        face: Face::wide(Visual::Spectrum, 9),
        samples: crate::devices::wavetable::SAMPLE_SLOTS,
        // ⚠ A saw an octave below middle C held two seconds, its release heard.
        audition: Some(Audition {
            note: 48,
            velocity: 100,
            hold_ms: 2_000,
            tail_ms: 600,
        }),
    },
    // ⛔⛔ **Wavelyne Resonance** — Phase M12 (TASK-631, TASK-632): a new core effect under THE
    // FLAGSHIP STANDARD, one device in two modes (TASK-620's answer). ⚠ Appended at the end, not
    // among the core effects, so the M12 builders' merges never touch one another's rows.
    DeviceSpec {
        type_id: "resonance",
        name: "Wavelyne Resonance",
        what_it_is: "resonance suppressor and tonal balance: harshness and ringing cut only while they ring, masked detail unmasked by a model of hearing",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: RESONANCE_PARAMS,
        face: Face::wide(Visual::Spectrum, 6),
        samples: &[],
        audition: None,
    },
    // ⛔⛔ **Wavelyne Voice Changer** — Phase M13 (TASK-650, FR-220): a voice's pitch and formants
    // moved apart in real time, snapped to a scale, or held on one note that MIDI can play; drive,
    // mix and a low-latency mode. ⛔ On M6's pitch engine (TASK-412's YIN and TD-PSOLA), given its
    // live path (`wavelyne_studio::pitch::live`) — never a second engine. A core effect: nothing
    // on the roster moved a voice's pitch and formants apart in real time (`Wavelyne Harmony`
    // adds harmony voices on the same TD-PSOLA since 2026-12-07; `Wavelyne Pitch Delay` pitches
    // echoes).
    DeviceSpec {
        type_id: "voice_changer",
        name: "Wavelyne Voice Changer",
        what_it_is: "voice changer: pitch and formant shifted apart in real time, snapped to a scale for the hard-tuned sound, a monotone robot voice played by MIDI notes, drive and mix",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: VOICE_CHANGER_PARAMS,
        face: Face::showing(Visual::Spectrum, 4),
        samples: &[],
        audition: None,
    },
    // ⛔⛔ **The echo reverb** — Phase M13 (TASK-651, § F-43): a feedback network of long lines
    // on the crate's one `fdn`, its twenty-two modes wirings of it, shimmer in its loop on the
    // crate's one shifter, and a freeze that holds. A core effect, appended rather than sorted
    // in, so no saved project's roster order moves.
    DeviceSpec {
        type_id: "echo_reverb",
        name: "Wavelyne Echo Reverb",
        what_it_is: "echo reverb for infinite reverb, shimmer and space: huge echoes that turn into endless clouds, frozen tails and octave shimmers from one network of long delays",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: ECHO_REVERB_PARAMS,
        face: Face::wide(Visual::Scope, 6),
        samples: &[],
        audition: None,
    },
    // ⛔⛔ **The drawn-curve shaper** — Phase M13 (TASK-649): eleven shapers in a chain, each a
    // curve played in time (`devices::shaper`). ⚠ Its controls are its own table, in blocks a
    // shaper each (`devices::shaper::controls`); its one slot takes the noise shaper's own file.
    DeviceSpec {
        type_id: "shaper",
        name: "Wavelyne Shaper",
        what_it_is: "volume shaper, sidechain pump and trance gate: drawn curves move volume, pan, filter, width, time (half time, stutter, reverse, tape stop), noise, crush, drive, pitch, comb and reverb in time",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: crate::devices::shaper::controls::PARAMS,
        face: Face::wide(Visual::Scope, 4),
        samples: crate::devices::shaper::SAMPLE_SLOTS,
        audition: None,
    },
];

/// The roster size § 1 of `build-stock-plugins-prompts.md` states in public.
///
/// ⛔ Against Live 12.4.3 Suite's comparable 80. The gap is entirely Live's
/// legacy shelf — see that file's § 1, which is the only place the comparison
/// is written down.
///
/// ▶ 75 → 76 on 2026-10-30: the Wavelyne Guitar Amp, Freally Handscore's amp, merged in
/// Phase M3 (TASK-379).
///
/// ▶ 76 → 77 on 2026-10-31: the Wavelyne Granular Wash, Freally Handscore's Granular
/// knob, merged in Phase M3 (TASK-378).
///
/// ▶ 77 → 79 on 2026-11-04: Wavelyne Doubler and Wavelyne Ducker, Freally
/// Handscore's studio's doubler and ducker, made devices in Phase M6 (TASK-415,
/// TASK-416).
///
/// ▶ 79 → 85 on 2026-11-04: device wave 1 (Phase M8) — Wavelyne Kick Carve,
/// Bass Unison, Groove, Groove Kit, Chord Trigger and Glide (TASK-442–449).
///
/// ▶ 85 → 86 on 2026-11-04: Wavelyne Storm, device wave 2 (Phase M9, TASK-467–469).
///
/// ▶ +2 on 2026-11-04: Wavelyne Siren and Wavelyne Dispersion Delay, device wave 2 (Phase M9,
/// TASK-461–463).
///
/// ▶ +1 on 2026-11-04: Wavelyne Grain Layers, device wave 2 (Phase M9, TASK-464–466).
///
/// ▶ 89 → 91 on 2026-11-12: Wavelyne Sub and Wavelyne Width, the low-end pair (Phase M11,
/// TASK-605–610) — the first devices built under THE FLAGSHIP STANDARD.
///
/// ▶ +1 on 2026-11-12: Wavelyne Wavetable, the flagship synth (Phase M14, TASK-661).
///
/// ▶ +1 in Phase M12: Wavelyne Resonance (TASK-631, TASK-632), a core effect.
///
/// ▶ +1 on 2026-11-12: Wavelyne Voice Changer, a core effect (Phase M13, TASK-650).
///
/// ▶ +1 on 2026-11-12: Wavelyne Echo Reverb, a core effect (Phase M13, TASK-651).
///
/// ▶ +1 on 2026-11-12: Wavelyne Shaper, the drawn-curve shaper (Phase M13, TASK-649).
///
/// ▶ +1 on 2026-12-06: Wavelyne Tune, Freally Takelight's tuner remade as a core effect (TASK-1340.8).
pub const ROSTER_SIZE: usize = 97;

/// ⛔⛔ **THE DEVICES WITH A SIDE-CHAIN INPUT** — TASK-416.
///
/// ⚠ Read where no device is built: the render graph deciding whether to route
/// a track's key to a slot, and the rack card deciding whether to offer
/// *Sidechain from*. ⛔ Pinned to each device's own
/// [`StockDevice::takes_key`] by `takes_key_agrees_with_every_device`, so a
/// keyed device added without its line here is a red gate rather than a ducker
/// that never hears its key.
///
/// ⚠ `compressor` and `bus_compressor` since TASK-622 and TASK-623: each listens to a key when
/// its Trigger says so. `resonance` since TASK-631: its key drives detection. `eq` since
/// TASK-621: its dynamic and spectral bands may listen to a key. `limiter` since TASK-624: an
/// outside key triggers it (stem mastering). `multiband` (a key per band) and `de_esser` since
/// TASK-625 and TASK-626. `gate` and `smart_gate` since TASK-627: opened by a key. `filter` since
/// TASK-645: its follower and trigger can hear a side chain. `shaper` since TASK-649: its
/// transient detector and its followers may listen to the side chain — a curve restarted by
/// another track's hits, never a gain computed from its level. `channel_strip` since TASK-629: its
/// dynamics may hear a key. `saturator` since TASK-641: its envelopes and followers can follow
/// the side chain. `guitar_amp` since TASK-648: its pedals' compressor and wah may follow it.
const KEYED: &[&str] = &[
    "eq",
    "ducker",
    "kick_carve",
    "compressor",
    "bus_compressor",
    "resonance",
    "limiter",
    "multiband",
    "de_esser",
    "gate",
    "smart_gate",
    "filter",
    "shaper",
    "channel_strip",
    "saturator",
    "guitar_amp",
];

/// ⛔ **Whether the device `type_id` names has a side-chain input** — answered
/// from the roster, without building one. See [`KEYED`].
#[must_use]
pub fn takes_key(type_id: &str) -> bool {
    KEYED.contains(&type_id)
}

/// ⛔⛔ **THE INSTRUMENTS THAT TAKE A NOTE'S OWN EXPRESSION** — TASK-437T, the roll's per-note
/// Mod X and Mod Y. ⚠ Read where no device is built — the arrangement's scheduler choosing,
/// per track, between a note's own timbre and pressure and the channel's mod wheel and
/// pressure — and pinned to each device's [`StockDevice::note_axes`] by
/// `note_axes_agree_with_every_device`. Grain Layers moves a voice's slide and pressure;
/// Siren a voice's pressure (it has no timbre to move).
const NOTE_AXES: &[(&str, crate::device::NoteAxes)] = &[
    (
        "grain_layers",
        crate::device::NoteAxes {
            timbre: true,
            pressure: true,
        },
    ),
    (
        "siren",
        crate::device::NoteAxes {
            timbre: false,
            pressure: true,
        },
    ),
    // ⛔ Wavelyne Wavetable: a note's own timbre and pressure are its voice's MPE sources.
    (
        "wavetable",
        crate::device::NoteAxes {
            timbre: true,
            pressure: true,
        },
    ),
];

/// ⛔ **Which of a note's own expressions the device `type_id` names takes per note** —
/// answered from the roster, without building one. See [`NOTE_AXES`].
#[must_use]
pub fn note_axes(type_id: &str) -> crate::device::NoteAxes {
    NOTE_AXES
        .iter()
        .find(|(id, _)| *id == type_id)
        .map_or(crate::device::NoteAxes::NONE, |(_, axes)| *axes)
}

/// ⛔⛔ **DEFAULTS THAT MOVED AFTER A RELEASE** — `(type_id, control id, what the device did before)`.
///
/// A project writes the controls its build knew, so a list saved before a control was appended
/// stops short of it, and the control takes its value from here. An appended control's default
/// is what the device did before it existed, so for every other control that is simply its
/// default; a row here is one whose default moved after it was released. There the old value
/// stands, so an old project still sounds as it did, while a new device (whose list is written
/// whole, `plugins::device_from`) starts at today's default.
///
/// - Wavelyne Saturator's Oversampling: 4× since 2026-11-15 (the owner: *"4× default +
///   exception"*); the device before the bands ran at 8×.
pub const MOVED_DEFAULTS: &[(&str, &str, f64)] = &[("saturator", "oversample", 3.0)];

/// ⛔ **What control `index` of `spec` holds when a stored list stops before it** — the old value
/// for a [`MOVED_DEFAULTS`] row, else `None` (its default). Allocates nothing: the audio thread
/// reads it.
#[must_use]
pub fn moved_default(spec: &DeviceSpec, index: usize) -> Option<f64> {
    let id = spec.params.get(index)?.id;
    MOVED_DEFAULTS
        .iter()
        .find(|(type_id, control, _)| *type_id == spec.type_id && *control == id)
        .map(|(_, _, before)| *before)
}

/// The device with this `type_id`, or `None`.
///
/// ⚠ A `.wavelyne` file naming a device this build does not have is ordinary — a
/// project from a later version, or a device that was cut — and it becomes the
/// missing-device placeholder rather than a refused file.
#[must_use]
pub fn find(type_id: &str) -> Option<&'static DeviceSpec> {
    ALL.iter().find(|spec| spec.type_id == type_id)
}

/// ⛔ **The id a renamed stock device has now, for the id it was saved under** —
/// the 2026-11-12 rename ([`crate::renamed`]). `None` for an id that was never
/// renamed.
#[must_use]
pub fn renamed_type_id(old: &str) -> Option<&'static str> {
    crate::renamed::renamed_type_id(old)
}

/// ⛔ **The id to look `id` up by**: its new name when it was renamed, itself
/// otherwise. ⚠ For a reader taking an id from outside the running app — a file,
/// a pasted line, a peer — never for [`find`] itself, which knows only today's ids.
#[must_use]
pub fn canonical_type_id(id: &str) -> &str {
    crate::renamed::canonical_type_id(id)
}

/// ⛔ **How many devices actually make a sound.**
///
/// This is the number that goes in the README, the CHANGELOG and the docs site.
/// [`ROSTER_SIZE`] is the roster; this is the build.
#[must_use]
pub fn implemented_count() -> usize {
    ALL.iter()
        .filter(|spec| spec.status == Status::Built)
        .count()
}

/// Every device in a category.
pub fn in_category(category: Category) -> impl Iterator<Item = &'static DeviceSpec> {
    ALL.iter().filter(move |spec| spec.category == category)
}

/// ⛔ **THE ONE DOOR TO A STOCK DEVICE.**
///
/// ▶ **`one_door_to_a_stock_device.rs` asserts this function is the only place
/// a `Box<dyn StockDevice>` is constructed outside its own module**, for the
/// reason Phase Gate 6 wrote down: a second construction site is a second place
/// that can forget to write the latency back, and plugin-delay compensation
/// silently not happening is this project's most repeated defect.
///
/// ⚠ `None` for a [`Status::Declared`] device and for a name this build does
/// not know. Both are shown as a named placeholder that keeps its position and
/// its state, exactly as a missing plugin is.
/// ⛔⛔ **WOULD [`build`] ANSWER `Some` FOR THIS ID — WITHOUT BUILDING ONE.**
///
/// ▶ **Owner, 2026-09-10:** *"i would like the additions of instruments to be as
/// close to instantaneous as possible."*
///
/// ⛔ **This exists because `is_rendered` asked the question with
/// `build(..).is_some()`.** That constructs the whole instrument — for a factory
/// id, an `Wavelyne Modelled Synth` with its patch, primed across all 32 voices — reads whether
/// the `Option` is `Some`, and drops it. ⚠ Measured in the shipped 0.5.5 build:
/// **1,143 ms**, inside `Projection::apply`, which runs on **every
/// reprojection** — so every edit and every polling command paid it. That is the
/// freeze the owner reported as *"it freezes for a few seconds when you switch
/// between them"*.
///
/// ⛔ **It mirrors [`build`]'s decision and must keep mirroring it.** The two
/// answers are pinned together by `is_buildable_agrees_with_build` below — if
/// `build` grows a third case, that gate goes red rather than this quietly
/// disagreeing. ⚠ A cheap answer that is *wrong* would drop a real device out of
/// the render graph and make the track silent, which is far worse than slow.
#[must_use]
pub fn is_buildable(type_id: &str) -> bool {
    // ⚠ Same order as `build`: the factory library first, then the roster.
    if crate::secretarium::find(type_id).is_some() {
        return find("modelled_synth").is_some_and(|spec| spec.status == Status::Built);
    }
    find(type_id).is_some_and(|spec| spec.status == Status::Built)
}

/// ⛔ **Constructs a stock device, or answers `None` because this build does not
/// have one.**
///
/// ⚠ **The expensive half of the pair above.** [`is_buildable`] answers the
/// *same question* from the spec table in nanoseconds; this one allocates,
/// primes and returns a live instance, and it is what the render graph needs
/// when a device is actually going to process audio. ⛔ Asking this in order to
/// throw the answer away was the **1,143 ms** on every reprojection that
/// [`is_buildable`] exists to remove — so a caller that only wants to know
/// *whether* a device exists must use that one.
///
/// ⛔ The two decisions are pinned together by `is_buildable_agrees_with_build`.
/// A third case here without one there fails that gate rather than silently
/// dropping a device out of the graph.
#[must_use]
pub fn build(type_id: &str, sample_rate: f64, max_block: usize) -> Option<Box<dyn StockDevice>> {
    // ⛔⛔ **THE FACTORY LIBRARY'S 248, BY THEIR OWN IDS.**
    //
    // ▶ `factory.cello` is `Cello`. They are not `ALL` entries — 248 more specs
    // would put 248 more devices through a gate suite that builds each one at
    // four block sizes, for devices that differ only by the patch they load. ⚠
    // They share `Wavelyne Modelled Synth`'s controls, because that is exactly what they are:
    // the same imported engine with an authored patch installed.
    //
    // ⛔ **And every other preset of theirs** — TASK-361I. `factory.cello@3.5.0.0`
    // finds a row whose preset is that genre, variation, articulation and tone,
    // and `patch_for` builds it: the same branch, the same one door, so
    // `is_buildable` mirrors it with no case of its own.
    if let Some(instrument) = crate::secretarium::find(type_id) {
        let spec = find("modelled_synth")?;
        let mut device = Box::new(crate::devices::instrument::ModelledSynth::factory(
            spec,
            crate::secretarium::patch_for(instrument),
        )) as Box<dyn StockDevice>;
        device.prepare(sample_rate, max_block);
        return Some(device);
    }
    let spec = find(type_id)?;
    if spec.status != Status::Built {
        return None;
    }
    let mut device = crate::devices::construct(spec)?;
    device.prepare(sample_rate, max_block);
    Some(device)
}

/// ⛔⛔ **WHY CONTROL `index` OF A `type_id` SET TO `values` DOES NOTHING — WITHOUT BUILDING IT**
/// (the owner's rule: no control may be dead). The answer its built device gives
/// ([`StockDevice::idle`](crate::device::StockDevice::idle)), for a rack card, which is never
/// built: a rack of twelve would pay twelve builds on every refresh. `None` while it is heard,
/// for a device that reports nothing, and for a `type_id` the roster does not have.
#[must_use]
pub fn idle(type_id: &str, values: &[f64], index: usize) -> Option<crate::device::Idle> {
    let spec = find(type_id)?;
    let mut params = crate::devices::Params::new(spec);
    for (at, value) in values.iter().enumerate() {
        params.set(at, *value);
    }
    crate::devices::idle(type_id, &params, index)
}

/// ⛔⛔ **[`build`], with the saved controls applied and SETTLED before a sample
/// is heard** — CRD16.
///
/// ▶ **The door a caller with saved values should use.** [`build`] prepares a
/// device at its defaults, and a caller that then applies the saved values
/// through `set_param` gets a device that GLIDES from the defaults to them over
/// its first blocks — a +12 dB makeup that comes back twelve decibels low,
/// a mix that fades in, every time the graph is rebuilt. This applies
/// `params` — `(index, value)` pairs, as `set_param` takes them — and then
/// asks the device to [`StockDevice::settle`], so every smoothed control
/// starts where its control is.
///
/// ⚠ Off the audio thread, like [`build`]: it allocates, and `set_param`
/// may too (an instrument loading an engine).
#[must_use]
pub fn build_with(
    type_id: &str,
    params: &[(usize, f64)],
    sample_rate: f64,
    max_block: usize,
) -> Option<Box<dyn StockDevice>> {
    let mut device = build(type_id, sample_rate, max_block)?;
    for (index, value) in params {
        device.set_param(*index, *value);
    }
    device.settle();
    Some(device)
}

#[cfg(test)]
mod face_tests {
    use super::ALL;
    use crate::face::{Face, Visual, Width};
    use std::collections::BTreeSet;

    /// ⛔⛔ **THE OWNER'S RULE, AS A GATE** — TASK-101.
    ///
    /// ▶ *"You cannot have the same type of UI card for every Audio Effect/MIDI
    /// effect, like the Limiter has to have it's own, the stock EQ has to have
    /// it's own."* ⚠ A `Face` field that every device filled in the same way
    /// would satisfy the compiler and fail the requirement — which is exactly
    /// how this project has shipped a feature that existed and did nothing.
    #[test]
    fn the_roster_does_not_wear_one_face() {
        let visuals: BTreeSet<Visual> = ALL.iter().map(|spec| spec.face.visual).collect();
        assert!(
            visuals.len() >= 5,
            "seventy-five devices declared only {} distinct visuals",
            visuals.len()
        );
        let widths: BTreeSet<Width> = ALL.iter().map(|spec| spec.face.width).collect();
        assert_eq!(widths.len(), 3, "every width should be in use");
    }

    /// ⛔⛔ **A LIMITER DOES NOT LOOK LIKE AN EQ**, which is the sentence the
    /// owner actually wrote.
    #[test]
    fn the_eq_draws_a_curve_and_the_limiter_draws_what_it_is_taking_off() {
        let face = |type_id: &str| -> Face {
            ALL.iter()
                .find(|spec| spec.type_id == type_id)
                .map(|spec| spec.face)
                .unwrap_or(Face::PLAIN)
        };
        assert_eq!(face("eq").visual, Visual::EqCurve);
        assert_eq!(face("limiter").visual, Visual::GainReduction);
        assert_ne!(
            face("eq").visual,
            face("limiter").visual,
            "the EQ and the limiter drew the same face"
        );
        // ⚠ And a saturator is neither of those two.
        assert_eq!(face("tube_saturator").visual, Visual::TransferCurve);
    }

    /// ⛔ **A HEADLINE THAT DOES NOT FIT IS A CARD DRAWING NOTHING.**
    ///
    /// ⚠ The card renders the first `headline` controls; a device that claimed
    /// more than it has would draw blanks, and one that claimed zero would draw
    /// a card with no controls at all. ▶ This is the invariant that makes
    /// seventy-five hand-written declarations safe.
    #[test]
    fn every_device_declares_a_face_that_fits_its_controls() {
        for spec in ALL {
            let headline = usize::from(spec.face.headline);
            if spec.params.is_empty() {
                // ⚠ A `Declared` device carries no controls at all — see
                // `Status::Declared`. Its headline is moot rather than wrong.
                continue;
            }
            assert!(
                headline >= 1,
                "{} declares no headline controls",
                spec.type_id
            );
            assert!(
                headline <= spec.params.len(),
                "{} declares {headline} headline controls and has {}",
                spec.type_id,
                spec.params.len()
            );
        }
    }

    /// ⛔ **A VISUAL IS FED BY A MEASUREMENT, OR IT IS AN ANIMATION.**
    ///
    /// ▶ § 3.5: *"these are measurements, not decorations, and the difference
    /// is the whole section."* ⚠ A note device measures nothing an audio picture
    /// could be drawn from, so one that declared a curve would be drawing a
    /// picture of nothing.
    #[test]
    fn a_note_device_does_not_claim_an_audio_picture() {
        for spec in ALL {
            if spec.domain == crate::device::Domain::Note {
                assert_eq!(
                    spec.face.visual,
                    Visual::None,
                    "{} is a note device and declared a {:?}",
                    spec.type_id,
                    spec.face.visual
                );
            }
        }
    }
}

#[cfg(test)]
mod buildable {
    //! ⛔⛔ **THE CHEAP ANSWER MUST MATCH THE EXPENSIVE ONE, FOR EVERY ID.**
    //!
    //! ▶ [`super::is_buildable`] exists so that asking *"does this build have
    //! this device?"* stops costing 1,143 ms. ⚠ It answers by reading the spec
    //! table; [`super::build`] answers by actually constructing the device. Two
    //! functions deciding one thing is this project's most repeated defect, and
    //! the only thing that makes it safe is a gate that asks both.
    //!
    //! ⛔ **A wrong `false` is silence.** `is_rendered` uses this to decide
    //! whether the render graph runs a device; answer `false` for a device that
    //! does exist and the graph skips it, the strip counts its latency as a
    //! placeholder, and the producer hears a track without their instrument.

    use super::{build, is_buildable, ALL};

    /// ⚠ The whole roster, built for real, against the lookup.
    #[test]
    fn is_buildable_agrees_with_build() {
        for spec in ALL {
            assert_eq!(
                is_buildable(spec.type_id),
                build(spec.type_id, 48_000.0, 512).is_some(),
                "is_buildable and build disagree about {}",
                spec.type_id
            );
        }
    }

    /// ⛔ **And about the factory library**, which `build` resolves down a
    /// different branch — through `secretarium::find` onto `modelled_synth`. ⚠ A
    /// handful rather than all 248: each one constructs a primed synth, and a
    /// gate that takes six minutes is a gate that gets skipped. The branch is
    /// what is under test, not each patch.
    #[test]
    fn is_buildable_agrees_with_build_for_the_factory_library() {
        for instrument in crate::secretarium::all().iter().take(6) {
            let id = instrument.id.as_str();
            assert_eq!(
                is_buildable(id),
                build(id, 48_000.0, 512).is_some(),
                "is_buildable and build disagree about the factory instrument {id}"
            );
        }
    }

    /// ⛔⛔ **EVERY FACTORY INSTRUMENT HAS CRUCIBLE'S LATENCY.**
    ///
    /// ▶ `wavelyne_app::plugins::latency_of_stock` gives all 248 of them one
    /// cache slot, on the grounds that they ARE an `Wavelyne Modelled Synth` with a patch
    /// installed. ⚠ This is the evidence for that, and the alarm if it stops
    /// being true: a patch that one day adds lookahead would make the shared
    /// answer wrong, and a wrong latency is a track that drifts against every
    /// other one — silent, gradual, and very hard to trace back to here.
    #[test]
    fn every_factory_instrument_has_crucibles_latency() {
        let modelled_synth = build("modelled_synth", 48_000.0, 512)
            .map(|device| device.latency_samples())
            .expect("crucible builds");
        // ⚠ A sample rather than all 248: each one primes 32 voices, and a gate
        // that takes six minutes is a gate somebody switches off. The claim is
        // about the shared engine, not about each patch.
        for instrument in crate::secretarium::all().iter().take(12) {
            let id = instrument.id.as_str();
            let mine = build(id, 48_000.0, 512)
                .map(|device| device.latency_samples())
                .expect("a factory instrument builds");
            assert_eq!(
                mine, modelled_synth,
                "{id} does not have crucible's latency, so the shared cache slot in                  wavelyne_app::plugins::latency_of_stock is now wrong"
            );
        }
    }

    /// ⛔ **And about a variant of one** — TASK-361I — which resolves through
    /// the same `secretarium::find`, so the two must agree on the ids it
    /// refuses as much as on the ones it takes. ⚠ Two real variants, each a
    /// primed synth; the refused ones build nothing.
    #[test]
    fn is_buildable_agrees_with_build_for_a_variant() {
        for id in [
            "factory.cello@3.5.0.0",
            "factory.cello@0.0.6.0",
            "factory.cello@0.0.0.0",
            "factory.cello@3.24.0.0",
            "factory.there-is-no-such-device@1.0.0.0",
        ] {
            assert_eq!(
                is_buildable(id),
                build(id, 48_000.0, 512).is_some(),
                "is_buildable and build disagree about the variant {id}"
            );
        }
        assert!(is_buildable("factory.cello@3.5.0.0"));
        assert!(
            !is_buildable("factory.cello@0.0.0.0"),
            "⛔ the signature's second spelling is a device"
        );
    }

    /// ⛔⛔ **THE ROSTER'S ANSWER ABOUT A SIDE-CHAIN INPUT IS EACH DEVICE'S OWN**
    /// — TASK-416. A wrong `false` is a ducker the graph never keys; a wrong
    /// `true` is a picker on a card whose device cannot hear the key.
    #[test]
    fn takes_key_agrees_with_every_device() {
        let mut keyed = Vec::new();
        for spec in ALL {
            let Some(device) = build(spec.type_id, 48_000.0, 512) else {
                assert!(
                    !super::takes_key(spec.type_id),
                    "{} is keyed and builds nothing",
                    spec.type_id
                );
                continue;
            };
            assert_eq!(
                super::takes_key(spec.type_id),
                device.takes_key(),
                "the roster and {} disagree about its side-chain input",
                spec.type_id
            );
            if device.takes_key() {
                keyed.push(spec.type_id);
            }
        }
        // ⚠ The presence half: a roster where nothing took a key would pass the
        // loop above with both answers `false`.
        // ⚠ The two compressors since TASK-622 and TASK-623.
        // ▶ + Wavelyne Resonance (TASK-631, TASK-632): its key drives detection.
        // ▶ + Wavelyne EQ (TASK-621): its dynamic and spectral bands' key.
        // ▶ + Wavelyne Limiter (TASK-624): an outside key triggers it (stem mastering).
        // ▶ + Wavelyne Multiband (a key per band) and Wavelyne De-Esser (TASK-625, TASK-626).
        // ▶ + Wavelyne Gate and Wavelyne Smart Gate (TASK-627): opened by a key.
        // ▶ + Wavelyne Filter (TASK-645): its follower and trigger can hear a side chain.
        // ▶ + Wavelyne Shaper (TASK-649): its detector and followers may hear a side chain.
        // ▶ + Wavelyne Channel Strip (TASK-629): its dynamics may hear a key.
        // ▶ + Wavelyne Saturator (TASK-641): its envelopes and followers hear the side chain.
        // ▶ + Wavelyne Guitar Amp (TASK-648): its pedals' compressor and wah may follow a key.
        assert_eq!(
            keyed,
            [
                "eq",
                "channel_strip",
                "compressor",
                "bus_compressor",
                "multiband",
                "gate",
                "ducker",
                "limiter",
                "de_esser",
                "guitar_amp",
                "filter",
                "smart_gate",
                "saturator",
                "kick_carve",
                "resonance",
                "shaper"
            ]
        );
        assert!(!super::takes_key("not-a-device"));
    }

    /// ⛔ TASK-437T: the roster's per-note expression table is each device's own answer.
    #[test]
    fn note_axes_agree_with_every_device() {
        let mut expressive = Vec::new();
        for spec in ALL {
            let Some(device) = build(spec.type_id, 48_000.0, 512) else {
                assert_eq!(
                    super::note_axes(spec.type_id),
                    crate::device::NoteAxes::NONE,
                    "{} takes per-note expression and builds nothing",
                    spec.type_id
                );
                continue;
            };
            assert_eq!(
                super::note_axes(spec.type_id),
                device.note_axes(),
                "the roster and {} disagree about its per-note expression",
                spec.type_id
            );
            if device.note_axes() != crate::device::NoteAxes::NONE {
                expressive.push(spec.type_id);
            }
        }
        // ⚠ The presence half.
        assert_eq!(expressive, ["grain_layers", "siren", "wavetable"]);
        assert_eq!(
            super::note_axes("not-a-device"),
            crate::device::NoteAxes::NONE
        );
    }

    /// ⛔ **The negative control.** Without this, an `is_buildable` that simply
    /// returned `true` would pass both gates above.
    #[test]
    fn a_name_this_build_does_not_have_is_not_buildable() {
        assert!(!is_buildable("factory.there-is-no-such-device"));
        assert!(!is_buildable(""));
        assert!(build("factory.there-is-no-such-device", 48_000.0, 512).is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn the_roster_is_the_size_the_spec_states_in_public() {
        // ⛔ GATE 11. The count in § 1 of `build-stock-plugins-prompts.md` is a
        // claim made to producers, so it is asserted against the code rather
        // than restated in a README that would drift.
        assert_eq!(ALL.len(), ROSTER_SIZE);
    }

    #[test]
    fn the_four_categories_add_up_the_way_the_table_counts_them() {
        // ▶ 28 → 29 core effects with the Wavelyne Guitar Amp (TASK-379).
        // ▶ 29 → 30 with the Wavelyne Granular Wash (TASK-378).
        // ▶ 30 → 32 with Wavelyne Doubler and Wavelyne Ducker (TASK-415, TASK-416).
        // ▶ Device wave 1 (TASK-442–449): two signature devices (Kick Carve, Bass
        // Unison), three note devices (Groove, Chord Trigger, Glide) and the Groove Kit.
        // ▶ 32 → 33 with Wavelyne Resonance (TASK-631, TASK-632).
        // ▶ 33 → 34 with Wavelyne Voice Changer (TASK-650).
        // ▶ 34 → 35 with Wavelyne Echo Reverb (TASK-651).
        // ▶ 35 → 36 with Wavelyne Shaper (TASK-649).
        // ▶ 36 → 37 with Wavelyne Tune (TASK-1340.8).
        assert_eq!(in_category(Category::CoreEffect).count(), 37);
        // ▶ Device wave 2 (TASK-462): Wavelyne Dispersion Delay, a signature device.
        // ▶ The low-end pair (TASK-605–610): Wavelyne Sub and Wavelyne Width.
        assert_eq!(in_category(Category::Signature).count(), 22);
        assert_eq!(in_category(Category::NoteEffect).count(), 19);
        // ▶ Device wave 2 (TASK-467–469): Wavelyne Storm, an instrument.
        // ▶ Device wave 2 (TASK-461): Wavelyne Siren, an instrument.
        // ▶ Device wave 2 (TASK-464–466): Wavelyne Grain Layers, an instrument.
        // ▶ Phase M14 (TASK-661): Wavelyne Wavetable, an instrument.
        assert_eq!(in_category(Category::Instrument).count(), 19);
    }

    #[test]
    fn every_type_id_and_every_name_is_unique() {
        // ⚠ A duplicated `type_id` is a preset that recalls the wrong device,
        // and it would be found by a producer rather than by a test.
        let ids: HashSet<_> = ALL.iter().map(|spec| spec.type_id).collect();
        assert_eq!(ids.len(), ALL.len());
        let names: HashSet<_> = ALL.iter().map(|spec| spec.name).collect();
        assert_eq!(names.len(), ALL.len());
    }

    #[test]
    fn a_type_id_is_lower_case_and_has_no_spaces() {
        // ⚠ It goes in a file and in a pasted recipe string.
        for spec in ALL {
            assert!(
                spec.type_id
                    .chars()
                    .all(|ch| ch.is_ascii_lowercase() || ch == '_'),
                "{}",
                spec.type_id
            );
        }
    }

    #[test]
    fn every_device_has_plain_english_for_the_browser_to_index() {
        // ⛔ § 1: "the search index over that column is not optional — it is the
        // only thing making an evocative name usable, and shipping the names
        // without it makes the whole set worse than generic ones."
        for spec in ALL {
            assert!(
                spec.what_it_is.len() > 10,
                "{} has nothing to search for",
                spec.name
            );
            // ⚠ A phrase, not a sentence — it is browser copy, not prose.
            // ⛔ An acronym is allowed to start it: `Wavelyne MPE Shaper` is an "MPE
            // shaper", and lower-casing that to satisfy a test would make the
            // browser worse to read in order to make the rule simpler.
            let first_word = spec
                .what_it_is
                .split_whitespace()
                .next()
                .unwrap_or_default();
            let acronym =
                first_word.len() > 1 && first_word.chars().all(|ch| ch.is_ascii_uppercase());
            assert!(
                acronym || spec.what_it_is.starts_with(char::is_lowercase),
                "{}'s search text is a sentence, not a phrase",
                spec.name
            );
        }
    }

    #[test]
    fn a_producer_who_types_a_generic_word_finds_the_device() {
        // ⚠ The property the search text exists for, spelled out with the two
        // examples § 1 gives by name.
        let search = |needle: &str| {
            ALL.iter()
                .find(|spec| spec.what_it_is.contains(needle))
                .map(|spec| spec.name)
        };
        assert_eq!(search("compressor"), Some("Wavelyne Compressor"));
        assert_eq!(search("EQ"), Some("Wavelyne EQ"));
        assert_eq!(search("limiter"), Some("Wavelyne Limiter"));
        assert_eq!(search("arpeggiator"), Some("Wavelyne Arpeggiator"));

        // ⛔⛔ **AND THE NAME NOW FINDS IT TOO — owner's rule, 2026-09-05.**
        //
        // ▶ *"rename the audio/midi effects to regular names"*. The search text
        // existed because the NAMES said nothing: a producer hunting for a
        // de-esser had to hope somebody had written "de-esser" in the blurb of a
        // device called `Wavelyne De-Esser`. ⚠ These assert the point of the rename — the
        // name a producer types is the name they read — and they are what would
        // go red if a device drifted back to a word that only means something to
        // whoever chose it.
        let by_name = |needle: &str| {
            ALL.iter()
                .find(|spec| spec.name.to_lowercase().contains(needle))
                .map(|spec| spec.name)
        };
        assert_eq!(by_name("de-esser"), Some("Wavelyne De-Esser"));
        assert_eq!(by_name("plate"), Some("Wavelyne Plate"));
        assert_eq!(by_name("arpeggiator"), Some("Wavelyne Arpeggiator"));
        assert_eq!(by_name("humaniz"), Some("Wavelyne Humanizer"));
    }

    #[test]
    fn a_built_device_has_controls_and_a_declared_one_has_none() {
        // ⛔ The distinction cannot be allowed to blur. A declared device with
        // invented ranges would look authoritative and be guesses; see the
        // module header.
        for spec in ALL {
            match spec.status {
                Status::Built => assert!(
                    !spec.params.is_empty(),
                    "{} is built with no controls",
                    spec.name
                ),
                Status::Declared => assert!(
                    spec.params.is_empty(),
                    "{} is declared with controls",
                    spec.name
                ),
            }
        }
    }

    #[test]
    fn every_built_device_can_actually_be_built() {
        // ⛔ **"What calls this?"** A registry that says `Built` and a factory
        // that cannot make one is the mechanism-with-no-caller defect, in the
        // one place this phase would put it.
        for spec in ALL.iter().filter(|spec| spec.status == Status::Built) {
            let device = build(spec.type_id, 48_000.0, 512);
            assert!(
                device.is_some(),
                "{} says Built and builds nothing",
                spec.name
            );
            let device = device.expect("just checked");
            assert_eq!(device.spec().type_id, spec.type_id);
        }
    }

    #[test]
    fn a_declared_device_builds_nothing_rather_than_something_silent() {
        // ⚠ A silent device that loads is worse than one that refuses: the
        // producer spends ten minutes wondering why the knobs do nothing.
        for spec in ALL.iter().filter(|spec| spec.status == Status::Declared) {
            assert!(
                build(spec.type_id, 48_000.0, 512).is_none(),
                "{}",
                spec.name
            );
        }
        assert!(build("not-a-device", 48_000.0, 512).is_none());
    }

    #[test]
    fn the_implemented_count_is_reported_separately_from_the_roster() {
        let built = implemented_count();
        assert!(built > 0);
        assert!(built <= ROSTER_SIZE);
        // ⛔ If these are ever equal, the README may say 75 — and not before.
        assert_eq!(
            built,
            ALL.iter().filter(|s| !s.params.is_empty()).count(),
            "the honest count and the parameterised count have drifted apart"
        );
    }

    #[test]
    fn every_control_round_trips_and_formats_across_its_whole_range() {
        // ⛔ GATE 8, over every control of every built device: "the readout
        // equals the DSP value, across the full range including both clamps."
        for spec in ALL {
            for param in spec.params {
                for step in 0..=64 {
                    let travel = f64::from(step) / 64.0;
                    let value = param.from_travel(travel);
                    assert!(value.is_finite(), "{}.{}", spec.type_id, param.id);
                    assert!(
                        value >= param.min - 1e-9 && value <= param.max + 1e-9,
                        "{}.{} left its range at {value}",
                        spec.type_id,
                        param.id
                    );
                    let mut text = String::new();
                    param.format_into(value, false, &mut text).expect("writes");
                    assert!(!text.is_empty());
                }
                assert!(
                    param.default >= param.min && param.default <= param.max,
                    "{}.{} defaults outside its own range",
                    spec.type_id,
                    param.id
                );
            }
        }
    }

    #[test]
    fn a_logarithmic_control_never_starts_at_zero() {
        // ⚠ The one way to write a taper that answers a NaN. `from_travel`
        // falls back rather than propagating it, and this stops the fallback
        // from being load-bearing.
        for spec in ALL {
            for param in spec.params {
                if matches!(param.taper, Taper::Logarithmic) {
                    assert!(
                        param.min > 0.0,
                        "{}.{} is logarithmic from {}",
                        spec.type_id,
                        param.id,
                        param.min
                    );
                }
            }
        }
    }

    #[test]
    fn every_control_id_is_unique_within_its_device() {
        for spec in ALL {
            let ids: HashSet<_> = spec.params.iter().map(|param| param.id).collect();
            assert_eq!(ids.len(), spec.params.len(), "{}", spec.type_id);
        }
    }

    #[test]
    fn crucibles_selector_reaches_every_engine_the_import_has() {
        // ⛔ TASK-192's warning as a gate, at the registry rather than in the
        // device: "a panel that only exposes what a wavetable needs makes the
        // other 36 unreachable." The selector's labels come from the import, so
        // it cannot claim an engine the crate does not have — nor miss one.
        let spec = find("modelled_synth").expect("in the roster");
        let engine = &spec.params[0];
        assert_eq!(engine.id, "engine");
        assert_eq!(
            engine.choices.len(),
            crate::devices::instrument::engine_count(),
            "the panel reaches {} of {} engines",
            engine.choices.len(),
            crate::devices::instrument::engine_count()
        );
    }
}
