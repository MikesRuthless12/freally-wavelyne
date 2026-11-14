//! ⛔⛔ **The saturation kernels, written once** (TASK-641): the static curves `Wavelyne
//! Saturator`'s styles, `Wavelyne Drive`'s circuits and `Wavelyne Tube Saturator`'s stages
//! are all made of, each with its antiderivative so every one of them is anti-aliased the same
//! way.
//!
//! ▶ **Why one table for three devices.** A valve stage in the Saturator, a valve circuit in
//! the Drive and the Tube Saturator's own stage are the same physics with different voicing
//! round it; written three times they would be three answers to what "a triode clips softer
//! on one side" means. So a curve lives here once, and a device owns only its voicing (the
//! filters, the gains, the bias) and which curve it puts where.
//!
//! ## A curve, asymmetric
//!
//! A [`Kernel`] is a [`Law`] — a symmetric function with `f(0) = 0` and slope one at zero —
//! scaled separately on each side: `f(x) = g(k₊·x)/k₊` for `x ≥ 0` and `g(k₋·x)/k₋` below. The
//! slope at zero stays one on both sides, so a quiet signal passes untouched, and the side with
//! the larger `k` clips sooner: **that asymmetry is what makes even harmonics**, which is the
//! whole audible difference between a triode and a diode pair. Its antiderivative is
//! `G(k·x)/k²`, continuous through zero because every `G(0) = 0`.
//!
//! ## Anti-aliasing
//!
//! [`Stage`] runs a kernel with first-order antiderivative anti-aliasing — the difference
//! quotient `(F(x[n]) − F(x[n−1])) / (x[n] − x[n−1])`, the shaper's scheme
//! ([`crate::shaper::Shaper`]) over these wider laws. ⚠ It is the same step `Shaper::process`
//! takes, written over a [`Kernel`] rather than a [`Curve`]: when the shared
//! `shaper::antiderivative_step` lands (the Tape and Clipper builder's, TASK-641), [`Stage`]
//! calls it and this copy of the quotient goes.

use crate::shaper::Curve;

/// ⛔ **The symmetric laws**, each `g(0) = 0`, `g'(0) = 1`, with an antiderivative `G(0) = 0`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Law {
    /// One of the shaper's five: hard clip, cubic, `tanh`, `atan`, triangle fold. ⛔ Their
    /// formulas are [`Curve`]'s, never restated here.
    Curve(Curve),
    /// `x / √(1 + x²)` — the algebraic sigmoid: softer than `tanh` in the knee, a longer tail.
    #[default]
    Algebraic,
    /// `sign(x)·(1 − e^{−|x|})` — a diode's exponential knee.
    Exponential,
    /// `x / (1 + |x|)` — the softest, slowest approach to its limit.
    Rational,
    /// `sin x` — a sine fold: it bends back past `π/2` rather than flattening.
    Sine,
    /// `|x|` — a full-wave rectifier: the octave up. ⚠ Its slope at zero is ±1, not 1.
    FullWave,
}

impl Law {
    /// `g(x)`.
    pub(crate) fn evaluate(self, x: f64) -> f64 {
        match self {
            Self::Curve(curve) => curve.evaluate(x),
            Self::Algebraic => x / x.mul_add(x, 1.0).sqrt(),
            Self::Exponential => (1.0 - (-x.abs()).exp()).copysign(x),
            Self::Rational => x / (1.0 + x.abs()),
            Self::Sine => x.sin(),
            Self::FullWave => x.abs(),
        }
    }

    /// ⛔ `G(x)`, the antiderivative with `G(0) = 0` — what makes the anti-aliasing exact.
    pub(crate) fn antiderivative(self, x: f64) -> f64 {
        match self {
            Self::Curve(curve) => curve.antiderivative(x),
            Self::Algebraic => x.mul_add(x, 1.0).sqrt() - 1.0,
            Self::Exponential => x.abs() + (-x.abs()).exp() - 1.0,
            // ⚠ `ln_1p` keeps the digits a quiet signal would lose in `ln(1 + |x|)`.
            Self::Rational => x.abs() - x.abs().ln_1p(),
            // ⚠ `1 − cos x` written as `2·sin²(x/2)`, which keeps its digits near zero.
            Self::Sine => {
                let half = (0.5 * x).sin();
                2.0 * half * half
            }
            Self::FullWave => 0.5 * x * x.abs(),
        }
    }
}

