//! The amp's promises: the same input gives the same bits (after a reset
//! too); silence stays exact silence and no sample is ever subnormal; no DC;
//! no aliasing; never a NaN, an infinity or a sample past full scale; the two
//! voices sound different; the reference pluck comes out at its own level; and
//! a block costs a small fraction of its own duration.
//!
//! The measured numbers are printed (`cargo test -p wavelyne-amp --
//! --nocapture`).

use std::f64::consts::PI;
use std::time::Instant;

use wavelyne_amp::{Amp, Voice};

const VOICES: [Voice; 2] = [Voice::Crunch, Voice::HighGain];
const BLOCK: usize = 512;

/// `input` through `amp`, in host blocks of `block` (both sides fed the same
/// signal); the left side out.
fn render_blocks(amp: &mut Amp, input: &[f32], block: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(input.len());
    let mut left = vec![0.0; block];
    let mut right = vec![0.0; block];
    for piece in input.chunks(block) {
        let n = piece.len();
        left[..n].copy_from_slice(piece);
        right[..n].copy_from_slice(piece);
        amp.process(&mut left[..n], &mut right[..n]);
        assert!(
            same_bits(&left[..n], &right[..n]),
            "the amp's mono output on both sides"
        );
        out.extend_from_slice(&left[..n]);
    }
    out
}

/// Bit for bit the same (as `==` is not, for a NaN or a signed zero).
fn same_bits(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
}

fn render(voice: Voice, rate: f32, input: &[f32]) -> Vec<f32> {
    render_blocks(&mut Amp::new(voice, rate, BLOCK), input, BLOCK)
}

fn sine(rate: f64, hz: f64, peak: f64, seconds: f64) -> Vec<f32> {
    let n = (rate * seconds) as usize;
    (0..n)
        .map(|i| (peak * (2.0 * PI * hz * i as f64 / rate).sin()) as f32)
        .collect()
}

/// The reference input: a decaying 110 Hz sawtooth-like pluck, its higher
/// partials dying faster, two seconds long, at −12 dBFS peak.
fn pluck(rate: f64) -> Vec<f32> {
    let n = (rate * 2.0) as usize;
    let raw: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / rate;
            (1..=40)
                .filter(|&k| f64::from(k) * 110.0 < 0.45 * rate)
                .map(|k| {
                    let k = f64::from(k);
                    (2.0 * PI * k * 110.0 * t).sin() / k * (-t * (1.2 + 0.35 * k)).exp()
                })
                .sum()
        })
        .collect();
    let peak = raw.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    raw.iter().map(|x| (x * 0.25 / peak) as f32).collect()
}

/// A seeded xorshift's uniform noise in ±1.
fn noise(n: usize) -> Vec<f32> {
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    (0..n)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            ((state >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0) as f32
        })
        .collect()
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|&v| f64::from(v) * f64::from(v)).sum::<f64>() / x.len() as f64).sqrt()
}

