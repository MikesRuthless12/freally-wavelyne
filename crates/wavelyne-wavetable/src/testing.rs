//! Test helpers: a transform for the table builder, and the measurements the tests share.
//!
//! ⚠ **Test code only.** The product's FFT is `wavelyne_dsp::fft`, handed in by the device
//! (`table::Fourier`); this crate's tests need one without depending on the crate above them.

use crate::table::build::Fourier;

/// A plain radix-2 transform, for the tests.
pub struct TestFourier;

impl TestFourier {
    fn run(re: &mut [f64], im: &mut [f64], sign: f64) {
        let n = re.len();
        if n < 2 || !n.is_power_of_two() || im.len() != n {
            return;
        }
        let mut j = 0;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j |= bit;
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= n {
            let angle = sign * core::f64::consts::TAU / len as f64;
            for start in (0..n).step_by(len) {
                for k in 0..len / 2 {
                    let (wi, wr) = (angle * k as f64).sin_cos();
                    let (a, b) = (start + k, start + k + len / 2);
                    let tr = re[b] * wr - im[b] * wi;
                    let ti = re[b] * wi + im[b] * wr;
                    re[b] = re[a] - tr;
                    im[b] = im[a] - ti;
                    re[a] += tr;
                    im[a] += ti;
                }
            }
            len <<= 1;
        }
    }
}

impl Fourier for TestFourier {
    fn forward(&mut self, re: &mut [f64], im: &mut [f64]) {
        Self::run(re, im, -1.0);
    }

    fn inverse(&mut self, re: &mut [f64], im: &mut [f64]) {
        Self::run(re, im, 1.0);
    }
}

/// The amplitude of `freq` in `signal`, by a Hann-windowed single-bin DFT.
pub fn amplitude_at(signal: &[f64], freq: f64, rate: f64) -> f64 {
    let n = signal.len() as f64;
    let (mut re, mut im, mut weight) = (0.0, 0.0, 0.0);
    for (index, value) in signal.iter().enumerate() {
        let t = index as f64;
        let window = 0.5 - 0.5 * (core::f64::consts::TAU * t / n).cos();
        let angle = core::f64::consts::TAU * freq * t / rate;
        re += value * window * angle.cos();
        im += value * window * angle.sin();
        weight += window;
    }
    2.0 * re.hypot(im) / weight
}

/// Root mean square.
pub fn rms(signal: &[f64]) -> f64 {
    (signal.iter().map(|x| x * x).sum::<f64>() / signal.len().max(1) as f64).sqrt()
}

#[test]
fn the_test_transform_inverts() {
    let mut re: Vec<f64> = (0..64).map(|n| f64::from(n % 7) - 3.0).collect();
    let mut im = vec![0.0; 64];
    let original = re.clone();
    let mut fourier = TestFourier;
    fourier.forward(&mut re, &mut im);
    fourier.inverse(&mut re, &mut im);
    for (a, b) in re.iter().zip(&original) {
        assert!((a / 64.0 - b).abs() < 1e-9);
    }
}
