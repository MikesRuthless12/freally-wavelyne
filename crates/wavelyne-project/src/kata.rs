//! ⛔ **Kata** — reusable automation shapes — TASK-062, FR-023, § F-12.
//!
//! *"An automation curve you draw once becomes a named, saved shape you can stamp
//! onto any lane, on any parameter, tempo-synced, with a per-instance amount and
//! a per-instance variance. Change the shape and every stamp of it updates."*
//!
//! ⛔ **A STAMP IS A REFERENCE, NOT A COPY.** § F-12: *"A copy-on-stamp
//! implementation looks identical until the first edit to the Kata, and then
//! quietly does nothing — which is the exact bug the test below exists to
//! catch."* Every function here reads the Kata through its id at render time,
//! and there is no path that copies its points into a stamp.
//!
//! ⛔ **VARIANCE IS SEEDED, PER STAMP.** The same project renders identical
//! automation twice, for ever, on every machine. A global generator would make a
//! mix that changed each time it was opened.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::automation::{bend, AutomationPoint, MAX_CURVE};
use crate::id::KataId;

/// How a Kata's length follows the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum KataSync {
    /// ⚠ Its own length in beats, whatever the tempo does.
    #[default]
    Beats,
    /// Stretched to whole bars.
    Bars,
    /// ⛔ Free — the stamp's own length wins and the shape stretches to it.
    Free,
}

/// One point of a Kata's shape.
///
/// ⚠ **Both axes are 0.0 to 1.0.** A shape is a *proportion*, not a duration and
/// not a value: that is what lets one Kata stamp onto a fader, a filter and a
/// send without meaning three different things.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct KataPoint {
    /// How far through the shape, 0.0 to 1.0.
    pub t: f32,
    /// The value there, 0.0 to 1.0.
    pub v: f32,
    /// How the segment leaving this point bends. ⚠ See `automation::Curve`.
    pub curve: f32,
}

/// ⛔ **A named, saved automation shape.**
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Kata {
    /// Its identity. ⛔ What a stamp refers to — never its points.
    pub id: KataId,
    /// What the producer calls it.
    pub name: String,
    /// The shape, in tick order of `t`.
    pub points: Vec<KataPoint>,
    /// How long it is, in beats.
    pub length_beats: f32,
    /// How its length follows the session.
    pub sync: KataSync,
}

/// ⛔ **One placement of a Kata on a lane** — a REFERENCE.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Stamp {
    /// ⛔ **Which Kata**, by id. Never a copy of its points.
    pub kata: KataId,
    /// Where it starts, in ticks.
    #[ts(type = "number")]
    pub start_tick: u64,
    /// How long it covers, in ticks.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// How much of the shape reaches the parameter, 0.0 to 1.0.
    pub amount: f32,
    /// What the shape is added to, 0.0 to 1.0.
    pub offset: f32,
    /// ⛔ How much this stamp wanders from the shape, 0.0 to 1.0.
    pub variance: f32,
    /// ⛔ **Its own seed.** The same seed gives the same wander, for ever.
    pub seed: u32,
    /// ⛔⛔ **The part of the lane's travel this stamp may reach**, when not all of it — the
    /// lane migration of 2026-11-14 (`Project::migrate_lanes`).
    ///
    /// ▶ A stamp on a control whose range then WIDENED is carried across by its own numbers —
    /// amount, offset and wander rescaled onto the new travel, the Kata itself untouched, so
    /// every other lane stamped with it is exactly as it was. ⚠ What the rescale cannot carry is
    /// the clamp: an offset and an amount that once ran into the top of the old range and held
    /// there would now run on past it. So the migration records the old range's ends here, in
    /// the new travel, and the stamp holds there as it always did.
    ///
    /// ⚠ `serde(default)` and left out when `None` — the whole travel — so every stamp written
    /// before it, and every one not migrated, reads and writes exactly as it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reach: Option<(f32, f32)>,
}

impl Stamp {
    /// ⛔ **The travel this stamp is held inside**: [its `reach`](field@Self::reach), or the
    /// whole of it. ⚠ A reach that is not a range inside 0.0 to 1.0 is the whole travel — the
    /// model refuses one (`Project::check_stamps`), and a render must not panic on a value it
    /// was never meant to see.
    #[must_use]
    pub fn reach(&self) -> (f32, f32) {
        match self.reach {
            Some((low, high)) if (0.0..=1.0).contains(&low) && (low..=1.0).contains(&high) => {
                (low, high)
            }
            _ => (0.0, 1.0),
        }
    }
}

/// The most points one Kata may hold.
///
/// ⛔ A `.wavelyne` is untrusted input, and a Kata is rendered per stamp per
/// planning pass. A shape of a million points is a session that will not play.
pub const MAX_KATA_POINTS: usize = 4_096;

/// The most stamps one automation lane may carry.
pub const MAX_STAMPS: usize = 1_024;

/// ⛔ **The most Katas one session may hold** — CRPA21, RC review of
/// 2026-09-24.
///
/// ▶ Every other list a session keeps had a bound and this one had none: a
/// `.wavelyne` or a peer could carry a million shapes, and every stamp looks
/// its shape up by id on each planning pass. ⚠ The same number as a lane's
/// stamps — a producer who has named a thousand shapes has a library, not a
/// session.
pub const MAX_KATAS: usize = 1_024;

/// The longest a Kata may be, in beats. ⚠ Sixty-four bars of 4/4.
pub const MAX_LENGTH_BEATS: f32 = 256.0;

