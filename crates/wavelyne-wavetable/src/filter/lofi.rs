//! ⛔ **The lo-fi and ring types** — sample-and-hold (the cutoff is the hold rate) and ring
//! modulation (the cutoff is the carrier).
//!
//! - **Sample and Hold** (`ShapeRole::Bits`): the input held at the cutoff's rate, its steps
//!   quantised above zero shape (16 bits at a hair above zero to 2 at +100 %), fed back by the
//!   resonance.
//! - **Sample and Hold Smooth**: the same, then a 12 dB low pass at half the hold rate, as
//!   resonant as the resonance.
//! - **Ring Sine** (`ShapeRole::Carrier`): the input times a sine at the cutoff; above zero shape
//!   its octave blended in, below it squared off. The resonance feeds the output back in.
//! - **Ring Square** (`ShapeRole::Carrier`): the input times a soft square at the cutoff, its
//!   width moved by the shape.
//!
//! ⚠ None is linear, so [`Lofi::response`] is nominal (a flat line, the smooth one's low pass);
//! each has its own test of what it does.

use super::math::{self, soft, stage_response, Cx, Drive, Stage};
use super::{FilterModel, FilterSettings};

/// What a mode is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Held steps.
    Hold,
    /// Held steps, smoothed.
    HoldSmooth,
    /// Times a sine.
    RingSine,
    /// Times a square.
    RingSquare,
}

/// The modes, in the model's order.
const KINDS: [Kind; 4] = [
    Kind::Hold,
    Kind::HoldSmooth,
    Kind::RingSine,
    Kind::RingSquare,
];

/// One voice's channel.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lane {
    /// Where the hold clock is in its period, `0 ..= 1`.
    clock: f64,
    /// What is held.
    held: f64,
    /// The smoothing stage.
    stage: [f64; 2],
    /// The carrier, `(cos, sin)`.
    carrier: (f64, f64),
    /// The last output, fed back.
    last: f64,
}

impl Default for Lane {
    fn default() -> Self {
        Self {
            clock: 0.0,
            held: 0.0,
            stage: [0.0; 2],
            carrier: (1.0, 0.0),
            last: 0.0,
        }
    }
}

/// ⛔ The lo-fi and ring types, for every voice of one unit.
#[derive(Clone, Debug, Default)]
pub struct Lofi {
    /// One pair of lanes per voice.
    lanes: Vec<[Lane; 2]>,
}

/// The mode at an index; past the end, the first.
fn kind(index: usize) -> Kind {
    KINDS.get(index).copied().unwrap_or(KINDS[0])
}

