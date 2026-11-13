//! ⛔ **Requantisation with dither and noise shaping** — the last stage of a master: the signal
//! taken to a word length a file will hold, the error turned into noise, and the noise moved to
//! where the ear hears it least. `Wavelyne Limiter`'s Bit Depth, Dither and Noise Shaping
//! (TASK-624).
//!
//! ## ⛔ Only published, unencumbered methods (the patents check, M12–M14)
//!
//! - **The noise**: TPDF dither (Vanderkooy & Lipshitz, 1984–87; the survey of Lipshitz,
//!   Wannamaker & Vanderkooy, JAES 1992) — two rectangular draws summed, ±1 LSB, which leaves the
//!   error independent of the signal in its first two moments; or RPDF, one draw, ±½ LSB, three
//!   decibels quieter, its noise floor moving a little with the music.
//! - **The shaping**: error feedback through the published filters, coefficient for coefficient:
//!   the E-weighted designs of Lipshitz, Vanderkooy & Wannamaker (*Minimally audible noise
//!   shaping*, JAES 1991) and the F-weighted nine-coefficient design of Wannamaker
//!   (*Psychoacoustically optimal noise shaping*, JAES 1992). Each was designed at 44.1 kHz; at
//!   88.2 kHz and over, where the audio band is under half of Nyquist, plain high-pass shaping of
//!   the first, second and third order moves the noise out of it instead (also free: the
//!   textbook error-feedback quantiser).
//!
//! ⛔ No proprietary curve: none is published, so none could be copied, and their names stay on
//! the never-use list.
//!
//! ## The loop
//!
//! `w = x − Σ hₖ·e[n−k]`, `y = Q(w + d)`, `e[n] = y − w`. So `y = x + e[n] − Σ hₖ·e[n−k]`: the
//! error (the dither and the rounding together) leaves through `NTF(z) = 1 − Σ hₖ·z⁻ᵏ`, which
//! [`Shaping::noise_gain_db`] answers and a test measures. ⚠ The loop is an FIR on the error, so
//! it cannot run away — and the error fed back is held to a few LSB, so a sample clamped at full
//! scale cannot feed back a step of its own.
//!
//! ## ⛔ Silence stays silence
//!
//! Dither over digital silence is hiss nobody asked for, and the gate suite holds every device to
//! silence in, silence out. So the requantiser starts MUTED, stays muted while its input is exactly
//! zero, and mutes again after [`MUTE_AFTER`] zeros in a row: a fade to digital black ends in
//! black.

use crate::rng::Stream;

/// ⛔ After this many exactly-zero samples in a row the dither stops (and before the first
/// non-zero one it never starts): digital silence stays digital silence.
pub const MUTE_AFTER: usize = 64;

/// The largest error the shaping loop feeds back, in LSB. ⚠ A step bigger than the dither and the
/// rounding together is a clamp at full scale, which must not ring through the filter.
const ERROR_BOUND_LSB: f64 = 4.0;

/// The longest shaping filter, in coefficients.
const MAX_TAPS: usize = 9;

/// Which noise is added before the rounding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Noise {
    /// ⛔ Triangular, ±1 LSB: no distortion at low level and no noise modulation.
    #[default]
    Triangular,
    /// Rectangular, ±½ LSB: 3 dB quieter, the floor moving a little with the signal.
    Rectangular,
}

/// Where the requantisation noise is moved to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shaping {
    /// Flat: the error left where it falls.
    #[default]
    Flat,
    /// The mildest: the modified E-weighted nine-coefficient filter (1991).
    Gentle,
    /// Stronger, the noise pushed hard above 10 kHz: the E-weighted five-coefficient filter
    /// (1991).
    Steep,
    /// Weighted to the ear at low levels: the F-weighted nine-coefficient filter (1992).
    Ear,
}

/// ⛔ The modified E-weighted filter, nine coefficients (Lipshitz, Vanderkooy & Wannamaker,
/// JAES 1991), for 44.1 kHz.
const GENTLE_44K: [f64; 9] = [
    1.662, -1.263, 0.4827, -0.2913, 0.1268, -0.1124, 0.03252, -0.01265, -0.03524,
];
/// ⛔ The E-weighted filter, five coefficients (Lipshitz, Vanderkooy & Wannamaker, JAES 1991),
/// for 44.1 kHz.
const STEEP_44K: [f64; 5] = [2.033, -2.165, 1.959, -1.590, 0.6149];
/// ⛔ The F-weighted filter, nine coefficients (Wannamaker, JAES 1992), for 44.1 kHz.
const EAR_44K: [f64; 9] = [
    2.412, -3.370, 3.937, -4.174, 3.353, -2.205, 1.281, -0.569, 0.0847,
];
/// ⚠ Over [`HIGH_RATE`]: plain high-pass shaping, `(1 − z⁻¹)ⁿ` of order one, two and three.
const FIRST_ORDER: [f64; 1] = [1.0];
const SECOND_ORDER: [f64; 2] = [2.0, -1.0];
const THIRD_ORDER: [f64; 3] = [3.0, -3.0, 1.0];

