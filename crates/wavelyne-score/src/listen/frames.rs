//! The input as the detectors read it (FR-158): each sample through a 30 Hz high-pass (DC, rumble
//! and handling noise out), kept in a ring the size of the longest look back any detector needs,
//! and cut into frames at a fixed hop — whatever size the blocks arrive in, the frames fall on
//! the same samples, which is why any block size gives the same detections.
//!
//! Each hop it can also take the latest frame's magnitude spectrum (a Hann window and our own
//! FFT), computed once and read by the onsets — and the ring every detector reads its own
//! windows from (a chord's, a stroke's, a syllable's band), through [`Frames::copy`].
//!
//! Frame and hop are powers of two scaled with the rate: 2048 and 256 at 44.1 and 48 kHz
//! (≈ 43 ms and 5.3 ms), 4096 and 512 at 96 kHz.

use super::fft::{hann, Complex, RealFft};

/// The frame and the hop (samples) at `rate` Hz: the hop the power of two nearest 5.3 ms, the
/// frame eight hops.
pub fn sizes(rate: f32) -> (usize, usize) {
    let hop = 2f32.powf((rate / 187.5).log2().round()).clamp(16.0, 4096.0) as usize;
    (hop * 8, hop)
}

/// `ms` milliseconds as samples at `rate` Hz, to the nearest sample.
pub fn samples(ms: f32, rate: f32) -> usize {
    (ms * rate / 1_000.0).round() as usize
}

/// The high-pass's corner (Hz): under a bass's low E (41 Hz) and its flat strings' reach.
const HIGH_PASS_HZ: f64 = 30.0;

/// A second-order Butterworth high-pass, in double precision (its corner is a tiny fraction of
/// the rate, where single precision drifts).
#[derive(Clone, Copy, Debug)]
pub(crate) struct HighPass {
    b: [f64; 3],
    a: [f64; 2],
    /// x[n−1], x[n−2], y[n−1], y[n−2].
    s: [f64; 4],
}

impl HighPass {
    pub(crate) fn new(rate: f32, corner: f64) -> Self {
        let k = (std::f64::consts::PI * corner / f64::from(rate)).tan();
        let q = std::f64::consts::FRAC_1_SQRT_2;
        let norm = 1.0 / (1.0 + k / q + k * k);
        Self {
            b: [norm, -2.0 * norm, norm],
            a: [2.0 * (k * k - 1.0) * norm, (1.0 - k / q + k * k) * norm],
            s: [0.0; 4],
        }
    }

    pub(crate) fn step(&mut self, x: f32) -> f32 {
        let x = f64::from(x);
        let s = &mut self.s;
        let y = self.b[0] * x + self.b[1] * s[0] + self.b[2] * s[1]
            - self.a[0] * s[2]
            - self.a[1] * s[3];
        *s = [x, s[0], y, s[2]];
        y as f32
    }

    pub(crate) fn reset(&mut self) {
        self.s = [0.0; 4];
    }
}

/// A second-order section (the audio cookbook's low-pass and high-pass), in double precision,
/// transposed direct form II — the detectors' own filters: pitch's refinement low-passes just
/// above the pitch it found, the syllables band-pass the speech band.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

impl Biquad {
    fn of(b: [f64; 3], a: [f64; 3]) -> Self {
        Self {
            b: [b[0] / a[0], b[1] / a[0], b[2] / a[0]],
            a: [a[1] / a[0], a[2] / a[0]],
            z: [0.0; 2],
        }
    }