/// ⛔ **A law, scaled on each side** — see the module's note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Kernel {
    /// The law.
    pub(crate) law: Law,
    /// How hard the positive side is driven into it, `> 0`.
    pub(crate) positive: f64,
    /// How hard the negative side is.
    pub(crate) negative: f64,
}

impl Default for Kernel {
    fn default() -> Self {
        Self::symmetric(Law::Curve(Curve::Tanh))
    }
}

impl Kernel {
    /// The same on both sides.
    pub(crate) const fn symmetric(law: Law) -> Self {
        Self {
            law,
            positive: 1.0,
            negative: 1.0,
        }
    }

    /// Driven `positive` times as hard on the positive side and `negative` on the other.
    pub(crate) const fn asymmetric(law: Law, positive: f64, negative: f64) -> Self {
        Self {
            law,
            positive,
            negative,
        }
    }

    /// The side's scale, never zero.
    fn side(self, x: f64) -> f64 {
        let k = if x >= 0.0 {
            self.positive
        } else {
            self.negative
        };
        k.max(1e-6)
    }

    /// `f(x) = g(k·x)/k`.
    pub(crate) fn evaluate(self, x: f64) -> f64 {
        let k = self.side(x);
        self.law.evaluate(k * x) / k
    }

    /// `F(x) = G(k·x)/k²`.
    pub(crate) fn antiderivative(self, x: f64) -> f64 {
        let k = self.side(x);
        self.law.antiderivative(k * x) / (k * k)
    }
}

/// Below this difference between consecutive samples the direct form is used — the shaper's
/// own figure (`crate::shaper`'s `ADAA_EPSILON`), chosen there by measurement.
const ADAA_EPSILON: f64 = 1e-6;

/// ⛔ **A kernel with first-order antiderivative anti-aliasing**, and the previous sample it
/// needs.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Stage {
    /// The curve.
    kernel: Kernel,
    /// The previous input.
    last_x: f64,
    /// Its antiderivative, cached.
    last_f: f64,
}

impl Stage {
    /// A stage running `kernel`, at rest.
    pub(crate) fn new(kernel: Kernel) -> Self {
        Self {
            kernel,
            last_x: 0.0,
            last_f: 0.0,
        }
    }

    /// The curve it runs.
    pub(crate) const fn kernel(&self) -> Kernel {
        self.kernel
    }

    /// ⚠ Change the curve, the history re-evaluated under it: a cached antiderivative of
    /// another function is a spike on the next sample.
    pub(crate) fn set_kernel(&mut self, kernel: Kernel) {
        if kernel != self.kernel {
            self.kernel = kernel;
            self.last_f = kernel.antiderivative(self.last_x);
        }
    }

    /// ⛔ Put the history where a constant `x` would have left it — see
    /// [`crate::shaper::Shaper::prime`], whose click this prevents.
    pub(crate) fn prime(&mut self, x: f64) {
        self.last_x = x;
        self.last_f = self.kernel.antiderivative(x);
    }

    /// Forget the previous sample.
    pub(crate) fn reset(&mut self) {
        self.prime(0.0);
    }

