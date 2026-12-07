//! Low-frequency oscillator with several shapes, optional retrigger, and a
//! sample-and-hold random mode. Outputs bipolar [-1, 1].

use crate::rng::Rng;
use core::f32::consts::PI;

#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LfoShape {
    Sine,
    Triangle,
    Saw,
    RampUp,
    Square,
    SampleHold,
}

impl Default for LfoShape {
    fn default() -> Self {
        LfoShape::Sine
    }
}

impl LfoShape {
    pub const ALL: [LfoShape; 6] = [
        LfoShape::Sine,
        LfoShape::Triangle,
        LfoShape::Saw,
        LfoShape::RampUp,
        LfoShape::Square,
        LfoShape::SampleHold,
    ];
    pub fn name(&self) -> &'static str {
        match self {
            LfoShape::Sine => "Sine",
            LfoShape::Triangle => "Triangle",
            LfoShape::Saw => "Saw",
            LfoShape::RampUp => "Ramp",
            LfoShape::Square => "Square",
            LfoShape::SampleHold => "S&H",
        }
    }
}

#[derive(Clone)]
pub struct Lfo {
    phase: f32,
    sample_rate: f32,
    sh_value: f32,
    last_phase: f32,
    /// A retrigger asks the next sample-and-hold sample for a new value.
    ///
    /// ⛔ (C; Mike, 2026-11-15, his pick) A value is drawn where the phase
    /// wraps, and a retrigger put the phase at the start without one, so a
    /// struck note held the last note's value for its whole first cycle. Read
    /// by the sample-and-hold alone: any other shape draws nothing for it.
    fresh: bool,
}

impl Lfo {
    pub fn new(sample_rate: f32) -> Self {
        Lfo {
            phase: 0.0,
            sample_rate,
            sh_value: 0.0,
            last_phase: 0.0,
            fresh: false,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr;
    }

    pub fn retrigger(&mut self, phase: f32) {
        self.phase = phase.fract();
        self.last_phase = self.phase;
        self.fresh = true;
    }

    #[inline]
    pub fn process(&mut self, rate_hz: f32, shape: LfoShape, rng: &mut Rng) -> f32 {
        let inc = rate_hz / self.sample_rate;
        let p = self.phase;
        let value = match shape {
            LfoShape::Sine => (2.0 * PI * p).sin(),
            LfoShape::Triangle => 4.0 * (p - 0.5).abs() - 1.0,
            LfoShape::Saw => 1.0 - 2.0 * p,
            LfoShape::RampUp => 2.0 * p - 1.0,
            LfoShape::Square => {
                if p < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            LfoShape::SampleHold => {
                if self.fresh || p < self.last_phase {
                    self.sh_value = rng.bipolar();
                }
                self.sh_value
            }
        };
        self.fresh = false;
        self.last_phase = p;
        self.phase = (p + inc).fract();
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ **(C) A retriggered sample-and-hold draws its first value at the
    /// strike** (Mike, 2026-11-15, his pick). It kept the last note's value for
    /// the whole of its first cycle, because a new value is drawn only where the
    /// phase wraps, and a retrigger puts the phase at the start without one.
    #[test]
    fn a_retriggered_sample_and_hold_draws_a_new_value_at_the_strike() {
        let sr = 1000.0;
        let mut rng = Rng::new(5);
        let mut lfo = Lfo::new(sr);
        // One and a half cycles at 1 Hz: past a wrap, so a value is held.
        let mut held = 0.0;
        for _ in 0..1500 {
            held = lfo.process(1.0, LfoShape::SampleHold, &mut rng);
        }
        assert_ne!(held, 0.0, "a value is held");
        lfo.retrigger(0.0);
        let first = lfo.process(1.0, LfoShape::SampleHold, &mut rng);
        assert_ne!(first, held, "the strike kept the last note's value");
        // And holds it for the cycle, as a sample-and-hold does.
        for _ in 0..900 {
            assert_eq!(lfo.process(1.0, LfoShape::SampleHold, &mut rng), first);
        }
    }

    /// A retrigger of any other shape draws nothing: the noise after it is the
    /// same stream it would have been.
    #[test]
    fn a_retrigger_draws_nothing_for_any_other_shape() {
        let mut rng = Rng::new(5);
        let mut lfo = Lfo::new(1000.0);
        lfo.retrigger(0.0);
        lfo.process(1.0, LfoShape::Sine, &mut rng);
        let mut untouched = Rng::new(5);
        assert_eq!(rng.bipolar(), untouched.bipolar());
    }
}
