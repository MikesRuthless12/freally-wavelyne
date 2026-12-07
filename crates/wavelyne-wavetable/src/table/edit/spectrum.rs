//! ⛔ **Harmonic-bin editing** (TASK-663): each harmonic of a frame as a magnitude and a phase,
//! read and written through the one FFT.
//!
//! ▶ A frame of [`FRAME`] samples holds harmonics `1 ..= PARTIALS` ([`PARTIALS`]: the Nyquist
//! bin is not a harmonic a cycle can carry with a phase). Harmonic `h` is
//! `magnitude · sin(2π·h·θ + phase)` — a phase of zero is a sine starting upward at the frame's
//! first sample, the same convention as `build::Harmonics::sines`.

use super::{EditError, Frames, SortKey, Target};
use crate::table::build::{analyse as analyse_harmonics, Fourier, Harmonics};
use crate::table::FRAME;

/// ⛔ The harmonics a frame carries: `1 ..= FRAME / 2 − 1`.
pub const PARTIALS: usize = FRAME / 2 - 1;

/// ⛔ **A frame as its harmonics' magnitudes and phases**: index `h − 1` is harmonic `h`.
#[derive(Clone, Debug, PartialEq)]
pub struct Bins {
    /// The constant.
    pub dc: f64,
    /// Each harmonic's peak amplitude.
    pub magnitude: Vec<f64>,
    /// Each harmonic's phase, in radians (`−π ..= π`).
    pub phase: Vec<f64>,
}

impl Default for Bins {
    fn default() -> Self {
        Self {
            dc: 0.0,
            magnitude: vec![0.0; PARTIALS],
            phase: vec![0.0; PARTIALS],
        }
    }
}

impl Bins {
    /// ⛔ From the builder's cosine and sine amplitudes.
    #[must_use]
    pub fn from_harmonics(harmonics: &Harmonics) -> Self {
        let mut bins = Self {
            dc: harmonics.dc,
            ..Self::default()
        };
        for (index, (magnitude, phase)) in bins
            .magnitude
            .iter_mut()
            .zip(bins.phase.iter_mut())
            .enumerate()
        {
            let c = harmonics.cos.get(index).copied().unwrap_or(0.0);
            let s = harmonics.sin.get(index).copied().unwrap_or(0.0);
            // `m·sin(θ + φ) = m·cos φ·sin θ + m·sin φ·cos θ`.
            *magnitude = c.hypot(s);
            *phase = if *magnitude > 0.0 { c.atan2(s) } else { 0.0 };
        }
        bins
    }

    /// ⛔ Back to the builder's cosine and sine amplitudes.
    #[must_use]
    pub fn to_harmonics(&self) -> Harmonics {
        let mut harmonics = Harmonics {
            dc: self.dc,
            ..Harmonics::default()
        };
        for (index, (magnitude, phase)) in self.magnitude.iter().zip(&self.phase).enumerate() {
            let (sin, cos) = phase.sin_cos();
            if let Some(slot) = harmonics.cos.get_mut(index) {
                *slot = magnitude * sin;
            }
            if let Some(slot) = harmonics.sin.get_mut(index) {
                *slot = magnitude * cos;
            }
        }
        harmonics
    }

    /// ⛔ **One harmonic edited**: its magnitude, its phase, or both (`None` leaves either).
    ///
    /// # Errors
    ///
    /// [`EditError::OutOfRange`] for a harmonic outside `1 ..= PARTIALS` or a negative
    /// magnitude; [`EditError::NotANumber`].
    pub fn set(
        &mut self,
        harmonic: usize,
        magnitude: Option<f64>,
        phase: Option<f64>,
    ) -> Result<(), EditError> {
        if harmonic == 0 || harmonic > PARTIALS {
            return Err(EditError::OutOfRange);
        }
        if magnitude.is_some_and(|m| !m.is_finite()) || phase.is_some_and(|p| !p.is_finite()) {
            return Err(EditError::NotANumber);
        }
        if magnitude.is_some_and(|m| m < 0.0) {
            return Err(EditError::OutOfRange);
        }
        if let Some(magnitude) = magnitude {
            self.magnitude[harmonic - 1] = magnitude;
        }
        if let Some(phase) = phase {
            self.phase[harmonic - 1] = wrap(phase);
        }
        Ok(())
    }

