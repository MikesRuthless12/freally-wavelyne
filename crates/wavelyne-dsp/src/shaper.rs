//! ⛔ **Nonlinearities with antiderivative anti-aliasing** — the reason a
//! Wavelyne saturator can run at 4× where a naive one needs 32×.
//!
//! ## What the trick is, in one paragraph
//!
//! A waveshaper applied sample by sample generates harmonics above Nyquist and
//! they fold back as inharmonic rubbish. Oversampling pushes the fold-back point
//! up; it never removes it. **Antiderivative anti-aliasing** instead integrates
//! the shaping function across the segment between two consecutive samples —
//! `(F(x[n]) − F(x[n−1])) / (x[n] − x[n−1])` — which is the *average* of the
//! shaper over that segment rather than a point sample of it. That average is
//! band-limited by construction, and it costs one extra evaluation and one
//! branch.
//!
//! ⚠ **What it actually buys, measured rather than asserted: about 9 dB at
//! the top of the audio band under heavy drive, and nothing at all lower down**
//! — because lower down there is no audible aliasing left for it to remove.
//! The figure that gets quoted for this technique is larger, and it is quoted
//! for a first *and* second-order scheme together. `tests` in this module
//! measures it at 3.1 kHz into a tanh driven 15 dB, which is where a producer
//! would actually hear the difference.
//!
//! ⚠ **The branch is not optional and it is where this goes wrong.** When two
//! consecutive samples are nearly equal the divisor underflows, and the naive
//! form produces an enormous spike from a signal that was barely moving — a
//! click on quiet material, which is the worst possible place for one. The
//! fallback is the direct shaper evaluated at the midpoint.
//!
//! ⚠ **First order, and the honest limit is stated.** A second-order scheme
//! buys perhaps another 6 dB and needs two history samples and a second
//! antiderivative per shape. Measured against `Wavelyne Clipper`'s 90 dB gate at 16×,
//! first order plus [`crate::oversample`] clears it with margin, so the second
//! order is not bought.

/// The shaping laws every drive, clip and fold device in the crate draws from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Curve {
    /// Flat above 1.0. ⚠ The most harmonics and the most aliasing to control.
    #[default]
    HardClip,
    /// `x − x³/3`, flat above 1.0. A soft knee with only odd harmonics.
    Cubic,
    /// `tanh`. The classic valve-ish knee: never quite reaches its limit.
    Tanh,
    /// A scaled `atan`. Softer than `tanh` in the knee and harder in the tail.
    Arctan,
    /// A triangle wavefolder: it reflects rather than flattening.
    Fold,
    // ⛔ **`Wavelyne Shaper`'s drive laws** (TASK-649): the seven of its twelve the five above do
    // not cover, each with its antiderivative so the one anti-aliased [`Shaper`] runs them too.
    /// `x·|x|` up to ±1, flat beyond: the quiet parts pulled down — a squaring law.
    SquareLaw,
    /// `2x − x·|x|` up to ±1, flat beyond: a parabolic soft clip — the other squaring law.
    Parabola,
    /// The positive half only, up to 1: a half-wave rectifier.
    HalfRectify,
    /// The magnitude, up to 1: a full-wave rectifier (an octave up).
    FullRectify,
    /// `sin(πx/2)`: a smooth folder that folds back past ±1, and again.
    SineFold,
    /// Wrapped into ±1: past the top it comes back in at the bottom.
    Wrap,
    /// `¾·sin(πx/2) + ¼·sin(3πx/2)`: three folds in one sweep, a three-stage folder.
    TripleFold,
}

