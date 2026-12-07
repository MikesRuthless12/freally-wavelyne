//! ⛔ **The four math units and the four trackers** — sources made from other sources.
//!
//! - **A math unit** takes two sources (*Input A*, *Input B*) and an *Amount* (`0 ..= 1`, itself
//!   a modulation destination) through one of sixteen operations ([`Operation`]). Its answer is
//!   kept to `-1 ..= 1`.
//! - **A tracker** reads one source through a drawn response curve (the patch's `ENVS` data; a
//!   straight line until drawn) and, with a *Glide*, eases to each new reading — velocity or the
//!   note as a drawn response, a pitch-wheel curve, a key-scaled map.
//!
//! ⚠ Units are worked out in order, once a tick, after every other source: a unit reading a later
//! unit (or itself) reads its value from the tick before, so a loop is a one-tick delay, never a
//! hang.

use super::shape::Shape;

/// The operations. ⚠ Order is `params::modulation::MATH_OPERATIONS`'.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Operation {
    /// A + B.
    #[default]
    Sum,
    /// A − B.
    Difference,
    /// A × B.
    Multiply,
    /// A ÷ B, B kept at least 0.05 from zero.
    Divide,
    /// The smaller.
    Minimum,
    /// The larger.
    Maximum,
    /// From A to B by the amount.
    Crossfade,
    /// A, eased: the amount sets how slowly (up to two seconds).
    Lag,
    /// One while A is over the amount (`-1 ..= 1` across it), zero below.
    Threshold,
    /// A moved by the amount (`-1 ..= 1` across it).
    Offset,
    /// A times the amount.
    Scale,
    /// A kept within ± the amount.
    Clamp,
    /// A's size, its sign dropped.
    Rectify,
    /// A rounded to steps (the amount: 1 to 16).
    Quantize,
    /// A upside down.
    Invert,
    /// A taken whenever B rises through one half, and held.
    SampleHold,
}

impl Operation {
    /// Every operation, in the selector's order.
    pub const ALL: [Self; 16] = [
        Self::Sum,
        Self::Difference,
        Self::Multiply,
        Self::Divide,
        Self::Minimum,
        Self::Maximum,
        Self::Crossfade,
        Self::Lag,
        Self::Threshold,
        Self::Offset,
        Self::Scale,
        Self::Clamp,
        Self::Rectify,
        Self::Quantize,
        Self::Invert,
        Self::SampleHold,
    ];

    /// The operation at a selector's index; past the end is Sum.
    #[must_use]
    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Self::Sum)
    }
}

/// ⛔ What a unit keeps between ticks (per voice): a lag's level, a hold's value and B's last
/// reading.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UnitState {
    /// The lag's level, or the value held.
    kept: f64,
    /// B, last tick.
    last_b: f64,
    /// Whether it has run since the note began.
    started: bool,
}

