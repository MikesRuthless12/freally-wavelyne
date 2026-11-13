//! ⛔ **Processing one frame or the whole table** (TASK-663): each a pure function of the frames
//! it is given. [`apply`] runs a [`Process`] on what a [`Target`] names; [`with_other`] runs one
//! that reads a second table (another oscillator's).
//!
//! ▶ A process keeps whether each frame is a keyframe, except those that change how many frames
//! there are ([`Process::HalveFrames`], [`Process::DoubleFrames`], [`Process::PulseWidth`]), whose
//! new frames are all keyframes.

use super::morph::{between, Morph};
use super::spectrum::{analyse, synthesise, wrap, Bins, PARTIALS};
use super::{EditError, Frames, Target};
use crate::table::build::Fourier;
use crate::table::{FRAME, MAX_FRAMES};

/// ⛔ The most a blur reaches either side.
pub const MAX_BLUR: usize = 64;

/// ⛔ **What a process does.** ⛔ Append only: a menu stores the order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Process {
    /// Each frame to a peak of full scale.
    NormaliseEach,
    /// The frames together to a peak of full scale, their balance kept.
    NormaliseTogether,
    /// Each frame's mean taken out.
    RemoveDc,
    /// Each frame backwards in time.
    Reverse,
    /// Each frame upside down.
    Invert,
    /// Each frame turned to start where it rises through zero.
    ZeroCrossing,
    /// Each frame faded in from silence and out to it, over `width` of the cycle at each end.
    FadeEdges {
        /// The share of the cycle each fade takes (`0 < width ≤ 0.5`).
        width: f64,
    },
    /// The jump where the cycle wraps shared out over both ends, so it loops without a click.
    SmoothWrap {
        /// The share of the cycle at each end the correction spreads over (`0 < width ≤ 0.5`).
        width: f64,
    },
    /// Every harmonic above `keep` taken out (a brick wall).
    LowPass {
        /// The highest harmonic kept (1 ..= [`PARTIALS`]).
        keep: usize,
    },
    /// Each sample held for `factor` samples (a lower sample rate inside the cycle).
    ReduceRate {
        /// How many samples each is held for (1 ..= 256).
        factor: usize,
    },
    /// The fundamental taken out.
    RemoveFundamental,
    /// Every harmonic under `harmonic` taken out.
    RemoveBelow {
        /// The lowest harmonic kept (2 ..= [`PARTIALS`]).
        harmonic: usize,
    },
    /// The phases of every harmonic under `harmonic` set to zero, magnitudes kept.
    ZeroPhasesBelow {
        /// The lowest harmonic whose phase is kept (2 ..= [`PARTIALS`] + 1).
        harmonic: usize,
    },
    /// Every other frame kept (half as many).
    HalveFrames,
    /// A crossfaded frame put between every two (twice as many, less one).
    DoubleFrames,
    /// The frame turned into a pulse-width table: itself less a copy of itself shifted by a
    /// width that narrows from half the cycle, over `frames` frames.
    PulseWidth {
        /// How many frames (2 ..= [`MAX_FRAMES`]).
        frames: usize,
    },
    /// Frame `from`'s magnitudes given to every frame named, each keeping its phases.
    CopySpectrum {
        /// The frame copied.
        from: usize,
    },
    /// Frame `from`'s phases given to every frame named, each keeping its magnitudes.
    CopyPhases {
        /// The frame copied.
        from: usize,
    },
    /// Each frame's magnitudes averaged over `radius` harmonics either side.
    BlurPartials {
        /// How far (1 ..= [`MAX_BLUR`]).
        radius: usize,
    },
    /// Each frame's magnitudes averaged with `radius` frames either side.
    BlurFrames {
        /// How far (1 ..= [`MAX_BLUR`]).
        radius: usize,
    },
    /// Each frame's phases averaged over `radius` harmonics either side (round the circle).
    BlurPhases {
        /// How far (1 ..= [`MAX_BLUR`]).
        radius: usize,
    },
    /// Each frame's phases averaged with `radius` frames either side (round the circle).
    BlurPhaseFrames {
        /// How far (1 ..= [`MAX_BLUR`]).
        radius: usize,
    },
}

