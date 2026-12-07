//! ⛔ **The tone shapers** — shelves at 6 and 12 dB, a bell, and a bass lift.
//!
//! **Shape** (`ShapeRole::Gain`) is the gain, −24 dB at −100 % to +24 dB at +100 %; the resonance
//! sharpens the 12 dB shelves (a bump before the shelf) and narrows the bell. The 12 dB shelves
//! and the bell are the trapezoidal state-variable filter's own mixes of its three outputs
//! (published by Andrew Simper, *Linear Trapezoidal State Variable Filter*, 2013); the 6 dB
//! shelves are one-poles. **Bass Lift** is the low shelf at its cutoff with its lift through a
//! soft clip, so a bass gains weight and a little grit without its peaks growing.

use super::math::{self, soft, stage_response, Cx, Drive, OnePole, Stage};
use super::{FilterModel, FilterSettings};

/// What a mode is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A first-order low shelf.
    LowShelf6,
    /// A second-order low shelf.
    LowShelf12,
    /// A bell.
    Bell,
    /// A first-order high shelf.
    HighShelf6,
    /// A second-order high shelf.
    HighShelf12,
    /// The low shelf, its lift saturated.
    BassLift,
}

/// The modes, in the model's order.
const KINDS: [Kind; 6] = [
    Kind::LowShelf6,
    Kind::LowShelf12,
    Kind::Bell,
    Kind::HighShelf6,
    Kind::HighShelf12,
    Kind::BassLift,
];

/// The most a shape lifts or cuts, in decibels.
pub const RANGE_DB: f64 = 24.0;

/// One channel's plan for a segment: the stage (or pole) and its output mix.
#[derive(Clone, Copy, Debug, Default)]
struct Plan {
    /// The stage.
    stage: Stage,
    /// The one-pole.
    pole: OnePole,
    /// `m0·x + m1·v1 + m2·v2` (for a one-pole, `m1` scales the low pass).
    m: [f64; 3],
}

/// ⛔ The tone shapers, for every voice of one unit.
#[derive(Clone, Debug, Default)]
pub struct Eq {
    /// Each voice's two channels' `[ic1, ic2]` (a one-pole uses the first).
    states: Vec<[[f64; 2]; 2]>,
}

/// The mode at an index; past the end, the first.
fn kind(index: usize) -> Kind {
    KINDS.get(index).copied().unwrap_or(KINDS[0])
}

