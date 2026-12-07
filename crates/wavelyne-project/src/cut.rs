//! ⛔ **The Cut** — TASK-061, FR-020, § F-09.
//!
//! *"Draw a stroke across the arrangement at any angle with the blade tool. It
//! splits **every clip it crosses** at the exact point of intersection, and the
//! angle of the stroke sets the crossfade slope — a steep stroke is a hard cut, a
//! shallow one is a long blend."*
//!
//! ⛔ **One gesture for what is currently thirty clicks**, and the most on-brand
//! interaction the product has.
//!
//! ⛔ **THE WHOLE STROKE IS ONE UNDO STEP**, however many clips it crossed. That
//! is why this module answers with *what the cut is* and the caller turns it into
//! one gesture — the same shape every other editor here follows.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The steepest angle from vertical that still counts, in degrees.
///
/// ⚠ Past 80° a stroke is nearly horizontal — it is travelling along one track
/// rather than across the arrangement, and treating it as a cut would give a
/// fade so long it swallows the clip.
pub const MAX_ANGLE: f64 = 80.0;

/// The longest crossfade a stroke can ask for, in milliseconds.
pub const MAX_CROSSFADE_MS: f64 = 2_000.0;

/// ⛔ **How steep is a hard cut** — the exponent in the angle→fade curve.
///
/// ⚠ **This number is the whole feel of the gesture.** § F-09: *"The exponent is
/// what makes near-vertical strokes feel like hard cuts — a linear mapping makes
/// every slightly-tilted stroke produce an unwanted 200 ms fade."*
pub const CURVE: f64 = 1.5;

/// How near a lane's edge a crossing may be and still count, in lane fractions.
///
/// ⛔ **A stroke that only TOUCHES a lane's edge did not cross it** — § F-09:
/// *"Never cut a clip the line only touched at an endpoint — require a genuine
/// crossing, with a 2 px tolerance."*
pub const EDGE_TOLERANCE: f64 = 0.02;

/// ⛔ **The crossfade a stroke of this angle asks for, in milliseconds.**
///
/// `from_vertical` is in degrees. ⚠ Clamped at both ends: a stroke straight down
/// is a hard cut and one lying almost flat is the longest fade there is.
#[must_use]
pub fn crossfade_ms(from_vertical: f64) -> f64 {
    if !from_vertical.is_finite() {
        return 0.0;
    }
    let angle = from_vertical.abs().clamp(0.0, MAX_ANGLE);
    (angle / MAX_ANGLE).powf(CURVE) * MAX_CROSSFADE_MS
}

/// The angle of a stroke from vertical, in degrees.
///
/// ⚠ `across` is how far it travelled in TRACKS and `down` how far in ticks —
/// but the angle a producer sees is in pixels, so the caller passes the stroke's
/// own screen deltas. Vertical is zero.
#[must_use]
pub fn angle_of(dx: f64, dy: f64) -> f64 {
    if !dx.is_finite() || !dy.is_finite() {
        return 0.0;
    }
    // ⚠ `atan2(dx, dy)`, deliberately: the angle is measured from VERTICAL, so
    // the vertical component is the one that goes second.
    dx.atan2(dy.abs()).abs().to_degrees()
}

/// ⛔ **Where a stroke crosses one lane** — the intersection, in lane fractions.
///
/// The stroke runs from `(x0, y0)` to `(x1, y1)` in (pixels × lane) space. This
/// answers where it crosses the middle of lane `lane`, or `None` when it does
/// not genuinely cross it.
///
/// ⛔ **A genuine crossing, not a touch.** A stroke whose endpoint lands exactly
/// on a lane's centre has not cut through it, and § F-09 forbids treating that
/// as a cut.
#[must_use]
pub fn crossing_x(x0: f64, y0: f64, x1: f64, y1: f64, lane: f64) -> Option<f64> {
    if ![x0, y0, x1, y1, lane].iter().all(|value| value.is_finite()) {
        return None;
    }
    let (low, high) = (y0.min(y1), y0.max(y1));
    // ⚠ The tolerance is what stops a stroke that merely ENDS on a lane from
    // cutting it.
    if lane < low + EDGE_TOLERANCE || lane > high - EDGE_TOLERANCE {
        return None;
    }
    let span = y1 - y0;
    if span.abs() < f64::EPSILON {
        // ⚠ A horizontal stroke runs ALONG one lane rather than across any, so
        // it crosses nothing. Answering with its start would cut every clip it
        // happened to begin over.
        return None;
    }
    Some(x0 + (x1 - x0) * ((lane - y0) / span))
}

/// ⛔ **One clip the stroke crosses, and what to do to it.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct CutAt {
    /// Which clip.
    pub clip: crate::ClipId,
    /// Where, in ticks.
    #[ts(type = "number")]
    pub tick: u64,
    /// ⛔ How long the crossfade is, in MILLISECONDS.
    ///
    /// ⛔ **Milliseconds, not ticks, and that is the point.** A tick is only a
    /// time once a tempo map says so, and the map lives in the project. The
    /// stroke's angle gives a duration; turning it into ticks is `ops::cut`'s
    /// job, on the side that holds the map — § 5 forbids the page working out a
    /// second answer.
    ///
    /// ⚠ It is what the stroke ASKED for. What each clip gets is clamped to
    /// what its two halves can support — see `supportable`.
    pub crossfade_ms: u32,
}

/// ⛔ **The crossfade a split can actually support**, in ticks.
///
/// ⛔ **Clamped to the SHORTER half.** A fade longer than either side reaches
/// past the material it is fading, which on the left is silence and on the right
/// is the next clip. § F-09 names this exactly.
///
/// ⚠ Halved because the fade is centred on the split: each side gives up half of
/// it.
#[must_use]
pub fn supportable(wanted: u64, from_start: u64, to_end: u64) -> u64 {
    let room = from_start.min(to_end).saturating_mul(2);
    wanted.min(room)
}