/// ⚠ At and above this rate the audio band is under half of Nyquist, and the 44.1 kHz designs
/// would put their dip far above where the ear is most sensitive.
const HIGH_RATE: f64 = 80_000.0;

impl Shaping {
    /// ⛔ **The error-feedback coefficients `hₖ`** at `sample_rate`: `NTF(z) = 1 − Σ hₖ·z⁻ᵏ`.
    #[must_use]
    pub fn coefficients(self, sample_rate: f64) -> &'static [f64] {
        let high = sample_rate >= HIGH_RATE;
        match (self, high) {
            (Self::Flat, _) => &[],
            (Self::Gentle, false) => &GENTLE_44K,
            (Self::Steep, false) => &STEEP_44K,
            (Self::Ear, false) => &EAR_44K,
            (Self::Gentle, true) => &FIRST_ORDER,
            (Self::Steep, true) => &SECOND_ORDER,
            (Self::Ear, true) => &THIRD_ORDER,
        }
    }

    /// ⛔ **How loud the shaped noise is at `freq_hz`** against the flat error, in decibels:
    /// `|NTF(e^{jω})|` — what a measurement of the requantiser's noise is checked against.
    #[must_use]
    pub fn noise_gain_db(self, freq_hz: f64, sample_rate: f64) -> f64 {
        let omega = core::f64::consts::TAU * freq_hz / sample_rate;
        let (mut real, mut imag) = (1.0_f64, 0.0_f64);
        for (index, h) in self.coefficients(sample_rate).iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let k = (index + 1) as f64;
            real -= h * (omega * k).cos();
            imag += h * (omega * k).sin();
        }
        20.0 * real.hypot(imag).max(1e-12).log10()
    }
}

/// ⛔ **A requantiser for one channel**: dither, noise shaping, rounding — and silence kept.
/// Built with its noise stream; [`Self::process`] never allocates.
#[derive(Clone, Debug)]
pub struct Requantiser {
    /// `2^(bits − 1)`: one LSB is its reciprocal. ⚠ Zero is off.
    steps: f64,
    /// Which noise.
    noise: Noise,
    /// ⚠ Rounded with no noise at all: the word length without the dither.
    undithered: bool,
    /// The shaping filter's coefficients.
    taps: &'static [f64],
    /// The last errors, newest at `at`, in LSB.
    errors: [f64; MAX_TAPS],
    /// Where the newest error is.
    at: usize,
    /// Exactly-zero inputs in a row.
    zeros: usize,
    /// Whether it is holding silence.
    muted: bool,
    /// The noise.
    stream: Stream,
}

impl Requantiser {
    /// Off, drawing from `stream` when it is turned on.
    #[must_use]
    pub fn new(stream: Stream) -> Self {
        Self {
            steps: 0.0,
            noise: Noise::Triangular,
            undithered: false,
            taps: &[],
            errors: [0.0; MAX_TAPS],
            at: 0,
            zeros: 0,
            muted: true,
            stream,
        }
    }

    /// ⛔ **Set the word length, the noise and the shaping.** `bits` of zero is off (the signal
    /// passes untouched). ⚠ Moving the shaping empties the loop: an error shaped by one filter
    /// fed back through another is a click.
    pub fn set(&mut self, bits: u32, noise: Noise, shaping: Shaping, sample_rate: f64) {
        let steps = if bits == 0 {
            0.0
        } else {
            f64::from(2_u32.saturating_pow(bits.clamp(2, 31) - 1))
        };
        let taps = shaping.coefficients(sample_rate);
        if !core::ptr::eq(taps, self.taps) {
            self.errors = [0.0; MAX_TAPS];
        }
        self.steps = steps;
        self.noise = noise;
        self.taps = taps;
    }

    /// ⚠ Round with no noise (`true`): the word length alone, its error left correlated with
    /// the signal — what a producer turning the dither off is asking to hear.
    pub fn set_undithered(&mut self, undithered: bool) {
        self.undithered = undithered;
    }

    /// Whether it changes anything.
    #[must_use]
    pub fn is_on(&self) -> bool {
        self.steps > 0.0
    }

    /// Back to silence, drawing from `stream` from here.
    pub fn reset(&mut self, stream: Stream) {
        self.errors = [0.0; MAX_TAPS];
        self.at = 0;
        self.zeros = 0;
        self.muted = true;
        self.stream = stream;
    }

