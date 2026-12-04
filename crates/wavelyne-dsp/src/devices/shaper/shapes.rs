//! ⛔ **`Wavelyne Shaper`'s own shapes** — every curve it ships, made here in code (TASK-649): the
//! line each lane plays before anything is drawn, the sixteen one-knob duck shapes, and the quick
//! shapes a face offers (a pump, a gate, a tape stop, a slow-down, a stutter, a reverse, the
//! basic waves). ⛔ None of them is anybody else's preset or curve: each is a few points of ours.

use super::controls::{kind, KINDS};
use super::curve::{Curve, Point, Segment};

/// A curve from points this file wrote, known sound. ⚠ Falls back to a level line rather than
/// panicking, which a test holds never happens (`every_shape_of_ours_is_a_sound_curve`).
fn of(points: &[Point]) -> Curve {
    Curve::from_points(points).unwrap_or_else(|| Curve::flat(1.0))
}

/// ⛔ **What lane A of `kind` plays before anything is drawn.**
#[must_use]
pub fn default_a(kind: usize) -> Curve {
    match kind {
        // A quarter-note pump: silent on the beat, back with a fast-then-slow bow.
        kind::VOLUME => pump(),
        kind::PAN => sine(),
        kind::WIDTH => of(&[
            Point::new(0.0, 0.5),
            Point::shaped(0.5, 1.0, Segment::SCurve, 0.0),
            Point::shaped(1.0, 0.5, Segment::SCurve, 0.0),
        ]),
        kind::FILTER => of(&[
            Point::new(0.0, 0.25),
            Point::shaped(0.5, 1.0, Segment::SCurve, 0.0),
            Point::shaped(1.0, 0.25, Segment::SCurve, 0.0),
        ]),
        // Half speed across the cycle — the slow-down a producer turns the time shaper on for.
        kind::TIME => half_time(0.5),
        // A burst on the beat, gone by the second sixteenth of the cycle.
        kind::NOISE => of(&[
            Point::new(0.0, 1.0),
            Point::shaped(0.25, 0.0, Segment::Curve, -0.5),
            Point::new(1.0, 0.0),
        ]),
        kind::CRUSH => of(&[
            Point::new(0.0, 1.0),
            Point::shaped(0.5, 0.0, Segment::SCurve, 0.0),
            Point::shaped(1.0, 1.0, Segment::SCurve, 0.0),
        ]),
        // Hardest on the beat.
        kind::DRIVE => of(&[
            Point::new(0.0, 1.0),
            Point::shaped(1.0, 0.2, Segment::Curve, -0.4),
        ]),
        // Level, then a dive down the last eighth.
        kind::PITCH => of(&[
            Point::new(0.0, 0.5),
            Point::new(0.875, 0.5),
            Point::shaped(1.0, 0.25, Segment::Curve, 0.3),
        ]),
        kind::COMB => of(&[
            Point::new(0.0, 0.0),
            Point::shaped(0.5, 1.0, Segment::SCurve, 0.0),
            Point::shaped(1.0, 0.0, Segment::SCurve, 0.0),
        ]),
        // A send on the last quarter only: a throw.
        kind::REVERB => of(&[
            Point::new(0.0, 0.0),
            Point::new(0.75, 0.0),
            Point::new(0.75, 1.0),
            Point::new(1.0, 1.0),
        ]),
        _ => Curve::flat(1.0),
    }
}

/// ⛔ **What lane B of `kind` plays before anything is drawn**: the filter at a third of its
/// resonance, the noise at its own pitch, the crusher's rate following lane A's shape, the comb
/// at most of its feedback, the reverb returning in full.
#[must_use]
pub fn default_b(kind: usize) -> Curve {
    match kind {
        kind::FILTER | kind::NOISE => Curve::flat(0.5),
        kind::CRUSH => default_a(kind::CRUSH),
        kind::COMB => Curve::flat(0.7),
        _ => Curve::flat(1.0),
    }
}

/// Every kind's two default lanes, `[kind][lane]`.
#[must_use]
pub fn defaults() -> [[Curve; 2]; KINDS] {
    let mut out = [[Curve::flat(1.0); 2]; KINDS];
    for (index, lanes) in out.iter_mut().enumerate() {
        *lanes = [default_a(index), default_b(index)];
    }
    out
}

// ─────────────────────────────────────────────────────────────────────────────
// The duck shapes
// ─────────────────────────────────────────────────────────────────────────────

