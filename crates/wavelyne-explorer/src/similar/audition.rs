//! ⛔ **A, B AND A+B** — the reference, the look-alike, or both together, heard through the
//! explorer's own preview voice (FR-040–041; the panel's three-way switch).
//!
//! ⚠ **A+B is lined up**: the search measured where the look-alike's sound starts against the
//! reference's (a padded copy starts later), and the pair is played from the same moment of the
//! sound, each at half level so two copies of a loud sample do not clip. ⚠ Nothing here runs on
//! the audio thread: the buffers are made on a worker and handed to the voice whole.

use std::path::Path;

use serde::Deserialize;
use ts_rs::TS;

use super::Unprintable;

/// ⛔ **Which of the pair is heard.**
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum SimilarSide {
    /// The reference.
    A,
    /// The look-alike.
    B,
    /// Both, lined up.
    Both,
}

/// ⛔ The longest an audition plays, in seconds.
pub const LONGEST_SECONDS: f64 = 30.0;

/// ⛔ **A sound as interleaved stereo at `rate`** — mono doubled, more than two channels folded
/// to their first two.
///
/// # Errors
/// [`Unprintable::Unreadable`] when it cannot be opened or decoded.
pub fn stereo(path: &Path, rate: u32) -> Result<Vec<f32>, Unprintable> {
    let mut source =
        crate::stream::Source::open_at(path, rate).map_err(|_| Unprintable::Unreadable)?;
    let channels = usize::from(source.channels().max(1));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let bound = (LONGEST_SECONDS * f64::from(rate)) as u64;
    let frames = usize::try_from(source.frames_out().min(bound)).unwrap_or(0);
    let mut interleaved = vec![0.0_f32; frames * channels];
    let read = source
        .read_at(0, &mut interleaved)
        .map_err(|_| Unprintable::Unreadable)?;
    let mut out = Vec::with_capacity(read * 2);
    for frame in interleaved[..read * channels].chunks_exact(channels) {
        let left = frame[0];
        let right = if channels > 1 { frame[1] } else { frame[0] };
        out.push(left);
        out.push(right);
    }
    Ok(out)
}

/// ⛔⛔ **THE PAIR TOGETHER**: `a` and `b` (interleaved stereo), `b` moved `lag` frames earlier
/// (its sound starts that much later in its file), each at half level.
#[must_use]
pub fn together(a: &[f32], b: &[f32], lag: i64) -> Vec<f32> {
    let (skip_a, skip_b) = if lag >= 0 {
        (0, usize::try_from(lag).unwrap_or(0) * 2)
    } else {
        (usize::try_from(-lag).unwrap_or(0) * 2, 0)
    };
    let a = a.get(skip_a..).unwrap_or(&[]);
    let b = b.get(skip_b..).unwrap_or(&[]);
    let length = a.len().max(b.len());
    (0..length)
        .map(|i| 0.5 * (a.get(i).copied().unwrap_or(0.0) + b.get(i).copied().unwrap_or(0.0)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pair_is_lined_up_by_the_lag_and_halved() {
        // ⚠ B is A padded with two frames of silence: lined up, they add exactly.
        let a = [1.0, 1.0, 0.5, 0.5];
        let b = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.5, 0.5];
        let both = together(&a, &b, 2);
        assert_eq!(both, vec![1.0, 1.0, 0.5, 0.5]);
        // And the other way: the reference is the padded one.
        assert_eq!(together(&b, &a, -2), vec![1.0, 1.0, 0.5, 0.5]);
    }

    #[test]
    fn the_longer_of_the_two_plays_to_its_end() {
        let both = together(&[1.0, 1.0], &[0.2, 0.2, 0.4, 0.4], 0);
        assert_eq!(both, vec![0.6, 0.6, 0.2, 0.2]);
    }
}
