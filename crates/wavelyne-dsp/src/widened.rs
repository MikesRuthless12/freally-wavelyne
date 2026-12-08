//! ⛔⛔ **THE STOCK CONTROLS WHOSE TRAVEL CHANGED, AND HOW AN OLD LANE ON ONE IS READ** — the
//! owner's answer of 2026-11-14 (TASK-620's second table): *"Widen, migrate the lanes: an old
//! project's values and automation lanes rewritten on load so it sounds as it did, proved by a
//! test"*.
//!
//! ▶ **A control's VALUE is saved in its own units and an automation lane is not.** A project keeps
//! a stock device's controls as numbers in decibels, seconds and choice indices, so they load
//! exactly whatever the range now is. A lane keeps a FRACTION OF THE CONTROL'S TRAVEL
//! (`wavelyne_project::automation`, read through [`ParamSpec::from_travel`]) — so a lane drawn on
//! the Reverb's Decay when it ran to 12 s, three quarters of the way up, now asks for three
//! quarters of the way to 100 s; and a lane on a choice that gained choices lands on another one,
//! because a choice's travel is `round(t·(N−1))`.
//!
//! ⛔ **This is every such control since the last release (v0.17.0)**: each with the spec it had
//! and the spec it has, and [`Widened::remap`] is the one map from a fraction of the old travel to
//! the same value's fraction of the new — the DSP's own [`ParamSpec::from_travel`] and
//! [`ParamSpec::to_travel`], never a second copy of the law. A project records the table version
//! its lanes were written at (`Project::lane_ranges`); opening it applies every row past that, once.
//!
//! ⛔ **The specs here are frozen literals, never the registry's.** A row read from the registry
//! would follow the next widening on its own and silently change what version 1 meant for every
//! project already migrated by it. `every_row_s_new_spec_is_the_registry_s` is the one place they
//! meet: the newest row of each control must be what the registry ships.
//!
//! ⚠ **Every row is an affine map of travel** (`every_row_is_an_affine_map_of_travel`): both ends
//! keep their taper's law (linear to linear, logarithmic to logarithmic, a choice's index to the
//! same index). That is what carries a whole lane across exactly — the points, the straight and the
//! bent segments between them, and a Kata stamp's amount, offset and wander — and not only the
//! points. ⚠ A choice control's map is its law WITHOUT the rounding (a choice is linear travel,
//! rounded): rounded per point, a lane from 0.3 to 0.9 on two choices would switch halfway along
//! the segment instead of a third of the way, where it always switched.
//!
//! ⛔ **A row is never removed or edited once a build has shipped it.** A control that widens again
//! is a new row at a new [`VERSION`], whose `old` is the previous row's `new`.

use crate::device::{ParamSpec, Taper, Unit};

/// ⛔ **The newest table version** — what a project written by this build records as the version
/// its lanes are at (`wavelyne_project::LANE_RANGES` is pinned to it by `wavelyne-app`'s
/// `the_project_s_lane_version_is_the_table_s`).
///
/// ⛔ Version 2 (2026-12-05): the splits that keep the lows out of a widening, narrowed to
/// 150 Hz at most (6 kHz at least for Width's high one) — the owner's *no live patent in any
/// app* (US 8,391,498 B2; `docs/legal-review.md`). A narrowed row reads an old lane's value onto
/// the new travel, held at the new end where it was past it.
///
/// ⛔ Version 3 (2026-12-07): choices retired from the end of a selector for the owner's legal
/// choices of 2026-12-07 (`docs/legal/decisions-2026-12-07-m12.md`) — Wavelyne Sub's Sub 2
/// *Light* (§ 4). A lane on a retired choice holds the last choice left, as a saved value does.
pub const VERSION: u32 = 3;

/// ⛔ **One stock control whose travel changed**: the spec a lane written before `version` was
/// drawn against, and the spec it has since.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Widened {
    /// The device, by its id since the 2026-11-12 rename. ⚠ [`remap`] reads an old one through
    /// [`crate::renamed`] first.
    pub type_id: &'static str,
    /// ⛔ **Its place in the device's list** — what a lane names
    /// (`AutomationTarget::Device { parameter }`) and what a project's `params` is ordered by. ⚠
    /// The same at both ends: a device only ever appends controls.
    pub index: u32,
    /// The table version that changed it.
    pub version: u32,
    /// The spec it had.
    pub old: ParamSpec,
    /// The spec it has.
    pub new: ParamSpec,
}

