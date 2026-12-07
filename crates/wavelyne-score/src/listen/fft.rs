//! Our own radix-2 FFT (the lock has none, plan § 0.6): a complex transform planned once — its
//! twiddles and its bit-reversal — and the real transform built on a complex one of half the
//! size. Planning in `new` is the only place it allocates; the transforms themselves run on the
//! audio thread (PRD § 7 *Listening*).

use std::f64::consts::PI;
use std::ops::{Add, Mul, Sub};

/// A complex number in single precision — the spectra's bins.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Complex {
    pub re: f32,
    pub im: f32,
}

impl Complex {
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };

    pub const fn new(re: f32, im: f32) -> Self {
        Self { re, im }
    }

    /// Its complex conjugate.
    pub fn conj(self) -> Self {
        Self::new(self.re, -self.im)
    }

    /// Its magnitude.
    pub fn norm(self) -> f32 {
        self.re.hypot(self.im)
    }

    /// Its magnitude squared.
    pub fn norm_sqr(self) -> f32 {
        self.re * self.re + self.im * self.im
    }

    /// Times a real number.
    pub fn scale(self, k: f32) -> Self {
        Self::new(self.re * k, self.im * k)
    }

    /// `e^{iθ}`, computed in double precision.
    fn unit(theta: f64) -> Self {
        Self::new(theta.cos() as f32, theta.sin() as f32)
    }
}

impl Add for Complex {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.re + o.re, self.im + o.im)
    }
}

impl Sub for Complex {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.re - o.re, self.im - o.im)
    }
}

impl Mul for Complex {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self::new(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }
}

/// A complex FFT of one power-of-two size, planned: its twiddles `e^{-2πik/n}` and the
/// bit-reversed order its input is put in.
pub struct ComplexFft {
    twiddles: Vec<Complex>,
    reversed: Vec<u32>,
}

impl ComplexFft {
    /// Plans a transform of `n` points (a power of two, at least 1). Allocates.
    pub fn new(n: usize) -> Self {
        assert!(n.is_power_of_two(), "an FFT's size is a power of two");
        let bits = n.trailing_zeros();
        let reversed = (0..n)
            .map(|i| {
                if bits == 0 {
                    0
                } else {
                    (i as u32).reverse_bits() >> (32 - bits)
                }
            })
            .collect();
        let twiddles = (0..n / 2)
            .map(|k| Complex::unit(-2.0 * PI * k as f64 / n as f64))
            .collect();
        Self { twiddles, reversed }
    }

    /// Its size.
    pub fn len(&self) -> usize {
        self.reversed.len()
    }

    /// Whether it is the trivial one-point transform.
    pub fn is_empty(&self) -> bool {
        self.len() <= 1
    }

    /// The forward transform of `data` (its length is the plan's), in place.
    pub fn forward(&self, data: &mut [Complex]) {
        self.run(data, false);
    }

    /// The inverse transform of `data`, in place and **not** divided by its size.
    pub fn inverse(&self, data: &mut [Complex]) {
        self.run(data, true);
    }

    fn run(&self, data: &mut [Complex], inverse: bool) {
        let n = self.len();
        debug_assert_eq!(data.len(), n);
        for (i, &j) in self.reversed.iter().enumerate() {
            let j = j as usize;
            if i < j {
                data.swap(i, j);
            }
        }
        // ⚠ The direction chosen once, not at every butterfly (425.1's `/simplify`, for the
        // listening worker's budget): the same twiddles, conjugated or not, in the same order —
        // the same bits.
        if inverse {
            self.passes(data, Complex::conj);
        } else {
            self.passes(data, |w| w);
        }
    }

    /// The butterflies, pass by pass, each twiddle turned by `turn` (the inverse's conjugate).
    /// ⚠ Each pass reads its twiddles in stride, `n / size` apart: exactly `size / 2` of them.
    #[inline]
    fn passes(&self, data: &mut [Complex], turn: impl Fn(Complex) -> Complex) {
        let n = data.len();
        let mut size = 2;
        while size <= n {
            let half = size / 2;
            let step = n / size;
            for group in data.chunks_exact_mut(size) {
                let (low, high) = group.split_at_mut(half);
                let twiddles = self.twiddles.iter().step_by(step);
                for ((a, b), &w) in low.iter_mut().zip(high.iter_mut()).zip(twiddles) {
                    let t = turn(w) * *b;
                    *b = *a - t;
                    *a = *a + t;
                }
            }
            size *= 2;
        }
    }
}

