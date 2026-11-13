//! ⛔ **Morphing between frames** (TASK-663): the frames between two keyframes filled, five
//! ways, and the morph taken off again ([`Frames::keep_keys`]).
//!
//! ▶ A keyframe is a frame the producer made ([`Frames::is_key`]); [`fill`] writes every frame
//! strictly between two keyframes, at its place between them (`at`, `0 ..< 1`), and leaves the
//! keyframes and anything before the first or after the last as they were.
//!
//! | morph | each frame between |
//! |---|---|
//! | [`Morph::Crossfade`] | the two frames' samples mixed |
//! | [`Morph::Spectral`] | each harmonic's magnitude moved in a straight line and its phase the short way round |
//! | [`Morph::Aligned`] | the same, both frames first turned so the fundamental's phase is zero — no partial cancels on the way |
//! | [`Morph::Magnitudes`] | the magnitudes alone, every phase zero |
//! | [`Morph::Harmonic`] | a wipe up the spectrum: the low harmonics change first, the high ones last |

use super::spectrum::{analyse, synthesise, wrap, Bins, PARTIALS};
use super::{EditError, Frames};
use crate::table::build::Fourier;

/// ⛔ How the frames between keyframes are made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Morph {
    /// The samples mixed.
    #[default]
    Crossfade,
    /// Magnitudes and phases moved.
    Spectral,
    /// Magnitudes and phases moved, the fundamental's phase first set to zero.
    Aligned,
    /// Magnitudes moved, every phase zero.
    Magnitudes,
    /// A wipe up the spectrum, harmonic by harmonic.
    Harmonic,
}

impl Morph {
    /// Every morph, in the menu's order. ⛔ Append only: a recipe stores the index.
    pub const ALL: [Self; 5] = [
        Self::Crossfade,
        Self::Spectral,
        Self::Aligned,
        Self::Magnitudes,
        Self::Harmonic,
    ];

    /// Its name in the menu.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Crossfade => "Crossfade",
            Self::Spectral => "Spectral",
            Self::Aligned => "Spectral, Aligned",
            Self::Magnitudes => "Spectral, No Phases",
            Self::Harmonic => "Harmonic Wipe",
        }
    }

    /// The morph at a menu index, or `None` past the end.
    #[must_use]
    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    /// Its menu index.
    #[must_use]
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|m| *m == self).unwrap_or(0)
    }
}

/// How soft the harmonic wipe's edge is, as a share of the spectrum it sweeps.
const WIPE_EDGE: f64 = 0.25;

/// ⛔ `bins` turned in time so harmonic `anchor`'s phase is zero.
fn aligned(bins: &Bins) -> Bins {
    // The fundamental, or the strongest harmonic when the fundamental is not there.
    let anchor = if bins.magnitude[0] > 1e-9 {
        0
    } else {
        bins.magnitude
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map_or(0, |(index, _)| index)
    };
    let turn = bins.phase[anchor] / (anchor + 1) as f64;
    let mut out = bins.clone();
    for (index, phase) in out.phase.iter_mut().enumerate() {
        *phase = wrap(*phase - (index + 1) as f64 * turn);
    }
    out
}

/// The highest harmonic with anything in it, in either frame.
fn top(a: &Bins, b: &Bins) -> usize {
    let strongest = a
        .magnitude
        .iter()
        .chain(&b.magnitude)
        .fold(0.0_f64, |top, m| top.max(*m));
    (0..PARTIALS)
        .rev()
        .find(|index| a.magnitude[*index].max(b.magnitude[*index]) > strongest * 1e-6)
        .map_or(1, |index| index + 1)
}

/// ⛔⛔ **One frame `at` of the way from `a` to `b`** by `morph`.
pub fn between(a: &[f32], b: &[f32], at: f64, morph: Morph, fourier: &mut dyn Fourier) -> Vec<f64> {
    if morph == Morph::Crossfade {
        return a
            .iter()
            .zip(b)
            .map(|(x, y)| {
                let (x, y) = (f64::from(*x), f64::from(*y));
                x + (y - x) * at
            })
            .collect();
    }
    let (from, to) = (analyse(a, fourier), analyse(b, fourier));
    synthesise(&between_bins(&from, &to, at, morph), fourier)
}

