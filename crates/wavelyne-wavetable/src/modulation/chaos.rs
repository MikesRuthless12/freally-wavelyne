//! ⛔ **Two chaotic attractors, read as a pure function of time** — the LFOs' *Butterfly* and
//! *Spiral* kinds.
//!
//! ▶ A chaotic system is integrated step by step, so a voice that integrated its own would sound
//! different at every block size, and a free-running one could not be shared by every voice. So
//! each attractor is integrated **once, off the audio thread** (fourth-order Runge–Kutta over a
//! fixed start), its two axes normalised to `-1 ..= 1` and kept as a long loop whose end is
//! crossfaded into its start. An LFO then reads it like any other shape: a pure function of its
//! phase (and of a seeded offset into the loop), so it is block-size independent, shared by
//! voices in mono, and different per voice in poly.
//!
//! - **Butterfly**: the two-lobed system of three coupled equations from 1963 (σ 10, ρ 28,
//!   β 8/3), integrated at 0.01, every second step kept.
//! - **Spiral**: the single-band spiralling system of 1976 (a 0.2, b 0.2, c 5.7), integrated at
//!   0.1, every second step kept.
//!
//! Each keeps about [`PER_CYCLE`] points a turn, so the LFO's rate is roughly turns a second.

use std::sync::OnceLock;

/// The points in each loop.
pub const POINTS: usize = 1 << 14;

/// The points read per LFO cycle.
pub const PER_CYCLE: f64 = 32.0;

/// The points crossfaded where a loop meets its start.
const SEAM: usize = 1_024;

/// One attractor's loop: its first two axes.
pub struct Trajectory {
    /// The first axis, `-1 ..= 1`.
    x: Box<[f32]>,
    /// The second.
    y: Box<[f32]>,
}

/// The two, once built.
static TABLES: OnceLock<[Trajectory; 2]> = OnceLock::new();

/// One step of fourth-order Runge–Kutta on `field`.
fn step(state: [f64; 3], dt: f64, field: impl Fn([f64; 3]) -> [f64; 3]) -> [f64; 3] {
    let add =
        |a: [f64; 3], b: [f64; 3], s: f64| [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s];
    let k1 = field(state);
    let k2 = field(add(state, k1, dt / 2.0));
    let k3 = field(add(state, k2, dt / 2.0));
    let k4 = field(add(state, k3, dt));
    let mut out = state;
    for axis in 0..3 {
        out[axis] += dt / 6.0 * (k1[axis] + 2.0 * k2[axis] + 2.0 * k3[axis] + k4[axis]);
    }
    out
}

/// Integrate `field` from `start`, skipping a transient, keeping every `keep`th step.
fn integrate(
    start: [f64; 3],
    dt: f64,
    keep: usize,
    field: impl Fn([f64; 3]) -> [f64; 3] + Copy,
) -> Trajectory {
    let mut state = start;
    for _ in 0..4_000 {
        state = step(state, dt, field);
    }
    let total = POINTS + SEAM;
    let mut raw = [Vec::with_capacity(total), Vec::with_capacity(total)];
    for _ in 0..total {
        for _ in 0..keep {
            state = step(state, dt, field);
        }
        raw[0].push(state[0]);
        raw[1].push(state[1]);
    }
    // ⚠ The loop's start is crossfaded from the continuation past its end, so reading on from
    // the last point into the first is smooth.
    let axis = |values: &[f64]| -> Box<[f32]> {
        let blended: Vec<f64> = (0..POINTS)
            .map(|index| {
                if index < SEAM {
                    let w = index as f64 / SEAM as f64;
                    values[index] * w + values[POINTS + index] * (1.0 - w)
                } else {
                    values[index]
                }
            })
            .collect();
        let low = blended.iter().copied().fold(f64::INFINITY, f64::min);
        let high = blended.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let span = (high - low).max(1e-9);
        blended
            .iter()
            .map(|value| {
                #[allow(clippy::cast_possible_truncation)]
                let normal = (2.0 * (value - low) / span - 1.0) as f32;
                normal
            })
            .collect()
    };
    Trajectory {
        x: axis(&raw[0]),
        y: axis(&raw[1]),
    }
}

/// ⛔ **Build both loops**, once per process. Off the audio thread (`Engine::new` calls it).
pub fn prepare() {
    TABLES.get_or_init(|| {
        [
            integrate([0.1, 0.0, 0.0], 0.01, 2, |[x, y, z]| {
                [10.0 * (y - x), x * (28.0 - z) - y, x * y - 8.0 / 3.0 * z]
            }),
            integrate([1.0, 1.0, 0.0], 0.1, 2, |[x, y, z]| {
                [-y - z, x + 0.2 * y, 0.2 + z * (x - 5.7)]
            }),
        ]
    });
}

/// ⛔ **Attractor `which` (0 Butterfly, 1 Spiral) `cycles` in, offset by `offset` points**: its
/// two axes. The audio thread: reads only; `(0, 0)` if [`prepare`] has not run.
#[must_use]
pub fn at(which: usize, cycles: f64, offset: u64) -> (f64, f64) {
    let Some(trajectory) = TABLES.get().and_then(|tables| tables.get(which)) else {
        return (0.0, 0.0);
    };
    if !cycles.is_finite() {
        return (0.0, 0.0);
    }
    let place = cycles * PER_CYCLE;
    let whole = crate::warp::floor(place);
    let fraction = place - whole;
    #[allow(clippy::cast_possible_truncation)]
    let whole = whole as i64;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let base =
        (whole.rem_euclid(POINTS as i64) as usize + (offset % POINTS as u64) as usize) % POINTS;
    let next = (base + 1) % POINTS;
    let read = |axis: &[f32]| {
        let a = f64::from(axis[base]);
        (f64::from(axis[next]) - a) * fraction + a
    };
    (read(&trajectory.x), read(&trajectory.y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_attractors_stay_in_range_wander_and_join_their_loop_smoothly() {
        prepare();
        for which in 0..2 {
            let mut largest_step: f64 = 0.0;
            let mut low = f64::INFINITY;
            let mut high = f64::NEG_INFINITY;
            let mut last = at(which, 0.0, 0);
            for step in 1..=(POINTS * 2) {
                let now = at(which, step as f64 / PER_CYCLE, 0);
                for value in [now.0, now.1] {
                    assert!((-1.0..=1.0).contains(&value), "{which}: {value}");
                    low = low.min(value);
                    high = high.max(value);
                }
                largest_step = largest_step.max((now.0 - last.0).abs());
                last = now;
            }
            // It covers its range, never jumps (the seam included: a seam that did not join
            // would step by up to the whole range), and is the same twice.
            assert!(low < -0.9 && high > 0.9, "{which}: {low} {high}");
            assert!(largest_step < 0.6, "{which}: {largest_step}");
            assert_eq!(at(which, 12.34, 7), at(which, 12.34, 7));
            assert_ne!(at(which, 12.34, 7), at(which, 12.34, 9_000));
        }
        assert_eq!(at(5, 1.0, 0), (0.0, 0.0));
        assert_eq!(at(0, f64::NAN, 0), (0.0, 0.0));
    }
}