/// A shape held to `−1 ..= 1`.
fn bipolar(shape: f64) -> f64 {
    if shape.is_finite() {
        shape.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// ⛔ The quantiser's steps across ±1 at a shape: none at zero and below.
#[must_use]
pub fn steps(shape: f64) -> Option<f64> {
    let shape = bipolar(shape);
    (shape > 0.0).then(|| (16.0 - 14.0 * shape).exp2())
}

/// `y` rounded to `steps` steps across ±1.
#[inline]
fn quantise(y: f64, steps: f64) -> f64 {
    #[allow(clippy::cast_possible_truncation)]
    let step = (y * steps + if y < 0.0 { -0.5 } else { 0.5 }) as i64;
    #[allow(clippy::cast_precision_loss)]
    let out = step as f64 / steps;
    out
}

impl Lofi {
    /// ⛔ The nominal response.
    #[must_use]
    pub fn response(&self, settings: &FilterSettings, freq: f64) -> Cx {
        let h = if kind(settings.mode) == Kind::HoldSmooth {
            let g = math::warp(0.5 * settings.cutoff, settings.rate);
            let w = math::analog(freq, settings.rate, g);
            stage_response(w, math::damping(settings.resonance)).0
        } else {
            Cx::real(1.0)
        };
        math::mixed(h, settings.mix)
    }
}

impl FilterModel for Lofi {
    fn prepare(&mut self, _rate: f64, voices: usize) {
        self.lanes = vec![[Lane::default(); 2]; voices];
    }

    fn reset(&mut self) {
        self.lanes.fill([Lane::default(); 2]);
    }

    fn reset_voice(&mut self, voice: usize) {
        if let Some(lanes) = self.lanes.get_mut(voice) {
            *lanes = [Lane::default(); 2];
        }
    }

    fn process(
        &mut self,
        voice: usize,
        settings: &FilterSettings,
        left: &mut [f64],
        right: &mut [f64],
    ) {
        let Some(lanes) = self.lanes.get_mut(voice) else {
            return;
        };
        let kind = kind(settings.mode);
        let drive = Drive::new(settings.drive, settings.clean);
        let mix = settings.mix.clamp(0.0, 1.0);
        let rate = settings.rate.max(1.0);
        let r = settings.resonance.clamp(0.0, 1.0);
        let shape = bipolar(settings.shape);
        let steps = steps(shape);
        for (channel, lane) in [left, right].into_iter().enumerate() {
            let hz = settings.cutoff_of(channel);
            let hz = if hz.is_finite() {
                hz.clamp(1.0, 0.5 * rate)
            } else {
                1_000.0
            };
            let state = &mut lanes[channel];
            match kind {
                Kind::Hold | Kind::HoldSmooth => {
                    let step = hz / rate;
                    let feedback = if kind == Kind::Hold { 0.9 * r } else { 0.0 };
                    let smooth = Stage::new(math::warp(0.5 * hz, rate), math::damping(r));
                    for sample in lane.iter_mut() {
                        let dry = math::finite(*sample);
                        let x = drive.input(dry);
                        state.clock += step;
                        if state.clock >= 1.0 {
                            state.clock -= 1.0;
                            let taken = soft(x + feedback * state.held);
                            state.held = match steps {
                                Some(steps) => quantise(taken, steps),
                                None => taken,
                            };
                        }
                        let wet = if kind == Kind::HoldSmooth {
                            smooth.tick(&mut state.stage, state.held).1
                        } else {
                            state.held
                        };
                        *sample = (wet * drive.pull - dry) * mix + dry;
                    }
                }
                Kind::RingSine | Kind::RingSquare => {
                    let omega = core::f64::consts::TAU * hz / rate;
                    let (cr, sr) = (omega.cos(), omega.sin());
                    let feedback = 0.9 * r;
                    let squareness = 1.0 + 6.0 * (-shape).max(0.0);
                    let square_norm = 1.0 / soft(squareness);
                    let octave = shape.max(0.0);
                    let width = 0.8 * shape;
                    let square_full = 1.0 / soft(8.0);
                    for sample in lane.iter_mut() {
                        let dry = math::finite(*sample);
                        let x = drive.input(dry);
                        let (c, s) = state.carrier;
                        // Turn the carrier, held to the unit circle.
                        let (c, s) = (c * cr - s * sr, s * cr + c * sr);
                        let norm = 1.5 - 0.5 * (c * c + s * s);
                        state.carrier = (c * norm, s * norm);
                        let c = state.carrier.0;
                        let carrier = if kind == Kind::RingSine {
                            let shaped = if squareness > 1.0 {
                                soft(c * squareness) * square_norm
                            } else {
                                c
                            };
                            shaped + octave * ((2.0 * c * c - 1.0) - shaped)
                        } else {
                            soft(8.0 * (c + width)) * square_full
                        };
                        let fed = soft(x + feedback * state.last);
                        let wet = fed * carrier;
                        state.last = wet;
                        *sample = (wet * drive.pull - dry) * mix + dry;
                    }
                }
            }
            state.held = math::clean(state.held);
            state.stage = [math::clean(state.stage[0]), math::clean(state.stage[1])];
            state.last = math::clean(state.last);
            if !(state.carrier.0.is_finite() && state.carrier.1.is_finite()) {
                state.carrier = (1.0, 0.0);
            }
            if !state.clock.is_finite() {
                state.clock = 0.0;
            }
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
    use crate::testing::amplitude_at;
    use core::f64::consts::TAU;

    fn run(mode: usize, cutoff: f64, shape: f64, input: &[f64]) -> Vec<f64> {
        let mut model = Lofi::default();
        model.prepare(48_000.0, 1);
        let set = FilterSettings {
            mode,
            cutoff,
            shape,
            ..FilterSettings::default()
        };
        let mut left = input.to_vec();
        let mut right = input.to_vec();
        for (l, r) in left.chunks_mut(32).zip(right.chunks_mut(32)) {
            model.process(0, &set, l, r);
        }
        left
    }

    #[test]
    fn a_hold_holds_for_its_period_and_quantises_to_its_steps() {
        let input: Vec<f64> = (0..4_800)
            .map(|n| (TAU * 50.0 * f64::from(n) / 48_000.0).sin() * 0.5)
            .collect();
        let held = run(0, 1_000.0, 0.0, &input);
        // Forty-eight samples a hold: the output changes at most once in any 48.
        let changes = held
            .windows(2)
            .filter(|w| (w[0] - w[1]).abs() > 1e-12)
            .count();
        assert!((95..=101).contains(&changes), "{changes}");
        // At +100 % shape, four steps across ±1: every value a multiple of a quarter.
        let crushed = run(0, 1_000.0, 1.0, &input);
        for value in crushed {
            assert!(
                ((value * 4.0).round() - value * 4.0).abs() < 1e-9,
                "{value}"
            );
        }
    }

    #[test]
    fn a_ring_moves_a_sine_to_its_sum_and_difference() {
        let input: Vec<f64> = (0..48_000)
            .map(|n| (TAU * 1_000.0 * f64::from(n) / 48_000.0).sin() * 0.1)
            .collect();
        let out = run(2, 300.0, 0.0, &input);
        let tail = &out[24_000..];
        let sum = amplitude_at(tail, 1_300.0, 48_000.0);
        let difference = amplitude_at(tail, 700.0, 48_000.0);
        let original = amplitude_at(tail, 1_000.0, 48_000.0);
        assert!(sum > 0.045 && difference > 0.045, "{sum} {difference}");
        assert!(original < 0.001, "{original}");
    }
}