impl UnitState {
    /// Forget everything (a new note).
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// ⛔ **One unit's answer**, `-1 ..= 1`, `dt` seconds after its last.
#[must_use]
pub fn apply(op: Operation, a: f64, b: f64, amount: f64, state: &mut UnitState, dt: f64) -> f64 {
    let a = if a.is_finite() { a } else { 0.0 };
    let b = if b.is_finite() { b } else { 0.0 };
    let amount = if amount.is_finite() {
        amount.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let first = !state.started;
    state.started = true;
    let out = match op {
        Operation::Sum => a + b,
        Operation::Difference => a - b,
        Operation::Multiply => a * b,
        Operation::Divide => {
            let floor = if b < 0.0 { b.min(-0.05) } else { b.max(0.05) };
            a / floor
        }
        Operation::Minimum => a.min(b),
        Operation::Maximum => a.max(b),
        Operation::Crossfade => a + (b - a) * amount,
        Operation::Lag => {
            let seconds = 2.0 * amount * amount;
            if first || seconds <= 0.0 {
                state.kept = a;
            } else {
                let keep = (-dt / seconds).exp();
                state.kept = (state.kept - a) * keep + a;
            }
            state.kept
        }
        Operation::Threshold => {
            if a > 2.0 * amount - 1.0 {
                1.0
            } else {
                0.0
            }
        }
        Operation::Offset => a + 2.0 * amount - 1.0,
        Operation::Scale => a * amount,
        Operation::Clamp => a.clamp(-amount, amount),
        Operation::Rectify => a.abs(),
        Operation::Quantize => {
            let steps = 1.0 + (amount * 15.0).round();
            (a * steps).round() / steps
        }
        Operation::Invert => -a,
        Operation::SampleHold => {
            if first || (state.last_b < 0.5 && b >= 0.5) {
                state.kept = a;
            }
            state.kept
        }
    };
    state.last_b = b;
    out.clamp(-1.0, 1.0)
}

/// ⛔ **A tracker's reading**: `input` (`0 ..= 1`, or `-1 ..= 1` for a two-way source, which is
/// mapped onto `0 ..= 1`) through `curve`, eased over `glide` seconds from `last` (`None` on the
/// note's first tick: no glide from nothing).
#[must_use]
pub fn track(
    input: f64,
    bipolar: bool,
    curve: &Shape,
    glide: f64,
    last: Option<f64>,
    dt: f64,
) -> f64 {
    let input = if input.is_finite() { input } else { 0.0 };
    let x = if bipolar { 0.5 * (input + 1.0) } else { input };
    let target = if curve.is_empty() {
        x.clamp(0.0, 1.0)
    } else {
        curve.value(x, false)
    };
    match last {
        Some(level) if glide > 0.0 && glide.is_finite() => {
            let keep = (-dt / glide).exp();
            (level - target) * keep + target
        }
        _ => target,
    }
}

#[cfg(test)]
mod tests {
    use super::super::shape::Point;
    use super::*;

    #[test]
    fn every_operation_does_what_it_says_and_stays_in_range() {
        let run = |op, a, b, amount| apply(op, a, b, amount, &mut UnitState::default(), 0.001);
        assert_eq!(run(Operation::Sum, 0.25, 0.5, 0.0), 0.75);
        assert_eq!(run(Operation::Sum, 0.75, 0.5, 0.0), 1.0);
        assert_eq!(run(Operation::Difference, 0.25, 0.5, 0.0), -0.25);
        assert_eq!(run(Operation::Multiply, -0.5, 0.5, 0.0), -0.25);
        assert!((run(Operation::Divide, 0.02, 0.0, 0.0) - 0.4).abs() < 1e-12);
        assert_eq!(run(Operation::Minimum, 0.2, -0.3, 0.0), -0.3);
        assert_eq!(run(Operation::Maximum, 0.2, -0.3, 0.0), 0.2);
        assert_eq!(run(Operation::Crossfade, 0.0, 1.0, 0.25), 0.25);
        assert_eq!(run(Operation::Threshold, 0.1, 0.0, 0.5), 1.0);
        assert_eq!(run(Operation::Threshold, -0.1, 0.0, 0.5), 0.0);
        assert!((run(Operation::Offset, 0.1, 0.0, 0.75) - 0.6).abs() < 1e-12);
        assert_eq!(run(Operation::Scale, 0.8, 0.0, 0.5), 0.4);
        assert_eq!(run(Operation::Clamp, 0.8, 0.0, 0.5), 0.5);
        assert_eq!(run(Operation::Rectify, -0.8, 0.0, 0.0), 0.8);
        assert_eq!(run(Operation::Quantize, 0.33, 0.0, 0.0), 0.0);
        assert_eq!(run(Operation::Quantize, 0.33, 0.0, 3.0 / 15.0), 0.25);
        assert_eq!(run(Operation::Invert, 0.3, 0.0, 0.0), -0.3);
        for op in Operation::ALL {
            for (a, b) in [
                (1.0, 1.0),
                (-1.0, 1.0),
                (1.0, -0.0),
                (f64::NAN, f64::INFINITY),
            ] {
                let out = run(op, a, b, 1.0);
                assert!((-1.0..=1.0).contains(&out), "{op:?} {out}");
            }
        }
    }

    #[test]
    fn a_lag_eases_and_a_hold_waits_for_its_trigger() {
        let mut state = UnitState::default();
        assert_eq!(apply(Operation::Lag, 0.0, 0.0, 0.5, &mut state, 0.01), 0.0);
        let next = apply(Operation::Lag, 1.0, 0.0, 0.5, &mut state, 0.01);
        // Half a second's time constant, a hundredth of a second on.
        assert!((next - (1.0 - (-0.02_f64).exp())).abs() < 1e-12);
        let mut hold = UnitState::default();
        assert_eq!(
            apply(Operation::SampleHold, 0.3, 0.0, 0.0, &mut hold, 0.01),
            0.3
        );
        assert_eq!(
            apply(Operation::SampleHold, 0.6, 0.2, 0.0, &mut hold, 0.01),
            0.3
        );
        assert_eq!(
            apply(Operation::SampleHold, 0.7, 0.9, 0.0, &mut hold, 0.01),
            0.7
        );
        assert_eq!(
            apply(Operation::SampleHold, 0.1, 0.95, 0.0, &mut hold, 0.01),
            0.7
        );
    }

    #[test]
    fn a_tracker_reads_through_its_curve_and_glides() {
        // A drawn velocity response: soft notes stay soft, then it rises steeply.
        let curve = Shape::new(vec![
            Point::at(0.0, 0.0),
            Point::at(0.5, 0.1),
            Point::at(1.0, 1.0),
        ])
        .expect("sound");
        assert!((track(0.25, false, &curve, 0.0, None, 0.0) - 0.05).abs() < 1e-7);
        assert!((track(0.75, false, &curve, 0.0, None, 0.0) - 0.55).abs() < 1e-7);
        // A two-way source is laid across the curve: its centre at the curve's middle.
        assert!((track(0.0, true, &curve, 0.0, None, 0.0) - 0.1).abs() < 1e-7);
        // Undrawn: the reading itself.
        assert_eq!(track(0.3, false, &Shape::default(), 0.0, None, 0.0), 0.3);
        // A glide eases from the last reading.
        let eased = track(1.0, false, &Shape::default(), 0.1, Some(0.0), 0.01);
        assert!((eased - (1.0 - (-0.1_f64).exp())).abs() < 1e-12);
    }
}
