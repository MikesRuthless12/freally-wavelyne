//! ⛔ **Automation** — TASK-058, FR-021.
//!
//! ⛔ **A lane is a PARAMETER's curve over the timeline**, and its points are
//! normalised — 0.0 to 1.0 — rather than in the parameter's own units.
//!
//! The reason is not tidiness. A fader runs −∞ to +6 dB, a pan −1 to 1, a plugin
//! parameter whatever its author chose, and a plugin's range can **change**
//! between versions. A curve stored in decibels is a curve that means something
//! different after an update; a curve stored as a fraction of the parameter's
//! own range still means "three quarters of the way up" whatever the range
//! turns out to be. It is the same reason a gain envelope is a fraction and not
//! decibels — see `Clip::gain_points`.
//!
//! ⛔⛔ **A STOCK control whose range widened is the one case decided the other
//! way** — the owner, 2026-11-14: *"an old project's values and automation lanes
//! rewritten on load so it sounds as it did"*. A stock device is ours, so what a
//! lane on one asked for is known: [`crate::project::Project::migrate_lanes`]
//! reads an old project's lanes across at open, by `wavelyne_dsp::widened`'s
//! table, so each asks for the value it always did.
//!
//! ⛔ **The curve is READ, never re-interpolated.** Build Philosophy § 5: the
//! drawing and the audio thread must not each work out what the value is at a
//! tick. [`value_at`] is the one answer, and both callers ask it.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::id::DeviceId;

/// ⛔ **Which parameter a lane automates.**
///
/// ⚠ **Named structurally rather than by a string.** A parameter addressed by
/// text is one a rename silently detaches; addressed by what it *is*, a lane
/// survives every rename there is. Plugin parameters (Phase 6) are the one case
/// that needs an index, and it is the plugin's own — see [`Self::Device`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "on")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum AutomationTarget {
    /// The track's fader.
    Volume,
    /// The track's pan control.
    Pan,
    /// ⚠ Its mute, as a curve. A value of 0.5 or more is muted.
    Mute,
    /// One of the track's sends, by its place in the list.
    Send {
        /// Which send.
        index: u16,
    },
    /// ⛔ One parameter of one device in the chain — including a hosted plugin's.
    Device {
        /// Which device.
        device: DeviceId,
        /// Which of its parameters, by the plugin's own index.
        parameter: u32,
    },
    // ── ⛔ The strip's own seven knobs — Flipcopy's grid ────────────────────
    //
    // ⚠ **After `Device`, deliberately**: lanes are kept in target order and
    // that order is the derive's, which is declaration order — so appending
    // keeps every saved project's lanes in the order they were written.
    //
    // ⚠ **One variant per knob**, so a lane names its knob with `on` alone
    // (`{ on: "room" }`) — the shape the automation panel already keys lanes
    // by. A lane's value is a fraction of the knob's travel; see
    // `crate::track::StripFxField::from_lane`.
    /// The strip's low EQ. ⚠ 0.5 is flat.
    EqLowDb,
    /// The strip's mid EQ. ⚠ 0.5 is flat.
    EqMidDb,
    /// The strip's high EQ. ⚠ 0.5 is flat.
    EqHighDb,
    /// The strip's room.
    Room,
    /// The strip's echo.
    Echo,
    /// The strip's heat.
    Heat,
    /// The strip's pitch mod.
    PitchMod,
    /// ⛔ The strip's Granular — TASK-423, appended, so every saved lane keeps
    /// its order.
    Granular,
    /// The strip compressor's switch: under half a lane is off.
    CompressorOn,
    /// The strip compressor's threshold.
    CompressorThresholdDb,
    /// Its ratio.
    CompressorRatio,
    /// Its attack.
    CompressorAttackMs,
    /// Its release.
    CompressorReleaseMs,
    /// Its makeup.
    CompressorMakeupDb,
    /// ⛔ Heat's character — TASK-864, appended, so every saved lane keeps its
    /// order. A lane's travel is the five characters, switched where it crosses
    /// from one to the next.
    HeatCharacter,
    /// ⛔ The strip compressor's source — TASK-867, appended. A lane's travel is
    /// the six sources, switched where it crosses from one to the next.
    CompressorSource,
    /// ⛔ Tame — TASK-867, appended.
    Tame,
}

