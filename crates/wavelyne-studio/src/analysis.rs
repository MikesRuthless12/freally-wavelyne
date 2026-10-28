//! What the effect cards draw from (TASK-396, FR-171): a spectrum, its 1/6-octave bands, the
//! display's ballistics, and the plain readings (RMS, peak, crest factor, correlation, a band's
//! energy).
//!
//! **Off the audio thread.** The plugin's bridge poll runs these on the signal the audio thread
//! copied out, once a frame for each card on screen; nothing here is on the audio path, so nothing
//! here has a latency. [`Spectrum::new`] and [`Smoother::new`] allocate everything; nothing else
//! allocates, and nothing panics on any length (an empty slice included).
//!
//! **The spectrum** ([`Spectrum`]). Its own radix-2 FFT of real input, run in `f64`: the frame's
//! even and odd samples packed as one complex sequence of half the size, transformed in place
//! (decimation in time, a precomputed bit-reversal and twiddle table), then split into the real
//! input's `size / 2 + 1` bins. A periodic Hann window goes first, and the magnitudes are scaled
//! by the window's coherent gain (its mean, ½): a full-scale sine centred on a bin reads 0 dB in
//! that bin, −6.02 dB in its two neighbours and nothing further out (the periodic Hann's spectrum
//! is three bins wide). Between two bins the peak reads up to 1.42 dB low (the scalloping) and the
//! highest sidelobe is −31.5 dB. Every reading floors at −120 dB ([`FLOOR_DB`]).
//!
//! **The bands** ([`bands`]). The base-ten 1/6-octave bands of IEC 61260-1, centred on
//! `1000 · 10^((i − 34) / 20)` Hz: [`BANDS`] of them, from 19.95 Hz (nominally 20) to 19.95 kHz
//! (nominally 20 k), 1 kHz the 35th, the familiar third-octave centres every other band. Each is
//! the power mean of the bins centred inside it; a low band narrower than a bin, with no bin
//! inside it, reads the spectrum interpolated at its centre.

use std::f64::consts::PI;
use std::ops::Range;

use crate::util::{time_coefficient, FLOOR_DB};

/// The spectrum's size unless told otherwise: 4096 points (85 ms, 11.7 Hz a bin, at 48 kHz).
pub const DEFAULT_FFT_SIZE: usize = 4096;
/// The smallest size [`Spectrum::new`] makes.
pub const MIN_FFT_SIZE: usize = 16;
/// The largest size [`Spectrum::new`] makes.
pub const MAX_FFT_SIZE: usize = 1 << 16;

/// The Hann window's equivalent noise bandwidth, in bins: a sine's power spreads over 1.5 bins'
/// worth, so [`band_energy_db`] divides by it.
pub const HANN_NOISE_BANDWIDTH: f64 = 1.5;

/// How many 1/6-octave bands [`bands`] gives: 20 Hz to 20 kHz.
pub const BANDS: usize = 61;

/// The band centred on 1 kHz.
const BAND_1K: f64 = 34.0;

/// How long a band on the display takes to fall: 63 % of the way down to a lower level in 300 ms.
pub const FALL_MS: f32 = 300.0;

/// A Hann-windowed magnitude spectrum, in dB. Built once; [`Spectrum::analyze`] never allocates.
#[derive(Clone, Debug)]
pub struct Spectrum {
    size: usize,
    /// The periodic Hann window.
    window: Vec<f64>,
    /// `(cos, −sin)` of `2πk / size`, `k` in `0..=size / 2`.
    twiddles: Vec<(f64, f64)>,
    /// The half-size transform's bit-reversed order.
    reversed: Vec<usize>,
    /// The windowed frame.
    frame: Vec<f64>,
    /// The half-size complex transform, worked in place.
    re: Vec<f64>,
    im: Vec<f64>,
    /// The real frame's spectrum, bins `0..=size / 2`.
    bin_re: Vec<f64>,
    bin_im: Vec<f64>,
    /// Each bin's power, scaled so a full-scale sine centred on a bin reads 1 there.
    power: Vec<f64>,
    /// The power's scale inside: `(2 / Σw)²` (a sine's amplitude is split between the positive
    /// and negative frequencies).
    scale: f64,
    /// At DC and Nyquist, which have no mirror: `(1 / Σw)²`.
    edge_scale: f64,
}

impl Default for Spectrum {
    fn default() -> Self {
        Self::new(DEFAULT_FFT_SIZE)
    }
}