impl Widened {
    /// ⛔ **A fraction of the old travel, as the same value's fraction of the new** — the DSP's own
    /// law both ways, `new.to_travel(old.from_travel(travel))`.
    #[must_use]
    pub fn remap(&self, travel: f64) -> f64 {
        unrounded(self.new).to_travel(unrounded(self.old).from_travel(travel))
    }
}

/// ⚠ **A choice control's law without its rounding.** [`Taper::Stepped`] IS [`Taper::Linear`],
/// rounded at the end (see [`ParamSpec::from_travel`]); left rounded, a lane's point between two
/// choices would be snapped onto one and its segment would switch somewhere it never did.
const fn unrounded(spec: ParamSpec) -> ParamSpec {
    if matches!(spec.taper, Taper::Stepped) {
        ParamSpec {
            taper: Taper::Linear,
            ..spec
        }
    } else {
        spec
    }
}

/// ⛔⛔ **A lane's travel on control `index` of stock device `type_id`, written when the table was
/// at `from`, as this build reads the same value** — every row past `from` applied in turn.
///
/// `None` when no row moved that control, which is every control but the few in [`WIDENED`]:
/// the caller then leaves the lane exactly as it was.
#[must_use]
pub fn remap(type_id: &str, index: u32, from: u32, travel: f64) -> Option<f64> {
    let type_id = crate::renamed::canonical_type_id(type_id);
    WIDENED
        .iter()
        .filter(|row| row.version > from && row.type_id == type_id && row.index == index)
        .fold(None, |moved, row| Some(row.remap(moved.unwrap_or(travel))))
}

// ── The choices each grown selector had, and has ─────────────────────────────────────────────

const EQ_SHAPES_OLD: &[&str] = &[
    "Low cut",
    "Low shelf",
    "Bell",
    "High shelf",
    "High cut",
    "Notch",
];
const EQ_SHAPES_NEW: &[&str] = &[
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
const MULTIBAND_STATES_OLD: &[&str] = &["Normal", "Mute", "Solo"];
const MULTIBAND_STATES_NEW: &[&str] = &["Normal", "Mute", "Solo", "Bypass"];
// ⚠ The first three renamed, never moved (TASK-624): each index keeps its law.
const LIMITER_CHARACTERS_OLD: &[&str] = &["Transparent", "Punch", "Hold"];
const LIMITER_CHARACTERS_NEW: &[&str] = &[
    "Clear", "Snap", "Hold", "Crisp", "Balanced", "Dense", "Adaptive", "Glue",
];
const LIMITER_OVERSAMPLE_OLD: &[&str] = &["1x", "2x", "4x", "8x"];
const LIMITER_OVERSAMPLE_NEW: &[&str] = &["1x", "2x", "4x", "8x", "16x", "32x"];
const DE_ESSER_MODES_OLD: &[&str] = &["Split", "Wide"];
const DE_ESSER_MODES_NEW: &[&str] = &["Split", "Wide", "Highs"];
const TAPE_FORMULATIONS_OLD: &[&str] = &["Type I", "Type II", "Type IV"];
const TAPE_FORMULATIONS_NEW: &[&str] = &["Type I", "Type II", "Type IV", "Aged"];
const DELAY_SYNC_OLD: &[&str] = &["Free", "1/16", "1/8T", "1/8", "1/4T", "1/4", "1/2", "1/1"];
const DELAY_SYNC_NEW: &[&str] = &[
    "Free", "1/16", "1/8T", "1/8", "1/4T", "1/4", "1/2", "1/1", "1/64T", "1/64", "1/32T", "1/64D",
    "1/32", "1/16T", "1/32D", "1/16D", "1/8D", "1/2T", "1/4D", "1/2D",
];
const TAPE_ECHO_SYNC_OLD: &[&str] = &["Free", "1/16", "1/8T", "1/8", "1/4T", "1/4", "1/2", "1 bar"];
const TAPE_ECHO_SYNC_NEW: &[&str] = &[
    "Free", "1/16", "1/8T", "1/8", "1/4T", "1/4", "1/2", "1 bar", "1/64T", "1/64", "1/32T",
    "1/64D", "1/32", "1/16T", "1/32D", "1/16D", "1/8D", "1/2T", "1/4D", "1/2D",
];
const TAPE_ECHO_HEADS_OLD: &[&str] = &["1", "2", "3"];
const TAPE_ECHO_HEADS_NEW: &[&str] = &["1", "2", "3", "4"];
const AMP_MODELS_OLD: &[&str] = &["Crunch", "High Gain"];
const AMP_MODELS_NEW: &[&str] = &[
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
const SUB_QUALITY_OLD: &[&str] = &["Best", "Balanced", "Light"];
const SUB_QUALITY_NEW: &[&str] = &["Best", "Balanced"];
const MIC_TYPES_OLD: &[&str] = &["Dynamic", "Condenser", "Ribbon"];
const MIC_TYPES_NEW: &[&str] = &[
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

/// A row of version 1: from v0.17.0's spec to this build's.
const fn v1(type_id: &'static str, index: u32, old: ParamSpec, new: ParamSpec) -> Widened {
    Widened {
        type_id,
        index,
        version: 1,
        old,
        new,
    }
}

/// ⛔ A row of version 2 (2026-12-05): a split narrowed so it never holds the lows back from a
/// widening between 150 Hz and 6 kHz (no live patent). `old` the spec it had, `new` the registry's.
const fn narrowed(type_id: &'static str, index: u32, old: ParamSpec, new: ParamSpec) -> Widened {
    Widened {
        type_id,
        index,
        version: 2,
        old,
        new,
    }
}

/// ⛔ A row of version 3 (2026-12-07): a selector whose last choices were retired for the
/// owner's legal choices (`docs/legal/decisions-2026-12-07-m12.md`). Every choice left keeps its
/// place; a lane on a retired one holds the last choice left, as the control's clamp holds a
/// saved value.
const fn retired(
    type_id: &'static str,
    index: u32,
    id: &'static str,
    name: &'static str,
    (old, new): (&'static [&'static str], &'static [&'static str]),
    default: f64,
) -> Widened {
    Widened {
        type_id,
        index,
        version: 3,
        old: ParamSpec::choice(id, name, old, default),
        new: ParamSpec::choice(id, name, new, default),
    }
}

/// A continuous control from v0.17.0's `min ..= max` to `min ..= max` now, everything else kept.
#[allow(clippy::too_many_arguments)]
const fn range(
    type_id: &'static str,
    index: u32,
    id: &'static str,
    name: &'static str,
    unit: Unit,
    (old_min, old_max): (f64, f64),
    (new_min, new_max): (f64, f64),
    default: f64,
    taper: Taper,
    (old_decimals, new_decimals): (u8, u8),
) -> Widened {
    v1(
        type_id,
        index,
        ParamSpec::new(
            id,
            name,
            unit,
            old_min,
            old_max,
            default,
            taper,
            old_decimals,
        ),
        ParamSpec::new(
            id,
            name,
            unit,
            new_min,
            new_max,
            default,
            taper,
            new_decimals,
        ),
    )
}

/// A selector that gained choices at its end, its old ones keeping their places.
const fn grew(
    type_id: &'static str,
    index: u32,
    id: &'static str,
    name: &'static str,
    (old, new): (&'static [&'static str], &'static [&'static str]),
    default: f64,
) -> Widened {
    v1(
        type_id,
        index,
        ParamSpec::choice(id, name, old, default),
        ParamSpec::choice(id, name, new, default),
    )
}

