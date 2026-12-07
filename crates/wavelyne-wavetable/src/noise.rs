//! ⛔ **The noise source's buffers, made in code** (TASK-661).
//!
//! ▶ A noise source that plays *a buffer* can be pitched, can follow the key, can start where it
//! is told and can play once or loop — which is what a producer reaches for a noise layer for.
//! So six colours are rendered once, seeded and fixed, each [`LENGTH`] samples and made to loop
//! seamlessly, and shared by every instance (`bank`). ⛔ Nothing recorded, nothing imported:
//! every buffer is a formula of ours run over a fixed seed.

use std::sync::{Arc, OnceLock};

/// The samples in each buffer: 2.7 s at 48 kHz.
pub const LENGTH: usize = 1 << 17;

/// The samples crossfaded where a buffer loops.
const SEAM: usize = 4_096;

/// The noise colours. ⚠ Order is `params::osc::NOISE_TYPES`'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    /// Flat.
    White,
    /// −3 dB an octave.
    Pink,
    /// −6 dB an octave.
    Brown,
    /// +3 dB an octave.
    Blue,
    /// Stepped and coarse: held values at random intervals, quantised.
    Digital,
    /// Sparse clicks and pops over a faint hiss.
    Crackle,
}

impl Colour {
    /// Every colour, in the selector's order.
    pub const ALL: [Self; 6] = [
        Self::White,
        Self::Pink,
        Self::Brown,
        Self::Blue,
        Self::Digital,
        Self::Crackle,
    ];

    /// The colour at a selector's index; past the end is white.
    #[must_use]
    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Self::White)
    }
}

/// ⛔ A small seeded generator (SplitMix64) — the engine's own stream, seeded from the
/// project's seed by the device, so every random thing it does renders the same twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Random(u64);