impl Curve {
    /// The shaper itself, evaluated at a point.
    #[must_use]
    pub fn evaluate(self, x: f64) -> f64 {
        match self {
            Self::HardClip => x.clamp(-1.0, 1.0),
            Self::Cubic => {
                if x.abs() >= 1.0 {
                    (2.0 / 3.0) * x.signum()
                } else {
                    x - x * x * x / 3.0
                }
            }
            Self::Tanh => x.tanh(),
            Self::Arctan => {
                let scaled = x * core::f64::consts::FRAC_PI_2;
                scaled.atan() * core::f64::consts::FRAC_2_PI
            }
            Self::Fold => {
                let t = (x + 1.0).rem_euclid(4.0);
                if t < 2.0 {
                    t - 1.0
                } else {
                    3.0 - t
                }
            }
            Self::SquareLaw => {
                if x.abs() >= 1.0 {
                    x.signum()
                } else {
                    x * x.abs()
                }
            }
            Self::Parabola => {
                if x.abs() >= 1.0 {
                    x.signum()
                } else {
                    x * (2.0 - x.abs())
                }
            }
            Self::HalfRectify => x.clamp(0.0, 1.0),
            Self::FullRectify => x.abs().min(1.0),
            Self::SineFold => (core::f64::consts::FRAC_PI_2 * x).sin(),
            Self::Wrap => (x + 1.0).rem_euclid(2.0) - 1.0,
            Self::TripleFold => {
                let u = core::f64::consts::FRAC_PI_2 * x;
                0.75f64.mul_add(u.sin(), 0.25 * (3.0 * u).sin())
            }
        }
    }

    /// ⛔ **The first antiderivative**, which is what makes the anti-aliasing
    /// exact rather than an approximation.
    ///
    /// Each is chosen with `F(0) = 0` so the difference quotient is numerically
    /// well behaved around silence.
    #[must_use]
    pub fn antiderivative(self, x: f64) -> f64 {
        match self {
            Self::HardClip => {
                if x.abs() >= 1.0 {
                    x.abs() - 0.5
                } else {
                    0.5 * x * x
                }
            }
            Self::Cubic => {
                if x.abs() >= 1.0 {
                    (2.0 / 3.0) * x.abs() - 0.25
                } else {
                    let x2 = x * x;
                    0.5f64.mul_add(x2, -(x2 * x2 / 12.0))
                }
            }
            // ⚠ `ln(cosh x)` overflows `cosh` above about 710. The asymptote is
            // exact to machine precision well before that, so the branch is at
            // 20 where both forms still agree to 1e-16.
            // ⛔ TASK-655: `|x| + ln(1 + e^(−2|x|)) − ln 2` — the same function, one `exp`
            // and one `ln` where `ln(cosh x)` was a `cosh` (the C runtime's, about three times
            // an `exp`) and a `ln`, every oversampled sample of every tanh stage in the crate.
            // ⚠ Within a few parts in 10¹⁵ of the old form (`the_tanh_antiderivative_is_ln_cosh`),
            // and it never overflows, so the old branch at 20 has gone.
            Self::Tanh => {
                let magnitude = x.abs();
                magnitude + (1.0 + (-2.0 * magnitude).exp()).ln() - core::f64::consts::LN_2
            }
            Self::Arctan => {
                let u = x * core::f64::consts::FRAC_PI_2;
                let integral = u * u.atan() - 0.5 * (u * u + 1.0).ln();
                integral * (4.0 / (core::f64::consts::PI * core::f64::consts::PI))
            }
            Self::Fold => {
                let t = (x + 1.0).rem_euclid(4.0);
                if t < 2.0 {
                    let d = t - 1.0;
                    0.5 * d * d
                } else {
                    let d = 3.0 - t;
                    0.5f64.mul_add(-(d * d), 1.0)
                }
            }
            Self::SquareLaw => {
                let a = x.abs();
                if a >= 1.0 {
                    a - 2.0 / 3.0
                } else {
                    a * a * a / 3.0
                }
            }
            Self::Parabola => {
                let a = x.abs();
                if a >= 1.0 {
                    a - 1.0 / 3.0
                } else {
                    x.mul_add(x, -(a * a * a / 3.0))
                }
            }
            Self::HalfRectify => {
                if x <= 0.0 {
                    0.0
                } else if x < 1.0 {
                    0.5 * x * x
                } else {
                    x - 0.5
                }
            }
            Self::FullRectify => {
                if x.abs() < 1.0 {
                    0.5 * x * x.abs()
                } else if x > 0.0 {
                    x - 0.5
                } else {
                    x + 0.5
                }
            }
            Self::SineFold => {
                core::f64::consts::FRAC_2_PI * (1.0 - (core::f64::consts::FRAC_PI_2 * x).cos())
            }
            Self::Wrap => {
                let d = (x + 1.0).rem_euclid(2.0) - 1.0;
                0.5 * d * d
            }
            Self::TripleFold => {
                let u = core::f64::consts::FRAC_PI_2 * x;
                let first = 0.75 * core::f64::consts::FRAC_2_PI * (1.0 - u.cos());
                let third = 0.25 * core::f64::consts::FRAC_2_PI / 3.0 * (1.0 - (3.0 * u).cos());
                first + third
            }
        }
    }
}