/// A real FFT of one power-of-two size `n`: a complex transform of `n / 2` points over the
/// even and odd samples packed together, then split into the `n / 2 + 1` bins a real signal
/// has (the rest are their conjugates).
pub struct RealFft {
    n: usize,
    inner: ComplexFft,
    /// `e^{-2πik/n}` for `k` in `0..n / 2`, the split's twiddles.
    split: Vec<Complex>,
    work: Vec<Complex>,
}

impl RealFft {
    /// Plans a real transform of `n` points (a power of two, at least 2). Allocates.
    pub fn new(n: usize) -> Self {
        assert!(
            n >= 2 && n.is_power_of_two(),
            "a real FFT's size is a power of two ≥ 2"
        );
        let half = n / 2;
        Self {
            n,
            inner: ComplexFft::new(half),
            split: (0..half)
                .map(|k| Complex::unit(-2.0 * PI * k as f64 / n as f64))
                .collect(),
            work: vec![Complex::ZERO; half],
        }
    }

    /// Its size in real samples.
    pub fn len(&self) -> usize {
        self.n
    }

    /// Never: a real transform has at least two points.
    pub fn is_empty(&self) -> bool {
        false
    }

    /// The spectrum of `input` (at most `n` samples, the rest taken as zeros) into `out`'s
    /// `n / 2 + 1` bins, from 0 Hz to the Nyquist frequency. Unnormalised.
    pub fn forward(&mut self, input: &[f32], out: &mut [Complex]) {
        let half = self.n / 2;
        debug_assert!(input.len() <= self.n && out.len() == half + 1);
        // The samples paired, even and odd; past the input, zeros (YIN's head is a short input
        // in a long transform). ⚠ Copied in runs rather than sample by sample through a bounds
        // test — the same values.
        let input = &input[..input.len().min(self.n)];
        let pairs = input.chunks_exact(2);
        let odd = pairs.remainder();
        let mut filled = input.len() / 2;
        for (z, pair) in self.work.iter_mut().zip(pairs) {
            *z = Complex::new(pair[0], pair[1]);
        }
        if let [last] = odd {
            self.work[filled] = Complex::new(*last, 0.0);
            filled += 1;
        }
        self.work[filled..].fill(Complex::ZERO);
        self.inner.forward(&mut self.work);
        let z = &self.work;
        for k in 0..=half {
            // ⚠ `z[k mod half]` and `z[(half − k) mod half]` without a division at every bin.
            let zk = z[if k == half { 0 } else { k }];
            let zm = z[if k == 0 { 0 } else { half - k }].conj();
            let even = (zk + zm).scale(0.5);
            // (zk − zm) / 2i
            let d = zk - zm;
            let odd = Complex::new(d.im * 0.5, -d.re * 0.5);
            let w = if k < half {
                self.split[k]
            } else {
                Complex::new(-1.0, 0.0)
            };
            out[k] = even + w * odd;
        }
    }

    /// The signal whose spectrum's `n / 2 + 1` bins are `input`, into `out`'s `n` samples —
    /// normalised, so `inverse(forward(x))` is `x`.
    pub fn inverse(&mut self, input: &[Complex], out: &mut [f32]) {
        let half = self.n / 2;
        debug_assert!(input.len() == half + 1 && out.len() == self.n);
        for k in 0..half {
            let xk = input[k];
            let xm = input[half - k].conj();
            let even = (xk + xm).scale(0.5);
            let odd = (xk - xm).scale(0.5) * self.split[k].conj();
            // E + iO
            self.work[k] = Complex::new(even.re - odd.im, even.im + odd.re);
        }
        self.inner.inverse(&mut self.work);
        let norm = 1.0 / half as f32;
        for (k, z) in self.work.iter().enumerate() {
            out[2 * k] = z.re * norm;
            out[2 * k + 1] = z.im * norm;
        }
    }
}

