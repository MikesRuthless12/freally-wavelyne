//! The building blocks every fixture is rendered with: the timeline
//! ([`Clock`]), oscillators ([`Phasor`]), filters ([`Biquad`], the formants'
//! [`Resonator`]), noise (white and pink), mains hum, a small room
//! ([`room`]) and a resampler ([`resample`], for the Studio kit's 48 kHz
//! strokes).
//!
//! It works in `f64` throughout.
//!
//! ⛔ **The same bits everywhere:** only `+ − × ÷`, `libm`'s functions and
//! conversions, in a fixed order — no std transcendental, no hash-map order,
//! no threads, no clock. A value decaying under 1e-30 becomes exact zero, so
//! nothing crawls through the subnormal numbers.

use core::f64::consts::{PI, TAU};

// The drum synthesizer's own: a value too small to hear as exact zero, a
// sound added in from a sample on, and the reverberation's eight-line mix.
pub(crate) use wavelyne_drumsynth::tap;
use wavelyne_drumsynth::{flush, hadamard};

use crate::rng::Rng;

/// The grid every recipe time is put on first: 48 kHz.
pub(crate) const BASE: f64 = 48_000.0;

/// ln(1000): an exponential falls by 60 dB over `t60` as `exp(−LN_1000·t/t60)`.
pub(crate) const LN_1000: f64 = 6.907_755_278_982_137;

/// The timeline at one rate. A recipe's time (seconds) is first put on the
/// 48 kHz grid — rounded to a whole sample there — then scaled to the rate and
/// rounded again ([`Clock::at`]): so every truth position at any rate is
/// exactly its 48 kHz position × rate / 48 000, rounded, and the sound is
/// placed on the same sample.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Clock {
    pub(crate) rate: f64,
}

impl Clock {
    pub(crate) fn new(rate: f64) -> Self {
        Self { rate }
    }

    /// `seconds` on the 48 kHz grid.
    pub(crate) fn grid(seconds: f64) -> u64 {
        libm::round(seconds.max(0.0) * BASE) as u64
    }

    /// A 48 kHz grid position at this rate.
    pub(crate) fn scale(self, grid: u64) -> u64 {
        libm::round(grid as f64 * self.rate / BASE) as u64
    }

    /// `seconds` as a position at this rate, by way of the grid.
    pub(crate) fn at(self, seconds: f64) -> u64 {
        self.scale(Self::grid(seconds))
    }

    /// [`Clock::at`] as an index.
    pub(crate) fn idx(self, seconds: f64) -> usize {
        self.at(seconds) as usize
    }

    /// A duration of sound (a fade, a decay) in samples at this rate, rounded
    /// — not a truth position, so straight from seconds.
    pub(crate) fn span(self, seconds: f64) -> usize {
        libm::round(seconds.max(0.0) * self.rate) as usize
    }
}

/// Decibels as a gain.
pub(crate) fn gain(db: f64) -> f64 {
    libm::pow(10.0, db / 20.0)
}

/// A gain as decibels (−inf for silence).
pub(crate) fn db(gain: f64) -> f64 {
    20.0 * libm::log10(gain)
}

/// A MIDI note (fractional for cents) in hertz, A4 = 440 Hz.
pub(crate) fn midi_hz(midi: f64) -> f64 {
    440.0 * libm::exp2((midi - 69.0) / 12.0)
}

/// The per-sample factor of an exponential falling 60 dB in `t60` seconds.
pub(crate) fn fall(t60: f64, rate: f64) -> f64 {
    libm::exp(-LN_1000 / (t60 * rate))
}

/// A raised cosine from 0 (`u` ≤ 0) to 1 (`u` ≥ 1).
pub(crate) fn rise(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    0.5 - 0.5 * libm::cos(PI * u)
}

/// The largest magnitude in `x`.
pub(crate) fn peak(x: &[f64]) -> f64 {
    x.iter().fold(0.0, |m, s| f64::max(m, s.abs()))
}