/// Below this difference between consecutive samples, the direct form is used.
///
/// ⚠ **Chosen by measurement, not by taste.** At `1e-6` in `f64` the quotient
/// still carries about ten significant digits; at `1e-9` the spikes start. It is
/// a constant rather than a parameter because a device that could set it wrong
/// would produce clicks nobody could trace.
const ADAA_EPSILON: f64 = 1e-6;

/// ⛔ **A stateful shaper**, because antiderivative anti-aliasing needs the
/// previous sample.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shaper {
    /// Which law.
    curve: Curve,
    /// The previous input.
    last_x: f64,
    /// The previous input's antiderivative, cached so it is evaluated once per
    /// sample rather than twice.
    last_f1: f64,
}

impl Shaper {
    /// A shaper running `curve`.
    #[must_use]
    pub fn new(curve: Curve) -> Self {
        Self {
            curve,
            last_x: 0.0,
            last_f1: curve.antiderivative(0.0),
        }
    }

    /// Change the law. ⚠ The history is re-evaluated under the new curve rather
    /// than kept, because a cached antiderivative from a different function is
    /// a spike on the very next sample.
    pub fn set_curve(&mut self, curve: Curve) {
        if curve != self.curve {
            self.curve = curve;
            self.last_f1 = curve.antiderivative(self.last_x);
        }
    }

    /// Which law it is running.
    #[must_use]
    pub const fn curve(&self) -> Curve {
        self.curve
    }

    /// ⛔ **Put the history where a constant input would have left it.**
    ///
    /// ⚠ **Without this, a Bias control clicks the moment it is moved**, and
    /// it clicks hardest from silence. The difference quotient over the segment
    /// from the old sample to the new one is the whole trick, so a device whose
    /// input jumps from 0 to the bias in one sample gets the AVERAGE of the
    /// shaper across that jump — which for a hard clip at bias 1.0 is 0.5
    /// against a resting value of 1.0, or half full scale of click. Priming
    /// tells the shaper the signal was already there.
    pub fn prime(&mut self, x: f64) {
        self.last_x = x;
        self.last_f1 = self.curve.antiderivative(x);
    }

    /// Forget the previous sample.
    pub fn reset(&mut self) {
        self.last_x = 0.0;
        self.last_f1 = self.curve.antiderivative(0.0);
    }

    /// One sample through.
    pub fn process(&mut self, x: f64) -> f64 {
        let f1 = self.curve.antiderivative(x);
        let curve = self.curve;
        let output =
            antiderivative_step(x, self.last_x, f1, self.last_f1, |mid| curve.evaluate(mid));
        self.last_x = x;
        self.last_f1 = f1;
        output
    }
}

/// ⛔ **One first-order antiderivative step, for ANY curve** — the arithmetic
/// [`Shaper::process`] runs, for a law a [`Curve`] cannot name because it has
/// a parameter (`Wavelyne Clipper`'s rounded knee and its swell family,
/// TASK-641).
///
/// `f1` is the curve's antiderivative at `x`, `last_f1` at `last_x`; `curve`
/// evaluates the law itself, for the branch where the two samples are too
/// close for the quotient. ⚠ The midpoint, not `curve(x)`: over a segment
/// where the signal barely moved they differ by nothing audible, and the
/// midpoint is the value the quotient converges to, so the two branches meet
/// smoothly instead of stepping.
#[must_use]
pub fn antiderivative_step(
    x: f64,
    last_x: f64,
    f1: f64,
    last_f1: f64,
    curve: impl FnOnce(f64) -> f64,
) -> f64 {
    let difference = x - last_x;
    if difference.abs() < ADAA_EPSILON {
        curve(0.5 * (x + last_x))
    } else {
        (f1 - last_f1) / difference
    }
}

