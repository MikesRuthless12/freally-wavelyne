//! ⛔⛔ **WAVELYNE SIREN'S BAND-LIMITED OSCILLATOR** — TASK-461: sine, triangle, square and saw,
//! band-limited so the harmonics past Nyquist do not fold back.
//!
//! ⛔⛔ **By differentiated polynomial waveforms (DPW), never by a correction pulse** (the legal
//! register's patents row, 2026-12-05). It used to lay a four-point B-spline BLEP onto each step and
//! a two-point BLAMP onto each corner: a pulse placed by the discontinuity's fractional phase and
//! summed onto the samples around it, which a live patent claims (Korg's US 7,589,272 B2, active
//! until 2028-07-04). The owner's rule for a live patent is to replace the technique.
//!
//! ▶ **Every shape is a sum of periodic Bernoulli polynomials** (a saw is `2·B₁(p)`, a square
//! `2·B₁(p + ½) − 2·B₁(p)`, a triangle `4·(B₂(p + ½) − B₂(p))`), so its fourth antiderivative over
//! the phase is exact and smooth. Its fourth difference across five successive samples, over the
//! phase step to the fourth, is the naive waveform averaged by four one-sample boxes: the cubic
//! B-spline the BLEP was built on, for steps and corners alike, and two samples late, as before
//! ([`LATENCY_HIGH_RATE`]). Nothing here looks for a discontinuity or adds anything to the
//! waveform; it differentiates a polynomial of the whole phase (DPW: the audio signal-processing
//! literature, 2005–2010; the 2026-12-05 search found nothing claiming it).
//!
//! ⚠ **A low note takes the second difference** (two boxes: a triangle over ±1 sample, centred on
//! the same two samples back): a fourth difference of a step under [`FOURTH_FROM`] is mostly
//! rounding even in `f64`, and a note that low has nothing near Nyquist to fold.

/// ⛔ How late the oscillator's output is, in samples at the rate it runs at.
pub(crate) const LATENCY_HIGH_RATE: usize = 2;

/// ⚠ The most a phase may move in one sample — a quarter of a turn, so a step and the square's
/// half-way edge can never fall in the same sample.
const MAX_STEP: f64 = 0.25;

/// The four shapes, in the Shape control's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wave {
    /// A sine: nothing to round.
    Sine,
    /// A triangle: two corners a cycle.
    Triangle,
    /// A square: two steps a cycle.
    Square,
    /// A rising saw: one step a cycle.
    Saw,
}

impl Wave {
    /// The shape at a control's index; past the list is a saw.
    pub(crate) const fn at(index: usize) -> Self {
        match index {
            0 => Self::Sine,
            1 => Self::Triangle,
            2 => Self::Square,
            _ => Self::Saw,
        }
    }
}

/// ⛔ The phase step from which the fourth difference is taken (below it, the second).
const FOURTH_FROM: f64 = 2.0e-3;

/// The periodic Bernoulli polynomials `B₃`, `B₅` and `B₆` of a phase.
#[inline]
fn bernoulli(x: f64) -> (f64, f64, f64) {
    let x = x.rem_euclid(1.0);
    let x2 = x * x;
    let x3 = x2 * x;
    let x4 = x2 * x2;
    let b3 = x3 - 1.5 * x2 + 0.5 * x;
    let b5 = x4 * x - 2.5 * x4 + (5.0 / 3.0) * x3 - x / 6.0;
    let b6 = x4 * x2 - 3.0 * x4 * x + 2.5 * x4 - 0.5 * x2 + 1.0 / 42.0;
    (b3, b5, b6)
}

/// The shape's second antiderivative over the phase (`order == 2`) or its fourth (`order == 4`).
#[inline]
fn antiderivative(wave: Wave, x: f64, order: u8) -> f64 {
    let (b3, b5, b6) = bernoulli(x);
    let (h3, h5, h6) = bernoulli(x + 0.5);
    match (wave, order) {
        // ∬ 2·B₁ = B₃ / 3;  ∫⁴ 2·B₁ = B₅ / 60.
        (Wave::Saw, 2) => b3 / 3.0,
        (Wave::Saw, _) => b5 / 60.0,
        (Wave::Square, 2) => (h3 - b3) / 3.0,
        (Wave::Square, _) => (h5 - b5) / 60.0,
        // ∫⁴ 4·B₂ = 4·B₆ / 360. (A low triangle is drawn naive: it has corners, not steps.)
        (Wave::Triangle, _) => 4.0 * (h6 - b6) / 360.0,
        (Wave::Sine, _) => 0.0,
    }
}

