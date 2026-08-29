//! Minimal in-place radix-2 Cooley-Tukey FFT. Used at patch-load time to build
//! band-limited wavetable mip levels (no realtime use, so clarity over speed).

use core::f32::consts::PI;

/// In-place complex FFT. `re`/`im` must have equal, power-of-two length.
/// `inverse = true` performs the inverse transform (with 1/N scaling).
pub fn fft_inplace(re: &mut [f32], im: &mut [f32], inverse: bool) {
    let n = re.len();
    assert_eq!(n, im.len(), "re/im length mismatch");
    assert!(n.is_power_of_two(), "FFT length must be a power of two");
    if n <= 1 {
        return;
    }

    // Bit-reversal permutation.
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    // Butterflies.
    let mut len = 2usize;
    while len <= n {
        let ang = (if inverse { 2.0 } else { -2.0 }) * PI / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        let half = len >> 1;
        let mut i = 0usize;
        while i < n {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..half {
                let a = i + k;
                let b = a + half;
                let (ur, ui) = (re[a], im[a]);
                let vr = re[b] * cr - im[b] * ci;
                let vi = re[b] * ci + im[b] * cr;
                re[a] = ur + vr;
                im[a] = ui + vi;
                re[b] = ur - vr;
                im[b] = ui - vi;
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
            i += len;
        }
        len <<= 1;
    }

    if inverse {
        let inv = 1.0 / n as f32;
        for x in re.iter_mut() {
            *x *= inv;
        }
        for x in im.iter_mut() {
            *x *= inv;
        }
    }
}

/// Magnitude spectrum of a real signal (length must be power of two).
/// Returns bins `0..=n/2`. Convenience used by tests to verify pitch.
pub fn magnitude_spectrum(signal: &[f32]) -> Vec<f32> {
    let n = signal.len();
    let mut re = signal.to_vec();
    let mut im = vec![0.0f32; n];
    fft_inplace(&mut re, &mut im, false);
    (0..=n / 2)
        .map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt())
        .collect()
}

/// Index of the strongest non-DC spectral bin. Used by tests to check pitch.
pub fn dominant_bin(signal: &[f32]) -> usize {
    let mag = magnitude_spectrum(signal);
    let mut best = 1usize;
    let mut best_v = 0.0f32;
    for (k, &v) in mag.iter().enumerate().skip(1) {
        if v > best_v {
            best_v = v;
            best = k;
        }
    }
    best
}
