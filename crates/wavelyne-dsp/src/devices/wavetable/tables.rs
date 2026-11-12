//! ⛔ **Wavelyne Wavetable's tables, made off the audio thread through the crate's one FFT.**
//!
//! - [`Fft`] hands `crate::fft::transform` to the engine's table builder
//!   (`wavelyne_wavetable::table::Fourier`) — the engine sits below this crate and keeps no FFT
//!   of its own (*never two of the same*).
//! - [`factory`] builds the factory tables and the sub's shapes **once per process** and shares
//!   them by `Arc`: every instance plays the same tables, and the second instance costs nothing.
//! - [`from_file`] turns a file loaded into an oscillator's slot into a table: frames of 2,048
//!   samples, the common layout a producer's own tables use (interoperability, § F-44).

use std::sync::{Arc, OnceLock};

use wavelyne_wavetable::table::{self, factory as recipes, Fourier, Wavetable};

use crate::complex::Complex;
use crate::sample::SampleData;

/// ⛔ The crate's FFT, as the engine's table builder takes it.
#[derive(Debug, Default)]
pub struct Fft {
    /// The transform's working buffer, grown to the longest length asked for.
    buffer: Vec<Complex>,
}

impl Fft {
    /// Run `crate::fft::transform` over `re`/`im`, conjugating around it for the inverse.
    fn run(&mut self, re: &mut [f64], im: &mut [f64], inverse: bool) {
        let len = re.len().min(im.len());
        self.buffer.clear();
        let sign = if inverse { -1.0 } else { 1.0 };
        self.buffer.extend(
            re.iter()
                .zip(im.iter())
                .take(len)
                .map(|(r, i)| Complex::new(*r, sign * i)),
        );
        crate::fft::transform(&mut self.buffer);
        for ((r, i), value) in re.iter_mut().zip(im.iter_mut()).zip(&self.buffer) {
            *r = value.re;
            *i = sign * value.im;
        }
    }
}

impl Fourier for Fft {
    fn forward(&mut self, re: &mut [f64], im: &mut [f64]) {
        self.run(re, im, false);
    }

    fn inverse(&mut self, re: &mut [f64], im: &mut [f64]) {
        self.run(re, im, true);
    }
}

/// ⛔ Every factory table, in the selector's order after "From File", and the sub's shapes.
#[derive(Debug)]
pub struct Factory {
    /// The factory tables.
    pub tables: Vec<Arc<Wavetable>>,
    /// The sub oscillator's shapes.
    pub sub: Arc<Wavetable>,
}

/// ⛔ **The factory tables, built the first time any instance needs them** and shared by every
/// one after. Off the audio thread (a device is built off it).
#[must_use]
pub fn factory() -> &'static Factory {
    static FACTORY: OnceLock<Factory> = OnceLock::new();
    FACTORY.get_or_init(|| {
        let mut fft = Fft::default();
        let tables = (0..recipes::NAMES.len())
            .filter_map(|index| recipes::make(index, &mut fft))
            .map(Arc::new)
            .collect();
        Factory {
            tables,
            sub: Arc::new(recipes::sub_shapes(&mut fft)),
        }
    })
}

/// ⛔ **A file loaded into an oscillator's slot, as a table**: its channels averaged, cut into
/// frames of 2,048 samples (at most 256), levelled as a whole. `None` for a file shorter than one
/// frame or with anything not a number in it.
#[must_use]
pub fn from_file(sample: &SampleData) -> Option<Wavetable> {
    let (left, right) = (sample.lane(0), sample.lane(1));
    let mono: Vec<f32> = if right.len() == left.len() {
        left.iter().zip(right).map(|(l, r)| 0.5 * (l + r)).collect()
    } else {
        left.to_vec()
    };
    table::from_samples(&mono, &mut Fft::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crates_fft_runs_the_engines_transforms_both_ways() {
        let mut fft = Fft::default();
        let mut re: Vec<f64> = (0..256).map(|n| (f64::from(n) * 0.37).sin()).collect();
        let original = re.clone();
        let mut im = vec![0.0; 256];
        fft.forward(&mut re, &mut im);
        // A real signal's spectrum is conjugate-symmetric.
        assert!((re[3] - re[253]).abs() < 1e-9 && (im[3] + im[253]).abs() < 1e-9);
        fft.inverse(&mut re, &mut im);
        for (back, was) in re.iter().zip(&original) {
            assert!((back / 256.0 - was).abs() < 1e-9);
        }
        // ⚠ The sign: a cosine at bin 1 lands in bin 1 and bin N − 1, a sine's imaginary part
        // negative in bin 1, as the engine's builder assumes.
        let mut re: Vec<f64> = (0..64)
            .map(|n| (core::f64::consts::TAU * f64::from(n) / 64.0).sin())
            .collect();
        let mut im = vec![0.0; 64];
        fft.forward(&mut re, &mut im);
        assert!((im[1] + 32.0).abs() < 1e-9, "{}", im[1]);
    }

    #[test]
    fn the_factory_is_built_once_and_shared() {
        let first = factory();
        let second = factory();
        assert!(std::ptr::eq(first, second));
        assert_eq!(first.tables.len(), recipes::NAMES.len());
        assert_eq!(first.sub.frames(), recipes::SUB_SHAPES);
    }

    #[test]
    fn a_file_of_frames_becomes_a_table_and_a_short_one_does_not() {
        let frames = 3 * table::FRAME;
        let lane: Vec<f32> = (0..frames)
            .map(|n| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
                let value = (core::f64::consts::TAU * (n % table::FRAME) as f64
                    / table::FRAME as f64)
                    .sin() as f32;
                value
            })
            .collect();
        let sample = SampleData::from_lanes(lane.clone(), lane, 48_000.0);
        let built = from_file(&sample).expect("three frames");
        assert_eq!(built.frames(), 3);
        let short = SampleData::from_lanes(vec![0.1; 100], vec![0.1; 100], 48_000.0);
        assert!(from_file(&short).is_none());
    }
}