impl Spectrum {
    /// `size` points, made a power of two (rounded up) from [`MIN_FFT_SIZE`] to [`MAX_FFT_SIZE`].
    pub fn new(size: usize) -> Self {
        let size = size.clamp(MIN_FFT_SIZE, MAX_FFT_SIZE).next_power_of_two();
        let half = size / 2;
        #[allow(clippy::cast_precision_loss)]
        let angle = |k: usize| 2.0 * PI * k as f64 / size as f64;
        let window: Vec<f64> = (0..size).map(|n| 0.5 - 0.5 * angle(n).cos()).collect();
        let sum: f64 = window.iter().sum();
        let bits = half.trailing_zeros();
        Self {
            size,
            window,
            twiddles: (0..=half)
                .map(|k| (angle(k).cos(), -angle(k).sin()))
                .collect(),
            reversed: (0..half)
                .map(|i| i.reverse_bits() >> (usize::BITS - bits))
                .collect(),
            frame: vec![0.0; size],
            re: vec![0.0; half],
            im: vec![0.0; half],
            bin_re: vec![0.0; half + 1],
            bin_im: vec![0.0; half + 1],
            power: vec![0.0; half + 1],
            scale: (2.0 / sum).powi(2),
            edge_scale: sum.recip().powi(2),
        }
    }

    /// Its size, in points.
    pub fn size(&self) -> usize {
        self.size
    }

    /// How many bins it reads: `size / 2 + 1`, DC to Nyquist.
    pub fn bins(&self) -> usize {
        self.size / 2 + 1
    }

    /// The spectrum of the last `size` of `samples` (fewer are padded with silence before them), in
    /// dB, bin `k` at `k · rate / size` Hz, into `out_db`: [`Spectrum::bins`] values, as many as
    /// fit, any more in `out_db` set to [`FLOOR_DB`].
    pub fn analyze(&mut self, samples: &[f32], out_db: &mut [f32]) {
        let power = self.power(samples);
        let n = power.len().min(out_db.len());
        for (db, &p) in out_db[..n].iter_mut().zip(power) {
            *db = power_db(p);
        }
        out_db[n..].fill(FLOOR_DB);
    }

    /// Each bin's power, as [`Spectrum::analyze`] reads it but not in dB (a full-scale sine
    /// centred on a bin: 1).
    pub(crate) fn power(&mut self, samples: &[f32]) -> &[f64] {
        let take = samples.len().min(self.size);
        let pad = self.size - take;
        self.frame[..pad].fill(0.0);
        let tail = &samples[samples.len() - take..];
        for ((x, &w), &s) in self.frame[pad..]
            .iter_mut()
            .zip(&self.window[pad..])
            .zip(tail)
        {
            *x = f64::from(s) * w;
        }
        self.transform();
        let nyquist = self.size / 2;
        for (k, p) in self.power.iter_mut().enumerate() {
            let scale = if k == 0 || k == nyquist {
                self.edge_scale
            } else {
                self.scale
            };
            *p = (self.bin_re[k] * self.bin_re[k] + self.bin_im[k] * self.bin_im[k]) * scale;
        }
        &self.power
    }

    /// The real FFT of `frame` into `bin_re` and `bin_im` (unscaled: `X[k] = Σ x[n] e^(−2πikn/N)`).
    fn transform(&mut self) {
        let Self {
            size,
            frame,
            re,
            im,
            twiddles,
            reversed,
            bin_re,
            bin_im,
            ..
        } = self;
        let half = *size / 2;
        // The even samples as the real part, the odd as the imaginary, in bit-reversed order.
        for (i, &r) in reversed.iter().enumerate() {
            re[r] = frame[2 * i];
            im[r] = frame[2 * i + 1];
        }
        let mut span = 1;
        while span < half {
            // A butterfly `span` apart turns by `2πj / (2 · span)`: the table's every `stride`-th.
            let stride = *size / (2 * span);
            for start in (0..half).step_by(2 * span) {
                for j in 0..span {
                    let (wr, wi) = twiddles[j * stride];
                    let (a, b) = (start + j, start + j + span);
                    let tr = re[b] * wr - im[b] * wi;
                    let ti = re[b] * wi + im[b] * wr;
                    re[b] = re[a] - tr;
                    im[b] = im[a] - ti;
                    re[a] += tr;
                    im[a] += ti;
                }
            }
            span *= 2;
        }
        // The split: X[k] = E[k] + e^(−2πik/N) · O[k], the even samples' spectrum
        // E[k] = (Z[k] + Z*[M − k]) / 2 and the odd ones' O[k] = (Z[k] − Z*[M − k]) / 2i,
        // Z of period M = N / 2.
        for k in 0..=half {
            let (zr, zi) = (re[k % half], im[k % half]);
            let (cr, ci) = (re[(half - k) % half], -im[(half - k) % half]);
            let (er, ei) = (0.5 * (zr + cr), 0.5 * (zi + ci));
            let (or, oi) = (0.5 * (zi - ci), -0.5 * (zr - cr));
            let (wr, wi) = twiddles[k];
            bin_re[k] = er + wr * or - wi * oi;
            bin_im[k] = ei + wr * oi + wi * or;
        }
    }
}