impl AutomationTarget {
    /// ⛔ **Which of the strip's seven knobs this lane moves**, if any.
    #[must_use]
    pub const fn strip_fx(self) -> Option<crate::track::StripFxField> {
        use crate::track::StripFxField;
        match self {
            Self::EqLowDb => Some(StripFxField::EqLowDb),
            Self::EqMidDb => Some(StripFxField::EqMidDb),
            Self::EqHighDb => Some(StripFxField::EqHighDb),
            Self::Room => Some(StripFxField::Room),
            Self::Echo => Some(StripFxField::Echo),
            Self::Heat => Some(StripFxField::Heat),
            Self::PitchMod => Some(StripFxField::PitchMod),
            Self::Granular => Some(StripFxField::Granular),
            Self::CompressorOn => Some(StripFxField::CompressorOn),
            Self::CompressorThresholdDb => Some(StripFxField::CompressorThresholdDb),
            Self::CompressorRatio => Some(StripFxField::CompressorRatio),
            Self::CompressorAttackMs => Some(StripFxField::CompressorAttackMs),
            Self::CompressorReleaseMs => Some(StripFxField::CompressorReleaseMs),
            Self::CompressorMakeupDb => Some(StripFxField::CompressorMakeupDb),
            Self::HeatCharacter => Some(StripFxField::HeatCharacter),
            Self::CompressorSource => Some(StripFxField::CompressorSource),
            Self::Tame => Some(StripFxField::Tame),
            Self::Volume | Self::Pan | Self::Mute | Self::Send { .. } | Self::Device { .. } => None,
        }
    }

    /// ⛔ **The lane that moves one of the strip's knobs** — the inverse.
    #[must_use]
    pub const fn for_strip(knob: crate::track::StripFxField) -> Self {
        use crate::track::StripFxField;
        match knob {
            StripFxField::EqLowDb => Self::EqLowDb,
            StripFxField::EqMidDb => Self::EqMidDb,
            StripFxField::EqHighDb => Self::EqHighDb,
            StripFxField::Room => Self::Room,
            StripFxField::Echo => Self::Echo,
            StripFxField::Heat => Self::Heat,
            StripFxField::PitchMod => Self::PitchMod,
            StripFxField::Granular => Self::Granular,
            StripFxField::CompressorOn => Self::CompressorOn,
            StripFxField::CompressorThresholdDb => Self::CompressorThresholdDb,
            StripFxField::CompressorRatio => Self::CompressorRatio,
            StripFxField::CompressorAttackMs => Self::CompressorAttackMs,
            StripFxField::CompressorReleaseMs => Self::CompressorReleaseMs,
            StripFxField::CompressorMakeupDb => Self::CompressorMakeupDb,
            StripFxField::HeatCharacter => Self::HeatCharacter,
            StripFxField::CompressorSource => Self::CompressorSource,
            StripFxField::Tame => Self::Tame,
        }
    }
}

/// ⛔ **How a point leaves itself**, towards the next one.
///
/// ⚠ **A number, not a list of shapes.** `0.0` is a straight line; positive
/// bends the segment late (it holds, then moves); negative bends it early. One
/// number covers exponential, logarithmic and everything between, and a handle
/// a producer drags is exactly one degree of freedom — which is what a curve
/// handle *is*.
pub type Curve = f32;

/// The steepest a curve handle may be bent.
///
/// ⛔ A bound, because this is an exponent: an unbounded one turns a segment
/// into a step and, worse, into a `NaN` on the audio thread.
pub const MAX_CURVE: f32 = 8.0;

/// One point on an automation lane.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct AutomationPoint {
    /// Where it sits on the timeline, in ticks.
    #[ts(type = "number")]
    pub tick: u64,
    /// ⛔ The value there, **0.0 to 1.0** — see the module header.
    pub value: f32,
    /// ⛔ How the segment LEAVING this point is bent. See [`Curve`].
    pub curve: Curve,
}

/// ⛔ **One parameter's curve over the whole timeline.**
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct AutomationLane {
    /// Which parameter it moves.
    ///
    /// ⚠ There is no `track` field: a lane lives in its track's own list, so
    /// carrying the track as well would be a second answer to which track it
    /// is on — and the two could disagree.
    pub target: AutomationTarget,
    /// Its points, in tick order.
    pub points: Vec<AutomationPoint>,
    /// ⛔ **The Katas stamped onto it** — TASK-062, FR-023.
    ///
    /// ⛔ **A stamp is a REFERENCE.** Editing the Kata changes every stamp of it
    /// everywhere, with no other work — see `kata::Stamp`.
    ///
    /// ⚠ A stamp WINS over the lane's own points where it covers them: a
    /// producer who dropped a shape onto a span meant that span to be the shape.
    /// `value_at_with` is the one function that resolves the two.
    #[serde(default)]
    pub stamps: Vec<crate::kata::Stamp>,
}