/// The naive shape at a phase.
#[inline]
fn naive(wave: Wave, x: f64) -> f64 {
    let x = x.rem_euclid(1.0);
    match wave {
        Wave::Sine => (core::f64::consts::TAU * x).sin(),
        Wave::Triangle => {
            if x < 0.5 {
                x * 4.0 - 1.0
            } else {
                3.0 - x * 4.0
            }
        }
        Wave::Square => {
            if x < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        Wave::Saw => x * 2.0 - 1.0,
    }
}

/// ⛔ **One oscillator** — only its phase: every sample is a function of it and its step.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Oscillator {
    /// Where it is in its cycle, `0.0 .. 1.0`.
    phase: f64,
}

impl Oscillator {
    /// At the top of its cycle.
    pub(crate) const fn new() -> Self {
        Self { phase: 0.0 }
    }

    /// Back to the top of its cycle.
    pub(crate) fn reset(&mut self) {
        *self = Self::new();
    }

    /// ⛔ **One sample**, the phase moved by `step` cycles (clamped to a quarter turn): the shape
    /// [`LATENCY_HIGH_RATE`] samples ago, band-limited.
    ///
    /// ⚠ The audio thread: arithmetic only — and plain multiplies and adds, never `mul_add`,
    /// which without the FMA instructions is a library call, at four times the rate, per voice.
    #[inline]
    pub(crate) fn next(&mut self, wave: Wave, step: f64) -> f64 {
        let step = if step.is_finite() {
            step.clamp(0.0, MAX_STEP)
        } else {
            0.0
        };
        let mut phase = self.phase + step;
        if phase >= 1.0 {
            phase -= 1.0;
        }
        self.phase = phase;
        // ⚠ Two samples late, every shape and every order, so changing either never moves the
        // note in time.
        let centre = phase - 2.0 * step;
        if matches!(wave, Wave::Sine) || step <= 0.0 {
            return naive(wave, centre);
        }
        if step >= FOURTH_FROM {
            let f = |k: f64| antiderivative(wave, phase - k * step, 4);
            let s2 = step * step;
            (f(0.0) - 4.0 * f(1.0) + 6.0 * f(2.0) - 4.0 * f(3.0) + f(4.0)) / (s2 * s2)
        } else if matches!(wave, Wave::Triangle) {
            // A low triangle has corners, not steps: nothing near Nyquist to fold.
            naive(wave, centre)
        } else {
            // The second difference centred on the same sample: phases one sample either side.
            let f = |k: f64| antiderivative(wave, phase - k * step, 2);
            (f(1.0) - 2.0 * f(2.0) + f(3.0)) / (step * step)
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::complex::Complex;

    /// ⛔ **The aliasing a run carries in the audio band**, in decibels against its fundamental:
    /// the loudest component that is not a harmonic, and the sum of all of them — a 65 536-point
    /// Blackman–Harris spectrum, 20 Hz to 20 kHz.
    pub(crate) fn aliasing_db(signal: &[f64], fundamental: f64, rate: f64) -> (f64, f64) {
        let size = 1 << 16;
        assert!(
            signal.len() >= size,
            "a run of {} is too short",
            signal.len()
        );
        #[allow(clippy::cast_precision_loss)]
        let mut data: Vec<Complex> = signal[..size]
            .iter()
            .enumerate()
            .map(|(n, x)| {
                let p = core::f64::consts::TAU * n as f64 / size as f64;
                let window = 0.35875 - 0.48829 * p.cos() + 0.14128 * (2.0 * p).cos()
                    - 0.01168 * (3.0 * p).cos();
                Complex::new(x * window, 0.0)
            })
            .collect();
        crate::fft::transform(&mut data);
        #[allow(clippy::cast_precision_loss)]
        let bin = rate / size as f64;
        let power: Vec<f64> = data[..size / 2]
            .iter()
            .map(|c| c.re * c.re + c.im * c.im)
            .collect();
        let harmonic = |hz: f64| {
            let k = (hz / fundamental).round();
            k >= 1.0 && (hz - k * fundamental).abs() < 6.0 * bin
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let at = (fundamental / bin).round() as usize;
        let fundamental_power: f64 = power[at - 6..=at + 6].iter().sum();
        let (mut sum, mut worst) = (0.0, 0.0_f64);
        for k in 1..size / 2 - 6 {
            #[allow(clippy::cast_precision_loss)]
            let hz = k as f64 * bin;
            if !(20.0..=20_000.0).contains(&hz) || harmonic(hz) {
                continue;
            }
            sum += power[k];
            #[allow(clippy::cast_precision_loss)]
            let local: f64 = (k.saturating_sub(5)..=k + 5)
                .filter(|j| !harmonic(*j as f64 * bin))
                .map(|j| power[j])
                .sum();
            worst = worst.max(local);
        }
        (
            10.0 * (worst / fundamental_power).log10(),
            10.0 * (sum / fundamental_power).log10(),
        )
    }

    /// One shape at `hz`, run at `factor` × 48 kHz through the product's own oversampler down.
    pub(crate) fn rendered(wave: Wave, hz: f64, factor: usize, frames: usize) -> Vec<f64> {
        let rate = 48_000.0;
        let block = 512;
        let mut oversampler = crate::oversample::Oversampler::new(factor, block);
        let mut osc = Oscillator::new();
        #[allow(clippy::cast_precision_loss)]
        let step = hz / (rate * factor as f64);
        let mut out = Vec::with_capacity(frames);
        let mut scratch = vec![0.0; block];
        while out.len() < frames {
            scratch.fill(0.0);
            oversampler
                .run(&mut scratch, |up| {
                    for sample in up.iter_mut() {
                        *sample = osc.next(wave, step);
                    }
                })
                .expect("sized for the block");
            out.extend_from_slice(&scratch);
        }
        out.truncate(frames);
        out
    }

    /// ⛔⛔ **TASK-461's Verify: aliasing under −80 dB at 4×** — every shape, at a 4 kHz
    /// fundamental (off the grid, so an alias cannot hide on a harmonic), the loudest stray
    /// component AND their sum, in the audio band, through the product's own decimators.
    #[test]
    fn every_shape_aliases_under_eighty_decibels_at_four_times() {
        let hz = 4_013.7;
        for wave in [Wave::Sine, Wave::Triangle, Wave::Square, Wave::Saw] {
            let run = rendered(wave, hz, 4, (1 << 16) + 4_096);
            let (worst, sum) = aliasing_db(&run[4_096..], hz, 48_000.0);
            assert!(
                worst < -80.0 && sum < -80.0,
                "{wave:?} at 4×: worst {worst:.1} dB, all together {sum:.1} dB"
            );
        }
    }

    /// ⛔ **And the rounding is what does it**: at 1× the square's aliasing is far louder, so the
    /// figure above is the DPW's and the oversampler's, not a measurement that cannot see any.
    #[test]
    fn the_same_square_unrounded_or_unoversampled_aliases_far_more() {
        let hz = 4_013.7;
        let once = rendered(Wave::Square, hz, 1, (1 << 16) + 4_096);
        let (worst, _) = aliasing_db(&once[4_096..], hz, 48_000.0);
        assert!(
            worst > -60.0,
            "the square at 1× measured {worst:.1} dB — the meter is blind"
        );
    }

    /// ⛔ Each shape is the shape it says, at full scale, and the four start together.
    #[test]
    fn each_shape_swings_full_scale_and_none_runs_away() {
        for wave in [Wave::Sine, Wave::Triangle, Wave::Square, Wave::Saw] {
            let run = rendered(wave, 220.0, 1, 48_000);
            let peak = run[4_800..].iter().fold(0.0_f64, |top, x| top.max(x.abs()));
            let mean = run[4_800..].iter().sum::<f64>() / 43_200.0;
            assert!((0.95..1.12).contains(&peak), "{wave:?} peaks at {peak}");
            assert!(mean.abs() < 0.01, "{wave:?} sits {mean} off zero");
        }
    }

    /// ⛔ The antiderivatives are the shapes': their fourth difference over a tiny step is the
    /// naive shape, at every phase away from its edges.
    #[test]
    fn each_antiderivative_differentiates_back_to_its_shape() {
        let h = 1.0e-3;
        for wave in [Wave::Saw, Wave::Square, Wave::Triangle] {
            for i in 1..40 {
                let x = f64::from(i) / 40.0 + 0.013;
                let f = |k: f64| antiderivative(wave, x - k * h, 4);
                let fourth =
                    (f(0.0) - 4.0 * f(1.0) + 6.0 * f(2.0) - 4.0 * f(3.0) + f(4.0)) / h.powi(4);
                let near_edge = [0.0, 0.5, 1.0]
                    .iter()
                    .any(|e| (x - 2.0 * h - e).abs() < 3.0 * h);
                if !near_edge {
                    let expected = naive(wave, x - 2.0 * h);
                    assert!(
                        (fourth - expected).abs() < 5e-3,
                        "{wave:?} at {x}: {fourth} against {expected}"
                    );
                }
            }
        }
    }
}
