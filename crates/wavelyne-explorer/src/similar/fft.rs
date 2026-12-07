//! ⛔ **The one transform Find Similar reads**, and the short-time spectrum built on it.
//!
//! ⚠ **Written out rather than pulled in**, as `wavelyne_dsp::fft` is and for its reason:
//! `rustfft` is excellent and it is a dependency, a licence row and a build cost for one
//! radix-2 transform this module calls on a worker. ⚠ Not `wavelyne_dsp`'s own either: that
//! crate links the synth and the factory library, and the explorer is a file concern that must
//! not grow an instrument rack to read a spectrum.
//!
//! ⛔ **Nothing here runs on the audio thread** — every caller is a scan worker or a search.

/// A complex number, as the transform works on it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Complex {
    pub(crate) re: f32,
    pub(crate) im: f32,
}

/// ⛔ **An in-place radix-2 FFT**, decimation in time, forward.
///
/// ⚠ A length that is not a power of two is left untouched rather than panicking: every
/// caller sizes its own buffer to a power of two, and a wrong size draws a flat spectrum,
/// which a test sees, rather than taking a scan down.
pub(crate) fn transform(data: &mut [Complex]) {
    let length = data.len();
    if length < 2 || !length.is_power_of_two() {
        return;
    }
    let mut target = 0_usize;
    for source in 1..length {
        let mut bit = length >> 1;
        while target & bit != 0 {
            target ^= bit;
            bit >>= 1;
        }
        target |= bit;
        if source < target {
            data.swap(source, target);
        }
    }
    let mut span = 2;
    while span <= length {
        #[allow(clippy::cast_precision_loss)]
        let angle = -std::f64::consts::TAU / span as f64;
        #[allow(clippy::cast_possible_truncation)]
        let (step_re, step_im) = (angle.cos() as f32, angle.sin() as f32);
        for start in (0..length).step_by(span) {
            let (mut w_re, mut w_im) = (1.0_f32, 0.0_f32);
            for offset in 0..span / 2 {
                let even = data[start + offset];
                let odd = data[start + offset + span / 2];
                let t_re = odd.re * w_re - odd.im * w_im;
                let t_im = odd.re * w_im + odd.im * w_re;
                data[start + offset] = Complex {
                    re: even.re + t_re,
                    im: even.im + t_im,
                };
                data[start + offset + span / 2] = Complex {
                    re: even.re - t_re,
                    im: even.im - t_im,
                };
                let next_re = w_re * step_re - w_im * step_im;
                w_im = w_re * step_im + w_im * step_re;
                w_re = next_re;
            }
        }
        span <<= 1;
    }
}

/// ⛔ **A magnitude spectrogram**: one frame of `size / 2 + 1` power values in decibels per
/// hop, Hann-windowed.
///
/// ⚠ The window and the scratch are made once per spectrogram, not per frame.
pub(crate) struct Spectrogram {
    /// `frames × bins`, row-major, in dB (power, `10·log10`), floored at [`FLOOR_DB`].
    pub(crate) db: Vec<f32>,
    /// How many bins each frame has.
    pub(crate) bins: usize,
    /// How many frames there are.
    pub(crate) frames: usize,
}

/// ⚠ The quietest power the spectrum keeps: far below a 16-bit file's own floor.
pub(crate) const FLOOR_DB: f32 = -140.0;

impl Spectrogram {
    /// ⛔ The spectrogram of `signal` at `size` (a power of two) and `hop`. ⚠ The first frame
    /// is centred on sample 0 (the signal padded with `size / 2` zeros), so a sound that starts
    /// at once is not lost under the window's rising edge.
    pub(crate) fn of(signal: &[f32], size: usize, hop: usize) -> Self {
        Self::build(signal, size, hop, None)
    }

    /// ⛔ The same, with each frame's **linear power** kept beside the decibels (`frames ×
    /// bins`, row-major) — what the log-frequency bands sum, from the one set of transforms.
    pub(crate) fn with_power(signal: &[f32], size: usize, hop: usize) -> (Self, Vec<f32>) {
        let mut power = Vec::new();
        let spectrum = Self::build(signal, size, hop, Some(&mut power));
        (spectrum, power)
    }

    fn build(signal: &[f32], size: usize, hop: usize, mut keep: Option<&mut Vec<f32>>) -> Self {
        let bins = size / 2 + 1;
        if signal.is_empty() || size < 2 || hop == 0 {
            return Self {
                db: Vec::new(),
                bins,
                frames: 0,
            };
        }
        let frames = signal.len().div_ceil(hop);
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let window: Vec<f32> = (0..size)
            .map(|n| (0.5 - 0.5 * (std::f64::consts::TAU * n as f64 / size as f64).cos()) as f32)
            .collect();
        let mut scratch = vec![Complex::default(); size];
        let mut db = Vec::with_capacity(frames * bins);
        if let Some(power) = keep.as_deref_mut() {
            power.clear();
            power.reserve(frames * bins);
        }
        let half = size / 2;
        for frame in 0..frames {
            let centre = frame * hop;
            for (n, slot) in scratch.iter_mut().enumerate() {
                let at = (centre + n).checked_sub(half);
                let sample = at.and_then(|i| signal.get(i)).copied().unwrap_or(0.0);
                *slot = Complex {
                    re: sample * window[n],
                    im: 0.0,
                };
            }
            transform(&mut scratch);
            for bin in scratch.iter().take(bins) {
                let power = bin.re * bin.re + bin.im * bin.im;
                if let Some(kept) = keep.as_deref_mut() {
                    kept.push(power);
                }
                let value = if power > 0.0 {
                    10.0 * power.log10()
                } else {
                    FLOOR_DB
                };
                db.push(value.max(FLOOR_DB));
            }
        }
        Self { db, bins, frames }
    }

    /// One frame's bins.
    pub(crate) fn frame(&self, index: usize) -> &[f32] {
        &self.db[index * self.bins..(index + 1) * self.bins]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sine_lands_in_its_own_bin() {
        // ⚠ 1 kHz at 8 kHz in 64 points is exactly bin 8.
        let size = 64;
        let mut data: Vec<Complex> = (0..size)
            .map(|n| Complex {
                #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
                re: (std::f64::consts::TAU * 1_000.0 * n as f64 / 8_000.0).sin() as f32,
                im: 0.0,
            })
            .collect();
        transform(&mut data);
        let loudest = data[..size / 2]
            .iter()
            .enumerate()
            .max_by(|a, b| (a.1.re.hypot(a.1.im)).total_cmp(&b.1.re.hypot(b.1.im)))
            .map(|(bin, _)| bin);
        assert_eq!(loudest, Some(8));
    }

    #[test]
    fn a_length_that_is_not_a_power_of_two_is_left_alone() {
        let mut data = vec![Complex { re: 1.0, im: 0.0 }; 6];
        transform(&mut data);
        assert!(data.iter().all(|c| (c.re - 1.0).abs() < f32::EPSILON));
    }

    #[test]
    fn the_spectrogram_has_a_frame_per_hop() {
        let signal = vec![0.25_f32; 1_000];
        let spectrum = Spectrogram::of(&signal, 256, 100);
        assert_eq!(spectrum.frames, 10);
        assert_eq!(spectrum.bins, 129);
        assert_eq!(spectrum.db.len(), 10 * 129);
    }
}
