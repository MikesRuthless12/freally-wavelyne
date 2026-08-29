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
//! `Stance`, `Chamber`, `Foil`, `Coil`, `Shoal` and `Vault` are stereo devices,
//! and the render graph used to have no stereo node: every node held one buffer
//! and the pan law was applied once, at the master. Running two independent mono
//! instances would have given a widener that cannot widen and a correlation
//! meter stuck at 1.0, so they waited rather than shipping as something that
//! looked like them.
//!
//! ⛔ **Phase 7's stereo pass removed that, five of the six are built, and the
//! test that pinned them has been deleted.** `Vault` is `Declared` for the same
//! reason as every other unwritten device — nobody has written it — and no
//! comment anywhere should still say otherwise. ⚠ A blocker that is gone and a
//! note that still names it is how a roster starts lying about itself, which is
//! what [`Status`] exists to prevent.
//! See [`crate::device::CHANNELS`] and [`crate::device::Block`].

use crate::device::{Category, DeviceSpec, Domain, ParamSpec, Status, StockDevice, Taper, Unit};

/// whetstone's controls, in panel order.
const WHETSTONE_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice(
        "shape1",
        "Band 1 Shape",
        &[
            "Low cut",
            "Low shelf",
            "Bell",
            "High shelf",
            "High cut",
            "Notch",
        ],
        1.0,
    ),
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
    ParamSpec::choice(
        "shape2",
        "Band 2 Shape",
        &[
            "Low cut",
            "Low shelf",
            "Bell",
            "High shelf",
            "High cut",
            "Notch",
        ],
        2.0,
    ),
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
    ParamSpec::choice(
        "shape3",
        "Band 3 Shape",
        &[
            "Low cut",
            "Low shelf",
            "Bell",
            "High shelf",
            "High cut",
            "Notch",
        ],
        2.0,
    ),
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
    ParamSpec::choice(
        "shape4",
        "Band 4 Shape",
        &[
            "Low cut",
            "Low shelf",
            "Bell",
            "High shelf",
            "High cut",
            "Notch",
        ],
        3.0,
    ),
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
];

/// hilt's controls, in panel order.
const HILT_PARAMS: &[ParamSpec] = &[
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
];

/// vise's controls, in panel order.
const VISE_PARAMS: &[ParamSpec] = &[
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
        4.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "attack",
        "Attack",
        Unit::Milliseconds,
        0.05,
        300.0,
        10.0,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "release",
        "Release",
        Unit::Milliseconds,
        5.0,
        3000.0,
        150.0,
        Taper::Logarithmic,
        0,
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
    ParamSpec::choice("cell", "Cell", &["VCA", "Opto", "FET", "Vari-Mu"], 0.0),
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
        -12.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
];

/// weld's controls, in panel order.
const WELD_PARAMS: &[ParamSpec] = &[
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
];

/// parry's controls, in panel order.
const PARRY_PARAMS: &[ParamSpec] = &[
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
];

/// ceiling's controls, in panel order.
const CEILING_PARAMS: &[ParamSpec] = &[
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
    ParamSpec::choice(
        "character",
        "Character",
        &["Transparent", "Punch", "Hold"],
        0.0,
    ),
    ParamSpec::choice("oversample", "Oversample", &["1x", "2x", "4x", "8x"], 3.0),
    ParamSpec::choice("delta", "Delta Listen", &["Off", "On"], 0.0),
];

/// shear's controls, in panel order.
const SHEAR_PARAMS: &[ParamSpec] = &[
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
];

/// peen's controls, in panel order.
const PEEN_PARAMS: &[ParamSpec] = &[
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
];

/// quench's controls, in panel order.
const QUENCH_PARAMS: &[ParamSpec] = &[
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
    ParamSpec::choice("mode", "Mode", &["Split", "Wide"], 0.0),
    ParamSpec::new(
        "shape_sense",
        "Shape Sense",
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
];

/// triode's controls, in panel order.
const TRIODE_PARAMS: &[ParamSpec] = &[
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
];

/// rasp's controls, in panel order.
const RASP_PARAMS: &[ParamSpec] = &[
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
];

/// fold's controls, in panel order.
const FOLD_PARAMS: &[ParamSpec] = &[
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

/// relay's controls, in panel order.
const RELAY_PARAMS: &[ParamSpec] = &[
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
    ParamSpec::choice(
        "sync",
        "Sync",
        &["Free", "1/16", "1/8T", "1/8", "1/4T", "1/4", "1/2", "1/1"],
        0.0,
    ),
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
];

/// veer's controls, in panel order.
const VEER_PARAMS: &[ParamSpec] = &[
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
];

/// edge's controls, in panel order.
const EDGE_PARAMS: &[ParamSpec] = &[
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
];

/// crucible's controls, in panel order.
const CRUCIBLE_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice(
        "engine",
        "Engine",
        &[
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
        ],
        0.0,
    ),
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
    ),
];