    /// One draw of the noise, in LSB.
    fn draw(&mut self) -> f64 {
        if self.undithered {
            return 0.0;
        }
        match self.noise {
            Noise::Triangular => self.stream.unit() - self.stream.unit(),
            Noise::Rectangular => self.stream.unit() - 0.5,
        }
    }

    /// ⛔ **One sample through**: unchanged while off; otherwise dithered, shaped and rounded to
    /// the word length, held in `-1 ..= 1 − 1 LSB`. A sample that is not a finite number is
    /// silence.
    pub fn process(&mut self, x: f64) -> f64 {
        if self.steps <= 0.0 {
            return x;
        }
        let x = if x.is_finite() { x } else { 0.0 };
        if x == 0.0 {
            self.zeros = self.zeros.saturating_add(1);
            if self.zeros >= MUTE_AFTER {
                self.muted = true;
                self.errors = [0.0; MAX_TAPS];
            }
        } else {
            self.zeros = 0;
            self.muted = false;
        }
        if self.muted {
            return 0.0;
        }
        let scaled = x * self.steps;
        // The shaped input: the past errors fed back through the filter.
        let mut feedback = 0.0;
        for (k, h) in self.taps.iter().enumerate() {
            feedback += h * self.errors[(self.at + MAX_TAPS - k) % MAX_TAPS];
        }
        let shaped = scaled - feedback;
        let dithered = shaped + self.draw();
        let rounded = dithered.round().clamp(-self.steps, self.steps - 1.0);
        self.at = (self.at + 1) % MAX_TAPS;
        self.errors[self.at] = (rounded - shaped).clamp(-ERROR_BOUND_LSB, ERROR_BOUND_LSB);
        rounded / self.steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::complex::Complex;
    use crate::fft;
    use crate::rng;

    const RATE: f64 = 44_100.0;

    fn requantiser(bits: u32, noise: Noise, shaping: Shaping) -> Requantiser {
        let mut q = Requantiser::new(rng::stream(1, "test/dither"));
        q.set(bits, noise, shaping, RATE);
        q
    }

    #[test]
    fn off_passes_every_sample_untouched() {
        let mut q = requantiser(0, Noise::Triangular, Shaping::Ear);
        for x in [0.0, 0.123_456_789, -0.999, 1e-30] {
            assert_eq!(q.process(x).to_bits(), x.to_bits());
        }
    }

    #[test]
    fn every_output_sits_on_the_word_lengths_grid() {
        for bits in [8_u32, 16, 24] {
            let mut q = requantiser(bits, Noise::Triangular, Shaping::Ear);
            let steps = f64::from(1_u32 << (bits - 1));
            for n in 0..4_000 {
                #[allow(clippy::cast_precision_loss)]
                let x = 0.5 * (n as f64 * 0.013).sin();
                let y = q.process(x) * steps;
                assert!(
                    (y - y.round()).abs() < 1e-9,
                    "{bits} bits: {y} is off the grid"
                );
            }
        }
    }

    #[test]
    fn silence_in_is_silence_out_and_a_fade_to_black_ends_in_black() {
        let mut q = requantiser(16, Noise::Triangular, Shaping::Steep);
        assert!(
            (0..10_000).all(|_| q.process(0.0) == 0.0),
            "silence was dithered"
        );
        // ⚠ Signal, then silence: dithered while there is signal, black once the zeros run on.
        let loud: Vec<f64> = (0..1_000)
            .map(|n| q.process(0.1 * (f64::from(n) * 0.1).sin()))
            .collect();
        assert!(loud.iter().any(|y| *y != 0.0));
        let tail: Vec<f64> = (0..1_000).map(|_| q.process(0.0)).collect();
        assert!(
            tail[MUTE_AFTER..].iter().all(|y| *y == 0.0),
            "the dither ran on over silence"
        );
    }

    #[test]
    fn triangular_dither_takes_the_error_off_the_signal() {
        // ⛔ The reason for TPDF: a sine of a quarter LSB rounds to nothing undithered; dithered
        // its mean output follows it (the error independent of the signal), so averaged over
        // many passes the tone is there at its own level.
        let mut q = requantiser(16, Noise::Triangular, Shaping::Flat);
        let lsb = 1.0 / 32_768.0;
        let period = 64;
        let mut sum = vec![0.0_f64; period];
        let passes = 4_000;
        for _ in 0..passes {
            for (n, slot) in sum.iter_mut().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let x =
                    0.25 * lsb * (core::f64::consts::TAU * n as f64 / period as f64).sin() + 1e-3;
                *slot += q.process(x) - 1e-3;
            }
        }
        for (n, total) in sum.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let want = 0.25 * lsb * (core::f64::consts::TAU * n as f64 / period as f64).sin();
            #[allow(clippy::cast_precision_loss)]
            let got = total / f64::from(passes);
            assert!(
                (got - want).abs() < 0.03 * lsb,
                "at {n}: {got:e} against {want:e}"
            );
        }
    }

    /// The noise's power in `[low, high)` Hz, from an averaged, Hann-windowed spectrum of
    /// `noise` (relative: only ratios of it are read).
    fn band_power(noise: &[f64], low: f64, high: f64) -> f64 {
        let size = 4_096;
        let mut total = 0.0;
        let mut frames = 0.0;
        let mut data = vec![Complex::default(); size];
        for frame in noise.chunks_exact(size) {
            for (index, (slot, sample)) in data.iter_mut().zip(frame).enumerate() {
                *slot = Complex {
                    re: sample * fft::Window::Hann.value(index, size),
                    im: 0.0,
                };
            }
            fft::transform(&mut data);
            for (bin, value) in data.iter().take(size / 2).enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let hz = bin as f64 * RATE / size as f64;
                if hz >= low && hz < high {
                    total += value.norm_sqr();
                }
            }
            frames += 1.0;
        }
        total / frames
    }

    #[test]
    fn each_curve_moves_the_noise_out_of_the_ears_most_sensitive_band() {
        // ⛔ Measured, not asserted from the coefficients: the requantisation noise of a quiet
        // signal, shaped by each curve, against the flat floor — less in 2–5 kHz, more above
        // 15 kHz; and the measured shape follows each filter's own `NTF`.
        let noise_of = |shaping: Shaping| -> Vec<f64> {
            let mut q = requantiser(16, Noise::Triangular, shaping);
            (0..(1 << 17))
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let x = 0.01 * (core::f64::consts::TAU * 1_000.0 * n as f64 / RATE).sin();
                    q.process(x) - x
                })
                .collect()
        };
        let flat = noise_of(Shaping::Flat);
        let flat_mid = band_power(&flat, 2_000.0, 5_000.0);
        let flat_top = band_power(&flat, 15_000.0, 20_000.0);
        for shaping in [Shaping::Gentle, Shaping::Steep, Shaping::Ear] {
            let shaped = noise_of(shaping);
            let mid = 10.0 * (band_power(&shaped, 2_000.0, 5_000.0) / flat_mid).log10();
            let top = 10.0 * (band_power(&shaped, 15_000.0, 20_000.0) / flat_top).log10();
            assert!(
                mid < -3.0,
                "{shaping:?}: 2–5 kHz moved {mid:.1} dB, not down"
            );
            assert!(
                top > 6.0,
                "{shaping:?}: 15–20 kHz moved {top:.1} dB, not up"
            );
            // ⚠ The measurement against the filter's own response, at 3.5 kHz.
            let predicted = shaping.noise_gain_db(3_500.0, RATE);
            let measured = 10.0
                * (band_power(&shaped, 3_000.0, 4_000.0) / band_power(&flat, 3_000.0, 4_000.0))
                    .log10();
            assert!(
                (measured - predicted).abs() < 2.0,
                "{shaping:?}: at 3.5 kHz measured {measured:.1} dB, its NTF says {predicted:.1}"
            );
        }
    }

    #[test]
    fn rectangular_is_quieter_than_triangular() {
        let power = |noise: Noise| -> f64 {
            let mut q = requantiser(16, noise, Shaping::Flat);
            let n = 200_000;
            (0..n)
                .map(|i| {
                    #[allow(clippy::cast_precision_loss)]
                    let x = 0.3 * (i as f64 * 0.001).sin();
                    let e = (q.process(x) - x) * 32_768.0;
                    e * e
                })
                .sum::<f64>()
                / f64::from(n)
        };
        let gap = 10.0 * (power(Noise::Triangular) / power(Noise::Rectangular)).log10();
        // TPDF error: 1/12 + 2/12 LSB²; RPDF: 1/12 + 1/12 — 1.76 dB apart.
        assert!(
            (gap - 1.76).abs() < 0.3,
            "triangular sat {gap:.2} dB over rectangular"
        );
    }

    #[test]
    fn a_clamped_sample_does_not_ring_through_the_loop() {
        // ⚠ Full scale and over, through the steepest filter: the output stays on the grid and
        // in range, and the next quiet stretch is quiet again within a few samples.
        let mut q = requantiser(16, Noise::Triangular, Shaping::Ear);
        for _ in 0..500 {
            let y = q.process(1.5);
            assert!((-1.0..=1.0).contains(&y));
        }
        let quiet: Vec<f64> = (0..200).map(|_| q.process(1e-3)).collect();
        assert!(
            quiet[50..].iter().all(|y| (y - 1e-3).abs() < 0.01),
            "it rang after a clamp"
        );
    }
}