impl Random {
    /// A stream from `seed`.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// The next 64 bits.
    pub const fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0 ..= 1`.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1_u64 << 53) as f64
    }

    /// Uniform in `-1 ..= 1`.
    pub fn bipolar(&mut self) -> f64 {
        2.0f64.mul_add(self.unit(), -1.0)
    }
}

/// ⛔ **Every colour's buffer**, rendered once.
#[derive(Debug)]
pub struct Bank {
    /// One buffer per [`Colour`], each [`LENGTH`] long.
    buffers: Vec<Vec<f32>>,
}

impl Bank {
    /// Render every colour. ⚠ Off the audio thread; a few milliseconds.
    #[must_use]
    pub fn render() -> Self {
        Self {
            buffers: Colour::ALL.iter().map(|colour| render(*colour)).collect(),
        }
    }

    /// A colour's buffer.
    #[must_use]
    pub fn buffer(&self, colour: Colour) -> &[f32] {
        self.buffers
            .get(colour as usize)
            .map_or(&[][..], Vec::as_slice)
    }
}

/// ⛔ **The one shared bank** — rendered the first time any instance asks.
#[must_use]
pub fn bank() -> Arc<Bank> {
    static BANK: OnceLock<Arc<Bank>> = OnceLock::new();
    Arc::clone(BANK.get_or_init(|| Arc::new(Bank::render())))
}

/// One colour, rendered and made to loop.
fn render(colour: Colour) -> Vec<f32> {
    let mut random = Random::new(0x5EED_0000 + colour as u64);
    let total = LENGTH + SEAM;
    let mut raw = vec![0.0_f64; total];
    match colour {
        Colour::White => {
            for value in &mut raw {
                *value = random.bipolar();
            }
        }
        Colour::Pink => {
            // A sum of first-order low-passes an octave apart over white: a pink slope.
            let mut stages = [0.0_f64; 7];
            for value in &mut raw {
                let white = random.bipolar();
                let mut sum = 0.0;
                for (index, stage) in stages.iter_mut().enumerate() {
                    let pole = 1.0 - (0.5_f64).powi(i32::try_from(index).unwrap_or(0) + 1);
                    *stage = pole.mul_add(*stage, white * (1.0 - pole));
                    sum += *stage * (1.0 + index as f64).sqrt();
                }
                *value = sum + 0.1 * white;
            }
        }
        Colour::Brown => {
            let mut level = 0.0_f64;
            for value in &mut raw {
                level = 0.998f64.mul_add(level, 0.02 * random.bipolar());
                *value = level;
            }
        }
        Colour::Blue => {
            let mut last = 0.0;
            for value in &mut raw {
                let white = random.bipolar();
                *value = white - last;
                last = white;
            }
        }
        Colour::Digital => {
            let mut held = 0.0;
            let mut left = 0_u64;
            for value in &mut raw {
                if left == 0 {
                    held = (random.bipolar() * 8.0).round() / 8.0;
                    left = 1 + random.next_u64() % 24;
                }
                left -= 1;
                *value = held;
            }
        }
        Colour::Crackle => {
            let mut pop = 0.0_f64;
            for value in &mut raw {
                if random.unit() < 0.000_8 {
                    pop = random.bipolar();
                }
                pop *= 0.92;
                *value = 0.04f64.mul_add(random.bipolar(), pop);
            }
        }
    }
    // ⚠ Remove the mean, then fade the overhang into the start so the loop has no seam.
    let mean = raw.iter().sum::<f64>() / total as f64;
    for value in &mut raw {
        *value -= mean;
    }
    for at in 0..SEAM {
        let fade = at as f64 / SEAM as f64;
        raw[at] = raw[at].mul_add(fade, raw[LENGTH + at] * (1.0 - fade));
    }
    raw.truncate(LENGTH);
    let peak = raw.iter().fold(0.0_f64, |top, x| top.max(x.abs()));
    let scale = if peak > 0.0 { 1.0 / peak } else { 0.0 };
    #[allow(clippy::cast_possible_truncation)]
    raw.iter().map(|x| (x * scale) as f32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_colour_is_full_scale_centred_and_the_same_every_time() {
        let bank = Bank::render();
        let again = Bank::render();
        for colour in Colour::ALL {
            let buffer = bank.buffer(colour);
            assert_eq!(buffer.len(), LENGTH);
            let peak = buffer.iter().fold(0.0_f32, |top, x| top.max(x.abs()));
            assert!((peak - 1.0).abs() < 1e-6, "{colour:?}");
            let mean: f64 = buffer.iter().map(|x| f64::from(*x)).sum::<f64>() / LENGTH as f64;
            assert!(mean.abs() < 0.05, "{colour:?} mean {mean}");
            assert_eq!(buffer, again.buffer(colour));
        }
    }

    #[test]
    fn the_loop_has_no_seam() {
        let bank = Bank::render();
        for colour in [Colour::Brown, Colour::Pink] {
            let buffer = bank.buffer(colour);
            let jump = (buffer[0] - buffer[LENGTH - 1]).abs();
            let typical: f32 =
                buffer.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>() / (LENGTH - 1) as f32;
            assert!(
                jump < 10.0 * typical + 1e-3,
                "{colour:?}: {jump} against {typical}"
            );
        }
    }

    #[test]
    fn brown_is_darker_than_white_and_blue_brighter() {
        let bank = Bank::render();
        let roughness = |colour: Colour| {
            let buffer = bank.buffer(colour);
            let diff: f64 = buffer
                .windows(2)
                .map(|w| f64::from(w[1] - w[0]).powi(2))
                .sum();
            let power: f64 = buffer.iter().map(|x| f64::from(*x).powi(2)).sum();
            diff / power
        };
        assert!(roughness(Colour::Brown) < roughness(Colour::Pink));
        assert!(roughness(Colour::Pink) < roughness(Colour::White));
        assert!(roughness(Colour::White) < roughness(Colour::Blue));
    }
}