/// `Strata`'s controls: three crossovers, then a block of seven per band, then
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
const STRATA_PARAMS: &[ParamSpec] = &[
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
    ParamSpec::choice("band1_state", "Low", STRATA_STATES, 0.0),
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
    ParamSpec::choice("band2_state", "Low Mid", STRATA_STATES, 0.0),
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
    ParamSpec::choice("band3_state", "High Mid", STRATA_STATES, 0.0),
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
    ParamSpec::choice("band4_state", "High", STRATA_STATES, 0.0),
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
];

/// What a `Strata` band's state selector offers.
///
/// ⚠ **Not a switch**, so `Params::on` is not what reads it — and "Off" is not
/// one of the three, because a band is never off: it is heard, silenced, or the
/// only one heard.
const STRATA_STATES: &[&str] = &["Normal", "Mute", "Solo"];

/// ⛔ **The sync divisions every tempo-locked device in the crate offers.**
///
/// ⚠ **One table, so a dotted eighth is a dotted eighth.** `Relay`, `Spool`,
/// `Sparks`, `Comb` and `Veer` all read it; two copies would be two delays on
/// the same division drifting apart, which a producer finds by ear and cannot
/// explain. `devices::echo::DIVISIONS` holds the numbers these labels name.
const SYNC_DIVISIONS: &[&str] = &["Free", "1/16", "1/8T", "1/8", "1/4T", "1/4", "1/2", "1 bar"];

/// `Spool`'s controls, in panel order.
///
/// ⚠ **Stages is only meaningful when Medium is BBD**, and it stays on the panel
/// on tape rather than vanishing: a control that appears and disappears as
/// another moves is a panel a producer cannot learn.
const SPOOL_PARAMS: &[ParamSpec] = &[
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
    ParamSpec::choice("sync", "Sync", SYNC_DIVISIONS, 0.0),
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
    ParamSpec::choice("heads", "Heads", &["1", "2", "3"], 0.0),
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
];

/// `Sparks`'s controls, in panel order.
///
/// ⚠ **Pitch is in semitones and Spread is in cents**, which is not an
/// inconsistency: one is a musical interval a producer chooses and the other is
/// a scatter they do not want to think about in twelfths.
const SPARKS_PARAMS: &[ParamSpec] = &[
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
];

/// `Comb`'s controls, in panel order.
///
/// ⚠ **Feedback is signed.** A flanger's notches move to the odd harmonics when
/// the feedback is inverted, which is a different sound rather than the same
/// sound backwards — so the control runs through zero rather than from it.
const COMB_PARAMS: &[ParamSpec] = &[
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
];

