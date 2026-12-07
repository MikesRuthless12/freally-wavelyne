//! ⛔ **The half-band decimator an oversampled oscillator comes down through** (D9).
//!
//! ▶ An oscillator that runs at 2× or 4× (the quality tiers, and always at least 2× under a sync
//! warp — *patents file, D9*) sums its unison copies at the high rate and comes down here: a
//! polyphase pair of all-pass chains, `½·[A₀(z²) + z⁻¹·A₁(z²)]`, the classic elliptic half-band
//! (a 1983 IEE Proceedings paper on digital halfband filters) with its coefficients solved at construction from the
//! published design equations (the elliptic nome and theta-function series). Two multiplies a
//! coefficient a sample, and a group delay of a few samples at the high rate — so it reports no
//! latency, the same as the oscillator's own interpolation.
//!
//! ⚠ **Why not `wavelyne_dsp::oversample`**: this crate sits below it and cannot name it. This
//! decimator runs per voice, per oscillator, inside the engine, which no device-level
//! oversampler serves.

use core::f64::consts::PI;

/// ⛔ The coefficients of the steep stage (2× to 1×): 12 all-pass sections, transition band
/// 0.0275 of the high rate either side of its quarter — passband to 20.4 kHz at 48 kHz, stopband
/// past 27.6 kHz, ≥ 100 dB down (`the_steep_stage_holds_its_stopband`).
const STEEP: (usize, f64) = (12, 0.0275);

/// ⛔ The coefficients of the first stage of a 4× decimation (4× to 2×): its passband only has
/// to reach the audio band, so a wide transition and 6 sections do.
const WIDE: (usize, f64) = (6, 0.15);

/// ⛔ **The elliptic half-band's all-pass coefficients**: `count` of them, for a transition
/// band `transition` (of the high rate) either side of a quarter of it. Ascending.
#[must_use]
pub fn design(count: usize, transition: f64) -> Vec<f64> {
    let transition = transition.clamp(1e-4, 0.24);
    let k = ((1.0 - 2.0 * transition) * PI / 4.0).tan().powi(2);
    let root = (1.0 - k * k).sqrt().sqrt();
    let e = 0.5 * (1.0 - root) / (1.0 + root);
    let e4 = e.powi(4);
    let q = e * (1.0 + e4 * (2.0 + e4 * (15.0 + 150.0 * e4)));
    let order = (2 * count + 1) as f64;
    (1..=count)
        .map(|c| {
            let c = c as f64;
            let mut numerator = 0.0;
            for n in 0..64_u32 {
                let i = f64::from(n);
                let sign = if n.is_multiple_of(2) { 1.0 } else { -1.0 };
                let term = sign * q.powf(i * (i + 1.0)) * ((2.0 * i + 1.0) * c * PI / order).sin();
                numerator += term;
                if term.abs() < 1e-30 {
                    break;
                }
            }
            numerator *= q.powf(0.25);
            let mut denominator = 0.5;
            for n in 1..64_u32 {
                let i = f64::from(n);
                let sign = if n.is_multiple_of(2) { 1.0 } else { -1.0 };
                let term = sign * q.powf(i * i) * (2.0 * i * c * PI / order).cos();
                denominator += term;
                if term.abs() < 1e-30 {
                    break;
                }
            }
            let w = numerator / denominator;
            let w2 = w * w;
            let x = ((1.0 - w2 * k) * (1.0 - w2 / k)).sqrt() / (1.0 + w2);
            (1.0 - x) / (1.0 + x)
        })
        .collect()
}

/// One chain of first-order all-pass sections at the low rate.
#[derive(Clone, Debug, Default)]
struct Chain {
    /// Each section's coefficient.
    coefficients: Vec<f64>,
    /// Each section's last input.
    inputs: Vec<f64>,
    /// Each section's last output.
    outputs: Vec<f64>,
}

impl Chain {
    fn new(coefficients: Vec<f64>) -> Self {
        let len = coefficients.len();
        Self {
            coefficients,
            inputs: vec![0.0; len],
            outputs: vec![0.0; len],
        }
    }

    #[inline]
    fn run(&mut self, mut x: f64) -> f64 {
        for ((a, last_in), last_out) in self
            .coefficients
            .iter()
            .zip(&mut self.inputs)
            .zip(&mut self.outputs)
        {
            // `y = a·(x − y₋₁) + x₋₁`: `(a + z⁻¹) / (1 + a·z⁻¹)`.
            let y = a * (x - *last_out) + *last_in;
            *last_in = x;
            *last_out = if y.is_finite() && y.abs() > 1e-30 {
                y
            } else {
                0.0
            };
            x = *last_out;
        }
        x
    }

    fn reset(&mut self) {
        self.inputs.fill(0.0);
        self.outputs.fill(0.0);
    }
}

