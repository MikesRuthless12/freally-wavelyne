//! ⛔ **Making a band-limited table — off the audio thread, through the one FFT.**
//!
//! ▶ A frame is described by its harmonics ([`Harmonics`]): a factory table is written that way
//! ([`super::factory`]), and a file's frames are turned into it by a forward transform
//! ([`from_samples`]). Each mip level is then the inverse transform of the harmonics it keeps, at
//! its own length ([`super::length`]): exact, with nothing above its top harmonic.
//!
//! ⛔ **The transform is handed in** ([`Fourier`]): `wavelyne_dsp::fft::transform`, wrapped by
//! the device. This crate sits below `wavelyne-dsp` and keeps no FFT of its own.

use super::{harmonics, length, Wavetable, FRAME, LEVELS, MAX_FRAMES};

/// ⛔ How many harmonics a frame of [`FRAME`] samples can describe (1 to `FRAME / 2`).
pub const HARMONICS: usize = FRAME / 2;

/// ⛔⛔ **The one FFT, handed in.** Both directions are unscaled, in place, over a power-of-two
/// length; `re` and `im` are the same length.
pub trait Fourier {
    /// `X[k] = Σ x[n] · e^(−2πi·kn/N)`.
    fn forward(&mut self, re: &mut [f64], im: &mut [f64]);
    /// `x[n] = Σ X[k] · e^(+2πi·kn/N)` — no `1/N`.
    fn inverse(&mut self, re: &mut [f64], im: &mut [f64]);
}

/// ⛔ **One frame, as its harmonics**: `x(θ) = dc + Σ cos[h−1]·cos(2πhθ) + sin[h−1]·sin(2πhθ)`
/// for `h` in `1 ..= HARMONICS`.
#[derive(Clone, Debug, PartialEq)]
pub struct Harmonics {
    /// The constant.
    pub dc: f64,
    /// Each harmonic's cosine amplitude, harmonic 1 first.
    pub cos: Vec<f64>,
    /// Each harmonic's sine amplitude.
    pub sin: Vec<f64>,
}

impl Default for Harmonics {
    fn default() -> Self {
        Self {
            dc: 0.0,
            cos: vec![0.0; HARMONICS],
            sin: vec![0.0; HARMONICS],
        }
    }
}

impl Harmonics {
    /// ⛔ A frame from sine amplitudes alone: `amplitude(h)` for each harmonic `h`.
    #[must_use]
    pub fn sines(amplitude: impl Fn(usize) -> f64) -> Self {
        let mut frame = Self::default();
        for (index, slot) in frame.sin.iter_mut().enumerate() {
            *slot = amplitude(index + 1);
        }
        frame
    }

    /// The value at `phase` cycles, summed directly. ⚠ Slow; for tests and checks.
    #[must_use]
    pub fn at(&self, phase: f64) -> f64 {
        let tau = core::f64::consts::TAU;
        let mut sum = self.dc;
        for (index, (c, s)) in self.cos.iter().zip(&self.sin).enumerate() {
            if *c != 0.0 || *s != 0.0 {
                let angle = tau * (index + 1) as f64 * phase;
                sum += c * angle.cos() + s * angle.sin();
            }
        }
        sum
    }
}

/// How a built table is levelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Normalise {
    /// As described.
    None,
    /// Every frame to a peak of one — a factory sweep keeps one loudness through its morph.
    PerFrame,
    /// The whole table to a peak of one, its frames' balance kept — a file as it was made.
    Whole,
}

/// ⛔ **Build a table from its frames' harmonics.** Off the audio thread (it allocates and
/// transforms). At most [`MAX_FRAMES`] frames are taken; none makes a one-frame silent table.
pub fn build(frames: &[Harmonics], normalise: Normalise, fourier: &mut dyn Fourier) -> Wavetable {
    let count = frames.len().clamp(1, MAX_FRAMES);
    let mut table = Wavetable::empty(count);
    let longest = length(0);
    let mut re = vec![0.0; longest];
    let mut im = vec![0.0; longest];
    for (frame, harmonics_of) in frames.iter().take(count).enumerate() {
        for level in 0..LEVELS {
            let len = length(level);
            let top = harmonics(level).min(len / 2 - 1);
            let (re, im) = (&mut re[..len], &mut im[..len]);
            re.fill(0.0);
            im.fill(0.0);
            re[0] = harmonics_of.dc;
            for h in 1..=top {
                let a = harmonics_of.cos.get(h - 1).copied().unwrap_or(0.0);
                let b = harmonics_of.sin.get(h - 1).copied().unwrap_or(0.0);
                // `Y[h] = (a − ib)/2`, `Y[L−h] = (a + ib)/2`.
                re[h] = 0.5 * a;
                im[h] = -0.5 * b;
                re[len - h] = 0.5 * a;
                im[len - h] = 0.5 * b;
            }
            fourier.inverse(re, im);
            table.store(level, frame, re);
        }
    }
    match normalise {
        Normalise::None => {}
        Normalise::PerFrame => {
            for frame in 0..table.frames() {
                let peak = table.peak(frame);
                if peak > 1e-12 {
                    table.scale_frame(frame, 1.0 / peak);
                }
            }
        }
        Normalise::Whole => {
            let peak = (0..table.frames()).fold(0.0_f64, |top, frame| top.max(table.peak(frame)));
            if peak > 1e-12 {
                for frame in 0..table.frames() {
                    table.scale_frame(frame, 1.0 / peak);
                }
            }
        }
    }
    table
}