/// The centre of 1/6-octave band `i` (of [`BANDS`]), in Hz: `1000 · 10^((i − 34) / 20)`.
pub fn band_centre_hz(i: usize) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let hz = band_centre(i) as f32;
    hz
}

fn band_centre(i: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let i = i as f64;
    1000.0 * 10f64.powf((i - BAND_1K) / 20.0)
}

/// A spectrum's bins (`bin_db`, from a [`Spectrum`] of `fft_size` points at `sample_rate`) as
/// 1/6-octave bands, into `out`: [`BANDS`] values, as many as fit. Each band is the power mean of
/// the bins centred inside it, edges a twelfth of an octave (`10^(1/40)`) either side of its
/// centre; a band with no bin inside it reads the spectrum interpolated at its centre, a band past
/// the last bin [`FLOOR_DB`].
pub fn bands(bin_db: &[f32], sample_rate: f32, fft_size: usize, out: &mut [f32]) {
    let width = bin_width(sample_rate, fft_size);
    let edge = 10f64.powf(1.0 / 40.0);
    for (i, band) in out.iter_mut().take(BANDS).enumerate() {
        let centre = band_centre(i);
        *band = match bin_range(bin_db.len(), width, centre / edge, centre * edge) {
            Some(range) => {
                #[allow(clippy::cast_precision_loss)]
                let count = range.len() as f64;
                power_db(sum_power(&bin_db[range]) / count)
            }
            None => interpolated_db(bin_db, centre / width),
        };
    }
}

/// The energy of the bins centred from `lo_hz` up to (not including) `hi_hz`, in dB, from a
/// [`Spectrum`]'s `bin_db` of `fft_size` points at `sample_rate`: their power summed over the
/// window's noise bandwidth ([`HANN_NOISE_BANDWIDTH`]), so a sine well inside the band reads its
/// own peak level (full scale: 0 dB) and noise the level of a sine carrying the same power (its
/// RMS level + 3.01 dB). No bin in the range: [`FLOOR_DB`].
pub fn band_energy_db(
    bin_db: &[f32],
    sample_rate: f32,
    fft_size: usize,
    lo_hz: f32,
    hi_hz: f32,
) -> f32 {
    let width = bin_width(sample_rate, fft_size);
    match bin_range(bin_db.len(), width, f64::from(lo_hz), f64::from(hi_hz)) {
        Some(range) => power_db(sum_power(&bin_db[range]) / HANN_NOISE_BANDWIDTH),
        None => FLOOR_DB,
    }
}

/// The level of `samples`' RMS, in dBFS (a full-scale sine: −3.01). None or silence: [`FLOOR_DB`].
pub fn rms_db(samples: &[f32]) -> f32 {
    power_db(mean_square(samples))
}

/// The largest sample's level, in dBFS. None or silence: [`FLOOR_DB`].
pub fn peak_db(samples: &[f32]) -> f32 {
    let peak = samples.iter().fold(0.0f32, |peak, x| peak.max(x.abs()));
    power_db(f64::from(peak).powi(2))
}

/// How far the peak stands above the RMS, in dB (a sine: 3.01). Silence: 0.
pub fn crest_factor_db(samples: &[f32]) -> f32 {
    let rms = rms_db(samples);
    if rms <= FLOOR_DB {
        0.0
    } else {
        peak_db(samples) - rms
    }
}