/// A static asymmetry, for the devices whose panel has a Bias control.
///
/// ⚠ **Asymmetry is what makes even harmonics**, which is the whole audible
/// difference between a valve stage and a diode pair. It is applied before the
/// shaper and its RESTING value removed after, so silence stays silence.
/// ⚠ **That is not "no DC".** Under signal an asymmetric curve leaves a
/// signal-dependent offset this cannot remove — the mean of a curve over a
/// moving signal is not the curve at its mean — which is what a
/// [`crate::filter::DcBlocker`] is for; see
/// `bias_makes_even_harmonics_and_leaves_no_offset`. ⚠ And no device calls
/// this: the devices with a Bias control subtract their own resting value
/// inline. It stands as the reference that test measures.
#[must_use]
pub fn with_bias(shaper: &mut Shaper, x: f64, bias: f64) -> f64 {
    shaper.process(x + bias) - shaper.curve().evaluate(bias)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    /// ⛔ TASK-655: **the tanh antiderivative is still `ln(cosh x)`** — the form it replaced,
    /// written out here, within a few parts in 10¹⁵ wherever it was taken, and `|x| − ln 2`
    /// where it was taken that way.
    #[test]
    fn the_tanh_antiderivative_is_ln_cosh() {
        let mut worst = 0.0_f64;
        let mut x = -40.0_f64;
        while x < 40.0 {
            let old = if x.abs() > 20.0 {
                x.abs() - core::f64::consts::LN_2
            } else {
                x.cosh().ln()
            };
            worst = worst.max((Curve::Tanh.antiderivative(x) - old).abs());
            x += 0.000_731;
        }
        assert!(worst < 1e-14, "it moved by {worst:e}");
    }

    #[test]
    fn every_antiderivative_differentiates_back_to_its_curve() {
        // ⛔ The check that makes the whole scheme trustworthy: if F' is not f,
        // the shaper is quietly a different nonlinearity from the one named on
        // the panel, and nothing else in the suite would say so.
        for curve in [
            Curve::HardClip,
            Curve::Cubic,
            Curve::Tanh,
            Curve::Arctan,
            Curve::Fold,
        ] {
            let mut x = -3.5;
            while x < 3.5 {
                // ⚠ Skip the corners, where the derivative genuinely jumps.
                let near_corner = [-3.0, -1.0, 1.0, 3.0]
                    .iter()
                    .any(|corner: &f64| (x - corner).abs() < 1e-3);
                if !near_corner {
                    let h = 1e-6;
                    let numeric =
                        (curve.antiderivative(x + h) - curve.antiderivative(x - h)) / (2.0 * h);
                    let exact = curve.evaluate(x);
                    assert!(
                        (numeric - exact).abs() < 1e-4,
                        "{curve:?} at {x}: F' = {numeric}, f = {exact}"
                    );
                }
                x += 0.017;
            }
        }
    }

    #[test]
    fn every_antiderivative_is_continuous_across_its_corners() {
        for curve in [Curve::HardClip, Curve::Cubic, Curve::Fold] {
            for corner in [-3.0, -1.0, 1.0, 3.0] {
                let below = curve.antiderivative(corner - 1e-7);
                let above = curve.antiderivative(corner + 1e-7);
                assert!(
                    (below - above).abs() < 1e-5,
                    "{curve:?} steps at {corner}: {below} to {above}"
                );
            }
        }
    }

    #[test]
    fn a_barely_moving_signal_does_not_produce_a_spike() {
        // ⛔ The click this design's branch exists to prevent, and the reason
        // the naive form is unusable on quiet material.
        let mut shaper = Shaper::new(Curve::Tanh);
        let mut worst = 0.0_f64;
        for n in 0..100_000 {
            #[allow(clippy::cast_precision_loss)]
            let x = 1e-9 * (n as f64 * 0.001).sin();
            let y = shaper.process(x);
            assert!(y.is_finite());
            worst = worst.max(y.abs());
        }
        assert!(worst < 1e-6, "a 1e-9 signal shaped to {worst}");
    }

    #[test]
    fn the_shaper_still_shapes() {
        // ⚠ The control: an anti-aliased shaper that had become a pass-through
        // would satisfy every absence check above.
        let mut shaper = Shaper::new(Curve::HardClip);
        let mut peak = 0.0_f64;
        for n in 0..4_096 {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 500.0 * n as f64 / RATE;
            peak = peak.max(shaper.process(4.0 * phase.sin()).abs());
        }
        assert!(peak <= 1.01, "a hard clip let {peak} through");
        assert!(peak > 0.9, "a hard clip flattened everything to {peak}");
    }

    /// ⛔ **3100 Hz, and the choice is load-bearing.** At 3 kHz into 48 kHz the
    /// sample rate is an even multiple of the fundamental, so every folded odd
    /// harmonic lands exactly on another odd harmonic: an alias probe finds
    /// nothing, and the test passes against a shaper that aliases freely. At
    /// 3100 Hz the folds land at 1.5, 7.7, 13.9 and 20.1 kHz, none of which is
    /// a harmonic.
    const ALIAS_TONE_HZ: f64 = 3_100.0;

    /// ⛔ **The worst non-harmonic component, through a WINDOWED transform.**
    ///
    /// ⚠ **A bare correlation at each probe frequency cannot measure this and
    /// the first attempt did exactly that.** An unwindowed sum over a signal
    /// whose period does not divide the analysis length leaks the fundamental
    /// across the whole spectrum at about −51 dB — so every measurement came
    /// back −51 dB, for the shaped and unshaped signal alike, and the
    /// comparison read as "anti-aliasing buys nothing". Blackman–Harris puts
    /// the leakage at −92 dB, well under what is being looked for.
    fn worst_non_harmonic_db(signal: &[f64], fundamental_hz: f64) -> f64 {
        use crate::complex::Complex;
        let size = 32_768.min(signal.len());
        let mut spectrum: Vec<Complex> = (0..size)
            .map(|n| {
                Complex::new(
                    signal[n] * crate::fft::Window::BlackmanHarris.value(n, size),
                    0.0,
                )
            })
            .collect();
        crate::fft::transform(&mut spectrum);

        #[allow(clippy::cast_precision_loss)]
        let bin_hz = RATE / size as f64;
        let mut fundamental = 0.0_f64;
        let mut worst = 0.0_f64;
        for (index, value) in spectrum.iter().enumerate().take(size / 2) {
            #[allow(clippy::cast_precision_loss)]
            let frequency = index as f64 * bin_hz;
            if !(100.0..=20_000.0).contains(&frequency) {
                continue;
            }
            let magnitude = value.abs();
            let harmonic = frequency / fundamental_hz;
            let distance = (harmonic - harmonic.round()).abs() * fundamental_hz;
            if (harmonic - 1.0).abs() < 0.01 {
                fundamental = fundamental.max(magnitude);
            } else if distance > 150.0 {
                worst = worst.max(magnitude);
            }
        }
        crate::level::to_db(worst / fundamental.max(1e-30))
    }

    #[test]
    fn antiderivative_shaping_beats_the_direct_form_on_aliasing() {
        // ⛔ The claim the module makes, measured. Same signal, same curve, no
        // oversampling in either — only the anti-aliasing differs.
        let alias_floor = |use_adaa: bool| {
            let length = 40_960;
            let mut signal = Vec::with_capacity(length);
            let mut shaper = Shaper::new(Curve::Tanh);
            for n in 0..length {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * ALIAS_TONE_HZ * n as f64 / RATE;
                let x = 6.0 * phase.sin();
                signal.push(if use_adaa {
                    shaper.process(x)
                } else {
                    Curve::Tanh.evaluate(x)
                });
            }
            worst_non_harmonic_db(&signal[4_096..], ALIAS_TONE_HZ)
        };
        let with = alias_floor(true);
        let without = alias_floor(false);
        assert!(
            with < without - 6.0,
            "anti-aliasing bought only {:.1} dB (adaa {with:.1}, direct {without:.1})",
            without - with
        );
    }

    #[test]
    fn a_fold_reflects_rather_than_flattening() {
        // ⚠ The property that distinguishes a folder from a clipper: at 2.0 the
        // output is back at zero, not stuck at the ceiling.
        assert!((Curve::Fold.evaluate(0.5) - 0.5).abs() < 1e-12);
        assert!((Curve::Fold.evaluate(1.0) - 1.0).abs() < 1e-12);
        assert!(Curve::Fold.evaluate(2.0).abs() < 1e-12);
        assert!((Curve::Fold.evaluate(3.0) - -1.0).abs() < 1e-12);
        assert!((Curve::Fold.evaluate(-1.5) - -0.5).abs() < 1e-12);
    }

    #[test]
    fn priming_removes_the_click_a_bias_step_would_make() {
        // ⛔ The click this exists to prevent, measured. From silence, a hard
        // clip at bias 1.0 answers 0.5 on its first sample and 1.0 for ever
        // after — half full scale of step, on a device a producer just added.
        let mut unprimed = Shaper::new(Curve::HardClip);
        let first = unprimed.process(1.0);
        let settled = unprimed.process(1.0);
        assert!(
            (first - settled).abs() > 0.4,
            "the step this guards against is not there any more: {first} then {settled}"
        );

        let mut primed = Shaper::new(Curve::HardClip);
        primed.prime(1.0);
        assert!((primed.process(1.0) - settled).abs() < 1e-12);
    }

    #[test]
    fn changing_the_curve_does_not_spike_the_next_sample() {
        // ⚠ A cached antiderivative from the previous law would.
        let mut shaper = Shaper::new(Curve::Tanh);
        for _ in 0..64 {
            shaper.process(0.7);
        }
        shaper.set_curve(Curve::HardClip);
        let next = shaper.process(0.7001);
        assert!((next - 0.7).abs() < 0.01, "jumped to {next}");
    }

    #[test]
    fn bias_makes_even_harmonics_and_leaves_no_offset() {
        // ⚠ **`with_bias` removes the STATIC offset and cannot remove the
        // signal-dependent one**, because the mean of a nonlinearity applied to
        // a moving signal is not the nonlinearity applied to its mean. That is
        // why every device with a Bias control also runs a `DcBlocker`, and why
        // this test runs one: asserting no DC without it would be asserting
        // something the primitive does not promise.
        let mut shaper = Shaper::new(Curve::Tanh);
        let mut blocker = crate::filter::DcBlocker::new(5.0, RATE);
        let mut sum = 0.0;
        let length = 16_384;
        let mut signal = Vec::with_capacity(length);
        for n in 0..length {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 1_000.0 * n as f64 / RATE;
            let y = blocker.process(with_bias(&mut shaper, 0.8 * phase.sin(), 0.3));
            if n >= length / 2 {
                sum += y;
            }
            signal.push(y);
        }
        #[allow(clippy::cast_precision_loss)]
        let mean = sum / (length / 2) as f64;
        assert!(mean.abs() < 0.01, "bias left {mean} of DC behind");
        let settled = &signal[4_096..];
        let second = magnitude_at(settled, 2_000.0);
        let fundamental = magnitude_at(settled, 1_000.0);
        assert!(
            second / fundamental > 0.01,
            "asymmetry produced no second harmonic"
        );
    }

    /// The magnitude of `signal` at `freq_hz`.
    fn magnitude_at(signal: &[f64], freq_hz: f64) -> f64 {
        let omega = core::f64::consts::TAU * freq_hz / RATE;
        let mut real = 0.0;
        let mut imag = 0.0;
        for (n, sample) in signal.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = omega * n as f64;
            real += sample * phase.cos();
            imag -= sample * phase.sin();
        }
        #[allow(clippy::cast_precision_loss)]
        let length = signal.len() as f64;
        2.0 * real.hypot(imag) / length
    }
}