/// The root mean square of `x`.
pub(crate) fn rms(x: &[f64]) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    libm::sqrt(x.iter().map(|s| s * s).sum::<f64>() / x.len() as f64)
}

/// Scale `x` so its peak is `peak_db` dBFS (silence stays silent).
pub(crate) fn normalize(x: &mut [f64], peak_db: f64) {
    let p = peak(x);
    if p > 0.0 {
        let g = gain(peak_db) / p;
        for s in x.iter_mut() {
            *s *= g;
        }
    }
}

/// A sine oscillator as a rotating phasor: one complex multiply a sample,
/// no transcendental function after [`Phasor::new`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct Phasor {
    re: f64,
    im: f64,
    cr: f64,
    ci: f64,
}

impl Phasor {
    /// A sine at `hz`, starting at `phase` radians.
    pub(crate) fn new(hz: f64, phase: f64, rate: f64) -> Self {
        let w = TAU * hz / rate;
        Self {
            re: libm::cos(phase),
            im: libm::sin(phase),
            cr: libm::cos(w),
            ci: libm::sin(w),
        }
    }

    /// This sample's sine, then one step on.
    #[inline]
    pub(crate) fn tick(&mut self) -> f64 {
        let s = self.im;
        let re = self.re * self.cr - self.im * self.ci;
        self.im = self.re * self.ci + self.im * self.cr;
        self.re = re;
        s
    }
}