/// The two channels' correlation, as a phase meter reads it: `Σ l·r / √(Σ l² · Σ r²)`, from +1 (the
/// same) through 0 (unrelated) to −1 (one inverted), over the samples both have. Either silent: 0.
pub fn correlation(left: &[f32], right: &[f32]) -> f32 {
    let (mut lr, mut ll, mut rr) = (0.0f64, 0.0f64, 0.0f64);
    for (&l, &r) in left.iter().zip(right) {
        let (l, r) = (f64::from(l), f64::from(r));
        lr += l * r;
        ll += l * l;
        rr += r * r;
    }
    let norm = (ll * rr).sqrt();
    if norm > 0.0 && norm.is_finite() {
        #[allow(clippy::cast_possible_truncation)]
        let c = (lr / norm).clamp(-1.0, 1.0) as f32;
        c
    } else {
        0.0
    }
}

/// A display's ballistics over a row of levels (a spectrum's bands, say), in dB: a level rises at
/// once and falls with a [`FALL_MS`] time constant, counted in calls of the poll's interval.
/// Built once; [`Smoother::update`] never allocates.
#[derive(Clone, Debug)]
pub struct Smoother {
    levels: Vec<f32>,
    /// The fall's one-pole coefficient per call.
    fall: f32,
}

impl Smoother {
    /// `len` levels, all at [`FLOOR_DB`], updated every `interval_ms` (the poll's).
    pub fn new(len: usize, interval_ms: f32) -> Self {
        Self {
            levels: vec![FLOOR_DB; len],
            fall: fall_coefficient(interval_ms),
        }
    }

    /// The poll's interval changed.
    pub fn set_interval(&mut self, interval_ms: f32) {
        self.fall = fall_coefficient(interval_ms);
    }

    /// Every level back to [`FLOOR_DB`].
    pub fn reset(&mut self) {
        self.levels.fill(FLOOR_DB);
    }

    /// The levels shown.
    pub fn levels(&self) -> &[f32] {
        &self.levels
    }

    /// One poll's levels in (as many as both have), the levels to show out: each higher one taken
    /// at once, each lower one fallen toward by one interval's worth.
    pub fn update(&mut self, levels_db: &[f32]) -> &[f32] {
        for (shown, &level) in self.levels.iter_mut().zip(levels_db) {
            let level = level.max(FLOOR_DB);
            *shown = if level >= *shown {
                level
            } else {
                level + (*shown - level) * self.fall
            };
        }
        &self.levels
    }
}

/// The fall's coefficient for one call every `interval_ms` (the calls a second as the rate).
fn fall_coefficient(interval_ms: f32) -> f32 {
    time_coefficient(FALL_MS, 1000.0 / interval_ms.max(1.0))
}

/// A power (amplitude squared) in dB, floored at [`FLOOR_DB`]; nothing, or not a number, is the
/// floor.
pub(crate) fn power_db(power: f64) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let db = (10.0 * power.log10()).max(f64::from(FLOOR_DB)) as f32;
    db
}

/// The mean of the squares (0 for none).
pub(crate) fn mean_square(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|&x| f64::from(x).powi(2)).sum();
    #[allow(clippy::cast_precision_loss)]
    let n = samples.len() as f64;
    sum / n
}

/// One bin's width in Hz.
fn bin_width(sample_rate: f32, fft_size: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let size = fft_size.max(1) as f64;
    f64::from(sample_rate.max(1.0)) / size
}

/// The bins (of `bins`, `width` Hz apart) centred from `lo_hz` up to (not including) `hi_hz`.
fn bin_range(bins: usize, width: f64, lo_hz: f64, hi_hz: f64) -> Option<Range<usize>> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (first, end) = (
        (lo_hz / width).ceil() as usize,
        ((hi_hz / width).ceil() as usize).min(bins),
    );
    (first < end).then_some(first..end)
}

/// The bins' powers summed.
fn sum_power(bin_db: &[f32]) -> f64 {
    bin_db
        .iter()
        .map(|&db| 10f64.powf(f64::from(db) / 10.0))
        .sum()
}