fn decibels(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

/// The energy of DFT bin `k` of `x` (Goertzel), as the time-domain energy of
/// the sinusoid it holds.
fn bin_energy(x: &[f64], k: usize) -> f64 {
    let n = x.len();
    if k == 0 {
        let sum: f64 = x.iter().sum();
        return sum * sum / n as f64;
    }
    let coefficient = 2.0 * (2.0 * PI * k as f64 / n as f64).cos();
    let (mut s1, mut s2) = (0.0, 0.0);
    for &v in x {
        let s = v + coefficient * s1 - s2;
        s2 = s1;
        s1 = s;
    }
    let power = s1 * s1 + s2 * s2 - coefficient * s1 * s2;
    if 2 * k == n {
        power / n as f64
    } else {
        2.0 * power / n as f64
    }
}

/// A steady stretch of the output: one second in (every envelope settled),
/// `rate / 10` samples long — 10 Hz bins, so any multiple of 10 Hz (an input,
/// its harmonics and their aliases alike) sits exactly on a bin.
fn steady(out: &[f32], rate: f64) -> Vec<f64> {
    let start = rate as usize;
    let n = (rate / 10.0) as usize;
    out[start..start + n]
        .iter()
        .map(|&v| f64::from(v))
        .collect()
}

/// How far under the whole the energy off the harmonics of `hz` is, dB:
/// everything that is not DC or a multiple of the input — aliases folded back.
fn off_harmonic_db(out: &[f32], rate: f64, hz: f64) -> f64 {
    let window = steady(out, rate);
    let total: f64 = window.iter().map(|v| v * v).sum();
    let step = (hz / 10.0).round() as usize;
    let half = window.len() / 2;
    let harmonic: f64 = (0..=half)
        .step_by(step)
        .map(|k| bin_energy(&window, k))
        .sum();
    10.0 * ((total - harmonic).max(1e-300) / total).log10()
}

/// The energy in the harmonics past the first over the first's, dB.
fn distortion_db(out: &[f32], rate: f64, hz: f64) -> f64 {
    let window = steady(out, rate);
    let step = (hz / 10.0).round() as usize;
    let half = window.len() / 2;
    let fundamental = bin_energy(&window, step);
    let overtones: f64 = (2 * step..=half)
        .step_by(step)
        .map(|k| bin_energy(&window, k))
        .sum();
    10.0 * (overtones / fundamental).log10()
}

#[test]
fn the_same_input_gives_the_same_bits_and_after_a_reset_too() {
    let mut input = pluck(48_000.0);
    input.extend(noise(24_000).iter().map(|x| x * 0.3));
    for voice in VOICES {
        let first = render(voice, 48_000.0, &input);
        let second = render(voice, 48_000.0, &input);
        assert!(same_bits(&first, &second), "{voice:?}: two amps");

        let mut amp = Amp::new(voice, 48_000.0, BLOCK);
        let once = render_blocks(&mut amp, &input, BLOCK);
        amp.reset();
        let again = render_blocks(&mut amp, &input, BLOCK);
        assert!(same_bits(&once, &again), "{voice:?}: after a reset");
        assert!(same_bits(&first, &once), "{voice:?}: one amp, as new");

        // Any block length — longer than `max_block`, odd, one sample —
        // gives the same bits as the host's blocks.
        for (max_block, block) in [(64, 1000), (512, 1), (100, 333), (4096, 4096)] {
            let mut amp = Amp::new(voice, 48_000.0, max_block);
            let other = render_blocks(&mut amp, &input, block);
            assert!(
                same_bits(&first, &other),
                "{voice:?}: max_block {max_block}, blocks of {block}"
            );
        }
    }
}

#[test]
fn the_f64_path_is_the_f32_path_without_the_rounding() {
    // ⛔ TASK-379: Wavelyne's render graph carries `f64`, and the amp computes
    // in `f64` inside, so the device hands it `f64` rather than narrowing every
    // sample to `f32` and back. ⚠ The two paths are one amp: the `f64` output,
    // rounded, is the `f32` output bit for bit — and here in blocks of 333
    // against the `f32` path's 512, which the amp promises makes no difference.
    let mut input = pluck(48_000.0);
    input.extend(noise(24_000).iter().map(|x| x * 0.3));
    for voice in VOICES {
        let narrow = render(voice, 48_000.0, &input);
        let mut amp = Amp::new(voice, 48_000.0, BLOCK);
        let mut wide = Vec::with_capacity(input.len());
        let (mut left, mut right) = (vec![0.0_f64; 333], vec![0.0_f64; 333]);
        for piece in input.chunks(333) {
            let n = piece.len();
            for (slot, &x) in left.iter_mut().zip(piece) {
                *slot = f64::from(x);
            }
            right[..n].copy_from_slice(&left[..n]);
            amp.process_f64(&mut left[..n], &mut right[..n]);
            assert!(
                left[..n]
                    .iter()
                    .zip(&right[..n])
                    .all(|(a, b)| a.to_bits() == b.to_bits()),
                "{voice:?}: the amp's mono output on both sides"
            );
            wide.extend_from_slice(&left[..n]);
        }
        let rounded: Vec<f32> = wide.iter().map(|&y| y as f32).collect();
        assert!(
            same_bits(&narrow, &rounded),
            "{voice:?}: the f64 path, rounded, is not the f32 path"
        );
    }
}

#[test]
fn silence_stays_exact_silence_and_nothing_is_ever_subnormal() {
    for voice in VOICES {
        let out = render(voice, 48_000.0, &vec![0.0; 48_000]);
        assert!(
            out.iter().all(|&x| x == 0.0),
            "{voice:?}: silence in, silence out"
        );

        // A loud second, then four of silence: the tail dies to exact zero,
        // and never through the subnormal numbers.
        let mut input = pluck(48_000.0);
        input.truncate(48_000);
        input.extend(std::iter::repeat_n(0.0, 4 * 48_000));
        let out = render(voice, 48_000.0, &input);
        let subnormal = out.iter().filter(|x| x.is_subnormal()).count();
        assert_eq!(subnormal, 0, "{voice:?}: subnormal samples");
        let tail = &out[out.len() - 48_000..];
        assert!(
            tail.iter().all(|&x| x == 0.0),
            "{voice:?}: the last second of silence is exact zero"
        );
    }
}

#[test]
fn a_sine_comes_out_with_no_dc() {
    for voice in VOICES {
        for hz in [110.0, 440.0, 2000.0] {
            let out = render(voice, 48_000.0, &sine(48_000.0, hz, 0.25, 2.0));
            let window = steady(&out, 48_000.0);
            let mean = window.iter().sum::<f64>() / window.len() as f64;
            let rms = (window.iter().map(|v| v * v).sum::<f64>() / window.len() as f64).sqrt();
            println!("{voice:?} {hz} Hz: mean / RMS {:.2e}", mean.abs() / rms);
            assert!(mean.abs() < 1e-3 * rms, "{voice:?} {hz} Hz: DC {mean}");
        }
    }
}

#[test]
fn no_alias_folds_back() {
    // 3 kHz and 6.5 kHz, as asked; 3 kHz is a 128th of the oversampled rate
    // at 48 kHz, so every alias of its harmonics lands on another harmonic
    // where this measure cannot see it, and 3.1 kHz beside it can. Then a
    // stepped sweep, 110 Hz to 5.9 kHz in quarter octaves, each a multiple of
    // 10 Hz so every alias sits on a bin of its own. At the reference level
    // (−12 dBFS) no alias may come within 80 dB of the whole (the roadmap's
    // TASK-374); at full scale, within 60.
    let mut frequencies = vec![3000.0, 3100.0, 6500.0];
    frequencies.extend((0..24).map(|i| (11.0 * 2f64.powf(f64::from(i) / 4.0)).round() * 10.0));
    for voice in VOICES {
        let mut worst = [(0.0, f64::NEG_INFINITY); 2];
        for &hz in &frequencies {
            for (rate, peak, limit, at) in [
                (48_000.0, 0.25, -80.0, 0),
                (44_100.0, 0.25, -80.0, 0),
                (48_000.0, 1.0, -60.0, 1),
            ] {
                let out = render(voice, rate as f32, &sine(rate, hz, peak, 1.2));
                let alias = off_harmonic_db(&out, rate, hz);
                if alias > worst[at].1 {
                    worst[at] = (hz, alias);
                }
                assert!(
                    alias < limit,
                    "{voice:?} {hz} Hz at {rate} Hz, peak {peak}: aliases {alias:.1} dB"
                );
            }
        }
        println!(
            "{voice:?}: aliases at worst {:.1} dB ({} Hz) at -12 dBFS, {:.1} dB ({} Hz) at full scale",
            worst[0].1, worst[0].0, worst[1].1, worst[1].0
        );
    }
}

#[test]
fn noise_and_a_full_scale_square_stay_finite_and_under_full_scale() {
    let square: Vec<f32> = (0..96_000)
        .map(|i| if (i / 200) % 2 == 0 { 1.0 } else { -1.0 })
        .collect();
    let fast: Vec<f32> = (0..96_000)
        .map(|i| if (i / 3) % 2 == 0 { 1.0 } else { -1.0 })
        .collect();
    for voice in VOICES {
        for (name, input) in [
            ("noise", noise(96_000)),
            ("square", square.clone()),
            ("fast square", fast.clone()),
        ] {
            for rate in [44_100.0, 48_000.0, 96_000.0] {
                let out = render(voice, rate, &input);
                let peak = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
                assert!(
                    out.iter().all(|x| x.is_finite()),
                    "{voice:?} {name}: not finite"
                );
                assert!(peak <= 1.0, "{voice:?} {name} at {rate}: peak {peak}");
                println!("{voice:?} {name} at {rate} Hz: peak {peak:.4}");
            }
        }
    }
}

#[test]
fn high_gain_has_more_harmonics_than_crunch() {
    // At a held note's level (−30 dBFS), where the crunch is still half
    // clean and the high gain long saturated. (Hit hard, both are near a
    // square, and this measure of it stops growing.)
    for hz in [110.0, 220.0, 440.0] {
        let input = sine(48_000.0, hz, 0.03, 1.2);
        let crunch = distortion_db(&render(Voice::Crunch, 48_000.0, &input), 48_000.0, hz);
        let high = distortion_db(&render(Voice::HighGain, 48_000.0, &input), 48_000.0, hz);
        println!(
            "{hz} Hz at -30 dBFS: harmonics over the fundamental, Crunch {crunch:.1} dB, HighGain {high:.1} dB"
        );
        assert!(
            high > crunch + 6.0,
            "{hz} Hz: HighGain {high:.1} dB, Crunch {crunch:.1} dB"
        );
    }
}

#[test]
fn the_reference_pluck_comes_out_at_its_own_level() {
    for voice in VOICES {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            let input = pluck(rate);
            let out = render(voice, rate as f32, &input);
            let change = decibels(rms(&out) / rms(&input));
            println!("{voice:?} at {rate} Hz: the pluck's RMS {change:+.2} dB");
            assert!(change.abs() <= 3.0, "{voice:?} at {rate}: {change:+.2} dB");
        }
    }
}

#[test]
fn a_block_costs_a_small_fraction_of_its_duration() {
    // Printed, never asserted: a debug build or a busy machine is no failure.
    let input = noise(BLOCK);
    for voice in VOICES {
        let mut amp = Amp::new(voice, 48_000.0, BLOCK);
        let mut left = input.clone();
        let mut right = input.clone();
        for _ in 0..200 {
            left.copy_from_slice(&input);
            right.copy_from_slice(&input);
            amp.process(&mut left, &mut right);
        }
        let blocks = 2000;
        let start = Instant::now();
        for _ in 0..blocks {
            left.copy_from_slice(&input);
            right.copy_from_slice(&input);
            amp.process(&mut left, &mut right);
        }
        let each = start.elapsed().as_secs_f64() / f64::from(blocks);
        println!(
            "{voice:?}: one {BLOCK}-sample stereo block at 48 kHz in {:.1} µs ({:.2}% of its {:.2} ms)",
            each * 1e6,
            each / (BLOCK as f64 / 48_000.0) * 100.0,
            BLOCK as f64 / 48.0
        );
    }
}