    /// One sample through, anti-aliased. ⚠ A non-finite input is taken as silence, so one bad
    /// sample cannot poison the history.
    pub(crate) fn process(&mut self, x: f64) -> f64 {
        let x = if x.is_finite() { x } else { 0.0 };
        let difference = x - self.last_x;
        let f = self.kernel.antiderivative(x);
        let out = if difference.abs() < ADAA_EPSILON {
            self.kernel.evaluate(0.5 * (x + self.last_x))
        } else {
            (f - self.last_f) / difference
        };
        self.last_x = x;
        self.last_f = f;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every law the table holds.
    const LAWS: [Law; 10] = [
        Law::Curve(Curve::HardClip),
        Law::Curve(Curve::Cubic),
        Law::Curve(Curve::Tanh),
        Law::Curve(Curve::Arctan),
        Law::Curve(Curve::Fold),
        Law::Algebraic,
        Law::Exponential,
        Law::Rational,
        Law::Sine,
        Law::FullWave,
    ];

    #[test]
    fn each_law_is_its_formula() {
        // ⛔ TASK-641's *each curve against its formula*: the closed forms, written out here a
        // second time on purpose, so a kernel that drifted from what its doc says fails.
        let formulas: [(Law, fn(f64) -> f64); 5] = [
            (Law::Algebraic, |x| x / (1.0 + x * x).sqrt()),
            (Law::Exponential, |x| x.signum() * (1.0 - (-x.abs()).exp())),
            (Law::Rational, |x| x / (1.0 + x.abs())),
            (Law::Sine, f64::sin),
            (Law::FullWave, f64::abs),
        ];
        for (law, formula) in formulas {
            let mut x = -4.0;
            while x <= 4.0 {
                assert!(
                    (law.evaluate(x) - formula(x)).abs() < 1e-12,
                    "{law:?} at {x}"
                );
                x += 0.013;
            }
        }
    }

    #[test]
    fn every_antiderivative_differentiates_back_to_its_law() {
        for law in LAWS {
            for kernel in [
                Kernel::symmetric(law),
                Kernel::asymmetric(law, 1.7, 0.6),
                Kernel::asymmetric(law, 0.5, 2.5),
            ] {
                let mut x = -3.3;
                while x < 3.3 {
                    let corner = [-3.0_f64, -1.0, 0.0, 1.0, 3.0]
                        .iter()
                        .any(|c| (x * kernel.positive - c).abs() < 2e-3)
                        || [-3.0_f64, -1.0, 1.0, 3.0]
                            .iter()
                            .any(|c| (x * kernel.negative - c).abs() < 2e-3);
                    if !corner {
                        let h = 1e-6;
                        let numeric =
                            (kernel.antiderivative(x + h) - kernel.antiderivative(x - h)) / (2.0 * h);
                        assert!(
                            (numeric - kernel.evaluate(x)).abs() < 1e-4,
                            "{kernel:?} at {x}: F' = {numeric}, f = {}",
                            kernel.evaluate(x)
                        );
                    }
                    x += 0.0171;
                }
            }
        }
    }

    #[test]
    fn a_slow_signal_through_a_stage_is_the_curve_itself() {
        // ⚠ The anti-aliasing averages the curve over each step, so a signal that barely moves
        // must come out as the curve at that point: the stage is the formula, not an
        // approximation of it.
        for law in LAWS {
            let kernel = Kernel::asymmetric(law, 1.3, 0.8);
            let mut stage = Stage::new(kernel);
            let mut x = -2.0;
            stage.prime(x);
            while x < 2.0 {
                x += 1e-4;
                let out = stage.process(x);
                assert!(
                    (out - kernel.evaluate(x)).abs() < 2e-4,
                    "{law:?} at {x}: {out} against {}",
                    kernel.evaluate(x)
                );
            }
        }
    }

    #[test]
    fn asymmetry_makes_even_harmonics_and_symmetry_does_not() {
        let second = |kernel: Kernel| {
            let mut stage = Stage::new(kernel);
            let rate = 48_000.0;
            let mut real = 0.0;
            let mut imag = 0.0;
            let mut fund = (0.0, 0.0);
            for n in 0..48_000 {
                #[allow(clippy::cast_precision_loss)]
                let t = n as f64 / rate;
                let y = stage.process(2.0 * (core::f64::consts::TAU * 500.0 * t).sin());
                let p2 = core::f64::consts::TAU * 1_000.0 * t;
                let p1 = core::f64::consts::TAU * 500.0 * t;
                real += y * p2.cos();
                imag += y * p2.sin();
                fund.0 += y * p1.cos();
                fund.1 += y * p1.sin();
            }
            real.hypot(imag) / fund.0.hypot(fund.1)
        };
        let tanh = Law::Curve(Curve::Tanh);
        assert!(second(Kernel::symmetric(tanh)) < 1e-4);
        assert!(second(Kernel::asymmetric(tanh, 2.0, 0.5)) > 0.02);
    }

    #[test]
    fn a_stage_survives_a_non_finite_sample() {
        let mut stage = Stage::new(Kernel::symmetric(Law::Algebraic));
        assert!(stage.process(f64::NAN).is_finite());
        assert!(stage.process(f64::INFINITY).is_finite());
        assert!(stage.process(0.5).is_finite());
    }
}
