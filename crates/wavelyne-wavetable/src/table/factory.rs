//! ⛔ **The factory tables, made in code** — so the synth plays before TASK-673's library exists.
//!
//! ⛔ *Sounds: MIDI Master's library or code* (THE FLAGSHIP STANDARD, rule 5). Every table here is
//! written as its harmonics from a formula of ours — a ramp's series, a pulse's, a vowel's
//! formants from textbook averages, a synced ramp sampled finely and analysed — never a table of
//! any other product. ⚠ TASK-673 adds the full library after [`NAMES`]' last entry, never between.

use super::build::{analyse, build, Fourier, Harmonics, Normalise, HARMONICS};
use super::Wavetable;

/// ⛔ The factory tables, in the order the table selector lists them after "From File".
pub const NAMES: &[&str] = &[
    "Saw",
    "Basic Shapes",
    "Square",
    "Pulse Sweep",
    "Vowel Sweep",
    "Formant Sweep",
    "Additive Morph",
    "Sync Sweep",
    "Odd Harmonics",
];

/// ⛔ The sub oscillator's shapes, one frame each, in `params::osc::SUB_SHAPES`' order.
pub const SUB_SHAPES: usize = 6;

/// How many frames a sweep has. ⚠ Read between smoothly, so 32 is a continuous sweep.
const SWEEP: usize = 32;

/// The length a shape defined in time is sampled at before it is analysed: sixteen times a
/// frame, so its first 1,024 harmonics are measured with almost nothing folded onto them.
const FINE: usize = 32_768;

/// A rising ramp: `x(θ) = 2θ − 1`.
fn saw() -> Harmonics {
    Harmonics::sines(|h| -2.0 / (core::f64::consts::PI * h as f64))
}

/// A sine.
fn sine() -> Harmonics {
    Harmonics::sines(|h| if h == 1 { 1.0 } else { 0.0 })
}

/// A triangle.
fn triangle() -> Harmonics {
    Harmonics::sines(|h| {
        if h % 2 == 0 {
            0.0
        } else {
            let sign = if (h / 2) % 2 == 0 { 1.0 } else { -1.0 };
            sign * 8.0 / (core::f64::consts::PI * core::f64::consts::PI * (h * h) as f64)
        }
    })
}

/// A square.
fn square() -> Harmonics {
    Harmonics::sines(|h| {
        if h % 2 == 0 {
            0.0
        } else {
            4.0 / (core::f64::consts::PI * h as f64)
        }
    })
}

/// A pulse high for `duty` of the cycle, zero-mean.
fn pulse(duty: f64) -> Harmonics {
    let mut frame = Harmonics::default();
    for h in 1..=HARMONICS {
        let angle = core::f64::consts::TAU * h as f64 * duty;
        let scale = 2.0 / (core::f64::consts::PI * h as f64);
        frame.cos[h - 1] = scale * angle.sin();
        frame.sin[h - 1] = scale * (1.0 - angle.cos());
    }
    frame
}

/// A ramp's harmonics shaped by `gain` at each harmonic's frequency, for a note at `reference`
/// hertz.
fn shaped(reference: f64, gain: impl Fn(f64) -> f64) -> Harmonics {
    Harmonics::sines(|h| -2.0 / (core::f64::consts::PI * h as f64) * gain(h as f64 * reference))
}

/// A resonance of `width` hertz at `centre`, one at its peak.
fn peak(frequency: f64, centre: f64, width: f64) -> f64 {
    let off = (frequency - centre) / width;
    1.0 / off.mul_add(off, 1.0)
}

/// Five vowels' first three formants, in hertz — textbook averages for an adult voice.
const VOWELS: [[f64; 3]; 5] = [
    [730.0, 1_090.0, 2_440.0],
    [530.0, 1_840.0, 2_480.0],
    [270.0, 2_290.0, 3_010.0],
    [570.0, 840.0, 2_410.0],
    [300.0, 870.0, 2_240.0],
];

/// A vowel `at` of the way through [`VOWELS`].
fn vowel(at: f64) -> Harmonics {
    let span = at.clamp(0.0, 1.0) * (VOWELS.len() - 1) as f64;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let first = (span as usize).min(VOWELS.len() - 2);
    let mix = span - first as f64;
    let formant = |k: usize| {
        let (a, b) = (VOWELS[first][k], VOWELS[first + 1][k]);
        a * (b / a).powf(mix)
    };
    let (f1, f2, f3) = (formant(0), formant(1), formant(2));
    shaped(130.0, move |f| {
        0.02 + peak(f, f1, 80.0) + 0.6 * peak(f, f2, 100.0) + 0.3 * peak(f, f3, 120.0)
    })
}

