//! ⛔ **The corpus's files**: WAVE writing (16-bit with dither, 24-bit, float), a deterministic
//! windowed-sinc resampler for the rate and varispeed variants, and a deterministic equaliser
//! for the EQ variant.

use super::det::{cos, sin, Rng};
use std::f64::consts::PI;

/// How a file stores its samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    /// 16-bit integers.
    Pcm16,
    /// 24-bit integers.
    Pcm24,
    /// 32-bit floats.
    Float,
}

/// ⛔ **A sound quantised to 16 bits with triangular dither** — the integers a base is.
pub fn quantise(signal: &[f64], dither: &mut Rng) -> Vec<i16> {
    signal
        .iter()
        .map(|s| {
            let tpdf = (dither.unit() - dither.unit()) / 32_768.0;
            let v = ((s + tpdf).clamp(-1.0, 1.0) * 32_767.0).round();
            #[allow(clippy::cast_possible_truncation)]
            let v = v as i16;
            v
        })
        .collect()
}

/// ⛔ **A WAVE of 16-bit samples** stored at `depth`: a 24-bit or float copy of the same
/// integers decodes to the very same numbers (`v / 32768`), so it is the same audio.
pub fn wave(samples: &[i16], channels: u16, rate: u32, depth: Depth) -> Vec<u8> {
    let (format, bits): (u16, u16) = match depth {
        Depth::Pcm16 => (1, 16),
        Depth::Pcm24 => (1, 24),
        Depth::Float => (3, 32),
    };
    let block = channels * bits / 8;
    let mut data = Vec::with_capacity(samples.len() * usize::from(bits / 8));
    for &v in samples {
        match depth {
            Depth::Pcm16 => data.extend_from_slice(&v.to_le_bytes()),
            Depth::Pcm24 => {
                let wide = i32::from(v) << 8;
                data.extend_from_slice(&wide.to_le_bytes()[..3]);
            }
            Depth::Float => data.extend_from_slice(&(f32::from(v) / 32_768.0).to_le_bytes()),
        }
    }
    let mut out = Vec::with_capacity(44 + data.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&u32::try_from(36 + data.len()).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&format.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * u32::from(block)).to_le_bytes());
    out.extend_from_slice(&block.to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&u32::try_from(data.len()).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(&data);
    out
}

/// ⛔ **An equaliser's band**: a shelf below or above a corner (Hz), or a peak at a centre (Hz)
/// with its Q.
#[derive(Clone, Copy, Debug)]
pub enum Equaliser {
    LowShelf(f64),
    HighShelf(f64),
    Peak(f64, f64),
}

/// ⛔ **A signal through one equaliser band** of `db` gain at `rate` — the familiar
/// second-order shelves and peak (slope 1, the cookbook's), with [`super::det`]'s `sin`, `cos`
/// and `exp` and IEEE's exact `sqrt`, so the same bytes come out on every machine.
pub fn equalise(signal: &[f64], rate: f64, band: Equaliser, db: f64) -> Vec<f64> {
    use super::det::gain_of;
    // ⚠ `A` is the square root of the gain: 10^(dB/40).
    let a = gain_of(db / 2.0);
    let (hz, q) = match band {
        Equaliser::LowShelf(hz) | Equaliser::HighShelf(hz) => (hz, std::f64::consts::FRAC_1_SQRT_2),
        Equaliser::Peak(hz, q) => (hz, q),
    };
    let w = 2.0 * PI * hz / rate;
    let (cw, sw) = (cos(w), sin(w));
    let alpha = sw / (2.0 * q);
    let root = 2.0 * a.sqrt() * alpha;
    let (b0, b1, b2, a0, a1, a2) = match band {
        Equaliser::LowShelf(_) => (
            a * ((a + 1.0) - (a - 1.0) * cw + root),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cw),
            a * ((a + 1.0) - (a - 1.0) * cw - root),
            (a + 1.0) + (a - 1.0) * cw + root,
            -2.0 * ((a - 1.0) + (a + 1.0) * cw),
            (a + 1.0) + (a - 1.0) * cw - root,
        ),
        Equaliser::HighShelf(_) => (
            a * ((a + 1.0) + (a - 1.0) * cw + root),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cw),
            a * ((a + 1.0) + (a - 1.0) * cw - root),
            (a + 1.0) - (a - 1.0) * cw + root,
            2.0 * ((a - 1.0) - (a + 1.0) * cw),
            (a + 1.0) - (a - 1.0) * cw - root,
        ),
        Equaliser::Peak(..) => (
            1.0 + alpha * a,
            -2.0 * cw,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cw,
            1.0 - alpha / a,
        ),
    };
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    signal
        .iter()
        .map(|&x| {
            let y = (b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2) / a0;
            (x2, x1, y2, y1) = (x1, x, y1, y);
            y
        })
        .collect()
}

/// Taps on each side of the resampler's kernel.
const HALF: usize = 16;
/// Phases the kernel is tabulated at.
const PHASES: usize = 256;

/// ⛔ **Resample `signal` by `ratio` source samples per output sample** — `44100/48000` for a
/// 48 kHz copy; `2^(st/12)` to play it faster (varispeed). A Hann-windowed sinc, its cutoff
/// lowered when going down so nothing folds back.
pub fn resample(signal: &[f64], ratio: f64) -> Vec<f64> {
    let cutoff = if ratio > 1.0 { 0.94 / ratio } else { 0.94 };
    // ⚠ The kernel tabulated once per call: PHASES fractional positions × 2·HALF taps.
    let taps = 2 * HALF;
    let mut table = vec![0.0_f64; (PHASES + 1) * taps];
    for phase in 0..=PHASES {
        #[allow(clippy::cast_precision_loss)]
        let frac = phase as f64 / PHASES as f64;
        for tap in 0..taps {
            #[allow(clippy::cast_precision_loss)]
            let x = tap as f64 - HALF as f64 + 1.0 - frac;
            let sinc = if x.abs() < 1e-12 {
                1.0
            } else {
                sin(PI * cutoff * x) / (PI * cutoff * x)
            };
            #[allow(clippy::cast_precision_loss)]
            let window = 0.5 + 0.5 * cos(PI * x / HALF as f64);
            table[phase * taps + tap] = cutoff * sinc * window;
        }
    }
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let n = (signal.len() as f64 / ratio).floor() as usize;
    (0..n)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let at = i as f64 * ratio;
            let whole = at.floor();
            let frac = at - whole;
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss
            )]
            let phase = (frac * PHASES as f64).floor() as usize;
            #[allow(clippy::cast_precision_loss)]
            let blend = frac * PHASES as f64 - phase as f64;
            #[allow(clippy::cast_possible_truncation)]
            let base = whole as i64;
            let mut sum = 0.0;
            for tap in 0..taps {
                #[allow(clippy::cast_possible_wrap)]
                let j = base + tap as i64 - HALF as i64 + 1;
                let Some(x) = usize::try_from(j).ok().and_then(|j| signal.get(j)) else {
                    continue;
                };
                let k0 = table[phase * taps + tap];
                let k1 = table[(phase + 1) * taps + tap];
                sum += x * (k0 + (k1 - k0) * blend);
            }
            sum
        })
        .collect()
}
