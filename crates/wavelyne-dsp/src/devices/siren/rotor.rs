//! ⛔⛔ **THE ROTOR'S INERTIA** — TASK-461 (Freally Klaxon's plan, its FR-004 and § 8): a siren's
//! pitch is how fast its rotor turns, and a rotor is a heavy thing.
//!
//! ## ⛔ The equation
//!
//! The rotor's speed `s` (as a ratio of 440 Hz, so its pitch is `440·s`) obeys
//!
//! ```text
//! J ds/dt = τ_motor − b·s − c·s·|s|        J = 1, b = 1 / Spin-Down, c = drag · b
//! ```
//!
//! — viscous drag `b`, aerodynamic drag `c`, and a motor that, while it is on, is a speed servo
//! toward the target `s*`: `τ = K (s* − s) + b s* + c s*|s*|`, with `K = b (motor − 1)`. ⚠ The
//! feed-forward terms make `s*` the rest point whatever the drag; `motor` is how many times faster
//! the rotor spins up than it spins down. With the motor off nothing drives it: it spins down
//! through its drag alone. A **winding lag** delays the torque by a first-order lag (the surge of a
//! motor finding its speed), and a **surge** ripples it.
//!
//! ## ⛔ Its closed forms, which the tests hold the integrator to
//!
//! - **Spin-up, no aerodynamic drag, no lag:** `s(t) = s* + (s₀ − s*)·e^{−b·motor·t}`.
//! - **Spin-down, viscous only:** `s(t) = s₀·e^{−b t}` — the Spin-Down control is that time constant.
//! - **Spin-down, both drags:** `s(t) = b s₀ e^{−bt} / (b + c s₀ (1 − e^{−bt}))` (Bernoulli).
//!
//! ⚠ **Integrated by exponential Euler, one step a sample**: `ds/dt = F − Λ s` with `F` and `Λ`
//! frozen over the step, solved exactly — so the linear part is exact and the aerodynamic part is
//! first-order in a step of 1/48 000 s.

/// The ratio of 440 Hz a rotor turning at `pitch` (a MIDI note number, fractional) is.
#[inline]
pub(crate) fn speed_of(pitch: f64) -> f64 {
    ((pitch - 69.0) / 12.0).exp2()
}

/// ⛔ **One of the twelve rotors** — the physical constants a Rotor choice names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotorModel {
    /// What the Rotor selector calls it.
    pub name: &'static str,
    /// Aerodynamic drag against viscous at 440 Hz: `c = drag · b`.
    pub drag: f64,
    /// How many times faster it spins up than down (`≥ 1`).
    pub motor: f64,
    /// The winding's lag, in seconds — zero for a motor with none.
    pub lag_s: f64,
    /// How far the torque ripples, `0 ..= 0.2`.
    pub surge: f64,
    /// How fast it ripples, in hertz.
    pub surge_hz: f64,
}

/// ⛔⛔ **THE TWELVE ROTOR MODELS** (TASK-463), in the Rotor selector's order after `Off`.
///
/// ⚠ Each is a different body, and `the_twelve_rotors_are_twelve` holds that: a light hand crank
/// that spins up four times faster than it slows; an air-raid drum whose air drag is most of its
/// braking; a flywheel that hardly notices the motor; a loose bearing whose torque ripples.
pub const ROTOR_MODELS: [RotorModel; 12] = [
    RotorModel {
        name: "Hand Crank",
        drag: 0.2,
        motor: 4.0,
        lag_s: 0.0,
        surge: 0.0,
        surge_hz: 0.0,
    },
    RotorModel {
        name: "Brass Bell",
        drag: 0.6,
        motor: 3.0,
        lag_s: 0.04,
        surge: 0.0,
        surge_hz: 0.0,
    },
    RotorModel {
        name: "Fire Hall",
        drag: 1.2,
        motor: 2.5,
        lag_s: 0.08,
        surge: 0.02,
        surge_hz: 7.0,
    },
    RotorModel {
        name: "Air-Raid Drum",
        drag: 3.0,
        motor: 1.6,
        lag_s: 0.25,
        surge: 0.01,
        surge_hz: 3.5,
    },
    RotorModel {
        name: "Ship Horn",
        drag: 0.4,
        motor: 1.4,
        lag_s: 0.3,
        surge: 0.0,
        surge_hz: 0.0,
    },
    RotorModel {
        name: "Toy Whirler",
        drag: 0.05,
        motor: 8.0,
        lag_s: 0.0,
        surge: 0.05,
        surge_hz: 13.0,
    },
    RotorModel {
        name: "Heavy Flywheel",
        drag: 0.1,
        motor: 1.15,
        lag_s: 0.5,
        surge: 0.0,
        surge_hz: 0.0,
    },
    RotorModel {
        name: "Twin Rotor",
        drag: 0.8,
        motor: 2.0,
        lag_s: 0.12,
        surge: 0.06,
        surge_hz: 1.9,
    },
    RotorModel {
        name: "Dub Box",
        drag: 0.3,
        motor: 6.0,
        lag_s: 0.02,
        surge: 0.0,
        surge_hz: 0.0,
    },
    RotorModel {
        name: "Turbine",
        drag: 2.0,
        motor: 5.0,
        lag_s: 0.15,
        surge: 0.004,
        surge_hz: 41.0,
    },
    RotorModel {
        name: "Loose Bearing",
        drag: 0.7,
        motor: 2.2,
        lag_s: 0.06,
        surge: 0.15,
        surge_hz: 5.3,
    },
    RotorModel {
        name: "Motor Siren",
        drag: 1.5,
        motor: 3.5,
        lag_s: 0.18,
        surge: 0.03,
        surge_hz: 23.0,
    },
];