/// [`between`], on bins already measured.
fn between_bins(from: &Bins, to: &Bins, at: f64, morph: Morph) -> Bins {
    let (from, to) = if morph == Morph::Aligned {
        (aligned(from), aligned(to))
    } else {
        (from.clone(), to.clone())
    };
    let mut out = Bins {
        dc: from.dc + (to.dc - from.dc) * at,
        ..Bins::default()
    };
    let top = top(&from, &to) as f64;
    for index in 0..PARTIALS {
        let (ma, mb) = (from.magnitude[index], to.magnitude[index]);
        let (pa, pb) = (from.phase[index], to.phase[index]);
        match morph {
            Morph::Crossfade | Morph::Harmonic => {
                // ⚠ Each harmonic crossfaded as a complex number, the wipe giving each its own
                // moment (`Crossfade` never reaches here with bins; it is the same at one).
                let local = if morph == Morph::Harmonic {
                    let s = at * (1.0 + WIPE_EDGE) - index as f64 / top;
                    (s / WIPE_EDGE).clamp(0.0, 1.0)
                } else {
                    at
                };
                let (sa, ca) = pa.sin_cos();
                let (sb, cb) = pb.sin_cos();
                let (re_a, im_a) = (ma * ca, ma * sa);
                let (re_b, im_b) = (mb * cb, mb * sb);
                let re = re_a + (re_b - re_a) * local;
                let im = im_a + (im_b - im_a) * local;
                out.magnitude[index] = re.hypot(im);
                out.phase[index] = if out.magnitude[index] > 0.0 {
                    im.atan2(re)
                } else {
                    0.0
                };
            }
            Morph::Spectral | Morph::Aligned => {
                out.magnitude[index] = ma + (mb - ma) * at;
                // ⚠ A phase with no magnitude behind it is no phase: take the other's.
                let (pa, pb) = match (ma > 1e-12, mb > 1e-12) {
                    (false, true) => (pb, pb),
                    (true, false) => (pa, pa),
                    _ => (pa, pb),
                };
                out.phase[index] = wrap(pa + wrap(pb - pa) * at);
            }
            Morph::Magnitudes => {
                out.magnitude[index] = ma + (mb - ma) * at;
                out.phase[index] = 0.0;
            }
        }
    }
    out
}

