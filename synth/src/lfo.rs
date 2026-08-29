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
}

impl Lfo {
    pub fn new(sample_rate: f32) -> Self {
        Lfo {
            phase: 0.0,
            sample_rate,
            sh_value: 0.0,
            last_phase: 0.0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr;
    }

    pub fn retrigger(&mut self, phase: f32) {
        self.phase = phase.fract();
        self.last_phase = self.phase;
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
                if p < self.last_phase {
                    self.sh_value = rng.bipolar();
                }
                self.sh_value
            }
        };
        self.last_phase = p;
        self.phase = (p + inc).fract();
        value
    }
}