    /// A low-pass at `hz` with quality `q` (0.707: Butterworth).
    pub(crate) fn low(rate: f32, hz: f64, q: f64) -> Self {
        let w = std::f64::consts::TAU * hz / f64::from(rate);
        let (cos, alpha) = (w.cos(), w.sin() / (2.0 * q));
        Self::of(
            [(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }

    /// A high-pass at `hz` with quality `q`.
    pub(crate) fn high(rate: f32, hz: f64, q: f64) -> Self {
        let w = std::f64::consts::TAU * hz / f64::from(rate);
        let (cos, alpha) = (w.cos(), w.sin() / (2.0 * q));
        Self::of(
            [(1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }

    pub(crate) fn step(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }

    pub(crate) fn reset(&mut self) {
        self.z = [0.0; 2];
    }
}

/// The input, high-passed, ringed and framed — plus the latest frame's spectrum.
pub struct Frames {
    frame: usize,
    hop: usize,
    high_pass: HighPass,
    ring: Vec<f32>,
    mask: usize,
    /// Samples taken since the start or the last reset.
    pos: u64,
    window: Vec<f32>,
    /// 2 / Σ window: a sine of amplitude `a` peaks near `a` in [`Frames::magnitudes`].
    norm: f32,
    fft: RealFft,
    buf: Vec<f32>,
    bins: Vec<Complex>,
    mag: Vec<f32>,
}

impl Frames {
    /// Frames at `rate` Hz that keep at least `history` past samples readable. Allocates.
    pub fn new(rate: f32, history: usize) -> Self {
        let (frame, hop) = sizes(rate);
        let size = (history.max(frame) + hop).next_power_of_two();
        let window = hann(frame);
        let norm = 2.0 / window.iter().sum::<f32>();
        Self {
            frame,
            hop,
            high_pass: HighPass::new(rate, HIGH_PASS_HZ),
            ring: vec![0.0; size],
            mask: size - 1,
            pos: 0,
            window,
            norm,
            fft: RealFft::new(frame),
            buf: vec![0.0; frame],
            bins: vec![Complex::ZERO; frame / 2 + 1],
            mag: vec![0.0; frame / 2 + 1],
        }
    }

    /// The hop between frames (samples).
    pub fn hop(&self) -> usize {
        self.hop
    }

    /// Samples taken since the start or the last reset — the end of the latest frame.
    pub fn end(&self) -> u64 {
        self.pos
    }

    /// One sample in; `true` when it completes a hop (a frame now ends here).
    pub fn push(&mut self, x: f32) -> bool {
        let y = self.high_pass.step(x);
        self.ring[self.pos as usize & self.mask] = y;
        self.pos += 1;
        self.pos.is_multiple_of(self.hop as u64)
    }

    /// The high-passed samples from `start` (wrapping: before the first sample there are
    /// zeros) into `out`. They must still be in the ring: `end() − start` no more than the
    /// `history` it was made with.
    pub fn copy(&self, start: u64, out: &mut [f32]) {
        let size = self.ring.len();
        let from = start as usize & self.mask;
        let first = out.len().min(size - from);
        out[..first].copy_from_slice(&self.ring[from..from + first]);
        let rest = out.len() - first;
        out[first..].copy_from_slice(&self.ring[..rest]);
    }

    /// The high-passed sample at `at` (wrapping like [`Frames::copy`]).
    pub fn sample(&self, at: u64) -> f32 {
        self.ring[at as usize & self.mask]
    }

    /// Takes the latest frame's magnitude spectrum (call it at a hop's end).
    pub fn analyse(&mut self) {
        let start = self.pos.wrapping_sub(self.frame as u64);
        let mut buf = std::mem::take(&mut self.buf);
        self.copy(start, &mut buf);
        for (x, w) in buf.iter_mut().zip(&self.window) {
            *x *= w;
        }
        self.fft.forward(&buf, &mut self.bins);
        self.buf = buf;
        for (m, b) in self.mag.iter_mut().zip(&self.bins) {
            *m = b.norm() * self.norm;
        }
    }

    /// The latest analysed frame's magnitudes, from 0 Hz to the Nyquist frequency in steps of
    /// the rate over the frame — scaled so a sine of amplitude `a` peaks near `a`.
    pub fn magnitudes(&self) -> &[f32] {
        &self.mag
    }

    /// Forgets every sample: zeros in the ring, the filter at rest, the count at 0.
    pub fn reset(&mut self) {
        self.high_pass.reset();
        self.ring.fill(0.0);
        self.pos = 0;
        self.mag.fill(0.0);
    }
}

/// A level in dBFS from a mean square, a sine at full scale reading 0 dB (AES17).
pub(crate) fn db(mean_square: f64) -> f32 {
    (10.0 * (mean_square.max(1e-14) * 2.0).log10()) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_and_hops_scale_with_the_rate() {
        assert_eq!(sizes(44_100.0), (2048, 256));
        assert_eq!(sizes(48_000.0), (2048, 256));
        assert_eq!(sizes(96_000.0), (4096, 512));
        assert_eq!(sizes(192_000.0), (8192, 1024));
    }

    /// The high-pass takes DC out and leaves the middle of the range alone.
    #[test]
    fn the_high_pass_takes_dc_out() {
        let rate = 48_000.0;
        let mut hp = HighPass::new(rate, HIGH_PASS_HZ);
        let mut last = 1.0;
        for _ in 0..48_000 {
            last = hp.step(1.0);
        }
        assert!(last.abs() < 1e-4, "DC gone: {last}");
        let mut hp = HighPass::new(rate, HIGH_PASS_HZ);
        let mut peak = 0.0f32;
        for n in 0..48_000 {
            let y = hp.step((2.0 * std::f32::consts::PI * 440.0 * n as f32 / rate).sin());
            if n > 24_000 {
                peak = peak.max(y.abs());
            }
        }
        assert!((peak - 1.0).abs() < 0.01, "440 Hz passes: {peak}");
    }

    /// The ring reads back what went in, across its wrap, with zeros before the start.
    #[test]
    fn the_ring_reads_back_across_its_wrap() {
        let mut frames = Frames::new(48_000.0, 100);
        let mut out = [1.0; 4];
        frames.copy(0u64.wrapping_sub(4), &mut out);
        assert_eq!(out, [0.0; 4]);
        let mut hops = 0;
        for n in 0..10_000 {
            if frames.push(if n % 2 == 0 { 0.5 } else { -0.5 }) {
                hops += 1;
            }
        }
        assert_eq!(hops, 10_000 / 256);
        // Every sample it keeps readable.
        let mut out = vec![0.0; frames.ring.len() - frames.hop];
        frames.copy(frames.end() - out.len() as u64, &mut out);
        assert_eq!(out[out.len() - 1], frames.sample(frames.end() - 1));
    }

    /// A sine's spectrum peaks at its bin with its amplitude.
    #[test]
    fn a_sine_peaks_at_its_bin() {
        let rate = 48_000.0;
        let mut frames = Frames::new(rate, 0);
        let bin = 40.0;
        let hz = bin * rate / sizes(rate).0 as f32;
        for n in 0..4096 {
            frames.push(0.5 * (2.0 * std::f32::consts::PI * hz * n as f32 / rate).sin());
        }
        frames.analyse();
        let mag = frames.magnitudes();
        let (k, peak) = mag
            .iter()
            .enumerate()
            .fold((0, 0.0f32), |a, (k, &m)| if m > a.1 { (k, m) } else { a });
        assert_eq!(k, 40);
        assert!((peak - 0.5).abs() < 0.01, "{peak}");
    }
}