/// ⛔ A process that reads a second table ([`with_other`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WithOther {
    /// Each frame takes the other table's magnitudes (the frame at the same place), keeping its
    /// own phases.
    TakeSpectrum,
    /// The other table's magnitudes subtracted from each frame's (never below zero).
    SubtractSpectrum,
}

/// Each frame `range` names, as numbers.
fn frames_of(
    frames: &Frames,
    range: core::ops::Range<usize>,
) -> Result<Vec<(usize, Vec<f64>)>, EditError> {
    range
        .map(|index| {
            frames
                .frame_f64(index)
                .map(|values| (index, values))
                .ok_or(EditError::NoSuchFrame)
        })
        .collect()
}

/// Write frames back, keeping whether each is a keyframe.
fn put_all(frames: &mut Frames, made: Vec<(usize, Vec<f64>)>) -> Result<(), EditError> {
    for (index, values) in made {
        frames.put(index, &values)?;
    }
    Ok(())
}

/// Check a width.
fn width_of(width: f64) -> Result<usize, EditError> {
    if !width.is_finite() {
        return Err(EditError::NotANumber);
    }
    if width <= 0.0 || width > 0.5 {
        return Err(EditError::OutOfRange);
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let samples = ((width * FRAME as f64).round() as usize).clamp(1, FRAME / 2);
    Ok(samples)
}

/// A raised-cosine rise over `0 ..= 1`.
fn rise(u: f64) -> f64 {
    0.5 - 0.5 * (core::f64::consts::PI * u.clamp(0.0, 1.0)).cos()
}

/// Check a radius.
fn radius_of(radius: usize) -> Result<usize, EditError> {
    if radius == 0 || radius > MAX_BLUR {
        Err(EditError::OutOfRange)
    } else {
        Ok(radius)
    }
}

/// ⛔⛔ **Run a process** on the frames `target` names.
///
/// # Errors
///
/// [`EditError::NoSuchFrame`], [`EditError::OutOfRange`] or [`EditError::NotANumber`] for an
/// amount outside the process's own range (each says it), [`EditError::Full`] for a table that
/// would grow past [`MAX_FRAMES`]. Nothing is changed when it is refused.
#[allow(clippy::too_many_lines)]
pub fn apply(
    frames: &mut Frames,
    process: Process,
    target: Target,
    fourier: &mut dyn Fourier,
) -> Result<(), EditError> {
    let range = target.range(frames.count())?;
    match process {
        Process::NormaliseEach | Process::RemoveDc | Process::Reverse | Process::Invert => {
            let mut made = frames_of(frames, range)?;
            for (_, values) in &mut made {
                match process {
                    Process::NormaliseEach => {
                        let peak = values.iter().fold(0.0_f64, |p, v| p.max(v.abs()));
                        if peak > 1e-12 {
                            values.iter_mut().for_each(|v| *v /= peak);
                        }
                    }
                    Process::RemoveDc => {
                        let mean = values.iter().sum::<f64>() / FRAME as f64;
                        values.iter_mut().for_each(|v| *v -= mean);
                    }
                    Process::Reverse => {
                        // ⚠ Backwards about the cycle's start: sample n takes sample −n.
                        let copy = values.clone();
                        for (n, value) in values.iter_mut().enumerate() {
                            *value = copy[(FRAME - n) % FRAME];
                        }
                    }
                    _ => values.iter_mut().for_each(|v| *v = -*v),
                }
            }
            put_all(frames, made)
        }
        Process::NormaliseTogether => {
            let mut made = frames_of(frames, range)?;
            let peak = made
                .iter()
                .flat_map(|(_, values)| values.iter())
                .fold(0.0_f64, |p, v| p.max(v.abs()));
            if peak > 1e-12 {
                for (_, values) in &mut made {
                    values.iter_mut().for_each(|v| *v /= peak);
                }
            }
            put_all(frames, made)
        }
        Process::ZeroCrossing => {
            let mut made = frames_of(frames, range)?;
            for (_, values) in &mut made {
                let start =
                    (0..FRAME).find(|n| values[(n + FRAME - 1) % FRAME] < 0.0 && values[*n] >= 0.0);
                if let Some(start) = start {
                    values.rotate_left(start);
                }
            }
            put_all(frames, made)
        }
        Process::FadeEdges { width } => {
            let samples = width_of(width)?;
            let mut made = frames_of(frames, range)?;
            for (_, values) in &mut made {
                for k in 0..samples {
                    let gain = rise(k as f64 / samples as f64);
                    values[k] *= gain;
                    values[FRAME - 1 - k] *= gain;
                }
            }
            put_all(frames, made)
        }
        Process::SmoothWrap { width } => {
            let samples = width_of(width)?;
            let mut made = frames_of(frames, range)?;
            for (_, values) in &mut made {
                // The jump from the last sample to the first, as the line through the two ends
                // would continue it: half taken off the end, half put on the start.
                let slope_end = values[FRAME - 1] - values[FRAME - 2];
                let expected = values[FRAME - 1] + slope_end;
                let jump = values[0] - expected;
                for k in 0..samples {
                    let weight = rise(1.0 - k as f64 / samples as f64);
                    values[k] -= 0.5 * jump * weight;
                    values[FRAME - 1 - k] +=
                        0.5 * jump * rise(1.0 - (k + 1) as f64 / samples as f64);
                }
            }
            put_all(frames, made)
        }
        Process::LowPass { keep } => {
            if keep == 0 || keep > PARTIALS {
                return Err(EditError::OutOfRange);
            }
            spectral(frames, range, fourier, |bins| {
                bins.magnitude[keep..].iter_mut().for_each(|m| *m = 0.0);
            })
        }
        Process::ReduceRate { factor } => {
            if factor == 0 || factor > 256 {
                return Err(EditError::OutOfRange);
            }
            let mut made = frames_of(frames, range)?;
            for (_, values) in &mut made {
                for n in 0..FRAME {
                    values[n] = values[n - n % factor];
                }
            }
            put_all(frames, made)
        }
        Process::RemoveFundamental => spectral(frames, range, fourier, |bins| {
            bins.magnitude[0] = 0.0;
        }),
        Process::RemoveBelow { harmonic } => {
            if !(2..=PARTIALS).contains(&harmonic) {
                return Err(EditError::OutOfRange);
            }
            spectral(frames, range, fourier, |bins| {
                bins.magnitude[..harmonic - 1]
                    .iter_mut()
                    .for_each(|m| *m = 0.0);
            })
        }
        Process::ZeroPhasesBelow { harmonic } => {
            if !(2..=PARTIALS + 1).contains(&harmonic) {
                return Err(EditError::OutOfRange);
            }
            spectral(frames, range, fourier, |bins| {
                bins.phase[..harmonic - 1].iter_mut().for_each(|p| *p = 0.0);
            })
        }
        Process::HalveFrames => {
            let kept: Vec<usize> = (0..frames.count()).step_by(2).collect();
            frames.reorder_subset(&kept);
            frames.keys.iter_mut().for_each(|key| *key = true);
            Ok(())
        }
        Process::DoubleFrames => {
            let count = frames.count();
            if 2 * count - 1 > MAX_FRAMES {
                return Err(EditError::Full);
            }
            let mut made = Vec::with_capacity(2 * count - 1);
            for index in 0..count {
                let here = frames.frame(index).ok_or(EditError::NoSuchFrame)?;
                made.push(here.iter().map(|v| f64::from(*v)).collect());
                if let Some(next) = frames.frame(index + 1) {
                    made.push(between(here, next, 0.5, Morph::Crossfade, fourier));
                }
            }
            let keys = vec![true; made.len()];
            frames.replace(made, keys)
        }
        Process::PulseWidth { frames: count } => {
            if !(2..=MAX_FRAMES).contains(&count) {
                return Err(EditError::OutOfRange);
            }
            let Target::Frame(source) = target else {
                return Err(EditError::NoSuchFrame);
            };
            let shape = frames.frame_f64(source).ok_or(EditError::NoSuchFrame)?;
            let made: Vec<Vec<f64>> = (0..count)
                .map(|step| {
                    // From half the cycle down to a sixty-fourth.
                    let width = 0.5 * (1.0_f64 / 32.0).powf(step as f64 / (count - 1) as f64);
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let shift = ((width * FRAME as f64).round() as usize).clamp(1, FRAME - 1);
                    let mut values: Vec<f64> = (0..FRAME)
                        .map(|n| 0.5 * (shape[n] - shape[(n + shift) % FRAME]))
                        .collect();
                    let mean = values.iter().sum::<f64>() / FRAME as f64;
                    values.iter_mut().for_each(|v| *v -= mean);
                    values
                })
                .collect();
            let keys = vec![true; made.len()];
            frames.replace(made, keys)
        }
        Process::CopySpectrum { from } | Process::CopyPhases { from } => {
            let source = analyse(frames.frame(from).ok_or(EditError::NoSuchFrame)?, fourier);
            let magnitudes = matches!(process, Process::CopySpectrum { .. });
            spectral(frames, range, fourier, |bins| {
                if magnitudes {
                    bins.magnitude.clone_from(&source.magnitude);
                } else {
                    bins.phase.clone_from(&source.phase);
                }
            })
        }
        Process::BlurPartials { radius } => {
            let radius = radius_of(radius)?;
            spectral(frames, range, fourier, |bins| {
                bins.magnitude = blurred(&bins.magnitude, radius);
            })
        }
        Process::BlurPhases { radius } => {
            let radius = radius_of(radius)?;
            spectral(frames, range, fourier, |bins| {
                let (sin, cos): (Vec<f64>, Vec<f64>) =
                    bins.phase.iter().map(|p| p.sin_cos()).unzip();
                let (sin, cos) = (blurred(&sin, radius), blurred(&cos, radius));
                for (phase, (s, c)) in bins.phase.iter_mut().zip(sin.iter().zip(&cos)) {
                    *phase = if s.hypot(*c) > 1e-12 {
                        wrap(s.atan2(*c))
                    } else {
                        0.0
                    };
                }
            })
        }
        Process::BlurFrames { radius } | Process::BlurPhaseFrames { radius } => {
            let radius = radius_of(radius)?;
            let phases = matches!(process, Process::BlurPhaseFrames { .. });
            let every: Vec<Bins> = (0..frames.count())
                .map(|index| {
                    frames
                        .frame(index)
                        .map(|frame| analyse(frame, fourier))
                        .ok_or(EditError::NoSuchFrame)
                })
                .collect::<Result<_, _>>()?;
            let mut made = Vec::with_capacity(range.len());
            for index in range {
                let low = index.saturating_sub(radius);
                let high = (index + radius).min(every.len() - 1);
                let near = &every[low..=high];
                let mut bins = every[index].clone();
                for h in 0..PARTIALS {
                    if phases {
                        let (s, c) = near.iter().fold((0.0, 0.0), |(s, c), b| {
                            let (sin, cos) = b.phase[h].sin_cos();
                            (s + sin, c + cos)
                        });
                        bins.phase[h] = if s.hypot(c) > 1e-12 {
                            wrap(s.atan2(c))
                        } else {
                            0.0
                        };
                    } else {
                        let sum: f64 = near.iter().map(|b| b.magnitude[h]).sum();
                        bins.magnitude[h] = sum / near.len() as f64;
                    }
                }
                made.push((index, synthesise(&bins, fourier)));
            }
            put_all(frames, made)
        }
    }
}

/// `values` averaged over `radius` either side (fewer at the ends).
fn blurred(values: &[f64], radius: usize) -> Vec<f64> {
    (0..values.len())
        .map(|index| {
            let low = index.saturating_sub(radius);
            let high = (index + radius).min(values.len() - 1);
            values[low..=high].iter().sum::<f64>() / (high - low + 1) as f64
        })
        .collect()
}

/// Each frame `range` names, through its bins: measured, changed by `change`, written back.
fn spectral(
    frames: &mut Frames,
    range: core::ops::Range<usize>,
    fourier: &mut dyn Fourier,
    mut change: impl FnMut(&mut Bins),
) -> Result<(), EditError> {
    let mut made = Vec::with_capacity(range.len());
    for index in range {
        let mut bins = analyse(frames.frame(index).ok_or(EditError::NoSuchFrame)?, fourier);
        change(&mut bins);
        made.push((index, synthesise(&bins, fourier)));
    }
    put_all(frames, made)
}

/// ⛔ **A process reading a second table** — `other`'s frame at the same place in its table as
/// each frame named is in this one.
///
/// # Errors
///
/// [`EditError::NoSuchFrame`].
pub fn with_other(
    frames: &mut Frames,
    other: &Frames,
    process: WithOther,
    target: Target,
    fourier: &mut dyn Fourier,
) -> Result<(), EditError> {
    let count = frames.count();
    let range = target.range(count)?;
    let mut made = Vec::with_capacity(range.len());
    for index in range {
        let place = if count > 1 {
            index as f64 / (count - 1) as f64
        } else {
            0.0
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let theirs = ((place * (other.count() - 1) as f64).round() as usize).min(other.count() - 1);
        let source = analyse(other.frame(theirs).ok_or(EditError::NoSuchFrame)?, fourier);
        let mut bins = analyse(frames.frame(index).ok_or(EditError::NoSuchFrame)?, fourier);
        for (mine, theirs) in bins.magnitude.iter_mut().zip(&source.magnitude) {
            *mine = match process {
                WithOther::TakeSpectrum => *theirs,
                WithOther::SubtractSpectrum => (*mine - theirs).max(0.0),
            };
        }
        made.push((index, synthesise(&bins, fourier)));
    }
    put_all(frames, made)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::edit::tests::partial;
    use crate::testing::TestFourier;

    fn one(values: Vec<f64>) -> Frames {
        Frames::from_frames(&[values]).expect("one frame")
    }

    fn run(frames: &mut Frames, process: Process) {
        apply(frames, process, Target::Whole, &mut TestFourier).expect("in range");
    }

    fn sum(a: &[f64], b: &[f64]) -> Vec<f64> {
        a.iter().zip(b).map(|(x, y)| x + y).collect()
    }

    fn bins(frames: &Frames, index: usize) -> Bins {
        analyse(frames.frame(index).expect("a frame"), &mut TestFourier)
    }

    #[test]
    fn normalising_levels_each_frame_or_the_table_together() {
        let mut frames = Frames::from_frames(&[partial(1, 0.5), partial(1, 0.25)]).expect("two");
        let mut together = frames.clone();
        run(&mut frames, Process::NormaliseEach);
        assert!((bins(&frames, 1).magnitude[0] - 1.0).abs() < 1e-6);
        run(&mut together, Process::NormaliseTogether);
        assert!((bins(&together, 0).magnitude[0] - 1.0).abs() < 1e-6);
        assert!((bins(&together, 1).magnitude[0] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn dc_flips_and_a_zero_crossing() {
        let mut frames = one(partial(1, 0.5).iter().map(|v| v + 0.3).collect());
        run(&mut frames, Process::RemoveDc);
        assert!(bins(&frames, 0).dc.abs() < 1e-6);
        let mut flipped = one(partial(1, 0.5));
        run(&mut flipped, Process::Invert);
        assert!((bins(&flipped, 0).phase[0].abs() - core::f64::consts::PI).abs() < 1e-6);
        // A sine backwards is a sine upside down.
        let mut backwards = one(partial(1, 0.5));
        run(&mut backwards, Process::Reverse);
        for (a, b) in backwards.samples().iter().zip(flipped.samples()) {
            assert!((a - b).abs() < 1e-6);
        }
        // A cosine turned to start at its rising zero crossing becomes a sine.
        let cosine: Vec<f64> = (0..FRAME)
            .map(|n| 0.5 * (core::f64::consts::TAU * n as f64 / FRAME as f64).cos())
            .collect();
        let mut turned = one(cosine);
        run(&mut turned, Process::ZeroCrossing);
        assert!(bins(&turned, 0).phase[0].abs() < 0.01);
    }

    #[test]
    fn edges_fade_and_the_wrap_loses_its_jump() {
        let mut ramp = one((0..FRAME).map(|n| n as f64 / FRAME as f64).collect());
        let mut faded = ramp.clone();
        run(&mut faded, Process::FadeEdges { width: 0.1 });
        let frame = faded.frame(0).expect("a frame");
        assert_eq!(frame[0], 0.0);
        assert!(frame[FRAME - 1].abs() < 1e-3);
        assert!((f64::from(frame[1024]) - 0.5).abs() < 1e-6);
        // A ramp jumps from 1 to 0 at the wrap; smoothed, the jump is gone.
        run(&mut ramp, Process::SmoothWrap { width: 0.25 });
        let frame = ramp.frame(0).expect("a frame");
        let step = |a: f32, b: f32| (f64::from(a) - f64::from(b)).abs();
        assert!(
            step(frame[0], frame[FRAME - 1]) < 0.01,
            "{}",
            step(frame[0], frame[FRAME - 1])
        );
        assert_eq!(
            apply(
                &mut ramp,
                Process::FadeEdges { width: 0.9 },
                Target::Whole,
                &mut TestFourier
            ),
            Err(EditError::OutOfRange)
        );
    }

    #[test]
    fn partials_go_where_the_process_says() {
        let rich: Vec<f64> = (1..=8).fold(vec![0.0; FRAME], |acc, h| sum(&acc, &partial(h, 0.1)));
        let mut low = one(rich.clone());
        run(&mut low, Process::LowPass { keep: 3 });
        let b = bins(&low, 0);
        assert!((b.magnitude[2] - 0.1).abs() < 1e-6 && b.magnitude[3] < 1e-6);
        let mut high = one(rich.clone());
        run(&mut high, Process::RemoveBelow { harmonic: 5 });
        let b = bins(&high, 0);
        assert!(b.magnitude[3] < 1e-6 && (b.magnitude[4] - 0.1).abs() < 1e-6);
        let mut no_fundamental = one(rich);
        run(&mut no_fundamental, Process::RemoveFundamental);
        let b = bins(&no_fundamental, 0);
        assert!(b.magnitude[0] < 1e-6 && (b.magnitude[1] - 0.1).abs() < 1e-6);
        assert!(apply(
            &mut low,
            Process::LowPass { keep: 0 },
            Target::Whole,
            &mut TestFourier
        )
        .is_err());
    }

    #[test]
    fn low_phases_zeroed_and_blurred() {
        let shifted: Vec<f64> = (0..FRAME)
            .map(|n| {
                let theta = n as f64 / FRAME as f64;
                let tau = core::f64::consts::TAU;
                0.5 * (tau * theta + 1.0).sin() + 0.25 * (tau * 4.0 * theta + 2.0).sin()
            })
            .collect();
        let mut frames = one(shifted);
        run(&mut frames, Process::ZeroPhasesBelow { harmonic: 3 });
        let b = bins(&frames, 0);
        assert!(b.phase[0].abs() < 1e-6 && (b.phase[3] - 2.0).abs() < 1e-6);
        assert!((b.magnitude[0] - 0.5).abs() < 1e-6);
        // A blur of the partials spreads harmonic 10 over its neighbours.
        let mut spread = one(partial(10, 0.9));
        run(&mut spread, Process::BlurPartials { radius: 1 });
        let b = bins(&spread, 0);
        assert!((b.magnitude[8] - 0.3).abs() < 1e-6 && (b.magnitude[9] - 0.3).abs() < 1e-6);
    }

    #[test]
    fn frame_counts_halve_and_double() {
        let mut frames = Frames::from_frames(&(1..=5).map(|h| partial(h, 0.5)).collect::<Vec<_>>())
            .expect("five");
        let original = frames.clone();
        run(&mut frames, Process::HalveFrames);
        assert_eq!(frames.count(), 3);
        assert_eq!(frames.frame(1), original.frame(2));
        run(&mut frames, Process::DoubleFrames);
        assert_eq!(frames.count(), 5);
        assert_eq!(frames.frame(2), original.frame(2));
        let middle = bins(&frames, 1);
        assert!(
            (middle.magnitude[0] - 0.25).abs() < 1e-6 && (middle.magnitude[2] - 0.25).abs() < 1e-6
        );
        let mut full = Frames::silent(200);
        assert_eq!(
            apply(
                &mut full,
                Process::DoubleFrames,
                Target::Whole,
                &mut TestFourier
            ),
            Err(EditError::Full)
        );
    }

    #[test]
    fn a_ramp_becomes_a_pulse_width_table() {
        // A ramp less itself shifted by a width is a pulse of that width.
        let ramp: Vec<f64> = (0..FRAME)
            .map(|n| 2.0 * n as f64 / FRAME as f64 - 1.0)
            .collect();
        let mut frames = one(ramp);
        apply(
            &mut frames,
            Process::PulseWidth { frames: 16 },
            Target::Frame(0),
            &mut TestFourier,
        )
        .expect("in range");
        assert_eq!(frames.count(), 16);
        let duty = |index: usize| {
            let frame = frames.frame(index).expect("a frame");
            let mean = frame.iter().map(|v| f64::from(*v)).sum::<f64>() / FRAME as f64;
            frame.iter().filter(|v| f64::from(**v) > mean).count() as f64 / FRAME as f64
        };
        assert!((duty(0) - 0.5).abs() < 0.01, "{}", duty(0));
        assert!(duty(15) < 0.03, "{}", duty(15));
        assert!(duty(8) < duty(4));
        assert_eq!(
            apply(
                &mut frames,
                Process::PulseWidth { frames: 4 },
                Target::Whole,
                &mut TestFourier
            ),
            Err(EditError::NoSuchFrame)
        );
    }

    #[test]
    fn spectra_and_phases_are_copied_taken_and_subtracted() {
        let mut frames = Frames::from_frames(&[partial(1, 0.5), partial(3, 0.2)]).expect("two");
        apply(
            &mut frames,
            Process::CopySpectrum { from: 1 },
            Target::Whole,
            &mut TestFourier,
        )
        .expect("in range");
        assert!((bins(&frames, 0).magnitude[2] - 0.2).abs() < 1e-6);
        assert!(bins(&frames, 0).magnitude[0] < 1e-6);
        let mut mine = one(sum(&partial(1, 0.5), &partial(2, 0.5)));
        let theirs = one(partial(2, 0.2));
        with_other(
            &mut mine,
            &theirs,
            WithOther::SubtractSpectrum,
            Target::Whole,
            &mut TestFourier,
        )
        .expect("both");
        let b = bins(&mine, 0);
        assert!((b.magnitude[0] - 0.5).abs() < 1e-6 && (b.magnitude[1] - 0.3).abs() < 1e-6);
        with_other(
            &mut mine,
            &theirs,
            WithOther::TakeSpectrum,
            Target::Whole,
            &mut TestFourier,
        )
        .expect("both");
        let b = bins(&mine, 0);
        assert!(b.magnitude[0] < 1e-6 && (b.magnitude[1] - 0.2).abs() < 1e-6);
    }

    #[test]
    fn frames_blur_into_each_other_and_rate_reduction_holds_samples() {
        let mut frames = Frames::from_frames(&[partial(1, 0.9), partial(1, 0.0), partial(1, 0.0)])
            .expect("three");
        let mut turned = Frames::from_frames(&[
            partial(1, 0.5),
            partial(1, 0.5).iter().map(|v| -v).collect(),
            (0..FRAME)
                .map(|n| 0.5 * (core::f64::consts::TAU * n as f64 / FRAME as f64).cos())
                .collect(),
        ])
        .expect("three");
        run(&mut turned, Process::BlurPhaseFrames { radius: 1 });
        // Frame 2's phase between its own (a quarter turn) and frame 1's (a half): three-eighths.
        let b = bins(&turned, 2);
        assert!(
            (b.phase[0] - 0.75 * core::f64::consts::PI).abs() < 1e-6,
            "{}",
            b.phase[0]
        );
        assert!((b.magnitude[0] - 0.5).abs() < 1e-6);
        run(&mut frames, Process::BlurFrames { radius: 1 });
        assert!((bins(&frames, 1).magnitude[0] - 0.3).abs() < 1e-6);
        assert!((bins(&frames, 0).magnitude[0] - 0.45).abs() < 1e-6);
        let mut held = one(partial(1, 0.5));
        run(&mut held, Process::ReduceRate { factor: 4 });
        let frame = held.frame(0).expect("a frame");
        assert_eq!(frame[5], frame[4]);
        assert_eq!(frame[7], frame[4]);
        assert_ne!(frame[8], frame[4]);
        assert!(apply(
            &mut held,
            Process::ReduceRate { factor: 0 },
            Target::Whole,
            &mut TestFourier
        )
        .is_err());
        assert!(apply(
            &mut held,
            Process::BlurFrames { radius: 0 },
            Target::Whole,
            &mut TestFourier
        )
        .is_err());
    }
}
