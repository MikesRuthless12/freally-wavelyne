//! Loudness and true peak (PRD FR-134), the measures a mix is delivered against: integrated
//! loudness in LUFS as ITU-R BS.1770 defines it — each channel K-weighted (a high shelf and a
//! high-pass), its mean square over 400 ms blocks stepping 100 ms, blocks under −70 LUFS gated
//! out, then those more than 10 LU under the rest — and the true peak, the signal's peak between
//! its samples, from four times oversampling. Off the audio thread only (a print is measured).

use std::f64::consts::PI;

/// A biquad's coefficients, normalised (`a0` = 1).
#[derive(Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
}

impl Biquad {
    /// One sample through the filter, its state (x1, x2, y1, y2) carried in `s`.
    fn step(&self, s: &mut [f64; 4], x: f64) -> f64 {
        let y = self.b[0] * x + self.b[1] * s[0] + self.b[2] * s[1]
            - self.a[0] * s[2]
            - self.a[1] * s[3];
        *s = [x, s[0], y, s[2]];
        y
    }
}

/// The K-weighting's two stages at `rate`: the shelf (about +4 dB above 1.5 kHz) and the
/// high-pass (about 38 Hz), designed at any rate as the standard's 48 kHz pair are.
fn k_weighting(rate: f64) -> [Biquad; 2] {
    // The shelf.
    let (g, q, f0) = (
        3.999_843_853_973_347,
        0.707_175_236_955_419_6,
        1_681.974_450_955_533,
    );
    let k = (PI * f0 / rate).tan();
    let vh = 10f64.powf(g / 20.0);
    let vb = vh.powf(0.499_666_774_154_541_6);
    let a0 = 1.0 + k / q + k * k;
    let shelf = Biquad {
        b: [
            (vh + vb * k / q + k * k) / a0,
            2.0 * (k * k - vh) / a0,
            (vh - vb * k / q + k * k) / a0,
        ],
        a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
    };
    // The high-pass.
    let (q, f0) = (0.500_327_037_323_877_3, 38.135_470_876_024_44);
    let k = (PI * f0 / rate).tan();
    let a0 = 1.0 + k / q + k * k;
    let high_pass = Biquad {
        b: [1.0, -2.0, 1.0],
        a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
    };
    [shelf, high_pass]
}