/// ⛔ **One half-band stage: two high-rate samples in, one out.**
#[derive(Clone, Debug, Default)]
pub struct HalfBand {
    /// `A₀`, fed the even samples.
    even: Chain,
    /// `A₁`, fed the odd samples one high-rate sample late.
    odd: Chain,
    /// The last pair's odd sample.
    held: f64,
}

impl HalfBand {
    /// A stage from [`design`]'s coefficients, split alternately between the two chains.
    #[must_use]
    pub fn new(coefficients: &[f64]) -> Self {
        let even = coefficients.iter().step_by(2).copied().collect();
        let odd = coefficients.iter().skip(1).step_by(2).copied().collect();
        Self {
            even: Chain::new(even),
            odd: Chain::new(odd),
            held: 0.0,
        }
    }

    /// ⛔ `first` then `second` at the high rate; one sample at the low rate.
    #[inline]
    pub fn decimate(&mut self, first: f64, second: f64) -> f64 {
        let a = self.even.run(first);
        let b = self.odd.run(self.held);
        self.held = second;
        0.5 * (a + b)
    }

    /// Empty it.
    pub fn reset(&mut self) {
        self.even.reset();
        self.odd.reset();
        self.held = 0.0;
    }
}

/// ⛔ **A 1×, 2× or 4× decimator** — what one oscillator of one voice comes down through.
#[derive(Clone, Debug, Default)]
pub struct Decimator {
    /// 2× to 1×.
    steep: HalfBand,
    /// 4× to 2×.
    wide: HalfBand,
}

impl Decimator {
    /// Both stages, designed. ⚠ Allocates: off the audio thread.
    #[must_use]
    pub fn new() -> Self {
        Self {
            steep: HalfBand::new(&design(STEEP.0, STEEP.1)),
            wide: HalfBand::new(&design(WIDE.0, WIDE.1)),
        }
    }

    /// ⛔ `factor` (1, 2 or 4) high-rate samples down to one.
    #[inline]
    pub fn take(&mut self, samples: &[f64], factor: usize) -> f64 {
        match (factor, samples) {
            (2, [a, b, ..]) => self.steep.decimate(*a, *b),
            (4, [a, b, c, d, ..]) => {
                let first = self.wide.decimate(*a, *b);
                let second = self.wide.decimate(*c, *d);
                self.steep.decimate(first, second)
            }
            (_, [a, ..]) => *a,
            _ => 0.0,
        }
    }

    /// Empty it.
    pub fn reset(&mut self) {
        self.steep.reset();
        self.wide.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f64::consts::TAU;

    /// The level out, in dB, of a sine at `freq` (a fraction of the HIGH rate) through `factor`.
    fn through(freq: f64, factor: usize) -> f64 {
        let mut decimator = Decimator::new();
        let frames = 16_384;
        let mut out = Vec::with_capacity(frames);
        let mut buffer = [0.0; 4];
        for n in 0..frames {
            for (k, slot) in buffer.iter_mut().take(factor).enumerate() {
                *slot = (TAU * freq * (n * factor + k) as f64).sin();
            }
            out.push(decimator.take(&buffer[..factor], factor));
        }
        // ⚠ The level by RMS: a peak read off a few samples a cycle reads low.
        let tail = &out[frames / 2..];
        let power = tail.iter().map(|x| x * x).sum::<f64>() / tail.len() as f64;
        20.0 * (2.0 * power).sqrt().max(1e-12).log10()
    }

    #[test]
    fn the_coefficients_are_stable_all_passes() {
        for (count, transition) in [STEEP, WIDE] {
            let coefficients = design(count, transition);
            assert_eq!(coefficients.len(), count);
            for pair in coefficients.windows(2) {
                assert!(pair[0] < pair[1], "{coefficients:?}");
            }
            assert!(coefficients.iter().all(|a| *a > 0.0 && *a < 1.0));
        }
    }

    #[test]
    fn the_steep_stage_passes_the_audio_band_and_holds_its_stopband() {
        // At 96 kHz high rate: 20 kHz passes, 28 kHz and up is gone.
        for freq in [0.01, 0.1, 0.2] {
            assert!(
                through(freq, 2).abs() < 0.01,
                "{freq}: {}",
                through(freq, 2)
            );
        }
        for freq in [0.29, 0.35, 0.45, 0.49] {
            assert!(through(freq, 2) < -100.0, "{freq}: {}", through(freq, 2));
        }
    }

    #[test]
    fn four_times_down_passes_the_audio_band_and_stops_the_rest() {
        // At 192 kHz high rate: 20 kHz is 0.104; 28 kHz to 164 kHz must be gone.
        assert!(through(0.104, 4).abs() < 0.02, "{}", through(0.104, 4));
        for freq in [0.146, 0.2, 0.3, 0.4, 0.49] {
            assert!(through(freq, 4) < -90.0, "{freq}: {}", through(freq, 4));
        }
    }
}