/// The gain at a shape, in decibels.
fn gain_db(kind: Kind, shape: f64) -> f64 {
    let shape = if shape.is_finite() {
        shape.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    if kind == Kind::BassLift {
        // Always a lift: +3 dB to +15 dB.
        9.0 + 6.0 * shape
    } else {
        RANGE_DB * shape
    }
}

impl Eq {
    /// The plan at a cutoff. `g` is the unscaled gain; returns the plan and the gain the
    /// response is drawn against.
    fn plan(kind: Kind, cutoff: f64, settings: &FilterSettings) -> (Plan, f64) {
        let g = math::warp(cutoff, settings.rate);
        let a = 10.0_f64.powf(gain_db(kind, settings.shape) / 40.0);
        let r = settings.resonance.clamp(0.0, 1.0);
        let q = core::f64::consts::FRAC_1_SQRT_2 * (1.0 + 6.0 * r);
        let k = 1.0 / q;
        let mut plan = Plan::default();
        let drawn = match kind {
            Kind::LowShelf12 | Kind::BassLift => {
                let g = g / a.sqrt();
                plan.stage = Stage::new(g, k);
                plan.m = [1.0, k * (a - 1.0), a * a - 1.0];
                g
            }
            Kind::HighShelf12 => {
                let g = g * a.sqrt();
                plan.stage = Stage::new(g, k);
                plan.m = [a * a, k * (1.0 - a) * a, 1.0 - a * a];
                g
            }
            Kind::Bell => {
                let k = 1.0 / (q * a);
                plan.stage = Stage::new(g, k);
                plan.m = [1.0, k * (a * a - 1.0), 0.0];
                g
            }
            Kind::LowShelf6 => {
                // H = 1 + (G − 1)·low, the low pass's corner at cutoff / √G.
                let big = a * a;
                let g = g / big.sqrt();
                plan.pole = OnePole::new(g);
                plan.m = [1.0, big - 1.0, 0.0];
                g
            }
            Kind::HighShelf6 => {
                // H = 1 + (G − 1)·high = G − (G − 1)·low, the corner at cutoff·√G.
                let big = a * a;
                let g = g * big.sqrt();
                plan.pole = OnePole::new(g);
                plan.m = [big, 1.0 - big, 0.0];
                g
            }
        };
        (plan, drawn)
    }

    /// ⛔ The response, as a complex number.
    #[must_use]
    pub fn response(&self, settings: &FilterSettings, freq: f64) -> Cx {
        let kind = kind(settings.mode);
        let (plan, g) = Self::plan(kind, settings.cutoff, settings);
        let w = math::analog(freq, settings.rate, g);
        let h = match kind {
            Kind::LowShelf6 | Kind::HighShelf6 => {
                Cx::real(plan.m[0]) + math::one_pole_response(w).scale(plan.m[1])
            }
            _ => {
                let (low, band, _) = stage_response(w, plan.stage.k);
                Cx::real(plan.m[0]) + band.scale(plan.m[1]) + low.scale(plan.m[2])
            }
        };
        math::mixed(h, settings.mix)
    }
}

impl FilterModel for Eq {
    fn prepare(&mut self, _rate: f64, voices: usize) {
        self.states = vec![[[0.0; 2]; 2]; voices];
    }

    fn reset(&mut self) {
        self.states.fill([[0.0; 2]; 2]);
    }

    fn reset_voice(&mut self, voice: usize) {
        if let Some(state) = self.states.get_mut(voice) {
            *state = [[0.0; 2]; 2];
        }
    }

    fn process(
        &mut self,
        voice: usize,
        settings: &FilterSettings,
        left: &mut [f64],
        right: &mut [f64],
    ) {
        let Some(states) = self.states.get_mut(voice) else {
            return;
        };
        let kind = kind(settings.mode);
        let drive = Drive::new(settings.drive, settings.clean);
        let mix = settings.mix.clamp(0.0, 1.0);
        for (channel, lane) in [left, right].into_iter().enumerate() {
            let (plan, _) = Self::plan(kind, settings.cutoff_of(channel), settings);
            let state = &mut states[channel];
            let [m0, m1, m2] = plan.m;
            for sample in lane.iter_mut() {
                let dry = math::finite(*sample);
                let x = drive.input(dry);
                let wet = match kind {
                    Kind::LowShelf6 | Kind::HighShelf6 => {
                        let low = plan.pole.low(&mut state[0], x);
                        m0 * x + m1 * low
                    }
                    Kind::BassLift => {
                        let (band, low) = plan.stage.tick(state, x);
                        // The lift alone, through a soft clip.
                        x + soft(m1 * band + m2 * low)
                    }
                    _ => {
                        let (band, low) = plan.stage.tick(state, x);
                        m0 * x + m1 * band + m2 * low
                    }
                };
                *sample = (wet * drive.pull - dry) * mix + dry;
            }
            *state = [math::clean(state[0]), math::clean(state[1])];
        }
    }

    fn response_db(&self, settings: &FilterSettings, freq: f64) -> f64 {
        self.response(settings, freq).db()
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(mode: usize, shape: f64, freq: f64) -> f64 {
        Eq::default().response_db(
            &FilterSettings {
                mode,
                cutoff: 1_000.0,
                shape,
                ..FilterSettings::default()
            },
            freq,
        )
    }

    #[test]
    fn the_shelves_and_the_bell_reach_their_gain() {
        for shape in [-1.0, -0.5, 0.5, 1.0] {
            let want = RANGE_DB * shape;
            assert!((at(0, shape, 5.0) - want).abs() < 0.05, "low 6");
            assert!((at(1, shape, 5.0) - want).abs() < 0.01, "low 12");
            assert!((at(2, shape, 1_000.0) - want).abs() < 1e-6, "bell");
            assert!((at(3, shape, 23_000.0) - want).abs() < 0.3, "high 6");
            assert!((at(4, shape, 23_500.0) - want).abs() < 0.1, "high 12");
            // Half the gain at the cutoff (in decibels) for every shelf.
            for mode in [0, 1, 3, 4] {
                assert!(
                    (at(mode, shape, 1_000.0) - want / 2.0).abs() < 0.05,
                    "{mode} middle"
                );
            }
            // Far from a bell, flat.
            assert!(at(2, shape, 20.0).abs() < 0.1);
        }
        // Flat at zero shape.
        for mode in 0..5 {
            assert!(at(mode, 0.0, 300.0).abs() < 1e-9);
        }
    }
}
