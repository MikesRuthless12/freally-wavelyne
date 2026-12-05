//! ⛔⛔ **Anti-aliasing by differentiated polynomial waveforms, never by a correction pulse** (the
//! legal register's patents row, 2026-12-05).
//!
//! A naive saw, square or pulse jumps, and its harmonics run past Nyquist and fold back. The
//! voices here used to fix that with PolyBLEP: a small polynomial pulse, placed by the jump's
//! fractional phase, summed onto the samples either side of it. A live patent claims exactly that
//! step (Korg's US 7,589,272 B2: *summing … with a set of digital samples of an alias reducing
//! pulse, based on the phase of the discontinuity and having essentially no DC bias*, active
//! until 2028-07-04), and the owner's rule for a live patent is to replace the technique, not to
//! argue it.
//!
//! ▶ **What replaces it: DPW, the differentiated polynomial waveform** (published in the audio signal-processing
//! literature, 2005–2010; the patent search of 2026-12-05 found nothing claiming it). Every
//! shape here is a sum of periodic Bernoulli polynomials (a saw is `2·B₁(p)`), so its second
//! antiderivative over the phase is exact and continuous (`B₃(p) / 3`). Its second difference
//! across three successive samples, divided by the phase step squared, is the naive waveform
//! averaged by two one-sample boxes: a triangle over ±1 sample, the very frequency response the
//! two-point PolyBLEP had, one sample later. Nothing here finds a discontinuity, knows where one
//! is, or adds anything to the waveform: it differentiates a polynomial of the whole phase.
//!
//! ⚠ **Stateless and in `f64`.** The step is constant within a few samples, so the earlier phases
//! are `p − s` and `p − 2s`, and nothing is kept between calls; the arithmetic is double
//! precision because a second difference of small numbers is where `f32` loses its digits.

/// The periodic Bernoulli polynomial `B₃` of the phase (`0..1`).
#[inline]
fn b3(x: f64) -> f64 {
    let x = x.rem_euclid(1.0);
    x * x * x - 1.5 * x * x + 0.5 * x
}

/// The second difference of `f` at phases `p`, `p − s`, `p − 2s`, over `s²`.
#[inline]
fn second_difference(f: impl Fn(f64) -> f64, p: f64, s: f64) -> f64 {
    (f(p) - 2.0 * f(p - s) + f(p - 2.0 * s)) / (s * s)
}

/// The phase step under which the waveform is drawn as it is (a note this low has nothing that
/// can fold back, and the second difference would be all rounding).
const NAIVE_BELOW: f64 = 1.0e-5;

/// A band-limited saw, `−1..1`, rising: `phase` and its step `dt` per sample.
#[inline]
pub fn saw(phase: f32, dt: f32) -> f32 {
    let (p, s) = (f64::from(phase), f64::from(dt));
    if s < NAIVE_BELOW {
        return 2.0 * phase - 1.0;
    }
    // ∬ 2·B₁ = B₃ / 3.
    #[allow(clippy::cast_possible_truncation)]
    let out = second_difference(|x| b3(x) / 3.0, p, s) as f32;
    out
}

/// A band-limited pulse, `+1` for the first `width` of the cycle and `−1` after it.
#[inline]
pub fn pulse(phase: f32, dt: f32, width: f32) -> f32 {
    let (p, s, w) = (
        f64::from(phase),
        f64::from(dt),
        f64::from(width.clamp(0.0, 1.0)),
    );
    if s < NAIVE_BELOW {
        return if phase < width { 1.0 } else { -1.0 };
    }
    // pulse = 2·B₁(p + 1 − w) − 2·B₁(p) + (2w − 1); the constant passes a difference unchanged.
    #[allow(clippy::cast_possible_truncation)]
    let out =
        (second_difference(|x| (b3(x + 1.0 - w) - b3(x)) / 3.0, p, s) + (2.0 * w - 1.0)) as f32;
    out
}

/// A band-limited square: a pulse half a cycle wide.
#[inline]
pub fn square(phase: f32, dt: f32) -> f32 {
    pulse(phase, dt, 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fft::magnitude_spectrum;

    const SR: f32 = 48_000.0;
    const N: usize = 1 << 15;

    /// Energy between `lo` and `hi` Hz.
    fn band(x: &[f32], lo: f32, hi: f32) -> f32 {
        let mag = magnitude_spectrum(x);
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let (a, b) = ((lo / SR * N as f32) as usize, (hi / SR * N as f32) as usize);
        mag[a..b.min(mag.len())].iter().map(|m| m * m).sum()
    }

    fn render(f: f32, wave: impl Fn(f32, f32) -> f32) -> Vec<f32> {
        let dt = f / SR;
        let mut phase = 0.0f32;
        (0..N)
            .map(|_| {
                let v = wave(phase, dt);
                phase = (phase + dt) % 1.0;
                v
            })
            .collect()
    }

    #[test]
    fn the_foldover_falls_and_the_tone_stays() {
        // A 3.7 kHz saw has nothing of its own between its first two harmonics; a naive one has
        // its 11th harmonic folded to 7.3 kHz and more there.
        let f = 3_700.0;
        let naive = render(f, |p, _| 2.0 * p - 1.0);
        let dpw = render(f, saw);
        let (fold_naive, fold_dpw) = (band(&naive, f * 1.1, f * 1.9), band(&dpw, f * 1.1, f * 1.9));
        assert!(
            fold_dpw < fold_naive * 0.1,
            "{fold_dpw} against naive {fold_naive}"
        );
        let (tone_naive, tone_dpw) = (band(&naive, f * 0.9, f * 1.1), band(&dpw, f * 0.9, f * 1.1));
        assert!(
            tone_dpw > tone_naive * 0.7,
            "the tone fell: {tone_dpw} against {tone_naive}"
        );
    }

    #[test]
    fn each_shape_is_itself_away_from_its_edges() {
        // Mid-ramp, mid-plateau: the triangle over ±1 sample changes nothing where the waveform
        // is straight, one sample late.
        let s = 0.001_f32;
        assert!((saw(0.5, s) - (2.0 * (0.5 - s) - 1.0)).abs() < 1e-4);
        assert!((square(0.25, s) - 1.0).abs() < 1e-4);
        assert!((square(0.75, s) + 1.0).abs() < 1e-4);
        assert!((pulse(0.1, s, 0.3) - 1.0).abs() < 1e-4);
        assert!((pulse(0.6, s, 0.3) + 1.0).abs() < 1e-4);
    }

    #[test]
    fn a_very_low_note_is_drawn_as_it_is() {
        assert_eq!(saw(0.25, 1e-6), -0.5);
        assert_eq!(square(0.25, 1e-6), 1.0);
    }
}