    /// The total power of the harmonics.
    fn power(&self) -> f64 {
        self.magnitude.iter().map(|m| m * m).sum()
    }
}

/// A phase brought into `−π ..= π`.
#[must_use]
pub fn wrap(phase: f64) -> f64 {
    let tau = core::f64::consts::TAU;
    let wrapped = phase - tau * (phase / tau).round();
    if wrapped.is_finite() {
        wrapped
    } else {
        0.0
    }
}

/// ⛔ **A frame's bins**, by one forward transform.
pub fn analyse(frame: &[f32], fourier: &mut dyn Fourier) -> Bins {
    let samples: Vec<f64> = frame.iter().map(|value| f64::from(*value)).collect();
    analyse_f64(&samples, fourier)
}

/// [`analyse`] over numbers.
pub fn analyse_f64(frame: &[f64], fourier: &mut dyn Fourier) -> Bins {
    Bins::from_harmonics(&analyse_harmonics(frame, fourier))
}

/// ⛔ **A frame from its bins**, by one inverse transform at [`FRAME`] samples.
pub fn synthesise(bins: &Bins, fourier: &mut dyn Fourier) -> Vec<f64> {
    synthesise_harmonics(&bins.to_harmonics(), fourier)
}

/// ⛔ A frame of [`FRAME`] samples from the builder's harmonics (`h ≤ PARTIALS`).
pub fn synthesise_harmonics(harmonics: &Harmonics, fourier: &mut dyn Fourier) -> Vec<f64> {
    let mut re = vec![0.0; FRAME];
    let mut im = vec![0.0; FRAME];
    re[0] = harmonics.dc;
    for h in 1..=PARTIALS {
        let a = harmonics.cos.get(h - 1).copied().unwrap_or(0.0);
        let b = harmonics.sin.get(h - 1).copied().unwrap_or(0.0);
        // `Y[h] = (a − ib)/2`, `Y[N−h] = (a + ib)/2` — as `build::build` writes them.
        re[h] = 0.5 * a;
        im[h] = -0.5 * b;
        re[FRAME - h] = 0.5 * a;
        im[FRAME - h] = 0.5 * b;
    }
    fourier.inverse(&mut re, &mut im);
    re
}

/// ⛔⛔ **Harmonics edited on frames**: each `(harmonic, magnitude, phase)` applied to every
/// frame `target` names, then the frames written back (keyframes from then on).
///
/// # Errors
///
/// [`EditError::NoSuchFrame`], or the first edit [`Bins::set`] refuses (nothing is changed).
pub fn edit(
    frames: &mut Frames,
    target: Target,
    edits: &[(usize, Option<f64>, Option<f64>)],
    fourier: &mut dyn Fourier,
) -> Result<(), EditError> {
    let range = target.range(frames.count())?;
    // ⚠ Every edit checked before anything is written.
    let mut probe = Bins::default();
    for (harmonic, magnitude, phase) in edits {
        probe.set(*harmonic, *magnitude, *phase)?;
    }
    for index in range {
        let mut bins = analyse(frames.frame(index).ok_or(EditError::NoSuchFrame)?, fourier);
        for (harmonic, magnitude, phase) in edits {
            bins.set(*harmonic, *magnitude, *phase)?;
        }
        frames.write(index, &synthesise(&bins, fourier))?;
    }
    Ok(())
}