/// ⛔ **The Kata's own value at a point through its shape**, 0.0 to 1.0.
///
/// `through` is 0.0 to 1.0. ⚠ Before the first point it holds the first value
/// and after the last it holds the last — the same rule an automation lane
/// follows, and for the same reason.
#[must_use]
pub fn shape_at(points: &[KataPoint], through: f32) -> Option<f32> {
    let first = points.first()?;
    let through = through.clamp(0.0, 1.0);
    if through <= first.t {
        return Some(first.v);
    }
    let last = points.last()?;
    if through >= last.t {
        return Some(last.v);
    }
    let at = points.partition_point(|point| point.t <= through);
    let before = points.get(at - 1)?;
    let after = points.get(at)?;
    let span = after.t - before.t;
    if span.abs() < f32::EPSILON {
        // ⚠ Two points at one place is a STEP, and the later one wins.
        return Some(after.v);
    }
    Some(bend(
        before.v,
        after.v,
        (through - before.t) / span,
        before.curve,
    ))
}

/// ⛔ **What one stamp renders at a tick** — the ONE answer.
///
/// ⛔ **It reads the Kata through the reference.** § F-12: *"Never make stamps
/// copies."* Change the shape and this changes, everywhere, with no other work.
///
/// ⛔ **The result can never leave 0.0 to 1.0** after amount, offset and
/// variance — § F-12 names that too. A parameter driven past its own range is a
/// fader that pins, or worse, a `NaN` on the audio thread. ⚠ Nor its
/// [`reach`](field@Stamp::reach), which is the whole travel unless the lane migration
/// narrowed it to where the stamp always held.
///
/// ⚠ `None` outside the stamp's own span: a stamp is not a curve over the whole
/// timeline, and pretending otherwise would make one stamp silence the rest of
/// the lane.
#[must_use]
pub fn stamp_at(kata: &Kata, stamp: &Stamp, tick: u64) -> Option<f32> {
    if tick < stamp.start_tick || stamp.length_ticks == 0 {
        return None;
    }
    let into = tick - stamp.start_tick;
    if into >= stamp.length_ticks {
        return None;
    }

    #[allow(clippy::cast_precision_loss)]
    let through = into as f32 / stamp.length_ticks as f32;
    let shape = shape_at(&kata.points, through)?;

    // ⛔ **Seeded per stamp AND per position.** § F-12: *"Variance perturbs each
    // stamp deterministically from its own seed — the same project always
    // renders the same automation."* Mixing the position in is what makes the
    // wander a shape rather than one constant offset.
    let wander = if stamp.variance.abs() < f32::EPSILON {
        0.0
    } else {
        noise(stamp.seed, into) * stamp.variance
    };

    let (low, high) = stamp.reach();
    Some((stamp.offset + shape * stamp.amount + wander).clamp(low, high))
}

/// ⛔ **Deterministic noise in −0.5 to 0.5**, from a seed and a position.
///
/// ⚠ **Written out rather than pulled in**, for the reason `transform`'s is: a
/// few bits of repeatable noise is not a dependency, and this one has to give
/// the same answer on every machine for ever — which a crate's version bump
/// could quietly change.
#[must_use]
pub fn noise(seed: u32, at: u64) -> f32 {
    // ⚠ SplitMix64 over the two mixed together, so a stamp's wander is its own
    // and moving it does not reshuffle it.
    let mut z = u64::from(seed)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(at);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    // ⚠ **The top 24 bits over 2^24**, which is 0.0 to 1.0. An earlier version
    // divided a 24-bit number by 32 767 and answered up to 512 — every stamp
    // then clamped to full scale, and two different seeds looked identical.
    // The test that caught it asserts the RANGE, not just the repeatability.
    #[allow(clippy::cast_precision_loss)]
    let unit = (z >> 40) as f32 / 16_777_216.0;
    unit - 0.5
}

/// ⛔ **Detaches a stamp into plain automation points.**
///
/// § F-12: *"a Detach button that converts it to plain points"*, and
/// *"kata_detach.rs — detaching produces points that render identically."*
///
/// ⚠ `resolution` is how many points the answer holds. A curve is sampled
/// because a Kata's shape can be bent and an automation point's bend is one
/// number per segment: enough points and the two are the same line.
#[must_use]
pub fn detach(kata: &Kata, stamp: &Stamp, resolution: usize) -> Vec<AutomationPoint> {
    let steps = resolution.clamp(2, MAX_KATA_POINTS);
    (0..steps)
        .filter_map(|at| {
            #[allow(clippy::cast_precision_loss)]
            let through = at as f64 / (steps - 1) as f64;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let into = (through * stamp.length_ticks.saturating_sub(1) as f64) as u64;
            let value = stamp_at(kata, stamp, stamp.start_tick + into)?;
            Some(AutomationPoint {
                tick: stamp.start_tick + into,
                value,
                // ⚠ Straight between samples: the bend is already in the values.
                curve: 0.0,
            })
        })
        .collect()
}

/// Whether a Kata's shape is one the model will accept.
///
/// ⚠ Public so the seam can say no before an operation is built, rather than
/// after — a producer naming a shape should be told at once.
#[must_use]
pub fn is_valid(kata: &Kata) -> bool {
    if kata.points.is_empty() || kata.points.len() > MAX_KATA_POINTS {
        return false;
    }
    if !kata.length_beats.is_finite()
        || kata.length_beats <= 0.0
        || kata.length_beats > MAX_LENGTH_BEATS
    {
        return false;
    }
    if kata.points.windows(2).any(|pair| pair[0].t > pair[1].t) {
        return false;
    }
    kata.points.iter().all(|point| {
        point.t.is_finite()
            && (0.0..=1.0).contains(&point.t)
            && point.v.is_finite()
            && (0.0..=1.0).contains(&point.v)
            && point.curve.is_finite()
            && point.curve.abs() <= MAX_CURVE
    })
}
