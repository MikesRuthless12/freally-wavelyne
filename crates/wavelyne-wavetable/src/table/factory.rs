//! ⛔ **The factory tables, made in code** — so the synth plays before TASK-673's library exists.
//!
//! ⛔ *Sounds: MIDI Master's library or code* (THE FLAGSHIP STANDARD, rule 5). Every table here is
//! written as its harmonics from a formula of ours — a ramp's series, a pulse's, a vowel's
//! formants from textbook averages, a synced ramp sampled finely and analysed — never a table of
//! any other product. ⚠ TASK-673 added the library's tables after the first nine (an organ's
//! drawbars, FM at four ratios, folds and drives, resonances, a talking mouth and a choir's
//! vowels, a struck tine, a plucked string's comb, seeded digital spectra …), each written here
//! as a formula; a table added later goes after [`NAMES`]' last entry, never between.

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
    // ⛔ TASK-673's library tables: each a formula of ours, appended — never between.
    "Drawbars",
    "Harmonic Ladder",
    "Hollow Square",
    "Sine Fold",
    "Drive Sweep",
    "FM Unison",
    "FM Octave",
    "FM Twelfth",
    "FM Metal",
    "Resonant Saw",
    "Resonant Pulse",
    "Talk Sweep",
    "Choir Vowels",
    "Grit Sweep",
    "Bit Steps",
    "Glass Partials",
    "Reed",
    "Brass Bloom",
    "Tine",
    "Pluck Comb",
    "Comb Sweep",
    "Digital Spectra",
    "Sub Octaves",
    "Folded Saw",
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

/// How many frames a table made by sampling a shaper has: fewer than a [`SWEEP`], since each is
/// a [`FINE`]-sample analysis, and read between smoothly all the same.
const SHAPED: usize = 16;

/// `SHAPED` frames of a shape defined in time, frame `f`'s by `shape(f / (SHAPED − 1), phase)`.
fn shaped_sweep(fourier: &mut dyn Fourier, shape: impl Fn(f64, f64) -> f64) -> Vec<Harmonics> {
    (0..SHAPED)
        .map(|f| {
            let at = f as f64 / (SHAPED - 1) as f64;
            sampled(fourier, |phase| shape(at, phase))
        })
        .collect()
}

/// A sine at `phase` cycles.
fn sin_at(phase: f64) -> f64 {
    (core::f64::consts::TAU * phase).sin()
}

/// Two-operator FM at `phase`: a carrier moved by a modulator `ratio` times its rate, `index`
/// radians deep.
fn fm(phase: f64, ratio: f64, index: f64) -> f64 {
    (core::f64::consts::TAU * phase + index * sin_at(phase * ratio)).sin()
}

/// A small seeded generator, so a "random" table is the same bytes in every build.
struct Seeded(u64);