/// ⛔⛔ **THE TABLE** — every stock control whose travel changed since v0.17.0, in version order.
///
/// ▶ Found by comparing every device's controls at the `v0.17.0` tag with this build's, plus the
/// branches that widen the rest (the owner's TASK-620 table): the Compressor's five (TASK-622's
/// flagship, here), the Reverb's and the Plate's Decay and Pre-Delay, the Program EQ's three
/// boosts and cuts, the Utility's Width and Mono Below, the Delay's Feedback, and every selector
/// that gained choices at its end — the EQ's four shapes, the Multiband's four band states, the
/// Limiter's character and oversampling, the De-Esser's mode, the Tape's formulation, the Delay's
/// and the Tape Echo's sync, the Tape Echo's heads, the Guitar Amp's model and the Cabinet's mic.
pub const WIDENED: &[Widened] = &[
    // ── Wavelyne Compressor (TASK-622's flagship ranges) ──────────────────────────────────
    range(
        "compressor",
        1,
        "ratio",
        "Ratio",
        Unit::Ratio,
        (1.0, 20.0),
        (1.0, 50.0),
        4.0,
        Taper::Logarithmic,
        (1, 1),
    ),
    range(
        "compressor",
        2,
        "attack",
        "Attack",
        Unit::Milliseconds,
        (0.05, 300.0),
        (0.005, 300.0),
        10.0,
        Taper::Logarithmic,
        (2, 3),
    ),
    range(
        "compressor",
        3,
        "release",
        "Release",
        Unit::Milliseconds,
        (5.0, 3_000.0),
        (5.0, 5_000.0),
        150.0,
        Taper::Logarithmic,
        (0, 0),
    ),
    range(
        "compressor",
        4,
        "knee",
        "Knee",
        Unit::Decibels,
        (0.0, 24.0),
        (0.0, 72.0),
        6.0,
        Taper::Linear,
        (1, 1),
    ),
    range(
        "compressor",
        11,
        "makeup",
        "Makeup",
        Unit::Decibels,
        (-12.0, 24.0),
        (-60.0, 24.0),
        0.0,
        Taper::Linear,
        (1, 1),
    ),
    // ── Wavelyne Reverb and Wavelyne Plate ───────────────────────────────────────────────
    range(
        "reverb",
        1,
        "decay",
        "Decay",
        Unit::Seconds,
        (0.2, 12.0),
        (0.2, 100.0),
        1.8,
        Taper::Logarithmic,
        (2, 2),
    ),
    range(
        "reverb",
        2,
        "predelay",
        "Pre-Delay",
        Unit::Milliseconds,
        (0.0, 250.0),
        (0.0, 500.0),
        20.0,
        Taper::Linear,
        (0, 0),
    ),
    range(
        "plate",
        2,
        "decay",
        "Decay",
        Unit::Seconds,
        (0.3, 10.0),
        (0.3, 60.0),
        2.0,
        Taper::Logarithmic,
        (2, 2),
    ),
    range(
        "plate",
        4,
        "predelay",
        "Pre-Delay",
        Unit::Milliseconds,
        (0.0, 150.0),
        (0.0, 500.0),
        5.0,
        Taper::Linear,
        (0, 0),
    ),
    // ── Wavelyne Program EQ and Wavelyne Utility ─────────────────────────────────────────
    range(
        "program_eq",
        0,
        "low_boost",
        "Low Boost",
        Unit::Decibels,
        (0.0, 14.0),
        (0.0, 18.0),
        0.0,
        Taper::Linear,
        (1, 1),
    ),
    range(
        "program_eq",
        1,
        "low_cut",
        "Low Cut",
        Unit::Decibels,
        (0.0, 14.0),
        (0.0, 18.0),
        0.0,
        Taper::Linear,
        (1, 1),
    ),
    range(
        "program_eq",
        4,
        "high_boost",
        "High Boost",
        Unit::Decibels,
        (0.0, 14.0),
        (0.0, 18.0),
        0.0,
        Taper::Linear,
        (1, 1),
    ),
    range(
        "utility",
        2,
        "width",
        "Width",
        Unit::Percent,
        (0.0, 200.0),
        (0.0, 400.0),
        100.0,
        Taper::Linear,
        (0, 0),
    ),
    range(
        "utility",
        3,
        "mono_below",
        "Mono Below",
        Unit::Hertz,
        (20.0, 400.0),
        (20.0, 22_000.0),
        20.0,
        Taper::Logarithmic,
        (0, 0),
    ),
    // ── Wavelyne Delay and Wavelyne Tape Echo ────────────────────────────────────────────
    grew(
        "delay",
        1,
        "sync",
        "Sync",
        (DELAY_SYNC_OLD, DELAY_SYNC_NEW),
        0.0,
    ),
    range(
        "delay",
        2,
        "feedback",
        "Feedback",
        Unit::Percent,
        (0.0, 110.0),
        (0.0, 200.0),
        35.0,
        Taper::Linear,
        (0, 0),
    ),
    grew(
        "tape_echo",
        1,
        "sync",
        "Sync",
        (TAPE_ECHO_SYNC_OLD, TAPE_ECHO_SYNC_NEW),
        0.0,
    ),
    grew(
        "tape_echo",
        5,
        "heads",
        "Heads",
        (TAPE_ECHO_HEADS_OLD, TAPE_ECHO_HEADS_NEW),
        0.0,
    ),
    // ── Wavelyne Guitar Amp and Wavelyne Cabinet ─────────────────────────────────────────
    grew(
        "guitar_amp",
        0,
        "model",
        "Model",
        (AMP_MODELS_OLD, AMP_MODELS_NEW),
        0.0,
    ),
    grew(
        "cabinet",
        5,
        "mic_type",
        "Mic Type",
        (MIC_TYPES_OLD, MIC_TYPES_NEW),
        0.0,
    ),
    // ── The selectors that gained choices at their end ─────────────────────────────────────
    grew(
        "eq",
        0,
        "shape1",
        "Band 1 Shape",
        (EQ_SHAPES_OLD, EQ_SHAPES_NEW),
        1.0,
    ),
    grew(
        "eq",
        4,
        "shape2",
        "Band 2 Shape",
        (EQ_SHAPES_OLD, EQ_SHAPES_NEW),
        2.0,
    ),
    grew(
        "eq",
        8,
        "shape3",
        "Band 3 Shape",
        (EQ_SHAPES_OLD, EQ_SHAPES_NEW),
        2.0,
    ),
    grew(
        "eq",
        12,
        "shape4",
        "Band 4 Shape",
        (EQ_SHAPES_OLD, EQ_SHAPES_NEW),
        3.0,
    ),
    grew(
        "multiband",
        9,
        "band1_state",
        "Low",
        (MULTIBAND_STATES_OLD, MULTIBAND_STATES_NEW),
        0.0,
    ),
    grew(
        "multiband",
        16,
        "band2_state",
        "Low Mid",
        (MULTIBAND_STATES_OLD, MULTIBAND_STATES_NEW),
        0.0,
    ),
    grew(
        "multiband",
        23,
        "band3_state",
        "High Mid",
        (MULTIBAND_STATES_OLD, MULTIBAND_STATES_NEW),
        0.0,
    ),
    grew(
        "multiband",
        30,
        "band4_state",
        "High",
        (MULTIBAND_STATES_OLD, MULTIBAND_STATES_NEW),
        0.0,
    ),
    grew(
        "limiter",
        4,
        "character",
        "Character",
        (LIMITER_CHARACTERS_OLD, LIMITER_CHARACTERS_NEW),
        0.0,
    ),
    grew(
        "limiter",
        5,
        "oversample",
        "Oversample",
        (LIMITER_OVERSAMPLE_OLD, LIMITER_OVERSAMPLE_NEW),
        3.0,
    ),
    grew(
        "de_esser",
        4,
        "mode",
        "Mode",
        (DE_ESSER_MODES_OLD, DE_ESSER_MODES_NEW),
        0.0,
    ),
    grew(
        "tape",
        3,
        "formulation",
        "Formulation",
        (TAPE_FORMULATIONS_OLD, TAPE_FORMULATIONS_NEW),
        0.0,
    ),
    // ── Version 2 (2026-12-05): no live patent — the lows never held back from a widening
    // above 150 Hz or under 6 kHz (US 8,391,498 B2). Narrowed, each from the spec it had. ──
    narrowed(
        "bass_unison",
        6,
        ParamSpec::new(
            "crossover",
            "Crossover",
            Unit::Hertz,
            40.0,
            300.0,
            120.0,
            Taper::Logarithmic,
            0,
        ),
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
    ),
    narrowed(
        "sub",
        28,
        ParamSpec::new(
            "crossover",
            "Crossover",
            Unit::Hertz,
            40.0,
            300.0,
            120.0,
            Taper::Logarithmic,
            0,
        ),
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
    ),
    narrowed(
        "width",
        4,
        ParamSpec::new(
            "crossover1",
            "Crossover 1",
            Unit::Hertz,
            40.0,
            1_000.0,
            400.0,
            Taper::Logarithmic,
            0,
        ),
        ParamSpec::new(
            "crossover1",
            "Crossover 1",
            Unit::Hertz,
            40.0,
            150.0,
            120.0,
            Taper::Logarithmic,
            0,
        ),
    ),
    narrowed(
        "width",
        5,
        ParamSpec::new(
            "crossover2",
            "Crossover 2",
            Unit::Hertz,
            1_000.0,
            16_000.0,
            4_000.0,
            Taper::Logarithmic,
            0,
        ),
        ParamSpec::new(
            "crossover2",
            "Crossover 2",
            Unit::Hertz,
            6_000.0,
            16_000.0,
            8_000.0,
            Taper::Logarithmic,
            0,
        ),
    ),
    // ── Version 3 (2026-12-07): choices retired for the owner's legal choices ─────────────
    // Wavelyne Sub's Sub 2 Light (Eventide US 12,689,866 B2; decisions § 4, "Retire Light").
    retired(
        "sub",
        23,
        "quality",
        "Quality",
        (SUB_QUALITY_OLD, SUB_QUALITY_NEW),
        1.0,
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;

    /// Travel from 0 to 1 in `steps` equal parts, both ends included.
    fn travel(steps: u32) -> impl Iterator<Item = f64> {
        (0..=steps).map(move |step| f64::from(step) / f64::from(steps))
    }

    /// ⛔ **Every stock control as the last release shipped it** — written from the tag by
    /// `scripts/freeze-control-specs.mjs`, each device by the id it has now, no labels.
    const RELEASED: &str = include_str!("../data/released-control-specs.json");

    /// The frozen release.
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Released {
        tag: String,
        /// [`VERSION`] as the tag shipped it: a row past it is a change since.
        #[serde(default)]
        widened_version: u32,
        devices: Vec<ReleasedDevice>,
    }

    /// One device of the frozen release.
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct ReleasedDevice {
        type_id: String,
        params: Vec<ReleasedControl>,
    }

    /// One control of the frozen release: what decides its travel, and what a row's old spec
    /// carries. ⚠ `choices` is how many there were, never their labels.
    #[derive(serde::Deserialize)]
    struct ReleasedControl {
        id: String,
        unit: Unit,
        min: f64,
        max: f64,
        default: f64,
        taper: Taper,
        decimals: u8,
        choices: usize,
    }

    impl ReleasedControl {
        /// ⛔ Whether `spec` reads a lane as this did: the same ends, taper and choices.
        fn same_travel(&self, spec: &ParamSpec) -> bool {
            spec.min.to_bits() == self.min.to_bits()
                && spec.max.to_bits() == self.max.to_bits()
                && spec.taper == self.taper
                && spec.choices.len() == self.choices
        }

        /// Whether `spec` is this control exactly, as a row's frozen old spec must be.
        fn is(&self, spec: &ParamSpec) -> bool {
            spec.id == self.id
                && spec.unit == self.unit
                && spec.default.to_bits() == self.default.to_bits()
                && spec.decimals == self.decimals
                && self.same_travel(spec)
        }

        /// The spec, for a message.
        fn said(&self) -> String {
            format!(
                "{} ..= {} {:?} ({} choices)",
                self.min, self.max, self.taper, self.choices
            )
        }
    }

    /// A spec, for a message.
    fn said(spec: &ParamSpec) -> String {
        format!(
            "{} ..= {} {:?} ({} choices)",
            spec.min,
            spec.max,
            spec.taper,
            spec.choices.len()
        )
    }

    /// ⛔⛔ **EVERY CONTROL THAT MOVED SINCE THE RELEASE HAS ITS ROW** — 2026-11-15.
    ///
    /// ▶ Twenty-four stock controls widened between v0.17.0 and the M12–M14 integration, and they
    /// were found by a hand scan after the fact. A lane keeps a FRACTION OF ITS CONTROL'S
    /// TRAVEL, so a range, a taper or a choice list that moves without a row in [`WIDENED`] plays
    /// every old project's automation on that control somewhere else — silently.
    ///
    /// ⛔ So, for every control of every device the release had, at its place in the list:
    /// - **moved** (its ends, its taper or how many choices it has): the first row past the
    ///   release's table version must start from the release's spec exactly — the row that
    ///   reads an old lane across;
    /// - **not moved**: no row past the release may name it, because a row there would rewrite
    ///   lanes that were right;
    /// - **moved place** (another id at its index) or gone: red, because a lane on it now drives
    ///   another control or none.
    ///
    /// ⚠ Controls appended since and devices new since are not in the release, and need nothing.
    #[test]
    fn every_control_that_moved_since_the_release_has_a_row() {
        let released: Released = serde_json::from_str(RELEASED).expect("the frozen release reads");
        let controls: usize = released.devices.iter().map(|d| d.params.len()).sum();
        // ⛔ A file that read as nothing would make this pass for ever.
        assert!(
            released.devices.len() >= 80 && controls >= 1_000,
            "the frozen release holds {} devices and {controls} controls",
            released.devices.len()
        );
        let since = |type_id: &str, index: u32| {
            WIDENED.iter().find(|row| {
                row.version > released.widened_version
                    && row.type_id == type_id
                    && row.index == index
            })
        };
        let mut wrong = Vec::new();
        for device in &released.devices {
            let Some(spec) = registry::find(&device.type_id) else {
                wrong.push(format!(
                    "{}: on {}'s roster and not on this one",
                    device.type_id, released.tag
                ));
                continue;
            };
            for (at, was) in device.params.iter().enumerate() {
                let index = u32::try_from(at).expect("a device has few controls");
                let name = format!("{}[{index}] {}", device.type_id, was.id);
                let Some(now) = spec.params.get(at) else {
                    wrong.push(format!("{name}: gone, and a lane on it with it"));
                    continue;
                };
                if now.id != was.id {
                    wrong.push(format!(
                        "{name}: `{}` stands in its place, and a lane on it now drives that",
                        now.id
                    ));
                    continue;
                }
                match (was.same_travel(now), since(&device.type_id, index)) {
                    (true, None) => {}
                    (true, Some(_)) => wrong.push(format!(
                        "{name}: has a WIDENED row past version {}, but it did not move since {}",
                        released.widened_version, released.tag
                    )),
                    (false, None) => wrong.push(format!(
                        "{name}: {} at {}, {} now, and no WIDENED row reads its old lanes",
                        was.said(),
                        released.tag,
                        said(now)
                    )),
                    (false, Some(row)) if !was.is(&row.old) => wrong.push(format!(
                        "{name}: its first WIDENED row starts from {}, but {} shipped {}",
                        said(&row.old),
                        released.tag,
                        was.said()
                    )),
                    (false, Some(_)) => {}
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "{} of {}'s controls:\n{}",
            wrong.len(),
            released.tag,
            wrong.join("\n")
        );
    }

    /// ⛔⛔ **THE CROSS-CHECK: the newest row of each control is what the registry ships.**
    ///
    /// ⚠ **Red on `fix/lane-migration` alone, by design**: the Program EQ's and the Utility's
    /// ranges (M12 B6), the Delay's and the Tape Echo's (M13 C3) and the Guitar Amp's and the
    /// Cabinet's choices (M13 C7) widen in branches the integrator merges into `integrate/m12-14`
    /// BEFORE this one; once they are in, it is green. Until then it names exactly the rows still
    /// waiting, and a migration that rewrote lanes on a control that had not widened yet would be
    /// wrong — which is what this test is for.
    ///
    /// ⚠ Compared on what decides travel — id, place, unit, ends, taper, how many choices — never
    /// on a default, a decimal or a label, which move no lane.
    #[test]
    fn every_row_s_new_spec_is_the_registry_s() {
        let mut wrong = Vec::new();
        for (at, row) in WIDENED.iter().enumerate() {
            // ⚠ Only the newest row of a control meets the registry; an older one meets the next.
            let next = WIDENED[at + 1..]
                .iter()
                .find(|later| later.type_id == row.type_id && later.index == row.index);
            let shipped = match next {
                Some(later) => Some(later.old),
                None => registry::find(row.type_id)
                    .and_then(|spec| spec.params.get(row.index as usize))
                    .copied(),
            };
            let Some(shipped) = shipped else {
                wrong.push(format!("{}[{}]: no such control", row.type_id, row.index));
                continue;
            };
            let same = shipped.id == row.new.id
                && shipped.unit == row.new.unit
                && shipped.min.to_bits() == row.new.min.to_bits()
                && shipped.max.to_bits() == row.new.max.to_bits()
                && shipped.taper == row.new.taper
                && shipped.choices.len() == row.new.choices.len();
            if !same {
                wrong.push(format!(
                    "{}[{}] {}: the table says {} ..= {} {:?} ({} choices), the registry {} {} ..= {} {:?} ({} choices)",
                    row.type_id,
                    row.index,
                    row.new.id,
                    row.new.min,
                    row.new.max,
                    row.new.taper,
                    row.new.choices.len(),
                    shipped.id,
                    shipped.min,
                    shipped.max,
                    shipped.taper,
                    shipped.choices.len(),
                ));
            }
        }
        assert!(
            wrong.is_empty(),
            "{} rows:\n{}",
            wrong.len(),
            wrong.join("\n")
        );
    }

    /// ⛔ **A row that narrows** — version 2's splits held for no live patent (2026-12-05) and
    /// version 3's retired choices (2026-12-07): a value past the new end is held at it, and the
    /// rest read as they were.
    fn narrows(row: &Widened) -> bool {
        row.new.min > row.old.min || row.new.max < row.old.max
    }

    #[test]
    fn every_row_widens_and_keeps_every_old_value() {
        // ⛔ Widened, never moved: every value an old project holds is still a value of the
        // control, at the same place, in the same unit — so its saved VALUE loads as it was and
        // only its lane's fraction needs reading across. ⛔ Narrowed only for the owner's no live
        // patent — version 2's splits (2026-12-05) and version 3's retired choices (2026-12-07) —
        // and then only inside the old range.
        for row in WIDENED {
            let (old, new) = (row.old, row.new);
            let name = format!("{}[{}] {}", row.type_id, row.index, old.id);
            assert_eq!(old.id, new.id, "{name}");
            assert_eq!(old.unit, new.unit, "{name}");
            assert_eq!(old.taper, new.taper, "{name}");
            if narrows(row) {
                assert!(
                    (2..=3).contains(&row.version),
                    "{name} narrowed outside versions 2 and 3"
                );
                assert!(old.min <= new.min && new.max <= old.max, "{name} moved");
            } else {
                assert!(new.min <= old.min && old.max <= new.max, "{name} narrowed");
            }
            let wider = (new.min, new.max) != (old.min, old.max);
            // ⚠ A retired choice (version 3) is a selector that lost its last ones.
            let retired = narrows(row) && new.choices.len() < old.choices.len();
            assert!(
                (old.choices.is_empty() && wider)
                    || new.choices.len() > old.choices.len()
                    || retired,
                "{name} did not change"
            );
            if retired {
                // ⛔ Every choice left keeps its place and its words: only the end was retired.
                assert_eq!(
                    old.choices[..new.choices.len()],
                    *new.choices,
                    "{name} moved a choice"
                );
            }
            assert_eq!(
                old.clamp(old.default).to_bits(),
                old.default.to_bits(),
                "{name}"
            );
            assert_eq!(
                new.clamp(new.default).to_bits(),
                new.default.to_bits(),
                "{name}"
            );
        }
    }

    #[test]
    fn rows_are_in_version_order_and_the_newest_is_the_version() {
        assert!(WIDENED
            .windows(2)
            .all(|pair| pair[0].version <= pair[1].version));
        assert_eq!(WIDENED.iter().map(|row| row.version).max(), Some(VERSION));
        for (at, row) in WIDENED.iter().enumerate() {
            assert!(
                !WIDENED[at + 1..]
                    .iter()
                    .any(|later| later.type_id == row.type_id
                        && later.index == row.index
                        && later.version == row.version),
                "{}[{}] is in version {} twice",
                row.type_id,
                row.index,
                row.version
            );
        }
    }

    #[test]
    fn every_row_is_an_affine_map_of_travel() {
        // ⛔ What makes a whole lane carry across exactly — its points, the segments between them
        // straight or bent, and a stamp's amount and offset — and not only the points.
        for row in WIDENED {
            if narrows(row) {
                // ⛔ A narrowed row: the same line, held at the new ends — the old travel from
                // where its value is the new minimum to where it is the new maximum maps onto
                // the whole of the new, and past them a lane holds the end.
                let (from, to) = (
                    row.old.to_travel(row.new.min),
                    row.old.to_travel(row.new.max),
                );
                for t in travel(1_000) {
                    let mapped = row.remap(t);
                    let line = ((t - from) / (to - from)).clamp(0.0, 1.0);
                    assert!(
                        (mapped - line).abs() < 1e-9,
                        "{}[{}] at {t}: {mapped} is off the held line",
                        row.type_id,
                        row.index
                    );
                }
                continue;
            }
            let at_zero = row.remap(0.0);
            let slope = row.remap(1.0) - at_zero;
            assert!(
                (0.0..=1.0).contains(&at_zero) && slope > 0.0 && at_zero + slope <= 1.0 + 1e-12,
                "{}[{}]: the old travel is not inside the new",
                row.type_id,
                row.index
            );
            for t in travel(1_000) {
                let mapped = row.remap(t);
                assert!(
                    (mapped - slope.mul_add(t, at_zero)).abs() < 1e-9,
                    "{}[{}] at {t}: {mapped} is off the line",
                    row.type_id,
                    row.index
                );
            }
        }
    }

    #[test]
    fn an_old_lane_reads_the_value_it_always_read() {
        // ⛔ The whole point: through the old spec and through the new, the same value at every
        // fraction of the old travel — a choice the same choice, to the bit.
        for row in WIDENED {
            for t in travel(997) {
                let mut was = row.old.from_travel(t);
                if narrows(row) {
                    // ⛔ Past the narrowed range, the end it is held at (version 2).
                    was = was.clamp(row.new.min, row.new.max);
                }
                let now = row.new.from_travel(row.remap(t));
                if matches!(row.old.taper, Taper::Stepped) {
                    assert_eq!(
                        was.to_bits(),
                        now.to_bits(),
                        "{}[{}] at {t}: choice {was} became {now}",
                        row.type_id,
                        row.index
                    );
                } else {
                    let tolerance = 1e-9 * (row.new.max - row.new.min).abs().max(1.0);
                    assert!(
                        (was - now).abs() <= tolerance,
                        "{}[{}] at {t}: {was} became {now}",
                        row.type_id,
                        row.index
                    );
                }
            }
        }
    }

    #[test]
    fn remap_reads_an_old_id_once_and_leaves_every_other_control() {
        // ⛔ A v0.17.0 file names the compressor `vise`: its Ratio lane is read across.
        let ratio = WIDENED
            .iter()
            .find(|row| row.type_id == "compressor" && row.index == 1)
            .expect("the ratio row");
        assert_eq!(remap("vise", 1, 0, 0.75), Some(ratio.remap(0.75)));
        assert_eq!(remap("compressor", 1, 0, 0.75), Some(ratio.remap(0.75)));
        // ⚠ Its Threshold did not move, and a lane already at this version moves no more.
        assert_eq!(remap("compressor", 0, 0, 0.75), None);
        assert_eq!(remap("compressor", 1, VERSION, 0.75), None);
        assert_eq!(remap("no_such_device", 1, 0, 0.75), None);
    }
}
