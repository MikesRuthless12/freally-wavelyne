//! ⛔ **The first LFO** — six shapes, free or tempo-locked, one phase for every voice (Free) or
//! restarted at each note (Retrigger, One Shot), with a delay and a rise.
//!
//! ▶ Its value is a pure function of a phase ([`LfoShape::value`]), and its phase is a pure
//! function of time: in Free mode the engine's own sample clock, otherwise the voice's age. So
//! the LFO is the same however the host splits the stream. ⚠ TASK-669's builder adds the drawn
//! shapes, the path mode and nine more LFOs beside this one.

use crate::noise::Random;

/// The shapes. ⚠ Order is `params::modulation::LFO_SHAPES`'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoShape {
    /// A sine.
    Sine,
    /// A triangle.
    Triangle,
    /// A ramp up.
    SawUp,
    /// A ramp down.
    SawDown,
    /// A square.
    Square,
    /// A new random value each cycle, held.
    RandomSteps,
}

impl LfoShape {
    /// The shape at a selector's index; past the end is a sine.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Triangle,
            2 => Self::SawUp,
            3 => Self::SawDown,
            4 => Self::Square,
            5 => Self::RandomSteps,
            _ => Self::Sine,
        }
    }

    /// ⛔ **The value at `phase` cycles**, `-1 ..= 1`. `seed` picks the random steps.
    #[must_use]
    pub fn value(self, phase: f64, seed: u64) -> f64 {
        if !phase.is_finite() {
            return 0.0;
        }
        let cycle = phase.floor();
        let within = phase - cycle;
        match self {
            Self::Sine => (core::f64::consts::TAU * within).sin(),
            Self::Triangle => 4.0f64.mul_add(-(within - 0.5).abs(), 1.0),
            Self::SawUp => 2.0f64.mul_add(within, -1.0),
            Self::SawDown => 2.0f64.mul_add(-within, 1.0),
            Self::Square => {
                if within < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            Self::RandomSteps => {
                #[allow(clippy::cast_possible_truncation)]
                let index = cycle as i64 as u64;
                Random::new(seed ^ index.wrapping_mul(0x9E37_79B9_7F4A_7C15)).bipolar()
            }
        }
    }
}

/// How the LFO runs. ⚠ Order is `params::modulation::LFO_MODES`'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoMode {
    /// One phase for every voice, from the engine's clock.
    Free,
    /// Restarted at each note.
    Retrigger,
    /// Restarted at each note, and held at its end after one cycle.
    OneShot,
}

impl LfoMode {
    /// The mode at a selector's index; past the end is Free.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Retrigger,
            2 => Self::OneShot,
            _ => Self::Free,
        }
    }
}

/// ⛔ What the LFO's controls say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lfo {
    /// The shape.
    pub shape: LfoShape,
    /// Cycles a second.
    pub hz: f64,
    /// How it runs.
    pub mode: LfoMode,
    /// The start phase, in cycles.
    pub phase: f64,
    /// The delay before it rises, in seconds.
    pub delay: f64,
    /// The rise to full depth, in seconds.
    pub rise: f64,
}

impl Lfo {
    /// ⛔ **Its value**, `-1 ..= 1`, `clock_seconds` into the engine's run (Free) and
    /// `age_seconds` into the voice's (everything else, and the delay and rise always).
    #[must_use]
    pub fn value(&self, clock_seconds: f64, age_seconds: f64, seed: u64) -> f64 {
        let time = match self.mode {
            LfoMode::Free => clock_seconds,
            LfoMode::Retrigger | LfoMode::OneShot => age_seconds,
        };
        let mut phase = self.hz.mul_add(time, self.phase);
        if self.mode == LfoMode::OneShot {
            phase = phase.min(self.phase + 0.999_999);
        }
        let depth = if age_seconds < self.delay {
            0.0
        } else if self.rise > 0.0 {
            ((age_seconds - self.delay) / self.rise).min(1.0)
        } else {
            1.0
        };
        depth * self.shape.value(phase, seed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lfo(shape: LfoShape, mode: LfoMode) -> Lfo {
        Lfo {
            shape,
            hz: 2.0,
            mode,
            phase: 0.0,
            delay: 0.0,
            rise: 0.0,
        }
    }

    #[test]
    fn every_shape_stays_in_range_and_the_sine_is_a_sine() {
        for index in 0..6 {
            let shape = LfoShape::from_index(index);
            for step in 0..200 {
                let value = shape.value(f64::from(step) / 37.0, 9);
                assert!((-1.0..=1.0).contains(&value), "{shape:?}");
            }
        }
        let sine = lfo(LfoShape::Sine, LfoMode::Free);
        assert!((sine.value(0.125, 0.0, 0) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn free_follows_the_clock_and_retrigger_the_note() {
        let free = lfo(LfoShape::SawUp, LfoMode::Free);
        assert!((free.value(0.25, 0.0, 0) - 0.0).abs() < 1e-12);
        let retrigger = lfo(LfoShape::SawUp, LfoMode::Retrigger);
        assert!((retrigger.value(0.25, 0.0, 0) + 1.0).abs() < 1e-12);
        let once = lfo(LfoShape::SawUp, LfoMode::OneShot);
        assert!(once.value(9.0, 9.0, 0) > 0.99);
    }

    #[test]
    fn the_delay_and_rise_bring_it_in() {
        let mut slow = lfo(LfoShape::Square, LfoMode::Retrigger);
        slow.delay = 0.5;
        slow.rise = 1.0;
        assert_eq!(slow.value(0.0, 0.2, 0), 0.0);
        assert!((slow.value(0.0, 1.0, 0).abs() - 0.5).abs() < 1e-12);
        assert!((slow.value(0.0, 2.0, 0).abs() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn random_steps_hold_a_cycle_and_follow_the_seed() {
        let shape = LfoShape::RandomSteps;
        assert_eq!(shape.value(3.1, 5), shape.value(3.9, 5));
        assert_ne!(shape.value(3.1, 5), shape.value(4.1, 5));
        assert_ne!(shape.value(3.1, 5), shape.value(3.1, 6));
    }
}