/// A periodic Hann window of `n` points (the analysis window: its overlap-added copies at a
/// hop of `n / 2^k` sum to a constant). Allocates — call it in a `new`.
pub fn hann(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| (0.5 - 0.5 * (2.0 * PI * i as f64 / n as f64).cos()) as f32)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny seeded generator (SplitMix64), so the tests' noise is the same every run.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> f32 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^= z >> 31;
            (z >> 40) as f32 / (1u64 << 24) as f32 * 2.0 - 1.0
        }
    }

    fn naive_dft(x: &[f32]) -> Vec<(f64, f64)> {
        let n = x.len();
        (0..=n / 2)
            .map(|k| {
                x.iter().enumerate().fold((0.0, 0.0), |(re, im), (j, &v)| {
                    let a = -2.0 * PI * (k * j) as f64 / n as f64;
                    (re + v as f64 * a.cos(), im + v as f64 * a.sin())
                })
            })
            .collect()
    }

    /// The real FFT equals a naive DFT on random input, at every size from 2 to 1024.
    #[test]
    fn the_real_fft_equals_a_naive_dft() {
        let mut rng = Rng(7);
        let mut n = 2;
        while n <= 1024 {
            let x: Vec<f32> = (0..n).map(|_| rng.next()).collect();
            let mut fft = RealFft::new(n);
            let mut out = vec![Complex::ZERO; n / 2 + 1];
            fft.forward(&x, &mut out);
            let scale = (n as f64).sqrt();
            for (k, (got, want)) in out.iter().zip(naive_dft(&x)).enumerate() {
                let err = ((got.re as f64 - want.0).powi(2) + (got.im as f64 - want.1).powi(2))
                    .sqrt()
                    / scale;
                assert!(err < 1e-4, "n {n} bin {k}: {got:?} vs {want:?}");
            }
            n *= 2;
        }
    }

    /// The complex FFT equals a naive DFT, and its inverse brings the signal back.
    #[test]
    fn the_complex_fft_equals_a_naive_dft_and_round_trips() {
        let mut rng = Rng(11);
        let n = 256;
        let x: Vec<Complex> = (0..n)
            .map(|_| Complex::new(rng.next(), rng.next()))
            .collect();
        let fft = ComplexFft::new(n);
        let mut y = x.clone();
        fft.forward(&mut y);
        for (k, got) in y.iter().enumerate() {
            let (mut re, mut im) = (0.0f64, 0.0f64);
            for (j, v) in x.iter().enumerate() {
                let a = -2.0 * PI * (k * j) as f64 / n as f64;
                re += v.re as f64 * a.cos() - v.im as f64 * a.sin();
                im += v.re as f64 * a.sin() + v.im as f64 * a.cos();
            }
            assert!((got.re as f64 - re).abs() < 1e-3 && (got.im as f64 - im).abs() < 1e-3);
        }
        fft.inverse(&mut y);
        for (a, b) in x.iter().zip(&y) {
            let b = b.scale(1.0 / n as f32);
            assert!((a.re - b.re).abs() < 1e-5 && (a.im - b.im).abs() < 1e-5);
        }
    }

    /// The real FFT's inverse brings the signal back, and a short input is zero-padded.
    #[test]
    fn the_real_fft_round_trips_and_pads() {
        let mut rng = Rng(3);
        for n in [2, 4, 64, 4096] {
            let x: Vec<f32> = (0..n).map(|_| rng.next()).collect();
            let mut fft = RealFft::new(n);
            let mut spec = vec![Complex::ZERO; n / 2 + 1];
            let mut back = vec![0.0; n];
            fft.forward(&x, &mut spec);
            fft.inverse(&spec, &mut back);
            for (a, b) in x.iter().zip(&back) {
                assert!((a - b).abs() < 1e-4, "n {n}: {a} vs {b}");
            }
        }
        let mut fft = RealFft::new(16);
        let mut padded = vec![Complex::ZERO; 9];
        let mut explicit = vec![Complex::ZERO; 9];
        fft.forward(&[1.0, -0.5, 0.25], &mut padded);
        let mut full = [0.0; 16];
        full[..3].copy_from_slice(&[1.0, -0.5, 0.25]);
        fft.forward(&full, &mut explicit);
        assert_eq!(padded, explicit);
    }

    #[test]
    fn hann_is_periodic_and_peaks_at_its_middle() {
        let w = hann(8);
        assert_eq!(w[0], 0.0);
        assert!((w[4] - 1.0).abs() < 1e-7);
        assert!((w[2] - w[6]).abs() < 1e-7);
    }
}