impl Seeded {
    /// `0 ..= 1`.
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// ⛔ TASK-673's tables (index 9 on), each from a formula of ours.
fn library_frames(index: usize, fourier: &mut dyn Fourier) -> Vec<Harmonics> {
    use core::f64::consts::PI;
    match index {
        // Drawbars: an organ's footages (8', 4', 2⅔', 2', 1⅗', 1⅓', 1') pulled out in turn.
        9 => {
            let registrations: [[f64; 8]; 8] = [
                [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                [1.0, 0.7, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                [1.0, 0.7, 0.6, 0.0, 0.0, 0.0, 0.0, 0.0],
                [1.0, 0.8, 0.7, 0.6, 0.0, 0.0, 0.0, 0.0],
                [1.0, 0.5, 0.8, 0.0, 0.5, 0.0, 0.0, 0.0],
                [1.0, 0.8, 0.8, 0.8, 0.0, 0.5, 0.0, 0.5],
                [1.0, 1.0, 1.0, 1.0, 0.6, 0.6, 0.0, 0.8],
                [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 1.0],
            ];
            // Harmonic of each footage: 8' = 1, 4' = 2, 2⅔' = 3, 2' = 4, 1⅗' = 5, 1⅓' = 6, —, 1' = 8.
            registrations
                .iter()
                .map(|bars| {
                    Harmonics::sines(|h| {
                        if (1..=8).contains(&h) {
                            bars[h - 1]
                        } else {
                            0.0
                        }
                    })
                })
                .collect()
        }
        // Harmonic Ladder: every harmonic, falling as 1/hᵖ, p from 2.4 (dark) to 0.6 (bright).
        10 => sweep(|at| {
            let power = 2.4 - 1.8 * at;
            Harmonics::sines(|h| 1.0 / (h as f64).powf(power))
        }),
        // Hollow Square: odd harmonics, the third, fifth and seventh hollowed out more and more.
        11 => sweep(|at| {
            Harmonics::sines(|h| {
                if h % 2 == 0 {
                    0.0
                } else if (3..=7).contains(&h) {
                    (1.0 - 0.9 * at) / h as f64
                } else {
                    1.0 / h as f64
                }
            })
        }),
        // Sine Fold: a sine driven into a fold, gently to deeply.
        12 => shaped_sweep(fourier, |at, phase| {
            (PI * 0.5 * (1.0 + 6.0 * at) * sin_at(phase)).sin()
        }),
        // Drive Sweep: a sine driven into a soft clip until it is nearly square.
        13 => shaped_sweep(fourier, |at, phase| {
            let gain = 1.0 + 24.0 * at * at;
            (gain * sin_at(phase)).tanh()
        }),
        // FM at ratios of one, two, three and seven: the index from none to deep.
        14 => shaped_sweep(fourier, |at, phase| fm(phase, 1.0, 6.0 * at)),
        15 => shaped_sweep(fourier, |at, phase| fm(phase, 2.0, 5.0 * at)),
        16 => shaped_sweep(fourier, |at, phase| fm(phase, 3.0, 4.0 * at)),
        17 => shaped_sweep(fourier, |at, phase| fm(phase, 7.0, 3.0 * at)),
        // Resonant Saw: a falling ramp's window over a resonance that climbs, k = 1 … 16.
        18 => shaped_sweep(fourier, |at, phase| {
            let k = 1.0 + 15.0 * at;
            (1.0 - phase) * (core::f64::consts::TAU * k * phase).sin()
        }),
        // Resonant Pulse: a triangle window over a climbing resonance.
        19 => shaped_sweep(fourier, |at, phase| {
            let k = 1.0 + 15.0 * at;
            let window = 1.0 - (2.0 * phase - 1.0).abs();
            window * (core::f64::consts::TAU * k * phase).sin()
        }),
        // Talk Sweep: two sharp formants walking oo → oh → ah → eh → ee, a talking bass's mouth.
        20 => sweep(|at| {
            const PATH: [[f64; 2]; 5] = [
                [300.0, 870.0],
                [570.0, 840.0],
                [730.0, 1_090.0],
                [530.0, 1_840.0],
                [270.0, 2_290.0],
            ];
            let span = at * 4.0;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let first = (span as usize).min(3);
            let mix = span - first as f64;
            let f = |k: usize| PATH[first][k] * (PATH[first + 1][k] / PATH[first][k]).powf(mix);
            let (f1, f2) = (f(0), f(1));
            shaped(80.0, move |hz| {
                0.01 + peak(hz, f1, 50.0) + 0.8 * peak(hz, f2, 70.0)
            })
        }),
        // Choir Vowels: soft, wide formants for many voices at once, with air above them.
        21 => sweep(|at| {
            let v = vowel(at);
            let mut frame = Harmonics::default();
            for h in 1..=HARMONICS {
                let air = 0.004 * (h as f64 / 24.0).min(1.0);
                frame.sin[h - 1] = 0.85 * v.sin[h - 1] + air / (h as f64).sqrt();
            }
            frame
        }),
        // Grit Sweep: a ramp whose third to ninth harmonics are pushed forward, seeded phases.
        22 => {
            let mut seed = Seeded(0x6772_6974);
            let phases: Vec<f64> = (0..16)
                .map(|_| seed.next() * core::f64::consts::TAU)
                .collect();
            sweep(|at| {
                let mut frame = Harmonics::default();
                let Harmonics { sin, cos, .. } = &mut frame;
                for (index, (sin, cos)) in sin.iter_mut().zip(cos.iter_mut()).enumerate() {
                    let h = index + 1;
                    let base = 2.0 / (PI * h as f64);
                    let push = if (3..=9).contains(&h) {
                        1.0 + 3.0 * at
                    } else {
                        1.0
                    };
                    // ⚠ The first fifteen harmonics turn; the rest keep their phase.
                    let turn = phases.get(h).map_or(0.0, |phase| phase * at);
                    *sin = base * push * turn.cos();
                    *cos = base * push * turn.sin();
                }
                frame
            })
        }
        // Bit Steps: a sine read through fewer and fewer levels, 64 down to 3.
        23 => shaped_sweep(fourier, |at, phase| {
            let levels = 64.0 * (3.0_f64 / 64.0).powf(at);
            (sin_at(phase) * levels).round() / levels
        }),
        // Glass Partials: a sine whose sparse upper partials grow, the glass of a struck pane.
        24 => sweep(|at| {
            Harmonics::sines(|h| match h {
                1 => 1.0,
                3 => 0.35 * at,
                5 => 0.5 * at,
                9 => 0.4 * at * at,
                14 => 0.3 * at,
                21 => 0.2 * at * at,
                _ => 0.0,
            })
        }),
        // Reed: odd harmonics strong, even ones creeping in, a formant near a woodwind's.
        25 => sweep(|at| {
            let mut frame = shaped(220.0, |hz| 0.25 + peak(hz, 1_500.0 + 800.0 * at, 700.0));
            for (h, value) in frame.sin.iter_mut().enumerate() {
                // ⚠ Index 1 is the second harmonic: every odd index an even harmonic.
                if h % 2 == 1 {
                    *value *= 0.15 + 0.6 * at;
                }
            }
            frame
        }),
        // Brass Bloom: a ramp under a low pass that opens frame by frame, as a horn's tone grows.
        26 => sweep(|at| {
            let corner = 300.0 * 20.0_f64.powf(at);
            shaped(110.0, move |hz| 1.0 / (1.0 + (hz / corner).powi(3)).sqrt())
        }),
        // Tine: a sine with a struck tine's partials, the bell of an electric piano.
        27 => sweep(|at| {
            Harmonics::sines(|h| match h {
                1 => 1.0,
                2 => 0.15 + 0.2 * at,
                3 => 0.05 * at,
                7 => 0.25 * at,
                14 => 0.18 * at,
                _ => 0.0,
            })
        }),
        // Pluck Comb: a ramp through the comb a string's plucking point makes, the point moving.
        28 => sweep(|at| {
            let point = 0.5 - 0.45 * at;
            Harmonics::sines(|h| {
                let comb = (PI * h as f64 * point).sin().abs();
                2.0 / (PI * h as f64) * comb
            })
        }),
        // Comb Sweep: a ramp with a comb of notches drifting up its harmonics.
        29 => sweep(|at| {
            let spacing = 2.0 + 10.0 * at;
            Harmonics::sines(|h| {
                let notch = 0.5 + 0.5 * (core::f64::consts::TAU * h as f64 / spacing).cos();
                2.0 / (PI * h as f64) * notch
            })
        }),
        // Digital Spectra: each frame its own seeded set of harmonic levels, the step of an early
        // digital synth's table.
        30 => {
            let mut seed = Seeded(0x0064_6967);
            (0..SWEEP)
                .map(|_| {
                    let levels: Vec<f64> = (0..48).map(|_| seed.next()).collect();
                    Harmonics::sines(|h| {
                        if h <= levels.len() {
                            levels[h - 1] * levels[h - 1] / (h as f64).sqrt()
                        } else {
                            0.0
                        }
                    })
                })
                .collect()
        }
        // Sub Octaves: a fundamental with its octaves, then saturated toward a square.
        31 => shaped_sweep(fourier, |at, phase| {
            let pure = sin_at(phase) + 0.5 * sin_at(2.0 * phase) + 0.25 * sin_at(4.0 * phase);
            (pure * (1.0 + 6.0 * at)).tanh()
        }),
        // Folded Saw: a ramp folded back on itself harder and harder.
        32 => shaped_sweep(fourier, |at, phase| {
            let ramp = (2.0 * phase - 1.0) * (1.0 + 4.0 * at);
            (PI * 0.5 * ramp).sin()
        }),
        _ => Vec::new(),
    }
}

/// ⛔ **Factory table `index`'s frames** ([`NAMES`]' order), or none for an index past it.
pub fn frames(index: usize, fourier: &mut dyn Fourier) -> Vec<Harmonics> {
    match index {
        9.. => library_frames(index, fourier),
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
