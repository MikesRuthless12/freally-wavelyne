//! ⛔⛔ **DETERMINISTIC MATH** — so the corpus is the same bytes on every machine.
//!
//! ⚠ `f64::sin`, `exp`, `powf` and `tanh` call the platform's maths library, and Windows' and
//! Linux's differ in the last place (`the_factory_sounds_the_same` keeps a golden per platform
//! for exactly that). The corpus is pinned by ONE digest, so it uses none of them: only `+ − × ÷`
//! and `sqrt`, which IEEE 754 rounds exactly on every target, and the polynomials below.

use std::f64::consts::{FRAC_PI_2, LN_2, PI, TAU};

/// ⛔ `sin`, by symmetry to ±π/2 and a Taylor series to x¹⁷ (error under 1e-12).
pub fn sin(x: f64) -> f64 {
    let k = (x / TAU).round();
    let mut r = x - k * TAU;
    if r > FRAC_PI_2 {
        r = PI - r;
    } else if r < -FRAC_PI_2 {
        r = -PI - r;
    }
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut n = 1.0;
    for _ in 0..8 {
        term *= -r2 / ((n + 1.0) * (n + 2.0));
        sum += term;
        n += 2.0;
    }
    sum
}

/// `cos`, as a shifted [`sin`].
pub fn cos(x: f64) -> f64 {
    sin(x + FRAC_PI_2)
}

/// ⛔ `exp`, by `2^k · e^r` with `|r| ≤ ln2 / 2` and a series to r¹⁶.
pub fn exp(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    let x = x.min(700.0);
    let k = (x / LN_2).round();
    let r = x - k * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    for n in 1..=16 {
        term *= r / f64::from(n);
        sum += term;
    }
    #[allow(clippy::cast_possible_truncation)]
    let k = k as i64;
    if k < -1_020 {
        return 0.0;
    }
    #[allow(clippy::cast_sign_loss)]
    let scale = f64::from_bits(((k + 1_023) as u64) << 52);
    sum * scale
}

/// `tanh`, from [`exp`].
pub fn tanh(x: f64) -> f64 {
    if x > 20.0 {
        return 1.0;
    }
    if x < -20.0 {
        return -1.0;
    }
    let e = exp(2.0 * x);
    (e - 1.0) / (e + 1.0)
}

/// `2^(semitones / 12)`.
pub fn ratio_of(semitones: f64) -> f64 {
    exp(semitones / 12.0 * LN_2)
}

/// A level in dB as a gain.
pub fn gain_of(db: f64) -> f64 {
    exp(db / 20.0 * std::f64::consts::LN_10)
}

/// A MIDI note as Hz.
pub fn hz_of(note: f64) -> f64 {
    440.0 * ratio_of(note - 69.0)
}

/// ⛔ **SplitMix64** — a seeded generator with no state but one word.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    /// A generator for `(stream, index)` — every file has its own.
    pub fn new(stream: u64, index: u64) -> Self {
        let mut rng = Self(stream.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ index.wrapping_add(0x5EED));
        rng.next();
        rng
    }

    /// The next 64 bits.
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// In `[0, 1)`.
    pub fn unit(&mut self) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let v = (self.next() >> 11) as f64 / (1_u64 << 53) as f64;
        v
    }

    /// In `[low, high)`.
    pub fn range(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }

    /// In `low..=high`.
    pub fn int(&mut self, low: i64, high: i64) -> i64 {
        #[allow(clippy::cast_sign_loss, clippy::cast_possible_wrap)]
        let span = (high - low + 1) as u64;
        #[allow(clippy::cast_possible_wrap)]
        let v = low + (self.next() % span) as i64;
        v
    }

    /// True with probability `p`.
    pub fn chance(&mut self, p: f64) -> bool {
        self.unit() < p
    }

    /// `±` one of the two.
    pub fn sign(&mut self) -> f64 {
        if self.chance(0.5) {
            1.0
        } else {
            -1.0
        }
    }

    /// White noise in `[-1, 1)`.
    pub fn noise(&mut self) -> f64 {
        2.0 * self.unit() - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_polynomials_agree_with_the_library_closely() {
        for i in -200..200 {
            let x = f64::from(i) * 0.37;
            assert!((sin(x) - x.sin()).abs() < 1e-10, "sin {x}");
            assert!((cos(x) - x.cos()).abs() < 1e-10, "cos {x}");
            let y = f64::from(i) * 0.05;
            assert!((exp(y) - y.exp()).abs() / y.exp() < 1e-13, "exp {y}");
        }
    }
}
