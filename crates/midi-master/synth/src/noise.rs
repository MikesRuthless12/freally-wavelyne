//! Noise source: white and a simple pink (−3 dB/oct) variant. Cheap and
//! deterministic per-voice via the shared RNG.

use crate::rng::Rng;

#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NoiseColor {
    White,
    Pink,
}

impl Default for NoiseColor {
    fn default() -> Self {
        NoiseColor::White
    }
}

impl NoiseColor {
    pub const ALL: [NoiseColor; 2] = [NoiseColor::White, NoiseColor::Pink];
    pub fn name(&self) -> &'static str {
        match self {
            NoiseColor::White => "White",
            NoiseColor::Pink => "Pink",
        }
    }
}

/// Paul Kellet's economical pink-noise filter state.
#[derive(Default)]
pub struct Noise {
    b0: f32,
    b1: f32,
    b2: f32,
}

impl Noise {
    #[inline]
    pub fn render(&mut self, rng: &mut Rng, color: NoiseColor) -> f32 {
        let white = rng.bipolar();
        match color {
            NoiseColor::White => white,
            NoiseColor::Pink => {
                self.b0 = 0.99765 * self.b0 + white * 0.0990460;
                self.b1 = 0.96300 * self.b1 + white * 0.2965164;
                self.b2 = 0.57000 * self.b2 + white * 1.0526913;
                (self.b0 + self.b1 + self.b2 + white * 0.1848) * 0.25
            }
        }
    }
}