/// How many one-knob duck shapes there are (the selector's list less its Off).
pub const DUCKS: usize = 16;

/// ⛔⛔ **One-knob duck shape `index`** (0 → 15, the selector's order less Off), drawn across the
/// duck's own length (Volume Duck Length of the cycle); after it the curve holds its last level.
/// Five families: eight standard ducks, two for a sub, two kick trims, two inverse swells and two
/// rhythmic pulses.
#[must_use]
pub fn duck(index: usize) -> Curve {
    match index {
        // Standard ducks.
        0 => of(&[
            Point::new(0.0, 0.0),
            Point::shaped(1.0, 1.0, Segment::Curve, -0.5),
        ]),
        1 => of(&[
            Point::new(0.0, 0.0),
            Point::new(0.15, 0.0),
            Point::shaped(1.0, 1.0, Segment::Curve, -0.3),
        ]),
        2 => of(&[
            Point::new(0.0, 0.1),
            Point::shaped(0.35, 1.0, Segment::Curve, -0.6),
            Point::new(1.0, 1.0),
        ]),
        3 => of(&[
            Point::new(0.0, 0.0),
            Point::shaped(0.6, 0.2, Segment::Curve, 0.2),
            Point::shaped(1.0, 1.0, Segment::SCurve, 0.0),
        ]),
        4 => of(&[
            Point::new(0.0, 0.0),
            Point::shaped(1.0, 1.0, Segment::SCurve, 0.0),
        ]),
        5 => of(&[
            Point::new(0.0, 0.0),
            Point::shaped(0.5, 0.05, Segment::Curve, 0.0),
            Point::shaped(1.0, 1.0, Segment::Curve, 0.3),
        ]),
        // The hit's first instant kept, then the duck.
        6 => of(&[
            Point::new(0.0, 1.0),
            Point::new(0.03, 1.0),
            Point::new(0.03, 0.0),
            Point::new(0.25, 0.0),
            Point::shaped(1.0, 1.0, Segment::Curve, -0.5),
        ]),
        7 => of(&[
            Point::new(0.0, 0.5),
            Point::shaped(1.0, 1.0, Segment::Curve, -0.5),
        ]),
        // For a sub.
        8 => of(&[
            Point::new(0.0, 0.0),
            Point::new(0.3, 0.0),
            Point::shaped(1.0, 1.0, Segment::Curve, -0.4),
        ]),
        9 => of(&[
            Point::new(0.0, 0.2),
            Point::shaped(0.6, 0.6, Segment::Curve, 0.0),
            Point::shaped(1.0, 1.0, Segment::SCurve, 0.0),
        ]),
        // Kick trims: the click taken off; the tail taken off.
        10 => of(&[
            Point::new(0.0, 0.0),
            Point::shaped(0.05, 1.0, Segment::SCurve, 0.0),
            Point::new(1.0, 1.0),
        ]),
        11 => of(&[
            Point::new(0.0, 1.0),
            Point::new(0.4, 1.0),
            Point::shaped(0.6, 0.0, Segment::SCurve, 0.0),
            Point::new(1.0, 0.0),
        ]),
        // Inverse swells.
        12 => of(&[
            Point::new(0.0, 0.0),
            Point::shaped(1.0, 1.0, Segment::Curve, 0.6),
        ]),
        13 => of(&[
            Point::new(0.0, 0.0),
            Point::shaped(1.0, 1.0, Segment::Power, 0.67),
        ]),
        // Rhythmic pulses.
        14 => of(&[
            Point::new(0.0, 0.0),
            Point::shaped(0.5, 1.0, Segment::Curve, -0.5),
            Point::new(0.5, 0.0),
            Point::shaped(1.0, 1.0, Segment::Curve, -0.5),
        ]),
        _ => of(&[
            Point::new(0.0, 0.0),
            Point::shaped(1.0 / 3.0, 1.0, Segment::Curve, -0.5),
            Point::new(1.0 / 3.0, 0.0),
            Point::shaped(2.0 / 3.0, 1.0, Segment::Curve, -0.5),
            Point::new(2.0 / 3.0, 0.0),
            Point::shaped(1.0, 1.0, Segment::Curve, -0.5),
        ]),
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Quick shapes
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ A pump: silent on the beat, back by the cycle's middle with a fast-then-slow bow.
#[must_use]
pub fn pump() -> Curve {
    of(&[
        Point::new(0.0, 0.0),
        Point::shaped(0.5, 1.0, Segment::Curve, -0.6),
        Point::new(1.0, 1.0),
    ])
}

/// ⛔ A gate of `steps` even steps across the cycle (1 → 31), each open for `duty` of its step.
#[must_use]
pub fn gate(steps: usize, duty: f32) -> Curve {
    let steps = steps.clamp(1, 31);
    let duty = duty.clamp(0.05, 0.95);
    let mut points = [Point::new(0.0, 0.0); 64];
    let mut count = 0;
    #[allow(clippy::cast_precision_loss)]
    let width = 1.0 / steps as f32;
    for step in 0..steps {
        #[allow(clippy::cast_precision_loss)]
        let start = step as f32 * width;
        // ⚠ Every segment held, so each edge is a jump rather than a ramp.
        points[count] = Point::shaped(start, 1.0, Segment::Hold, 0.0);
        points[count + 1] = Point::shaped(start + width * duty, 0.0, Segment::Hold, 0.0);
        count += 2;
    }
    points[count] = Point::shaped(1.0, 1.0, Segment::Hold, 0.0);
    count += 1;
    of(&points[..count])
}

/// ⛔⛔ **A tape stop across the cycle** — for the time shaper with its range the cycle: the read
/// falls behind as `x²/2`, so the speed falls evenly from full to nothing and stops exactly on the
/// cycle's end (a square law is [`Segment::Power`] at a tension of ⅓).
#[must_use]
pub fn tape_stop() -> Curve {
    of(&[
        Point::new(0.0, 1.0),
        Point::shaped(1.0, 0.5, Segment::Power, 1.0 / 3.0),
    ])
}

/// ⛔ **A tape-style slow-down to `speed`** (½, ⅔, ¼ …) across the cycle, for the time shaper
/// with its range the cycle: the read falls behind by `(1 − speed)` of a cycle per cycle and
/// catches up at its end.
#[must_use]
pub fn half_time(speed: f32) -> Curve {
    let speed = speed.clamp(0.0, 1.0);
    of(&[Point::new(0.0, 1.0), Point::new(1.0, speed)])
}

/// ⛔ **A stutter**: the cycle's first `1/slices` played `slices` times — for the time shaper with
/// its range the cycle.
#[must_use]
pub fn stutter(slices: usize) -> Curve {
    let slices = slices.clamp(2, 16);
    // ⚠ Stairs of `slices` steps from the top to the bottom: step k reads k slices back.
    #[allow(clippy::cast_precision_loss)]
    let tension = (slices as f32 - 2.0) / 14.0 * 2.0 - 1.0;
    of(&[
        Point::new(0.0, 1.0),
        Point::shaped(1.0, 0.0, Segment::Stairs, tension),
    ])
}

/// ⛔ **Backwards**: the cycle's second half plays the first half reversed — for the time shaper
/// with its range the cycle.
#[must_use]
pub fn reverse() -> Curve {
    of(&[
        Point::new(0.0, 1.0),
        Point::new(0.5, 1.0),
        Point::new(1.0, 0.0),
    ])
}

/// A sine-like swing from the middle, up, down and back.
#[must_use]
pub fn sine() -> Curve {
    of(&[
        Point::new(0.0, 0.5),
        Point::shaped(0.25, 1.0, Segment::SCurve, 0.0),
        Point::shaped(0.75, 0.0, Segment::SCurve, 0.0),
        Point::shaped(1.0, 0.5, Segment::SCurve, 0.0),
    ])
}

/// A triangle, top at the middle.
#[must_use]
pub fn triangle() -> Curve {
    of(&[
        Point::new(0.0, 0.0),
        Point::new(0.5, 1.0),
        Point::new(1.0, 0.0),
    ])
}

/// A rising ramp.
#[must_use]
pub fn ramp_up() -> Curve {
    of(&[Point::new(0.0, 0.0), Point::new(1.0, 1.0)])
}

/// A falling ramp.
#[must_use]
pub fn ramp_down() -> Curve {
    of(&[Point::new(0.0, 1.0), Point::new(1.0, 0.0)])
}

/// A square: up for the first half.
#[must_use]
pub fn square() -> Curve {
    of(&[
        Point::new(0.0, 1.0),
        Point::new(0.5, 1.0),
        Point::new(0.5, 0.0),
        Point::new(1.0, 0.0),
    ])
}