/// The spectrum at fractional bin `at`, straight between its two neighbours in dB.
fn interpolated_db(bin_db: &[f32], at: f64) -> f32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let below = at.floor() as usize;
    if below >= bin_db.len().saturating_sub(1) {
        return FLOOR_DB;
    }
    #[allow(clippy::cast_possible_truncation)]
    let t = (at - at.floor()) as f32;
    bin_db[below] + (bin_db[below + 1] - bin_db[below]) * t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::Rng;
    use std::f64::consts::TAU;

    const RATE: f32 = 48_000.0;

    /// `len` samples of a sine at `amp`, `cycles` round per sample.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn sine(cycles: f64, amp: f64, len: usize) -> Vec<f32> {
        (0..len)
            .map(|n| (amp * (TAU * cycles * n as f64).sin()) as f32)
            .collect()
    }

    fn spectrum_of(samples: &[f32], size: usize) -> Vec<f32> {
        let mut spectrum = Spectrum::new(size);
        let mut db = vec![0.0; spectrum.bins()];
        spectrum.analyze(samples, &mut db);
        db
    }

    #[test]
    fn the_fft_is_the_dft() {
        let mut rng = Rng::new(7);
        for size in [16, 64, 1024] {
            let mut spectrum = Spectrum::new(size);
            for x in &mut spectrum.frame {
                *x = f64::from(rng.next_bipolar());
            }
            let input = spectrum.frame.clone();
            spectrum.transform();
            for k in 0..=size / 2 {
                let (mut re, mut im) = (0.0, 0.0);
                for (n, &x) in input.iter().enumerate() {
                    #[allow(clippy::cast_precision_loss)]
                    let w = TAU * ((k * n) % size) as f64 / size as f64;
                    re += x * w.cos();
                    im -= x * w.sin();
                }
                assert!((spectrum.bin_re[k] - re).abs() < 1e-3, "{size}: bin {k} re");
                assert!((spectrum.bin_im[k] - im).abs() < 1e-3, "{size}: bin {k} im");
            }
        }
    }

    #[test]
    fn a_full_scale_sine_on_a_bin_reads_0_db_there_and_nothing_two_bins_away() {
        // The periodic Hann's spectrum is exactly three bins: 0 dB, and −6.02 dB either side.
        let db = spectrum_of(&sine(100.0 / 4096.0, 1.0, 4096), 4096);
        assert!(db[100].abs() < 0.1, "{}", db[100]);
        assert!((db[99] + 6.02).abs() < 0.1 && (db[101] + 6.02).abs() < 0.1);
        for (k, &level) in db.iter().enumerate() {
            if k.abs_diff(100) >= 2 {
                assert!(level < -100.0, "bin {k}: {level}");
            }
        }
    }

    #[test]
    fn a_sine_at_minus_20_dbfs_reads_minus_20() {
        let db = spectrum_of(&sine(100.0 / 4096.0, 0.1, 4096), 4096);
        assert!((db[100] + 20.0).abs() < 0.2, "{}", db[100]);
    }

    #[test]
    fn between_two_bins_the_peak_scallops_and_the_sidelobes_stay_under_minus_30_db() {
        // Half a bin off: both neighbours read sin(π/2) / (π/2 · ¾) = −1.42 dB. A bin 2.5 bins or
        // more from the sine is past the main lobe; the Hann's sidelobes peak at −31.5 dB (2.5
        // bins away it reads −32.3).
        let db = spectrum_of(&sine(100.5 / 4096.0, 1.0, 4096), 4096);
        assert!((db[100] + 1.42).abs() < 0.1 && (db[101] + 1.42).abs() < 0.1);
        for (k, &level) in db.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let away = (k as f64 - 100.5).abs();
            if away >= 2.5 {
                assert!(level < -30.0, "bin {k}: {level}");
            }
        }
    }

    #[test]
    fn the_spectrum_takes_any_length_and_any_buffer() {
        assert_eq!(Spectrum::new(0).size(), MIN_FFT_SIZE);
        assert_eq!(Spectrum::new(1000).size(), 1024);
        assert_eq!(Spectrum::new(usize::MAX).size(), MAX_FFT_SIZE);
        let mut spectrum = Spectrum::new(64);
        let mut db = vec![0.0; 40];
        spectrum.analyze(&[], &mut db);
        assert!(db.iter().all(|&level| level == FLOOR_DB));
        // Longer than the frame (its last 64 samples), shorter (padded), and a short buffer.
        spectrum.analyze(&sine(8.0 / 64.0, 1.0, 1000), &mut db);
        assert!(db[8].abs() < 0.1 && db[33..].iter().all(|&level| level == FLOOR_DB));
        spectrum.analyze(&[0.5; 10], &mut db[..5]);
        spectrum.analyze(&[0.5; 10], &mut []);
    }

    #[test]
    fn a_1_khz_sine_lands_in_the_band_centred_nearest_1_khz() {
        assert!((band_centre_hz(34) - 1000.0).abs() < 0.01);
        assert!((band_centre_hz(0) - 19.95).abs() < 0.01);
        assert!((band_centre_hz(BANDS - 1) - 19_952.6).abs() < 1.0);
        let db = spectrum_of(&sine(1000.0 / f64::from(RATE), 1.0, 4096), 4096);
        let mut levels = [0.0; BANDS];
        bands(&db, RATE, 4096, &mut levels);
        let loudest = (0..BANDS)
            .max_by(|&a, &b| levels[a].total_cmp(&levels[b]))
            .unwrap();
        let nearest = (0..BANDS)
            .min_by(|&a, &b| {
                let off = |i: usize| (band_centre_hz(i) / 1000.0).ln().abs();
                off(a).total_cmp(&off(b))
            })
            .unwrap();
        assert_eq!(loudest, nearest);
        assert_eq!(nearest, 34);
    }

    #[test]
    fn the_bands_take_any_spectrum() {
        let mut levels = [0.0; BANDS];
        bands(&[], RATE, 4096, &mut levels);
        assert!(levels.iter().all(|&level| level == FLOOR_DB));
        // Flat at −40 dB: the bands with bins and the interpolated ones all read −40.
        bands(&[-40.0; 2049], RATE, 4096, &mut levels);
        assert!(levels.iter().all(|&level| (level + 40.0).abs() < 1e-3));
        bands(&[-40.0; 2049], RATE, 4096, &mut levels[..3]);
    }

    #[test]
    fn a_sine_inside_a_band_reads_its_own_level_as_the_band_energy() {
        let db = spectrum_of(&sine(1000.0 / f64::from(RATE), 0.5, 4096), 4096);
        let energy = band_energy_db(&db, RATE, 4096, 900.0, 1100.0);
        assert!((energy + 6.02).abs() < 0.05, "{energy}");
        assert_eq!(band_energy_db(&db, RATE, 4096, 1100.0, 900.0), FLOOR_DB);
        assert_eq!(band_energy_db(&[], RATE, 4096, 900.0, 1100.0), FLOOR_DB);
    }

    #[test]
    fn the_smoother_rises_at_once_and_falls_63_percent_in_300_ms() {
        let mut smoother = Smoother::new(2, 10.0);
        assert_eq!(smoother.update(&[0.0, -50.0]), &[0.0, -50.0]);
        // 30 calls 10 ms apart: 1 − 1/e of the way from 0 down to −120.
        for _ in 0..30 {
            smoother.update(&[FLOOR_DB, -50.0]);
        }
        let fallen = smoother.levels()[0];
        let expected = FLOOR_DB - FLOOR_DB * (-1.0f32).exp();
        assert!((fallen - expected).abs() < 0.1, "{fallen} vs {expected}");
        assert_eq!(smoother.levels()[1], -50.0);
        smoother.update(&[-10.0]);
        assert_eq!(smoother.levels(), &[-10.0, -50.0]);
        smoother.reset();
        assert_eq!(smoother.levels(), &[FLOOR_DB, FLOOR_DB]);
    }

    #[test]
    fn a_sine_reads_its_rms_peak_and_crest_factor() {
        // 1 kHz at 48 kHz, 100 whole cycles; a sample lands on each crest.
        let x = sine(1000.0 / f64::from(RATE), 1.0, 4800);
        assert!(peak_db(&x).abs() < 1e-4);
        assert!((rms_db(&x) + 3.0103).abs() < 0.01);
        assert!((crest_factor_db(&x) - 3.0103).abs() < 0.01);
        assert_eq!(rms_db(&[]), FLOOR_DB);
        assert_eq!(peak_db(&[0.0; 8]), FLOOR_DB);
        assert_eq!(crest_factor_db(&[]), 0.0);
    }

    #[test]
    fn the_same_correlates_at_one_and_the_inverted_at_minus_one() {
        let mut rng = Rng::new(3);
        let left: Vec<f32> = (0..4800).map(|_| rng.next_bipolar()).collect();
        let inverted: Vec<f32> = left.iter().map(|x| -x).collect();
        assert!((correlation(&left, &left) - 1.0).abs() < 1e-6);
        assert!((correlation(&left, &inverted) + 1.0).abs() < 1e-6);
        assert_eq!(correlation(&left, &[0.0; 4800]), 0.0);
        assert_eq!(correlation(&[], &[]), 0.0);
    }
}