/// `Shoal`'s controls, in panel order.
const SHOAL_PARAMS: &[ParamSpec] = &[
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

/// `Runner`'s controls, in panel order.
const RUNNER_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("rate", "Rate", NOTE_LENGTHS, 6.0),
    ParamSpec::choice(
        "mode",
        "Mode",
        &["Up", "Down", "Converge", "Order", "Random"],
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

/// `Weight`'s controls, in panel order.
///
/// ⚠ **Everything is in VELOCITY UNITS, not decibels.** A producer shaping a
/// part thinks in the numbers the piano roll shows them; converting to decibels
/// and back would put a threshold of "64" somewhere nobody can find.
const WEIGHT_PARAMS: &[ParamSpec] = &[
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

/// `Hold`'s controls, in panel order.
const HOLD_PARAMS: &[ParamSpec] = &[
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

/// `Scatter`'s controls, in panel order.
///
/// ⛔ **Each axis draws from its own stream** — see `devices::note`. Re-rolling
/// the pitch leaves the timing byte-identical, which is what makes this usable
/// to fix one thing.
const SCATTER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "pitch",
        "Pitch Amount",
        Unit::Semitones,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "pitch_bias",
        "Pitch Bias",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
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

/// `Trail`'s controls, in panel order.
const TRAIL_PARAMS: &[ParamSpec] = &[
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

/// ⛔ **The twelve roots, and the scales `Hone` and `Stack` share.**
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

/// `Hone`'s controls, in panel order.
///
/// ⚠ **The key comes from THIS DEVICE**, not from the project. § 2 offers a
/// project-key and a chord-track source as well; neither is built, because a
/// device cannot see the project — see `devices::note`.
const HONE_PARAMS: &[ParamSpec] = &[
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

/// `Stack`'s controls, in panel order.
const STACK_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("root", "Root", ROOTS, 0.0),
    ParamSpec::choice("scale", "Scale", SCALE_NAMES, 0.0),
    // ⚠ **Degrees, not intervals.** A third above C in C major is E and above D
    // is F — four semitones and three. See `devices::note::Stack::voices`.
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

/// `Hand`'s controls, in panel order.
///
/// ⚠ **The timing mean defaults NEGATIVE**, because a player commits before the
/// beat rather than after it — § 2 names −4 ms — and because a note device
/// declares no latency, so early is the only direction it can move within a
/// block.
const HAND_PARAMS: &[ParamSpec] = &[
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

/// `Rake`'s controls, in panel order.
const RAKE_PARAMS: &[ParamSpec] = &[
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

/// `Turn`'s controls, in panel order.
///
/// ⛔ **The same seed and the same phrase give the same result** — § 2 asks for
/// it by name. A mutator a producer cannot get back to is one nobody will touch.
const TURN_PARAMS: &[ParamSpec] = &[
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

/// `Approach`'s controls, in panel order.
///
/// ⚠ **The pitches come from what is HELD**, not from the incoming section's
/// chord — see `devices::note::Approach` for why. The boundary itself is real:
/// it comes from `Lookahead::next_section_ticks`, which the engine computes.
const APPROACH_PARAMS: &[ParamSpec] = &[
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

/// `Skin`'s controls, in panel order.
///
/// ⚠ **One device, four voices**, because a kick and a tom are the same
/// membrane with different numbers — see `devices::percussion`. The Wire control
/// does nothing on a kick and the panel says which model is selected, which is
/// the honest way round: a control that is inert in one mode is better than four
/// devices that share nine-tenths of their code.
const SKIN_PARAMS: &[ParamSpec] = &[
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

/// `Bronze`'s controls, in panel order.
const BRONZE_PARAMS: &[ParamSpec] = &[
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

/// `Sideband`'s controls, in panel order.
///
/// ⚠ **Feedback is capped below unity in the DSP as well as here.** A
/// self-modulating operator at 1.0 is a noise generator that never comes back,
/// and a control that could reach it is a control that can break the session.
const SIDEBAND_PARAMS: &[ParamSpec] = &[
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

/// `Waypoint`'s controls, in panel order.
///
/// ⛔ **Look Ahead is in BARS and costs nothing.** It reads the arrangement's
/// structure, not its audio — see `devices::timeline`, which is explicit that
/// the difference between those two is the difference between an advantage and
/// a latency.
const WAYPOINT_PARAMS: &[ParamSpec] = &[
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
        "Look Ahead",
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

/// `Guard`'s controls, in panel order.
///
/// ⚠ **The Key Source the specification names is not here.** A device cannot see
/// another track, so a gate keyed from one cannot be offered — and an inert
/// selector would be worse than an absent one.
const GUARD_PARAMS: &[ParamSpec] = &[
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
        "Look Ahead",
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
];

/// `Lantern`'s controls, in panel order.
const LANTERN_PARAMS: &[ParamSpec] = &[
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

/// `Gild`'s controls, in panel order.
///
/// ⛔ **Four harmonics, dialled independently.** A waveshaper gives whatever mix
/// falls out of its curve and the only control anybody has over it is "more".
/// See `devices::character`, where the Chebyshev basis that makes this possible
/// is explained.
const GILD_PARAMS: &[ParamSpec] = &[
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
    ParamSpec::new(
        "tone",
        "Tone",
        Unit::Hertz,
        500.0,
        12_000.0,
        3_000.0,
        Taper::Logarithmic,
        0,
    ),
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

/// `Wear`'s controls, in panel order.
const WEAR_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("medium", "Medium", &["Tape", "Vinyl", "Converter"], 0.0),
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
];

/// `Feint`'s controls, in panel order.
///
/// ⛔ **There is no Seed control here, and that is deliberate.** The seed is the
/// project's — `Context::seed` — so re-rolling is one undoable operation on the
/// session rather than a number on a panel that a preset would carry with it.
const FEINT_PARAMS: &[ParamSpec] = &[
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
];

/// `Skywave`'s controls, in panel order.
///
/// ⚠ **The Band selector § 2 names is not here.** A band is a carrier frequency
/// and a propagation model, and what changes between them is the numbers these
/// controls already carry — a selector that only moved them would be a preset
/// with a different shape.
const SKYWAVE_PARAMS: &[ParamSpec] = &[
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

/// `Toll`'s controls, in panel order.
///
/// ⛔ **Five objects, five modal series.** A bar, a plate, a tube, a membrane and
/// a bell ring at genuinely different ratios — see `devices::space`, which has
/// the series and says where each comes from. A device that used one series for
/// all five would be one object with a selector on it.
const TOLL_PARAMS: &[ParamSpec] = &[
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

/// `Vault`'s controls, in panel order.
///
/// ⛔ **A room in METRES, not a preset name.** The three dimensions decide the
/// early reflections' delays and gains, the tank's line lengths and the decay
/// the surfaces allow — change the ceiling and the sound changes, because the
/// ceiling is in the arithmetic. See `devices::space`.
const VAULT_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "length",
        "Length",
        Unit::None,
        1.0,
        60.0,
        9.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "width",
        "Width",
        Unit::None,
        1.0,
        40.0,
        6.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "height",
        "Height",
        Unit::None,
        1.5,
        20.0,
        3.5,
        Taper::Logarithmic,
        1,
    ),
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
];

/// `Cleave`'s controls, in panel order.
///
/// ⚠ **The two median windows are not controls.** § 2 names 9 frames and 17
/// bins, and a median over a window a producer could move would need a sort per
/// bin per frame. What the controls scale is how the score is *used*.
const CLEAVE_PARAMS: &[ParamSpec] = &[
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

/// `Strand`'s controls, in panel order.
const STRAND_PARAMS: &[ParamSpec] = &[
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

/// `Oxide`'s controls, in panel order.
///
/// ⚠ **Speed is a selector and not a knob**, because a transport has three
/// capstan speeds and not a continuum. It moves the head bump and the gap loss
/// together — see `devices::amp`, where both are derived from it.
const OXIDE_PARAMS: &[ParamSpec] = &[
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
    ParamSpec::choice(
        "formulation",
        "Formulation",
        &["Type I", "Type II", "Type IV"],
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
];

/// `Furnace`'s controls, in panel order.
///
/// ⚠ **The tone controls run 0 to 1, not in decibels**, because that is what a
/// passive stack's pots are: positions on a network, not gains. A stack at noon
/// is not flat — see `STACK_SCOOP_DB` in `devices::amp`.
const FURNACE_PARAMS: &[ParamSpec] = &[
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
];

/// `Baffle`'s controls, in panel order.
///
/// ⛔ **There is not an impulse response anywhere in it**, which is the claim on
/// the roster and is literally true — see `devices::amp`. Every control here
/// moves a coefficient rather than picking a file.
const BAFFLE_PARAMS: &[ParamSpec] = &[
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
    ParamSpec::choice(
        "mic_type",
        "Mic Type",
        &["Dynamic", "Condenser", "Ribbon"],
        0.0,
    ),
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
];

/// `Chamber`'s controls, in panel order.
///
/// ⚠ **Size is in metres and Decay is in seconds, and they are not the same
/// control.** A big room with a short decay is a treated live room; a small one
/// with a long decay is a plate. Reverbs that fold the two into one knob can
/// only make the diagonal.
const CHAMBER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "size",
        "Size",
        Unit::None,
        2.0,
        60.0,
        20.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "decay",
        "Decay",
        Unit::Seconds,
        0.2,
        12.0,
        1.8,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "predelay",
        "Pre-Delay",
        Unit::Milliseconds,
        0.0,
        250.0,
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
];

/// `Foil`'s controls, in panel order.
///
/// ⚠ **No Low Decay control**, and that is deliberate rather than an omission:
/// a plate's bass does not ring longer than its top. See `devices::reverb`.
const FOIL_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "tension",
        "Tension",
        Unit::None,
        0.0,
        1.0,
        0.5,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "size",
        "Size",
        Unit::None,
        1.0,
        8.0,
        4.0,
        Taper::Logarithmic,
        1,
    ),
    ParamSpec::new(
        "decay",
        "Decay",
        Unit::Seconds,
        0.3,
        10.0,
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
        150.0,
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
];

/// `Coil`'s controls, in panel order.
const COIL_PARAMS: &[ParamSpec] = &[
    ParamSpec::choice("springs", "Springs", &["1", "2", "3"], 2.0),
    ParamSpec::new(
        "tension",
        "Tension",
        Unit::None,
        0.0,
        1.0,
        0.5,
        Taper::Linear,
        2,
    ),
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

/// `Temper`'s controls, in panel order.
///
/// ⛔ **Boost and Cut are both positive numbers**, and that is the panel a
/// passive program equaliser has: you turn the boost up and you turn the cut up,
/// and what you get is not their difference. See `TEMPER_CUT_SPREAD` for why.
/// ⚠ A cut control that went negative would read as a boost with a minus sign,
/// which is the one thing this device is not.
const TEMPER_PARAMS: &[ParamSpec] = &[
    ParamSpec::new(
        "low_boost",
        "Low Boost",
        Unit::Decibels,
        0.0,
        14.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "low_cut",
        "Low Cut",
        Unit::Decibels,
        0.0,
        14.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("low_freq", "Low Frequency", TEMPER_LOW_LABELS, 3.0),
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
        14.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("boost_band", "Boost Band", TEMPER_BOOST_LABELS, 4.0),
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
        TEMPER_CUT_LABELS,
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
    // genuine either/or over two bases, like `Vise`'s topology.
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
];

/// The labels on `Temper`'s low-frequency selector.
///
/// ⚠ **The labels and the frequencies they name are two lists**, and
/// `the_selector_labels_name_the_frequencies_the_dsp_uses` asserts they agree.
/// A device whose panel says 60 Hz and whose filter sits at 100 is one nobody
/// can find by ear.
const TEMPER_LOW_LABELS: &[&str] = &["20 Hz", "30 Hz", "60 Hz", "100 Hz"];
/// The labels on its high-boost selector.
const TEMPER_BOOST_LABELS: &[&str] = &[
    "3 kHz", "4 kHz", "5 kHz", "8 kHz", "10 kHz", "12 kHz", "16 kHz",
];
/// The labels on its high-cut selector.
const TEMPER_CUT_LABELS: &[&str] = &["5 kHz", "10 kHz", "20 kHz"];

/// `Stance`'s controls, in panel order.
///
/// ⚠ **Balance is not a pan and Width is not a balance**, and the three sit
/// beside each other on the panel because a producer reaches for whichever one
/// matches the problem. See `crate::level::balance_gains`.
const STANCE_PARAMS: &[ParamSpec] = &[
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
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    // ⛔ **The minimum IS off**, and the panel says so by saying 20 Hz: there
    // is nothing on a record below it to fold. See `Stance::folding`, which
    // skips the crossover there rather than running an all-pass for nothing.
    ParamSpec::new(
        "mono_below",
        "Mono Below",
        Unit::Hertz,
        20.0,
        400.0,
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
];

/// ⛔ **Every stock device Ronin ships.** § 5 gate 11 counts this.
///
/// ⚠ In roster order: the 28 core effects, the 17 signature devices, the 16
/// note devices, then the 14 instrument devices — which is the order § 1's
/// table counts them in, so a reader can check one against the other.
pub const ALL: &[DeviceSpec] = &[
    DeviceSpec {
        type_id: "whetstone",
        name: "Whetstone",
        what_it_is: "surgical parametric EQ with live analyser",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: WHETSTONE_PARAMS,
    },
    DeviceSpec {
        type_id: "hilt",
        name: "Hilt",
        what_it_is: "fast four-band channel-strip EQ",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: HILT_PARAMS,
    },
    DeviceSpec {
        type_id: "temper",
        name: "Temper",
        what_it_is: "passive-style program EQ",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: TEMPER_PARAMS,
    },
    DeviceSpec {
        type_id: "vise",
        name: "Vise",
        what_it_is: "clean compressor, four modelled circuits",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: VISE_PARAMS,
    },
    DeviceSpec {
        type_id: "weld",
        name: "Weld",
        what_it_is: "bus glue compressor",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: WELD_PARAMS,
    },
    DeviceSpec {
        type_id: "strata",
        name: "Strata",
        what_it_is: "four-band multiband dynamics",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: STRATA_PARAMS,
    },
    DeviceSpec {
        type_id: "parry",
        name: "Parry",
        what_it_is: "expander and noise gate",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: PARRY_PARAMS,
    },
    DeviceSpec {
        type_id: "ceiling",
        name: "Ceiling",
        what_it_is: "true-peak limiter that reports what it costs",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: CEILING_PARAMS,
    },
    DeviceSpec {
        type_id: "shear",
        name: "Shear",
        what_it_is: "oversampled clipper, selectable knee",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: SHEAR_PARAMS,
    },
    DeviceSpec {
        type_id: "peen",
        name: "Peen",
        what_it_is: "transient shaper, attack and sustain",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: PEEN_PARAMS,
    },
    DeviceSpec {
        type_id: "quench",
        name: "Quench",
        what_it_is: "de-esser with sibilance detector",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: QUENCH_PARAMS,
    },
    DeviceSpec {
        type_id: "triode",
        name: "Triode",
        what_it_is: "valve saturation stage",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: TRIODE_PARAMS,
    },
    DeviceSpec {
        type_id: "oxide",
        name: "Oxide",
        what_it_is: "tape saturation and machine model",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: OXIDE_PARAMS,
    },
    DeviceSpec {
        type_id: "rasp",
        name: "Rasp",
        what_it_is: "transistor and diode drive stage",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: RASP_PARAMS,
    },
    DeviceSpec {
        type_id: "fold",
        name: "Fold",
        what_it_is: "wavefolder and harmonic multiplier",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: FOLD_PARAMS,
    },
    DeviceSpec {
        type_id: "furnace",
        name: "Furnace",
        what_it_is: "valve amplifier head",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: FURNACE_PARAMS,
    },
    DeviceSpec {
        type_id: "baffle",
        name: "Baffle",
        what_it_is: "modelled speaker cabinet, no impulse responses",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: BAFFLE_PARAMS,
    },
    DeviceSpec {
        type_id: "relay",
        name: "Relay",
        what_it_is: "clean tempo-synced digital delay",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: RELAY_PARAMS,
    },
    DeviceSpec {
        type_id: "spool",
        name: "Spool",
        what_it_is: "modelled tape and bucket-brigade echo",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: SPOOL_PARAMS,
    },
    DeviceSpec {
        type_id: "sparks",
        name: "Sparks",
        what_it_is: "granular pitched delay",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: SPARKS_PARAMS,
    },
    DeviceSpec {
        type_id: "chamber",
        name: "Chamber",
        what_it_is: "algorithmic room and hall reverb",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: CHAMBER_PARAMS,
    },
    DeviceSpec {
        type_id: "foil",
        name: "Foil",
        what_it_is: "modelled plate reverb",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: FOIL_PARAMS,
    },
    DeviceSpec {
        type_id: "coil",
        name: "Coil",
        what_it_is: "modelled spring reverb tank",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: COIL_PARAMS,
    },
    DeviceSpec {
        type_id: "shoal",
        name: "Shoal",
        what_it_is: "bucket-brigade chorus and ensemble",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: SHOAL_PARAMS,
    },
    DeviceSpec {
        type_id: "veer",
        name: "Veer",
        what_it_is: "phaser on modelled all-pass stages",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: VEER_PARAMS,
    },
    DeviceSpec {
        type_id: "comb",
        name: "Comb",
        what_it_is: "through-zero flanger",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: COMB_PARAMS,
    },
    DeviceSpec {
        type_id: "edge",
        name: "Edge",
        what_it_is: "self-oscillating multimode filter",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: EDGE_PARAMS,
    },
    DeviceSpec {
        type_id: "stance",
        name: "Stance",
        what_it_is: "gain, width and mono-fold utility",
        domain: Domain::Audio,
        category: Category::CoreEffect,
        status: Status::Built,
        params: STANCE_PARAMS,
    },
    DeviceSpec {
        type_id: "waypoint",
        name: "Waypoint",
        what_it_is: "compressor that moves before the section changes",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: WAYPOINT_PARAMS,
    },
    DeviceSpec {
        type_id: "quarry",
        name: "Quarry",
        what_it_is: "automatic frequency carving between tracks that collide",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "herald",
        name: "Herald",
        what_it_is: "reverse tail built from what plays next",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "guard",
        name: "Guard",
        what_it_is: "gate that knows when sound should exist",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: GUARD_PARAMS,
    },
    DeviceSpec {
        type_id: "rein",
        name: "Rein",
        what_it_is: "effect performed by a MIDI clip, not an LFO",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "ply",
        name: "Ply",
        what_it_is: "harmonizer that follows the song's actual chords",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "feint",
        name: "Feint",
        what_it_is: "stutter and glitch that re-rolls identically",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: FEINT_PARAMS,
    },
    DeviceSpec {
        type_id: "wear",
        name: "Wear",
        what_it_is: "tape, vinyl and converter aging, repeatably",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: WEAR_PARAMS,
    },
    DeviceSpec {
        type_id: "lantern",
        name: "Lantern",
        what_it_is: "delay that clears itself before the drop",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: LANTERN_PARAMS,
    },
    DeviceSpec {
        type_id: "toll",
        name: "Toll",
        what_it_is: "any sound made to ring like a struck object",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: TOLL_PARAMS,
    },
    DeviceSpec {
        type_id: "cleave",
        name: "Cleave",
        what_it_is: "splits hits from tone, processes each apart",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: CLEAVE_PARAMS,
    },
    DeviceSpec {
        type_id: "strand",
        name: "Strand",
        what_it_is: "rebuilds a sound from its tracked partials",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: STRAND_PARAMS,
    },
    DeviceSpec {
        type_id: "bevel",
        name: "Bevel",
        what_it_is: "morphs between two full effect chains",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "vault",
        name: "Vault",
        what_it_is: "reverb computed from a room you build",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: VAULT_PARAMS,
    },
    DeviceSpec {
        type_id: "sift",
        name: "Sift",
        what_it_is: "broadband noise removal profiled from your own timeline",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "gild",
        name: "Gild",
        what_it_is: "saturation where you choose the harmonics",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: GILD_PARAMS,
    },
    DeviceSpec {
        type_id: "skywave",
        name: "Skywave",
        what_it_is: "shortwave transmission, fading and all",
        domain: Domain::Audio,
        category: Category::Signature,
        status: Status::Built,
        params: SKYWAVE_PARAMS,
    },
    DeviceSpec {
        type_id: "runner",
        name: "Runner",
        what_it_is: "arpeggiator with a step-sequenced pattern lane",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: RUNNER_PARAMS,
    },
    DeviceSpec {
        type_id: "stack",
        name: "Stack",
        what_it_is: "chord builder that stacks in the project key",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: STACK_PARAMS,
    },
    DeviceSpec {
        type_id: "hone",
        name: "Hone",
        what_it_is: "scale corrector sharing the piano roll's scale",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: HONE_PARAMS,
    },
    DeviceSpec {
        type_id: "weight",
        name: "Weight",
        what_it_is: "velocity shaper — scale, compress, curve, randomise",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: WEIGHT_PARAMS,
    },
    DeviceSpec {
        type_id: "hold",
        name: "Hold",
        what_it_is: "note length device with legato and gate modes",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: HOLD_PARAMS,
    },
    DeviceSpec {
        type_id: "scatter",
        name: "Scatter",
        what_it_is: "seeded randomiser over pitch, velocity and timing",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: SCATTER_PARAMS,
    },
    DeviceSpec {
        type_id: "trail",
        name: "Trail",
        what_it_is: "note delay and echo with decay",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: TRAIL_PARAMS,
    },
    DeviceSpec {
        type_id: "hand",
        name: "Hand",
        what_it_is: "humaniser with real player timing distributions",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: HAND_PARAMS,
    },
    DeviceSpec {
        type_id: "weave",
        name: "Weave",
        what_it_is: "voice leading between chords by part-writing rules",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "yield",
        name: "Yield",
        what_it_is: "keeps a part clear of another track's register",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "approach",
        name: "Approach",
        what_it_is: "builds a fill into the next section boundary",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: APPROACH_PARAMS,
    },
    DeviceSpec {
        type_id: "tread",
        name: "Tread",
        what_it_is: "extracts groove from a played take, applies it",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "rake",
        name: "Rake",
        what_it_is: "strum and roll with real hand timing",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: RAKE_PARAMS,
    },
    DeviceSpec {
        type_id: "revoice",
        name: "Revoice",
        what_it_is: "turns a held chord into an instrument's comping pattern",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "turn",
        name: "Turn",
        what_it_is: "mutates a phrase, re-rolls identically from seed",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Built,
        params: TURN_PARAMS,
    },
    DeviceSpec {
        type_id: "press",
        name: "Press",
        what_it_is: "MPE shaper for pressure, slide and glide",
        domain: Domain::Note,
        category: Category::NoteEffect,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "crucible",
        name: "Crucible",
        what_it_is: "front panel for the modelled synthesis engines",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: CRUCIBLE_PARAMS,
    },
    DeviceSpec {
        type_id: "flint",
        name: "Flint",
        what_it_is: "fast one-shot and loop sampler for one sample",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "armory",
        name: "Armory",
        what_it_is: "multisample instrument with key and velocity zones",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "bench",
        name: "Bench",
        what_it_is: "drum pad grid, one chain per pad",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "hammer",
        name: "Hammer",
        what_it_is: "single-pad drum sampler with pitch, drive and envelopes",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "skin",
        name: "Skin",
        what_it_is: "modelled kick, snare, tom and clap voices",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: SKIN_PARAMS,
    },
    DeviceSpec {
        type_id: "bronze",
        name: "Bronze",
        what_it_is: "modelled hi-hat, cymbal and metallic clang voices",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: BRONZE_PARAMS,
    },
    DeviceSpec {
        type_id: "sideband",
        name: "Sideband",
        what_it_is: "FM percussion voice for bells and metal hits",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Built,
        params: SIDEBAND_PARAMS,
    },
    DeviceSpec {
        type_id: "quiver",
        name: "Quiver",
        what_it_is: "layer, split and macro-map instruments in one rack",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "outpost",
        name: "Outpost",
        what_it_is: "plays external hardware over MIDI, latency aligned",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "ember",
        name: "Ember",
        what_it_is: "plays back what this track just played",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "filings",
        name: "Filings",
        what_it_is: "granular player fed by any timeline clip",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "muster",
        name: "Muster",
        what_it_is: "turns one part into a section of players",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Declared,
        params: &[],
    },
    DeviceSpec {
        type_id: "salvage",
        name: "Salvage",
        what_it_is: "builds a drum kit from your own folders",
        domain: Domain::Instrument,
        category: Category::Instrument,
        status: Status::Declared,
        params: &[],
    },
];

/// The roster size § 1 of `build-stock-plugins-prompts.md` states in public.
///
/// ⛔ Against Live 12.4.3 Suite's comparable 80. The five-device gap is entirely
/// Live's legacy shelf — see that file's § 1, which is the only place the
/// comparison is written down.
pub const ROSTER_SIZE: usize = 75;

/// The device with this `type_id`, or `None`.
///
/// ⚠ A `.ronin` file naming a device this build does not have is ordinary — a
/// project from a later version, or a device that was cut — and it becomes the
/// missing-device placeholder rather than a refused file.
#[must_use]
pub fn find(type_id: &str) -> Option<&'static DeviceSpec> {
    ALL.iter().find(|spec| spec.type_id == type_id)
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
pub fn build(type_id: &str, sample_rate: f64, max_block: usize) -> Option<Box<dyn StockDevice>> {
    let spec = find(type_id)?;
    if spec.status != Status::Built {
        return None;
    }
    let mut device = crate::devices::construct(spec)?;
    device.prepare(sample_rate, max_block);
    Some(device)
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
        assert_eq!(in_category(Category::CoreEffect).count(), 28);
        assert_eq!(in_category(Category::Signature).count(), 17);
        assert_eq!(in_category(Category::NoteEffect).count(), 16);
        assert_eq!(in_category(Category::Instrument).count(), 14);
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
            // ⛔ An acronym is allowed to start it: `Press` is an "MPE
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
        assert_eq!(search("compressor"), Some("Vise"));
        assert_eq!(search("EQ"), Some("Whetstone"));
        assert_eq!(search("limiter"), Some("Ceiling"));
        assert_eq!(search("arpeggiator"), Some("Runner"));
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
        let spec = find("crucible").expect("in the roster");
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