/// A sampled shape analysed into its harmonics.
fn sampled(fourier: &mut dyn Fourier, shape: impl Fn(f64) -> f64) -> Harmonics {
    let samples: Vec<f64> = (0..FINE).map(|n| shape(n as f64 / FINE as f64)).collect();
    let mut frame = analyse(&samples, fourier);
    frame.dc = 0.0;
    frame
}

/// `SWEEP` frames, frame `f` made by `make(f / (SWEEP − 1))`.
fn sweep(make: impl FnMut(f64) -> Harmonics) -> Vec<Harmonics> {
    (0..SWEEP)
        .map(|f| f as f64 / (SWEEP - 1) as f64)
        .map(make)
        .collect()
}

/// ⛔ **Factory table `index`'s frames** ([`NAMES`]' order), or none for an index past it.
pub fn frames(index: usize, fourier: &mut dyn Fourier) -> Vec<Harmonics> {
    match index {
        0 => vec![saw()],
        1 => vec![sine(), triangle(), saw(), square()],
        2 => vec![square()],
        3 => sweep(|at| pulse(0.5 * 0.04_f64.powf(at))),
        4 => sweep(vowel),
        5 => sweep(|at| {
            let centre = 200.0 * 30.0_f64.powf(at);
            shaped(110.0, move |f| 0.03 + peak(f, centre, centre / 6.0))
        }),
        6 => sweep(|at| {
            let reach = 64.0_f64.powf(at);
            Harmonics::sines(|h| {
                let weight = (reach - h as f64 + 1.0).clamp(0.0, 1.0);
                weight / h as f64
            })
        }),
        7 => (0..SWEEP)
            .map(|f| {
                let ratio = 1.0 + 7.0 * f as f64 / (SWEEP - 1) as f64;
                sampled(fourier, |phase| 2.0 * (phase * ratio).fract() - 1.0)
            })
            .collect(),
        8 => sweep(|at| {
            Harmonics::sines(|h| {
                if h == 1 {
                    1.0
                } else if h % 2 == 1 {
                    at / h as f64
                } else {
                    0.0
                }
            })
        }),
        _ => Vec::new(),
    }
}

/// ⛔ **Factory table `index`, built** — every frame levelled to one. `None` past the list.
pub fn make(index: usize, fourier: &mut dyn Fourier) -> Option<Wavetable> {
    let frames = frames(index, fourier);
    (!frames.is_empty()).then(|| build(&frames, Normalise::PerFrame, fourier))
}

/// ⛔ **The sub oscillator's table**: its [`SUB_SHAPES`] shapes, one frame each.
pub fn sub_shapes(fourier: &mut dyn Fourier) -> Wavetable {
    let rounded = sampled(fourier, |phase| {
        (3.0 * (core::f64::consts::TAU * phase).sin()).tanh()
    });
    let frames = vec![sine(), rounded, triangle(), saw(), square(), pulse(0.25)];
    build(&frames, Normalise::PerFrame, fourier)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TestFourier;

    #[test]
    fn every_factory_table_builds_and_is_levelled() {
        for (index, name) in NAMES.iter().enumerate() {
            let table = make(index, &mut TestFourier).expect("a table");
            assert!(table.frames() >= 1);
            for frame in 0..table.frames() {
                assert!(
                    (table.peak(frame) - 1.0).abs() < 1e-5,
                    "{name} frame {frame}"
                );
            }
        }
        assert!(make(NAMES.len(), &mut TestFourier).is_none());
        assert_eq!(sub_shapes(&mut TestFourier).frames(), SUB_SHAPES);
    }

    #[test]
    fn the_saw_is_a_rising_ramp() {
        let ramp = saw();
        for step in 1..20 {
            let phase = f64::from(step) / 20.0;
            assert!(
                (ramp.at(phase) - (2.0 * phase - 1.0)).abs() < 0.02,
                "{phase}"
            );
        }
    }

    #[test]
    fn a_pulse_spends_its_duty_high() {
        let narrow = pulse(0.25);
        assert!(narrow.at(0.1) > narrow.at(0.6) + 1.5);
    }
}