/// ⛔⛔ **Fill the frames between keyframes** — every pair of neighbouring keyframes, by
/// `morph`. Answers how many frames it wrote; the filled frames are not keyframes.
///
/// # Errors
///
/// [`EditError::NoKeys`] for a table with fewer than two keyframes.
pub fn fill(
    frames: &mut Frames,
    morph: Morph,
    fourier: &mut dyn Fourier,
) -> Result<usize, EditError> {
    let keys = frames.keys();
    if keys.len() < 2 {
        return Err(EditError::NoKeys);
    }
    let mut written = 0;
    for pair in keys.windows(2) {
        let (first, last) = (pair[0], pair[1]);
        if last - first < 2 {
            continue;
        }
        let a = frames.frame(first).ok_or(EditError::NoSuchFrame)?.to_vec();
        let b = frames.frame(last).ok_or(EditError::NoSuchFrame)?.to_vec();
        let bins =
            (morph != Morph::Crossfade).then(|| (analyse(&a, fourier), analyse(&b, fourier)));
        for index in first + 1..last {
            let at = (index - first) as f64 / (last - first) as f64;
            let values = match &bins {
                Some((from, to)) => synthesise(&between_bins(from, to, at, morph), fourier),
                None => between(&a, &b, at, morph, fourier),
            };
            frames.put(index, &values)?;
            frames.set_key(index, false)?;
            written += 1;
        }
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::edit::tests::partial;
    use crate::table::FRAME;
    use crate::testing::TestFourier;

    /// A table: `first` at frame 0, `last` at frame `count − 1`, silent non-keys between.
    fn keyed(first: &[f64], last: &[f64], count: usize) -> Frames {
        let mut frames = Frames::silent(count);
        frames.write(0, first).expect("a frame");
        frames.write(count - 1, last).expect("a frame");
        frames
    }

    /// `amplitude · sin(2π·h·θ + phase)`.
    fn phased(h: usize, amplitude: f64, phase: f64) -> Vec<f64> {
        (0..FRAME)
            .map(|n| {
                let theta = n as f64 / FRAME as f64;
                amplitude * (core::f64::consts::TAU * h as f64 * theta + phase).sin()
            })
            .collect()
    }

    #[test]
    fn a_crossfade_mixes_the_samples() {
        let mut frames = keyed(&partial(1, 1.0), &partial(2, 1.0), 5);
        assert_eq!(fill(&mut frames, Morph::Crossfade, &mut TestFourier), Ok(3));
        let middle = frames.frame(2).expect("a frame");
        let (a, b) = (partial(1, 1.0), partial(2, 1.0));
        for n in (0..FRAME).step_by(61) {
            assert!((f64::from(middle[n]) - 0.5 * (a[n] + b[n])).abs() < 1e-6);
        }
        assert_eq!(frames.keys(), vec![0, 4]);
    }

    #[test]
    fn a_spectral_morph_keeps_a_partials_level_where_a_crossfade_cancels_it() {
        // The same partial, opposite in phase: a crossfade passes through silence, a spectral
        // morph keeps its magnitude and turns its phase.
        let (a, b) = (
            phased(3, 0.8, 0.0),
            phased(3, 0.8, core::f64::consts::PI * 0.9),
        );
        let middle = |morph| {
            let mut frames = keyed(&a, &b, 3);
            fill(&mut frames, morph, &mut TestFourier).expect("two keys");
            analyse(frames.frame(1).expect("a frame"), &mut TestFourier)
        };
        assert!(middle(Morph::Crossfade).magnitude[2] < 0.15);
        let spectral = middle(Morph::Spectral);
        assert!((spectral.magnitude[2] - 0.8).abs() < 1e-5);
        assert!((spectral.phase[2] - core::f64::consts::PI * 0.45).abs() < 1e-5);
        let none = middle(Morph::Magnitudes);
        assert!((none.magnitude[2] - 0.8).abs() < 1e-5 && none.phase[2].abs() < 1e-5);
    }

    #[test]
    fn an_aligned_morph_turns_each_frame_so_the_fundamental_starts_at_zero() {
        // Two frames: a fundamental and a third harmonic, the whole frame turned by different
        // amounts. Aligned, the morph's frames all start the fundamental at phase zero.
        let shifted = |turn: f64| -> Vec<f64> {
            let one = phased(1, 0.7, turn);
            let three = phased(3, 0.3, 3.0 * turn + 0.4);
            one.iter().zip(&three).map(|(a, b)| a + b).collect()
        };
        let mut frames = keyed(&shifted(0.5), &shifted(-1.9), 4);
        fill(&mut frames, Morph::Aligned, &mut TestFourier).expect("two keys");
        for index in 1..3 {
            let bins = analyse(frames.frame(index).expect("a frame"), &mut TestFourier);
            assert!(bins.phase[0].abs() < 1e-5, "{index}");
            assert!((bins.magnitude[0] - 0.7).abs() < 1e-5);
            assert!((bins.magnitude[2] - 0.3).abs() < 1e-5);
            assert!((bins.phase[2] - 0.4).abs() < 1e-5);
        }
    }

    #[test]
    fn a_harmonic_wipe_changes_the_low_partials_first() {
        // From harmonics 1 and 40 to nothing at all but a quiet harmonic 41: early in the wipe,
        // harmonic 1 has already gone and harmonic 40 has not.
        let mut first = partial(1, 0.5);
        for (value, add) in first.iter_mut().zip(partial(40, 0.5)) {
            *value += add;
        }
        let mut frames = keyed(&first, &partial(41, 0.01), 11);
        fill(&mut frames, Morph::Harmonic, &mut TestFourier).expect("two keys");
        let early = analyse(frames.frame(3).expect("a frame"), &mut TestFourier);
        assert!(early.magnitude[0] < 0.01, "{}", early.magnitude[0]);
        assert!(early.magnitude[39] > 0.49, "{}", early.magnitude[39]);
        let late = analyse(frames.frame(9).expect("a frame"), &mut TestFourier);
        assert!(late.magnitude[39] < 0.25);
    }

    #[test]
    fn a_morph_needs_two_keyframes_and_comes_back_off() {
        let mut frames = Frames::silent(4);
        assert_eq!(
            fill(&mut frames, Morph::Spectral, &mut TestFourier),
            Err(EditError::NoKeys)
        );
        let mut frames = keyed(&partial(1, 0.5), &partial(2, 0.5), 6);
        fill(&mut frames, Morph::Spectral, &mut TestFourier).expect("two keys");
        frames.keep_keys().expect("keys");
        assert_eq!(frames.count(), 2);
        for morph in Morph::ALL {
            assert_eq!(Morph::from_index(morph.index()), Some(morph));
        }
        assert_eq!(Morph::from_index(Morph::ALL.len()), None);
    }
}