/// The integrated loudness of `channels` (left and right, or one) at `rate`, in LUFS; `None` for
/// a signal shorter than one block or entirely under the absolute gate.
pub fn integrated(channels: &[&[f32]], rate: u32) -> Option<f64> {
    let rate_f = f64::from(rate);
    // A block is four 100 ms steps.
    let hop = (0.1 * rate_f) as usize;
    let len = channels.iter().map(|c| c.len()).min()?;
    if hop == 0 || len < 4 * hop {
        return None;
    }
    // Each step's energy, K-weighted as it streams and summed over the channels (each weighted
    // 1: left, right, centre).
    let [shelf, high_pass] = k_weighting(rate_f);
    let steps = len / hop;
    let mut energy = vec![0f64; steps];
    for c in channels {
        let (mut s1, mut s2) = ([0.0; 4], [0.0; 4]);
        for (i, &x) in c[..steps * hop].iter().enumerate() {
            let y = high_pass.step(&mut s2, shelf.step(&mut s1, f64::from(x)));
            energy[i / hop] += y * y;
        }
    }
    // Each block's mean square, stepping 100 ms.
    let block = (4 * hop) as f64;
    let powers: Vec<f64> = energy
        .windows(4)
        .map(|w| w.iter().sum::<f64>() / block)
        .collect();
    let lufs = |z: f64| -0.691 + 10.0 * z.log10();
    let absolute: Vec<f64> = powers
        .into_iter()
        .filter(|&z| z > 0.0 && lufs(z) > -70.0)
        .collect();
    if absolute.is_empty() {
        return None;
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let relative = lufs(mean(&absolute)) - 10.0;
    let gated: Vec<f64> = absolute
        .into_iter()
        .filter(|&z| lufs(z) > relative)
        .collect();
    (!gated.is_empty()).then(|| lufs(mean(&gated)))
}

/// The true peak of `channels`, in dBTP: the highest of the samples and of four-times-oversampled
/// values between them (a windowed-sinc interpolator, 12 taps a phase).
pub fn true_peak(channels: &[&[f32]]) -> f64 {
    const TAPS: usize = 12;
    const PHASES: usize = 4;
    let half = TAPS as f64 / 2.0;
    // Each phase's taps: sinc at the phase's offset, under a Hann window.
    let filters: Vec<Vec<f64>> = (0..PHASES)
        .map(|ph| {
            let frac = ph as f64 / PHASES as f64;
            (0..TAPS)
                .map(|k| {
                    let t = k as f64 - half + 1.0 - frac;
                    let sinc = if t.abs() < 1e-12 {
                        1.0
                    } else {
                        (PI * t).sin() / (PI * t)
                    };
                    let w = 0.5 + 0.5 * (PI * t / half).cos();
                    sinc * w.max(0.0)
                })
                .collect()
        })
        .collect();
    let mut peak = 0f64;
    for c in channels {
        for (n, &s) in c.iter().enumerate() {
            peak = peak.max(f64::from(s).abs());
            for f in &filters[1..] {
                let mut v = 0.0;
                for (k, tap) in f.iter().enumerate() {
                    let i = n as isize + k as isize - (TAPS as isize / 2) + 1;
                    if i >= 0 && (i as usize) < c.len() {
                        v += tap * f64::from(c[i as usize]);
                    }
                }
                peak = peak.max(v.abs());
            }
        }
    }
    20.0 * peak.max(1e-12).log10()
}

/// The sample peak of `channels`, in dBFS.
pub fn sample_peak(channels: &[&[f32]]) -> f64 {
    let peak = channels
        .iter()
        .flat_map(|c| c.iter())
        .fold(0f32, |p, s| p.max(s.abs()));
    20.0 * f64::from(peak).max(1e-12).log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f64, db: f64, seconds: f64, rate: u32, phase: f64) -> Vec<f32> {
        let amp = 10f64.powf(db / 20.0);
        (0..(seconds * f64::from(rate)) as usize)
            .map(|n| (amp * (2.0 * PI * freq * n as f64 / f64::from(rate) + phase).sin()) as f32)
            .collect()
    }

    #[test]
    fn a_stereo_sine_at_minus_23_reads_minus_23_lufs() {
        for rate in [44_100, 48_000] {
            let s = sine(1000.0, -23.0, 20.0, rate, 0.0);
            let l = integrated(&[&s, &s], rate).unwrap();
            assert!((l + 23.0).abs() < 0.1, "{rate}: {l}");
        }
    }

    #[test]
    fn silence_is_gated_and_quiet_parts_do_not_drag_the_mean() {
        let rate = 48_000;
        assert_eq!(integrated(&[&vec![0.0; 96_000]], rate), None);
        // Ten seconds at -20 and ten at -50: the quiet half is under the relative gate.
        let mut s = sine(1000.0, -20.0, 10.0, rate, 0.0);
        s.extend(sine(1000.0, -50.0, 10.0, rate, 0.0));
        let l = integrated(&[&s, &s], rate).unwrap();
        assert!((l + 20.0).abs() < 0.2, "{l}");
    }

    #[test]
    fn the_true_peak_finds_what_falls_between_samples() {
        // A quarter-rate sine sampled 45° off its crest: every sample at 0.707, the wave at 1.
        let s = sine(12_000.0, 0.0, 0.5, 48_000, PI / 4.0);
        assert!((sample_peak(&[&s]) + 3.01).abs() < 0.05);
        let tp = true_peak(&[&s]);
        assert!(tp > -0.5 && tp < 0.3, "{tp}");
    }
}