/// ⛔ The property [`Frames::sort`] orders by, measured on one frame.
pub fn measure(frame: &[f32], by: SortKey, fourier: &mut dyn Fourier) -> f64 {
    if by == SortKey::Loudness {
        let sum: f64 = frame.iter().map(|v| f64::from(*v) * f64::from(*v)).sum();
        return (sum / frame.len().max(1) as f64).sqrt();
    }
    let bins = analyse(frame, fourier);
    let power = bins.power();
    if power <= 0.0 {
        return 0.0;
    }
    match by {
        SortKey::Brightness => {
            bins.magnitude
                .iter()
                .enumerate()
                .map(|(index, m)| (index + 1) as f64 * m * m)
                .sum::<f64>()
                / power
        }
        SortKey::Fundamental => bins.magnitude[0] * bins.magnitude[0] / power,
        SortKey::Richness | SortKey::Loudness => {
            let strongest = bins.magnitude.iter().fold(0.0_f64, |top, m| top.max(*m));
            bins.magnitude
                .iter()
                .filter(|m| **m >= strongest * 0.01)
                .count() as f64
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::edit::tests::partial;
    use crate::testing::TestFourier;

    #[test]
    fn a_frame_reads_back_as_its_harmonics_magnitudes_and_phases() {
        // `0.5·sin(2π·3θ + 0.7) + 0.25·sin(2π·10θ)`.
        let frame: Vec<f64> = (0..FRAME)
            .map(|n| {
                let theta = n as f64 / FRAME as f64;
                let tau = core::f64::consts::TAU;
                0.5 * (tau * 3.0 * theta + 0.7).sin() + 0.25 * (tau * 10.0 * theta).sin()
            })
            .collect();
        let bins = analyse_f64(&frame, &mut TestFourier);
        assert!((bins.magnitude[2] - 0.5).abs() < 1e-9);
        assert!((bins.phase[2] - 0.7).abs() < 1e-9);
        assert!((bins.magnitude[9] - 0.25).abs() < 1e-9);
        assert!(bins.phase[9].abs() < 1e-9);
        assert!(bins.magnitude[0] < 1e-9 && bins.dc.abs() < 1e-12);
        // And back.
        let back = synthesise(&bins, &mut TestFourier);
        for (a, b) in back.iter().zip(&frame) {
            assert!((a - b).abs() < 1e-9);
        }
    }

    #[test]
    fn a_harmonic_set_by_hand_sounds_at_its_magnitude_and_phase() {
        let mut frames = Frames::silent(2);
        edit(
            &mut frames,
            Target::Frame(1),
            &[
                (3, Some(0.5), Some(0.0)),
                (5, Some(0.25), Some(core::f64::consts::FRAC_PI_2)),
            ],
            &mut TestFourier,
        )
        .expect("in range");
        let frame = frames.frame(1).expect("a frame");
        let tau = core::f64::consts::TAU;
        for (n, value) in frame.iter().enumerate() {
            let theta = n as f64 / FRAME as f64;
            let want = 0.5 * (tau * 3.0 * theta).sin() + 0.25 * (tau * 5.0 * theta).cos();
            assert!((f64::from(*value) - want).abs() < 1e-6, "{n}");
        }
        assert!(frames.is_key(1) && !frames.is_key(0));
        assert!(frames.frame(0).expect("a frame").iter().all(|v| *v == 0.0));
        // A phase edit alone keeps the magnitude.
        let mut sine = Frames::from_frames(&[partial(2, 0.8)]).expect("one");
        edit(
            &mut sine,
            Target::Whole,
            &[(2, None, Some(1.0))],
            &mut TestFourier,
        )
        .expect("in range");
        let bins = analyse(sine.frame(0).expect("a frame"), &mut TestFourier);
        assert!((bins.magnitude[1] - 0.8).abs() < 1e-6);
        assert!((bins.phase[1] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn an_edit_out_of_range_changes_nothing() {
        let mut frames = Frames::from_frames(&[partial(1, 0.5)]).expect("one");
        let before = frames.clone();
        for bad in [
            (0, Some(1.0), None),
            (PARTIALS + 1, Some(1.0), None),
            (2, Some(-1.0), None),
            (2, Some(f64::NAN), None),
            (2, None, Some(f64::INFINITY)),
        ] {
            assert!(edit(
                &mut frames,
                Target::Whole,
                &[(1, Some(0.1), None), bad],
                &mut TestFourier
            )
            .is_err());
            assert_eq!(frames, before);
        }
        assert_eq!(
            edit(&mut frames, Target::Frame(3), &[], &mut TestFourier),
            Err(EditError::NoSuchFrame)
        );
    }

    #[test]
    fn a_phase_wraps_into_one_turn() {
        let pi = core::f64::consts::PI;
        assert!((wrap(3.0 * pi) - pi).abs() < 1e-12 || (wrap(3.0 * pi) + pi).abs() < 1e-12);
        assert!((wrap(0.5 + 4.0 * pi) - 0.5).abs() < 1e-12);
        assert_eq!(wrap(f64::NAN), 0.0);
    }
}