/// ⛔ **A frame's harmonics from its samples** — one forward transform of a length that is a
/// power of two (`samples.len()`), keeping the first [`HARMONICS`] harmonics.
pub fn analyse(samples: &[f64], fourier: &mut dyn Fourier) -> Harmonics {
    let len = samples.len();
    let mut frame = Harmonics::default();
    if len < 4 || !len.is_power_of_two() {
        return frame;
    }
    let mut re = samples.to_vec();
    let mut im = vec![0.0; len];
    fourier.forward(&mut re, &mut im);
    let scale = 2.0 / len as f64;
    frame.dc = re[0] / len as f64;
    for h in 1..=HARMONICS.min(len / 2 - 1) {
        frame.cos[h - 1] = re[h] * scale;
        frame.sin[h - 1] = -im[h] * scale;
    }
    frame
}

/// ⛔ **A table from a file's samples, in the common layout**: consecutive frames of [`FRAME`]
/// samples (a trailing part frame is dropped), up to [`MAX_FRAMES`], levelled as a whole.
/// Answers `None` for fewer than one whole frame, or for a file with anything not a number in it.
pub fn from_samples(samples: &[f32], fourier: &mut dyn Fourier) -> Option<Wavetable> {
    let whole = (samples.len() / FRAME).min(MAX_FRAMES);
    if whole == 0 || samples.iter().any(|value| !value.is_finite()) {
        return None;
    }
    let mut frames = Vec::with_capacity(whole);
    let mut scratch = vec![0.0; FRAME];
    for frame in 0..whole {
        for (slot, value) in scratch
            .iter_mut()
            .zip(&samples[frame * FRAME..(frame + 1) * FRAME])
        {
            *slot = f64::from(*value);
        }
        frames.push(analyse(&scratch, fourier));
    }
    Some(build(&frames, Normalise::Whole, fourier))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::level_for;
    use crate::testing::TestFourier;

    #[test]
    fn a_built_sine_reads_back_as_the_sine() {
        let table = build(
            &[Harmonics::sines(|h| if h == 1 { 1.0 } else { 0.0 })],
            Normalise::None,
            &mut TestFourier,
        );
        for level in 0..LEVELS {
            for step in 0..97 {
                let phase = f64::from(step) / 97.0;
                let read = table.read(level, 0, 0, 0.0, phase);
                let want = (core::f64::consts::TAU * phase).sin();
                assert!((read - want).abs() < 1e-5, "{level} at {phase}: {read}");
            }
        }
    }

    #[test]
    fn each_level_keeps_only_its_harmonics() {
        // A saw: every harmonic present.
        let saw = Harmonics::sines(|h| 1.0 / h as f64);
        let table = build(
            std::slice::from_ref(&saw),
            Normalise::None,
            &mut TestFourier,
        );
        for level in 0..LEVELS {
            let samples: Vec<f64> = table
                .level(level)
                .expect("a level")
                .frame(0)
                .iter()
                .map(|v| f64::from(*v))
                .collect();
            let back = analyse(&samples, &mut TestFourier);
            let top = harmonics(level);
            for h in 1..=HARMONICS.min(samples.len() / 2 - 1) {
                let amplitude = back.cos[h - 1].hypot(back.sin[h - 1]);
                if h <= top {
                    assert!((amplitude - 1.0 / h as f64).abs() < 1e-5, "{level}/{h}");
                } else {
                    assert!(amplitude < 1e-6, "level {level} kept harmonic {h}");
                }
            }
        }
        assert_eq!(level_for(1.0 / 2_048.0), Some(0));
        assert_eq!(level_for(0.001), Some(1));
    }

    #[test]
    fn a_file_in_the_common_layout_round_trips_its_frames() {
        let samples: Vec<f32> = (0..FRAME * 3)
            .map(|n| {
                let frame = n / FRAME;
                let phase = (n % FRAME) as f64 / FRAME as f64;
                #[allow(clippy::cast_possible_truncation)]
                let value =
                    ((core::f64::consts::TAU * phase * (frame + 1) as f64).sin() * 0.5) as f32;
                value
            })
            .collect();
        let table = from_samples(&samples, &mut TestFourier).expect("three frames");
        assert_eq!(table.frames(), 3);
        // Levelled as a whole: the loudest frame peaks at one.
        let loudest = (0..3).fold(0.0_f64, |top, frame| top.max(table.peak(frame)));
        assert!((loudest - 1.0).abs() < 1e-6);
        let read = table.read(0, 2, 2, 0.0, 0.25 / 3.0);
        assert!((read - 1.0).abs() < 1e-4, "{read}");
        assert!(from_samples(&samples[..100], &mut TestFourier).is_none());
        let mut broken = samples.clone();
        broken[7] = f32::NAN;
        assert!(from_samples(&broken, &mut TestFourier).is_none());
    }
}