/// ⛔ **How a track follows its automation while a producer touches a control.**
///
/// The four modes every DAW has, and they mean the same here as everywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum AutomationMode {
    /// ⚠ The default: the curve moves the control and nothing writes.
    #[default]
    Read,
    /// ⛔ Every move is written, and the curve under it is replaced as it goes.
    Write,
    /// ⛔ Writing starts at the first touch and continues to the end of the pass.
    Latch,
    /// ⛔ Writing lasts only while the control is actually held.
    Touch,
    /// ⚠ The curve is ignored entirely — the control stays where it was left.
    Off,
}

/// ⛔ **The value of a lane at a tick** — the ONE answer.
///
/// ⛔ **Both the drawing and the audio thread call this.** § 5: a readout that
/// can disagree with what is heard will, and the only structural fix is for
/// there to be one function.
///
/// - Before the first point, the first point's value. ⚠ A curve does not fade in
///   from zero; it is flat until it has something to say.
/// - After the last point, the last point's value.
/// - Between two, [`Curve`]-bent interpolation.
/// - With no points at all, `None` — which means "this parameter is not
///   automated", and is different from "automated to zero".
#[must_use]
pub fn value_at(points: &[AutomationPoint], tick: u64) -> Option<f32> {
    let first = points.first()?;
    if tick <= first.tick {
        return Some(first.value);
    }
    let last = points.last()?;
    if tick >= last.tick {
        return Some(last.value);
    }

    // ⚠ Binary search rather than a walk: an automation lane can hold thousands
    // of points and this is called per block, per lane.
    let at = points.partition_point(|point| point.tick <= tick);
    let before = points.get(at - 1)?;
    let after = points.get(at)?;

    let span = after.tick.saturating_sub(before.tick);
    if span == 0 {
        // ⚠ Two points at one tick is a STEP, and the later one wins — which is
        // how a producer writes an instant jump.
        return Some(after.value);
    }
    #[allow(clippy::cast_precision_loss)]
    let across = (tick - before.tick) as f32 / span as f32;
    Some(bend(before.value, after.value, across, before.curve))
}

/// ⛔ **The value of a lane at a tick, WITH its Kata stamps** — TASK-062.
///
/// ⛔ **THE one answer once Katas exist**, and both the drawing and the planner
/// ask it. § 5: a lane that drew its stamps and played its points would be two
/// answers to where the fader is.
///
/// ⚠ **A stamp wins where it covers.** A producer who dropped a shape onto a
/// span meant that span to be the shape; falling back to the lane's own points
/// underneath would make a stamp a suggestion.
#[must_use]
pub fn value_at_with(lane: &AutomationLane, katas: &[crate::kata::Kata], tick: u64) -> Option<f32> {
    // ⚠ The LAST stamp that covers this tick, so a shape dropped over another
    // replaces it — the same last-writer rule the operation log follows.
    for stamp in lane.stamps.iter().rev() {
        let Some(kata) = katas.iter().find(|kata| kata.id == stamp.kata) else {
            // ⛔ A stamp whose Kata is gone renders NOTHING rather than zero. A
            // missing shape must not silence a fader — see `kata_delete_guard`.
            continue;
        };
        if let Some(value) = crate::kata::stamp_at(kata, stamp, tick) {
            return Some(value);
        }
    }
    value_at(&lane.points, tick)
}

/// One bent step between two values.
///
/// ⚠ `across` is 0.0 to 1.0. A curve of zero is a straight line, which is the
/// case that has to stay exact — a producer drawing a ramp must get a ramp.
#[must_use]
pub fn bend(from: f32, to: f32, across: f32, curve: Curve) -> f32 {
    let across = across.clamp(0.0, 1.0);
    let shaped = if curve.abs() < f32::EPSILON {
        across
    } else {
        // ⚠ `exp2` rather than `powf(2.0, …)`: the same number, and the one the
        // platform has an instruction for.
        across.powf(f32::exp2(curve.clamp(-MAX_CURVE, MAX_CURVE)))
    };
    from + (to - from) * shaped
}

/// The most points one automation lane may carry.
///
/// ⛔ A `.wavelyne` is untrusted input. A lane of ten million points is a file that
/// makes the editor unusable and the audio thread late, and the bound has to be
/// a number rather than a hope. ⚠ Ten times a controller lane's, because
/// automation covers a whole session rather than one pattern.
pub const MAX_AUTOMATION_POINTS: usize = 163_840;
