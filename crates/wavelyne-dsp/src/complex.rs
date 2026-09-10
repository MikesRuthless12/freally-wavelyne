//! A complex number, because the analyser and every analytic response need one.
//!
//! ⚠ **Written out rather than pulled in.** Four operations over two `f64` is
//! not a dependency, and `num-complex` would be a crate in the licence audit,
//! in `deny.toml`, in `THIRD-PARTY-NOTICES.md` and in every supply-chain scan
//! for the rest of the product's life. `docs/prd.md` § 2.2's rule is that a
//! dependency earns its place; this one cannot.

use core::ops::{Add, Div, Mul, Sub};

/// A complex number.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Complex {
    /// The real part.
    pub re: f64,
    /// The imaginary part.
    pub im: f64,
}

impl Complex {
    /// Zero.
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };
    /// One.
    pub const ONE: Self = Self { re: 1.0, im: 0.0 };

    /// From its parts.
    #[must_use]
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    /// `e^(i·theta)` — the unit circle, which is where a transfer function is
    /// evaluated.
    #[must_use]
    pub fn from_angle(theta: f64) -> Self {
        Self {
            re: theta.cos(),
            im: theta.sin(),
        }
    }

    /// The magnitude.
    #[must_use]
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }

    /// The magnitude squared. ⚠ No `sqrt`, for the analyser's inner loop.
    #[must_use]
    pub fn norm_sqr(self) -> f64 {
        self.re.mul_add(self.re, self.im * self.im)
    }

    /// The argument, in radians.
    #[must_use]
    pub fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }
}

impl Add for Complex {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(self.re + rhs.re, self.im + rhs.im)
    }
}

impl Sub for Complex {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.re - rhs.re, self.im - rhs.im)
    }
}

impl Mul for Complex {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self {
        Self::new(
            self.re.mul_add(rhs.re, -(self.im * rhs.im)),
            self.re.mul_add(rhs.im, self.im * rhs.re),
        )
    }
}

impl Mul<f64> for Complex {
    type Output = Self;
    fn mul(self, rhs: f64) -> Self {
        Self::new(self.re * rhs, self.im * rhs)
    }
}

impl Div for Complex {
    type Output = Self;
    /// ⚠ A zero divisor answers zero rather than a NaN. Nothing in this crate
    /// divides by a pole it has not already placed inside the unit circle, and a
    /// NaN reaching the audio thread is a click on every subsequent block —
    /// silence is recoverable and a NaN is not.
    fn div(self, rhs: Self) -> Self {
        let denominator = rhs.norm_sqr();
        if denominator == 0.0 {
            return Self::ZERO;
        }
        Self::new(
            self.re.mul_add(rhs.re, self.im * rhs.im) / denominator,
            self.im.mul_add(rhs.re, -(self.re * rhs.im)) / denominator,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiplication_matches_the_definition() {
        let a = Complex::new(3.0, 4.0);
        let b = Complex::new(-1.0, 2.0);
        let product = a * b;
        assert!((product.re - -11.0).abs() < 1e-12);
        assert!((product.im - 2.0).abs() < 1e-12);
    }

    #[test]
    fn division_inverts_multiplication() {
        let a = Complex::new(3.0, 4.0);
        let b = Complex::new(-1.0, 2.0);
        let back = (a * b) / b;
        assert!((back.re - a.re).abs() < 1e-12);
        assert!((back.im - a.im).abs() < 1e-12);
    }

    #[test]
    fn dividing_by_zero_is_zero_rather_than_a_nan() {
        let quotient = Complex::new(1.0, 1.0) / Complex::ZERO;
        assert_eq!(quotient, Complex::ZERO);
    }

    #[test]
    fn the_unit_circle_has_unit_magnitude() {
        for step in 0..64 {
            let theta = f64::from(step) * 0.1;
            assert!((Complex::from_angle(theta).abs() - 1.0).abs() < 1e-12);
        }
    }
}
