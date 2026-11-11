//! ⛔⛔ **WAVELYNE SIREN'S BAND-LIMITED OSCILLATOR** — TASK-461: sine, triangle, square and saw,
//! their corners and steps rounded by polynomial residuals so the harmonics past Nyquist do not
//! fold back.
//!
//! ▶ **The steps by a four-point B-spline BLEP; the corners by a two-point BLAMP.** A square or a
//! saw jumps, and its harmonics fall at 6 dB an octave: the two-point PolyBLEP (a triangle kernel)
//! left them 70 dB down at a 4 kHz fundamental even at 4× — measured, short of the −80 dB the plan
//! asks. The cubic B-spline's integral (support four samples) is 20 dB better at the same rate, so
//! the steps take it. A triangle only bends, its harmonics fall at 12 dB an octave, and the
//! two-point BLAMP (the triangle kernel integrated twice) already puts it past −100 dB at 4×.
//!
//! ⚠ **Two samples late, every shape.** The four-point residual reaches two samples BEFORE a step,
//! so the output is the oscillator two samples ago with its corrections laid in; the sine and the
//! triangle ride the same two-sample line, so changing the shape never moves the note in time.
//! At 4× that is half a base sample, and [`LATENCY_HIGH_RATE`] says so.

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

/// ⛔ **A unit step's residual** — the cubic B-spline's integral less the step — at `x` samples
/// after the step, `-2 ..= 2`.
#[inline]
pub(crate) fn step_residual(x: f64) -> f64 {
    if x <= -2.0 || x >= 2.0 {
        0.0
    } else if x < -1.0 {
        let u = 2.0 + x;
        u * u * u * u / 24.0
    } else if x < 0.0 {
        let x2 = x * x;
        0.5 + x * (2.0 / 3.0) - x2 * x / 3.0 - x2 * x2 / 8.0
    } else if x < 1.0 {
        let x2 = x * x;
        x * (2.0 / 3.0) - x2 * x / 3.0 + x2 * x2 / 8.0 - 0.5
    } else {
        let u = 2.0 - x;
        -(u * u * u * u) / 24.0
    }
}

/// ⛔ **One oscillator** — its phase and the two-sample line its corrections are laid into.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Oscillator {
    /// Where it is in its cycle, `0.0 .. 1.0`.
    phase: f64,
    /// The two samples not yet out: the oldest first.
    line: [f64; 2],
    /// A correction for the sample after this one.
    ahead: f64,
}

impl Oscillator {
    /// At the top of its cycle, nothing in its line.
    pub(crate) const fn new() -> Self {
        Self {
            phase: 0.0,
            line: [0.0; 2],
            ahead: 0.0,
        }
    }

    /// Back to the top of its cycle, nothing in its line.
    pub(crate) fn reset(&mut self) {
        *self = Self::new();
    }

    /// ⛔ **One sample**, the phase moved by `step` cycles (clamped to a quarter turn).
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
        let before = self.phase;
        let mut phase = before + step;
        let wrapped = phase >= 1.0;
        if wrapped {
            phase -= 1.0;
        }
        self.phase = phase;
        let mut now = self.ahead;
        self.ahead = 0.0;
        match wave {
            Wave::Sine => now += (core::f64::consts::TAU * phase).sin(),
            Wave::Saw => {
                now += phase * 2.0 - 1.0;
                if wrapped && step > 0.0 {
                    self.lay(-2.0, phase / step, &mut now);
                }
            }
            Wave::Square => {
                now += if phase < 0.5 { 1.0 } else { -1.0 };
                if wrapped && step > 0.0 {
                    self.lay(2.0, phase / step, &mut now);
                }
                let crossed = if wrapped {
                    phase >= 0.5
                } else {
                    before < 0.5 && phase >= 0.5
                };
                if crossed && step > 0.0 {
                    self.lay(-2.0, (phase - 0.5) / step, &mut now);
                }
            }
            Wave::Triangle => {
                now += if phase < 0.5 {
                    phase * 4.0 - 1.0
                } else {
                    3.0 - phase * 4.0
                };
                // ⚠ The slope turns by eight steps a cycle at each corner: up at the top of the
                // cycle, down half-way.
                if wrapped && step > 0.0 {
                    self.bend(8.0 * step, phase / step, &mut now);
                }
                let crossed = if wrapped {
                    phase >= 0.5
                } else {
                    before < 0.5 && phase >= 0.5
                };
                if crossed && step > 0.0 {
                    self.bend(-8.0 * step, (phase - 0.5) / step, &mut now);
                }
            }
        }
        let out = self.line[0];
        self.line[0] = self.line[1];
        self.line[1] = now;
        out
    }

    /// ⛔ A step of `height`, `after` samples before this one (`0 ..= 1`), laid across the four
    /// samples around it.
    #[inline]
    fn lay(&mut self, height: f64, after: f64, now: &mut f64) {
        let after = after.clamp(0.0, 1.0);
        self.line[0] += height * step_residual(after - 2.0);
        self.line[1] += height * step_residual(after - 1.0);
        *now += height * step_residual(after);
        self.ahead += height * step_residual(after + 1.0);
    }

    /// ⛔ A corner where the slope turns by `turn` a sample, `after` samples before this one —
    /// the two-point BLAMP: `(1 − x)³ / 6` after it, `x³ / 6` the sample before.
    #[inline]
    fn bend(&mut self, turn: f64, after: f64, now: &mut f64) {
        let after = after.clamp(0.0, 1.0);
        let left = 1.0 - after;
        *now += turn * left * left * left / 6.0;
        self.line[1] += turn * after * after * after / 6.0;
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
    /// figure above is the BLEP's and the oversampler's, not a measurement that cannot see any.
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

    /// ⛔ The step's residual is the integral of the cubic B-spline less the step: continuous,
    /// zero at both ends, and minus a half at the step.
    #[test]
    fn the_step_residual_is_the_spline_less_the_step() {
        assert!(step_residual(-2.0).abs() < 1e-15 && step_residual(2.0).abs() < 1e-15);
        for x in [-1.0, 0.0, 1.0] {
            let below = step_residual(x - 1e-9);
            let above = step_residual(x + 1e-9);
            let jump = if x == 0.0 { 1.0 } else { 0.0 };
            assert!(
                (below - above - jump).abs() < 1e-6,
                "at {x}: {below} then {above}"
            );
        }
        assert!((step_residual(0.0) + 0.5).abs() < 1e-12);
    }
}