/// The Rotor selector's labels: `Off`, then the twelve.
pub(crate) const ROTOR_CHOICES: [&str; 13] = [
    "Off",
    ROTOR_MODELS[0].name,
    ROTOR_MODELS[1].name,
    ROTOR_MODELS[2].name,
    ROTOR_MODELS[3].name,
    ROTOR_MODELS[4].name,
    ROTOR_MODELS[5].name,
    ROTOR_MODELS[6].name,
    ROTOR_MODELS[7].name,
    ROTOR_MODELS[8].name,
    ROTOR_MODELS[9].name,
    ROTOR_MODELS[10].name,
    ROTOR_MODELS[11].name,
];

/// ⛔ **One rotor's state**: how fast it turns, the torque its winding has built, and its ripple.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Rotor {
    /// Its speed, as a ratio of 440 Hz. ⚠ Never below zero: a siren does not turn backwards.
    pub(crate) speed: f64,
    /// The torque the winding has built so far.
    torque: f64,
    /// The ripple's phase, in turns.
    ripple: f64,
}

impl Rotor {
    /// ⛔ **One step of `dt` seconds** toward `target` (a speed), the motor `on` or not, its linear
    /// spin-down time constant `spin_down_s`. Answers the speed.
    ///
    /// ⚠ The audio thread: arithmetic only.
    #[inline]
    pub(crate) fn step(
        &mut self,
        model: &RotorModel,
        target: f64,
        on: bool,
        spin_down_s: f64,
        dt: f64,
    ) -> f64 {
        let b = 1.0 / spin_down_s.max(1e-3);
        let c = model.drag.max(0.0) * b;
        let gain = b * (model.motor.max(1.0) - 1.0);
        let target = target.max(0.0);
        let hold = b.mul_add(target, c * target * target);
        let ripple = if on && model.surge > 0.0 {
            self.ripple = (self.ripple + model.surge_hz * dt).fract();
            model
                .surge
                .mul_add((core::f64::consts::TAU * self.ripple).sin(), 1.0)
        } else {
            1.0
        };
        let (feed, rate) = if model.lag_s > 0.0 {
            // ⛔ The winding: the torque the servo asks for, reached through a first-order lag.
            let asked = if on {
                gain.mul_add(target - self.speed, hold) * ripple
            } else {
                0.0
            };
            let follow = 1.0 - (-dt / model.lag_s).exp();
            self.torque = follow.mul_add(asked - self.torque, self.torque);
            (self.torque, c.mul_add(self.speed.abs(), b))
        } else if on {
            // ⛔ No lag: the servo's own term folds into the rate, so the linear part is exact.
            self.torque = 0.0;
            (
                gain.mul_add(target, hold) * ripple,
                (gain * ripple + c.mul_add(self.speed.abs(), b)),
            )
        } else {
            self.torque = 0.0;
            (0.0, c.mul_add(self.speed.abs(), b))
        };
        let rest = if rate > 0.0 { feed / rate } else { self.speed };
        self.speed = ((self.speed - rest) * (-rate * dt).exp() + rest).max(0.0);
        self.speed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 48_000.0;

    /// A model with only the parts a closed form allows.
    fn plain(drag: f64, motor: f64) -> RotorModel {
        RotorModel {
            name: "plain",
            drag,
            motor,
            lag_s: 0.0,
            surge: 0.0,
            surge_hz: 0.0,
        }
    }

    /// The worst relative gap over `seconds` between the integrator and `closed`.
    fn worst_gap(
        mut rotor: Rotor,
        model: &RotorModel,
        target: f64,
        on: bool,
        down_s: f64,
        seconds: f64,
        closed: impl Fn(f64) -> f64,
    ) -> f64 {
        let mut worst = 0.0_f64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let steps = (seconds / DT) as usize;
        for n in 1..=steps {
            let got = rotor.step(model, target, on, down_s, DT);
            #[allow(clippy::cast_precision_loss)]
            let want = closed(n as f64 * DT);
            // ⚠ Relative to where it started or where it is going, whichever is larger, so a tail
            // near zero is not divided by nothing.
            let scale = want.abs().max(0.05);
            worst = worst.max((got - want).abs() / scale);
        }
        worst
    }

    /// ⛔⛔ **TASK-461's Verify: the rotor's ODE against its closed form** — the step response of a
    /// motor switched on (within 0.5 %, FR-004), at every end of the Spin-Down dial.
    #[test]
    fn the_spin_up_follows_its_closed_form() {
        for down in [0.2, 1.0, 4.0, 12.0] {
            for motor in [1.0, 3.0, 8.0] {
                let model = plain(0.0, motor);
                let gap = worst_gap(Rotor::default(), &model, 1.5, true, down, down * 3.0, |t| {
                    1.5 * (1.0 - (-motor * t / down).exp())
                });
                assert!(
                    gap < 0.005,
                    "spin-down {down} s, motor {motor}: {gap:.5} off"
                );
            }
        }
    }

    /// ⛔ **The spin-down, viscous drag only**: the Spin-Down control IS its time constant —
    /// 0.2 s to 12 s, both ends.
    #[test]
    fn the_spin_down_is_the_time_the_dial_says() {
        for down in [0.2, 0.5, 2.0, 12.0] {
            let rotor = Rotor {
                speed: 2.0,
                ..Rotor::default()
            };
            let gap = worst_gap(rotor, &plain(0.0, 3.0), 0.0, false, down, down * 4.0, |t| {
                2.0 * (-t / down).exp()
            });
            assert!(gap < 0.005, "spin-down {down} s: {gap:.5} off");
        }
    }

    /// ⛔ **The spin-down with air drag too** — the Bernoulli closed form, the drag heavy and
    /// light, the rotor fast and slow.
    #[test]
    fn the_spin_down_with_air_drag_follows_its_closed_form() {
        for drag in [0.5, 3.0] {
            for start in [0.5, 2.0] {
                let down = 3.0;
                let b = 1.0 / down;
                let c = drag * b;
                let rotor = Rotor {
                    speed: start,
                    ..Rotor::default()
                };
                let gap = worst_gap(rotor, &plain(drag, 2.0), 0.0, false, down, 8.0, |t| {
                    let fall = (-b * t).exp();
                    b * start * fall / (b + c * start * (1.0 - fall))
                });
                assert!(gap < 0.005, "drag {drag}, from {start}: {gap:.5} off");
            }
        }
    }

    /// ⛔ Every rotor rests at the target whatever its drag, lag and ripple — the feed-forward
    /// holds it there — and never turns backwards.
    #[test]
    fn every_rotor_comes_to_rest_at_its_target() {
        for model in &ROTOR_MODELS {
            let mut rotor = Rotor::default();
            let mut low = f64::MAX;
            for _ in 0..(48_000 * 20) {
                low = low.min(rotor.step(model, 1.2, true, 1.0, DT));
            }
            let mut sum = 0.0;
            for _ in 0..48_000 {
                sum += rotor.step(model, 1.2, true, 1.0, DT);
            }
            let mean = sum / 48_000.0;
            assert!((mean - 1.2).abs() < 0.012, "{} rests at {mean}", model.name);
            assert!(low >= 0.0);
        }
    }

    /// ⛔ **The twelve are twelve**: each spins up and down along its own curve.
    #[test]
    fn the_twelve_rotors_are_twelve() {
        let curve = |model: &RotorModel| -> Vec<f64> {
            let mut rotor = Rotor::default();
            let mut points = Vec::new();
            for n in 0..(48_000 * 3) {
                let speed = rotor.step(model, 1.0, n < 48_000 * 2, 1.5, DT);
                if n % 4_800 == 0 {
                    points.push(speed);
                }
            }
            points
        };
        let curves: Vec<Vec<f64>> = ROTOR_MODELS.iter().map(curve).collect();
        for (a, first) in curves.iter().enumerate() {
            for (b, second) in curves.iter().enumerate().skip(a + 1) {
                let apart = first
                    .iter()
                    .zip(second)
                    .map(|(x, y)| (x - y).abs())
                    .fold(0.0, f64::max);
                assert!(
                    apart > 0.02,
                    "{} and {} turn the same way ({apart})",
                    ROTOR_MODELS[a].name,
                    ROTOR_MODELS[b].name
                );
            }
        }
    }
}