/// A second-order filter (the audio cookbook's forms), transposed direct
/// form II.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn normalized(b: [f64; 3], a: [f64; 3]) -> Self {
        Self {
            b0: b[0] / a[0],
            b1: b[1] / a[0],
            b2: b[2] / a[0],
            a1: a[1] / a[0],
            a2: a[2] / a[0],
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// The cosine and the cookbook's `alpha` at `hz` (kept under 0.49 ×
    /// `rate`) and `q`.
    fn trig(hz: f64, q: f64, rate: f64) -> (f64, f64) {
        let w = TAU * hz.min(0.49 * rate) / rate;
        (libm::cos(w), libm::sin(w) / (2.0 * q))
    }

    /// Low-pass at `hz` (Q 0.707 is Butterworth's).
    pub(crate) fn low(hz: f64, q: f64, rate: f64) -> Self {
        let (c, alpha) = Self::trig(hz, q, rate);
        Self::normalized(
            [(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0],
            [1.0 + alpha, -2.0 * c, 1.0 - alpha],
        )
    }

    /// High-pass at `hz`.
    pub(crate) fn high(hz: f64, q: f64, rate: f64) -> Self {
        let (c, alpha) = Self::trig(hz, q, rate);
        Self::normalized(
            [(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0],
            [1.0 + alpha, -2.0 * c, 1.0 - alpha],
        )
    }

    /// Band-pass at `hz`, unity gain at its centre.
    pub(crate) fn band(hz: f64, q: f64, rate: f64) -> Self {
        let (c, alpha) = Self::trig(hz, q, rate);
        Self::normalized([alpha, 0.0, -alpha], [1.0 + alpha, -2.0 * c, 1.0 - alpha])
    }

    /// A peak of `gain_db` at `hz`, `q` wide.
    pub(crate) fn peak(hz: f64, q: f64, gain_db: f64, rate: f64) -> Self {
        let (c, alpha) = Self::trig(hz, q, rate);
        let a = libm::pow(10.0, gain_db / 40.0);
        Self::normalized(
            [1.0 + alpha * a, -2.0 * c, 1.0 - alpha * a],
            [1.0 + alpha / a, -2.0 * c, 1.0 - alpha / a],
        )
    }

    /// One sample in, one out.
    #[inline]
    pub(crate) fn tick(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = flush(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush(self.b2 * x - self.a2 * y);
        y
    }

    /// Filter `x` in place.
    pub(crate) fn run(&mut self, x: &mut [f64]) {
        for s in x.iter_mut() {
            *s = self.tick(*s);
        }
    }
}

/// A formant: a two-pole resonance at `hz`, `bandwidth` wide, with unity gain
/// at 0 Hz — the vocal tract's cascade of them (Klatt's form).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Resonator {
    a: f64,
    b: f64,
    c: f64,
    y1: f64,
    y2: f64,
}

impl Resonator {
    pub(crate) fn new(hz: f64, bandwidth: f64, rate: f64) -> Self {
        let r = libm::exp(-PI * bandwidth / rate);
        let b = 2.0 * r * libm::cos(TAU * hz.min(0.45 * rate) / rate);
        let c = -r * r;
        Self {
            a: 1.0 - b - c,
            b,
            c,
            y1: 0.0,
            y2: 0.0,
        }
    }

    #[inline]
    pub(crate) fn tick(&mut self, x: f64) -> f64 {
        let y = self.a * x + self.b * self.y1 + self.c * self.y2;
        self.y2 = self.y1;
        self.y1 = flush(y);
        y
    }
}

/// `x` through a cascade of formants.
#[inline]
pub(crate) fn cascade(filters: &mut [Resonator], x: f64) -> f64 {
    filters.iter_mut().fold(x, |x, f| f.tick(x))
}

/// The formants `(hz, bandwidth)` as a fresh cascade.
pub(crate) fn tract(formants: &[[f64; 2]], rate: f64) -> Vec<Resonator> {
    formants
        .iter()
        .map(|[f, b]| Resonator::new(*f, *b, rate))
        .collect()
}

/// `len` samples of pink noise — −3 dB an octave (Paul Kellet's filter of
/// white noise), its sub-sonic part taken off at 20 Hz — at an RMS of 1.
pub(crate) fn pink(len: usize, rate: f64, rng: &mut Rng) -> Vec<f64> {
    let mut b = [0.0f64; 7];
    let mut hp = Biquad::high(20.0, core::f64::consts::FRAC_1_SQRT_2, rate);
    let mut x: Vec<f64> = (0..len)
        .map(|_| {
            let w = rng.bipolar();
            b[0] = 0.99886 * b[0] + w * 0.055_517_9;
            b[1] = 0.99332 * b[1] + w * 0.075_075_9;
            b[2] = 0.969 * b[2] + w * 0.153_852;
            b[3] = 0.8665 * b[3] + w * 0.310_485_6;
            b[4] = 0.55 * b[4] + w * 0.532_952_2;
            b[5] = -0.7616 * b[5] - w * 0.016_898;
            let p = b[0] + b[1] + b[2] + b[3] + b[4] + b[5] + b[6] + w * 0.5362;
            b[6] = w * 0.115_926;
            hp.tick(p)
        })
        .collect();
    let r = rms(&x);
    if r > 0.0 {
        for s in &mut x {
            *s /= r;
        }
    }
    x
}

/// `len` samples of white noise at an RMS of 1.
pub(crate) fn white(len: usize, rng: &mut Rng) -> Vec<f64> {
    // Uniform in [−1, 1) has an RMS of 1/√3.
    let k = libm::sqrt(3.0);
    (0..len).map(|_| rng.bipolar() * k).collect()
}

/// A noise floor `rms_db` dBFS (RMS) under `x`: pink, or white.
pub(crate) fn floor(x: &mut [f64], rms_db: f64, pink_noise: bool, rate: f64, rng: &mut Rng) {
    let noise = if pink_noise {
        pink(x.len(), rate, rng)
    } else {
        white(x.len(), rng)
    };
    let g = gain(rms_db);
    for (s, n) in x.iter_mut().zip(noise) {
        *s += g * n;
    }
}

/// Mains hum at `hz`: the fundamental peaking at `level_db` dBFS, its second
/// and third harmonics under it (−6 and −10 dB), as a mains-powered preamp
/// picks it up.
pub(crate) fn hum(x: &mut [f64], hz: f64, level_db: f64, rate: f64) {
    let a = gain(level_db);
    let mut h = [
        Phasor::new(hz, 0.0, rate),
        Phasor::new(2.0 * hz, 0.4, rate),
        Phasor::new(3.0 * hz, 1.1, rate),
    ];
    for s in x.iter_mut() {
        *s += a * (h[0].tick() + 0.5 * h[1].tick() + 0.316 * h[2].tick());
    }
}

/// The reverberation's eight delay lines at 48 kHz (25 to 50 ms, coprime),
/// scaled to the rate.
const LINES: [usize; 8] = [1201, 1373, 1531, 1709, 1871, 2053, 2237, 2399];
/// The input's and the output's sign patterns over the lines.
const IN: [f64; 8] = [1.0, -1.0, 1.0, 1.0, -1.0, 1.0, -1.0, -1.0];
const OUT: [f64; 8] = [1.0, 1.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0];
/// The all-passes that diffuse the input (48 kHz delays, gains).
const DIFFUSERS: [(usize, f64); 4] = [(142, 0.62), (107, 0.62), (379, 0.55), (277, 0.55)];

/// A small room heard by one microphone: `dry`, its first reflections — eight
/// of them, seeded from `rng`, 2.5 to 25 ms late and fading as the room does —
/// and its reverberation, an eight-line feedback delay network (mixed by a
/// Hadamard matrix, each line's loop gain set to fall 60 dB in `rt60` seconds,
/// darkened a little on each pass), `wet_db` against the dry sound's energy.
/// As long as `dry`: leave room for the tail.
pub(crate) fn room(dry: &[f64], rate: f64, rt60: f64, wet_db: f64, rng: &mut Rng) -> Vec<f64> {
    let mut out = dry.to_vec();
    for _ in 0..8 {
        let delay = rng.range(0.0025, 0.025);
        let sign = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
        let g = sign * rng.range(0.2, 0.5) * libm::exp(-LN_1000 * delay / rt60);
        tap(&mut out, dry, libm::round(delay * rate) as usize, g);
    }

    let scaled = |n: usize| (libm::round(n as f64 * rate / BASE) as usize).max(1);
    let mut x = dry.to_vec();
    Biquad::low(7_000.0, core::f64::consts::FRAC_1_SQRT_2, rate).run(&mut x);
    for (d, g) in DIFFUSERS {
        let d = scaled(d);
        let mut buf = vec![0.0; d];
        let mut at = 0;
        for s in x.iter_mut() {
            let delayed = buf[at];
            let v = *s + g * delayed;
            *s = delayed - g * v;
            buf[at] = v;
            at = (at + 1) % d;
        }
    }
    let lens = LINES.map(scaled);
    let mut lines: [Vec<f64>; 8] = lens.map(|n| vec![0.0; n]);
    let gains = lens.map(|n| libm::pow(10.0, -3.0 * n as f64 / (rt60 * rate)));
    let damping = libm::exp(-TAU * 6_000.0 / rate);
    let mut lows = [0.0f64; 8];
    let mut at = [0usize; 8];
    let norm = 1.0 / libm::sqrt(8.0);
    let late: Vec<f64> = x
        .iter()
        .map(|input| {
            let mut v = [0.0f64; 8];
            let mut sum = 0.0;
            for i in 0..8 {
                let o = lines[i][at[i]];
                sum += OUT[i] * o;
                lows[i] = flush((1.0 - damping) * o + damping * lows[i]);
                v[i] = lows[i] * gains[i];
            }
            hadamard(&mut v);
            for i in 0..8 {
                lines[i][at[i]] = v[i] * norm + IN[i] * input;
                at[i] = (at[i] + 1) % lens[i];
            }
            sum
        })
        .collect();
    let energy = |x: &[f64]| x.iter().map(|s| s * s).sum::<f64>();
    let wet = gain(wet_db) * libm::sqrt(energy(dry) / energy(&late).max(1e-30));
    tap(&mut out, &late, 0, wet);
    out
}

/// `x` at `from` Hz as `to` Hz: a windowed-sinc interpolator — 16 zero
/// crossings each side, a Blackman window, the cutoff at 0.92 of the lower
/// rate's Nyquist — its kernel tabulated 512 points per input sample and
/// read with linear interpolation. Every output sample's position is exact
/// (integer arithmetic), so the same input gives the same output everywhere.
/// As long as `x` × `to` / `from`, rounded up.
pub(crate) fn resample(x: &[f64], from: u32, to: u32) -> Vec<f64> {
    if from == to {
        return x.to_vec();
    }
    const STEPS: usize = 512;
    let cut = 0.92 * (f64::from(to) / f64::from(from)).min(1.0);
    let half = 16.0 / cut;
    let reach = libm::ceil(half) as i64;
    let table: Vec<f64> = (0..reach as usize * STEPS + 2)
        .map(|k| {
            let t = k as f64 / STEPS as f64;
            if t >= half {
                return 0.0;
            }
            let sinc = if k == 0 {
                1.0
            } else {
                libm::sin(PI * cut * t) / (PI * cut * t)
            };
            let u = t / half;
            let window = 0.42 + 0.5 * libm::cos(PI * u) + 0.08 * libm::cos(TAU * u);
            cut * sinc * window
        })
        .collect();
    let kernel = |t: f64| {
        let p = t.abs() * STEPS as f64;
        let i = p as usize;
        if i + 1 >= table.len() {
            return 0.0;
        }
        let f = p - i as f64;
        table[i] + f * (table[i + 1] - table[i])
    };
    let (from, to) = (u64::from(from), u64::from(to));
    let n = (x.len() as u64 * to).div_ceil(from) as usize;
    (0..n)
        .map(|j| {
            let num = j as u64 * from;
            let i0 = (num / to) as i64;
            let frac = (num % to) as f64 / to as f64;
            let lo = (i0 - reach + 1).max(0);
            let hi = (i0 + reach).min(x.len() as i64 - 1);
            (lo..=hi)
                .map(|i| x[i as usize] * kernel((i - i0) as f64 - frac))
                .sum()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_scales_the_48k_grid_exactly() {
        let c = Clock::new(44_100.0);
        assert_eq!(Clock::grid(0.5), 24_000);
        assert_eq!(c.at(0.5), 22_050);
        assert_eq!(c.at(0.0375), libm::round(1800.0 * 0.91875) as u64);
        assert_eq!(Clock::new(96_000.0).at(1.0 / 3.0), 32_000);
    }

    #[test]
    fn a_resampled_sine_keeps_its_frequency_and_level() {
        let tone: Vec<f64> = {
            let mut p = Phasor::new(1_000.0, 0.0, 48_000.0);
            (0..4_800).map(|_| p.tick()).collect()
        };
        for to in [44_100u32, 96_000] {
            let y = resample(&tone, 48_000, to);
            assert_eq!(y.len(), (4_800 * to as usize).div_ceil(48_000));
            let mid = &y[y.len() / 4..3 * y.len() / 4];
            let p = peak(mid);
            assert!((p - 1.0).abs() < 0.01, "{to}: peak {p}");
            // The same sine at the new rate, phase-aligned at sample 0.
            let mut q = Phasor::new(1_000.0, 0.0, f64::from(to));
            let want: Vec<f64> = (0..y.len()).map(|_| q.tick()).collect();
            let err = mid
                .iter()
                .zip(&want[y.len() / 4..])
                .fold(0.0, |m: f64, (a, b)| m.max((a - b).abs()));
            assert!(err < 0.01, "{to}: error {err}");
        }
    }
}
