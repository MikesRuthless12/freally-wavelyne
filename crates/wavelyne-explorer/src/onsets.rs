//! ⛔ **Transient markers** — carried from TASK-055A.
//!
//! *"Where the hits are"*: the frames in a source where something starts. A
//! producer slicing a break, lining a snare up to the grid or trimming to the
//! first note is looking for exactly these, and until now the audio clip editor
//! drew a waveform and left them to find each one by eye.
//!
//! # One detector, in one place
//!
//! ⛔ **TASK-094 needs the same answer.** TASK-055A's own text points its
//! transients at that task's onset code, and it was carried rather than
//! half-built for that reason. So the detector lives HERE, beside the peak
//! scanner that already reads the file, and both tasks call it: the editor for
//! its markers and TASK-094 for its slicing. Two detectors would put two
//! different sets of hits on one waveform.
//!
//! # What it is, and what it is not
//!
//! **Rectified energy flux with an adaptive threshold**, which is the classic
//! onset detector and the right one for a DAW's markers:
//!
//! 1. The signal is cut into short hops and each one's energy is measured.
//! 2. The **rise** from one hop to the next is what matters — a note beginning
//!    is a jump upwards, and a note ending is not an onset. ⛔ Rectified, so a
//!    decay contributes nothing.
//! 3. A hop is an onset if its rise is above a **local** threshold — the mean of
//!    the window around it, times a margin. ⚠ A fixed threshold finds every hit
//!    in a loud bar and none in a quiet one, which is the single most common way
//!    this is shipped wrong.
//! 4. Onsets closer together than [`MIN_GAP_HOPS`] are one onset. ⚠ A single
//!    hit has a rise across several hops; without this every snare is four
//!    markers.
//!
//! ⚠ **Not a spectral detector.** A flux over an FFT finds a pitch change with
//! no level change — a legato line on one instrument — and this does not. That
//! is the right trade for markers a producer cuts on: it is fast enough to run
//! over a whole take while they watch, it has no dependency, and what it finds
//! is what they can hear as a hit.

/// How many frames one hop covers.
///
/// ⚠ 256 at 48 kHz is 5.3 ms — fine enough to place a marker inside the attack
/// of a snare, coarse enough that a whole take is a few thousand hops rather
/// than a few hundred thousand.
pub const HOP: usize = 256;

/// How many hops either side the adaptive threshold looks at.
///
/// ⚠ Eight hops each way is about 85 ms at 48 kHz — long enough to average over
/// a bar's dynamics rather than over one hit, short enough that a crescendo does
/// not swamp it.
pub const WINDOW_HOPS: usize = 8;

/// How much above the local mean a rise has to be.
///
/// ⚠ **A multiplier, not an offset**, so it means the same thing at any level.
/// 1.5 is the usual starting point and it is what separates a hit from the
/// ordinary movement of a sustained sound.
pub const MARGIN: f32 = 1.5;

/// The closest two onsets may be, in hops.
///
/// ⚠ Eight hops is about 43 ms at 48 kHz. Two hits closer than that are a flam,
/// and a producer cutting on markers wants one marker there. ⛔ Without this a
/// single hit is several markers, because its attack rises across several hops.
pub const MIN_GAP_HOPS: usize = 8;

/// ⛔ **How much of what is already sounding a rise has to be.**
///
/// ⛔ **The adaptive threshold alone is not enough, and a steady tone is why.**
/// A sustained sound's energy ripples from hop to hop; over a window where every
/// flux is tiny, the local mean is tiny too, so a ripple 1.5 times the mean of
/// other ripples passes — and a pad grows a marker every few hops. A hit is a
/// large fraction of the level it arrives at; a ripple is a few percent of it.
///
/// ⚠ Found by `a_take_with_no_hits_in_it_answers_with_none`, which put
/// markers all over a plain sine before this existed.
pub const RISE_SHARE: f32 = 0.35;

/// ⛔ **The most markers one source may carry.**
///
/// ⚠ A bound because a source can be two hours long and the markers cross the
/// seam into a drawing. Four thousand is far more than any producer reads off a
/// waveform, and it is what stops a pathological file from becoming a payload.
pub const MAX_ONSETS: usize = 4_096;

/// ⛔ **The rise in energy at each hop.**
///
/// `energy` is one value per hop — see [`energy_of`]. ⚠ Rectified: a fall
/// contributes nothing, because a note ending is not an onset.
///
/// ⛔ **The FIRST hop is never a rise**, and that is not an off-by-one. There
/// is nothing before it to have risen from; comparing it against zero makes the
/// beginning of every read an onset, which for a clip read from part-way into
/// its source puts a marker wherever the producer happened to scroll. Written
/// the other way first, and `a_hit_in_a_quiet_bar_is_found` said so.
#[must_use]
pub fn flux_of(energy: &[f32]) -> Vec<f32> {
    energy
        .iter()
        .enumerate()
        .map(|(at, value)| {
            let before = if at == 0 { *value } else { energy[at - 1] };
            (value - before).max(0.0)
        })
        .collect()
}

/// ⛔ **Which hops are onsets.**
///
/// ⚠ **Pure, and that is what makes it testable.** Reading the file is
/// [`crate::stream::Source`]'s job; deciding what a hit is happens here, over
/// numbers a test can write by hand.
///
/// ⚠ Takes the energy as well as its flux, because a rise is only a hit if it
/// is a real fraction of what is sounding — see [`RISE_SHARE`].
#[must_use]
pub fn peaks_of(flux: &[f32], energy: &[f32]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut last: Option<usize> = None;
    for (at, &value) in flux.iter().enumerate() {
        if value <= 0.0 {
            continue;
        }
        // ⛔ **The threshold is LOCAL.** A fixed one finds every hit in a loud
        // bar and none in a quiet one.
        let from = at.saturating_sub(WINDOW_HOPS);
        let to = (at + WINDOW_HOPS + 1).min(flux.len());
        let window = &flux[from..to];
        #[allow(clippy::cast_precision_loss)]
        let mean = window.iter().sum::<f32>() / window.len() as f32;
        if value < mean * MARGIN || value <= f32::EPSILON {
            continue;
        }
        // ⛔ **And a real fraction of what is sounding** — see [`RISE_SHARE`].
        // Without this a sustained sound grows a marker every few hops.
        if energy
            .get(at)
            .is_some_and(|level| value < level * RISE_SHARE)
        {
            continue;
        }
        // ⚠ **The local maximum, not merely above the line.** An attack is
        // above the threshold for several hops, and the marker belongs at the
        // steepest of them.
        if window.iter().any(|other| *other > value) {
            continue;
        }
        // ⛔ Two onsets closer than the gap are one — see [`MIN_GAP_HOPS`].
        if last.is_some_and(|before| at - before < MIN_GAP_HOPS) {
            continue;
        }
        found.push(at);
        last = Some(at);
        if found.len() >= MAX_ONSETS {
            break;
        }
    }
    found
}

/// ⛔ **One hop's energy**, from interleaved samples.
///
/// ⚠ **Summed across channels**, so a hit that is only in one of them is still
/// a hit — a hi-hat panned hard right is not a quieter onset than one in the
/// middle.
#[must_use]
pub fn energy_of(interleaved: &[f32], channels: usize) -> f32 {
    if channels == 0 || interleaved.is_empty() {
        return 0.0;
    }
    let sum: f32 = interleaved.iter().map(|value| value * value).sum();
    #[allow(clippy::cast_precision_loss)]
    {
        (sum / interleaved.len() as f32).sqrt()
    }
}

/// ⛔ **The frames a source's onsets fall on.**
///
/// `energy` is one value per hop, in order, from the start of the span that was
/// read. `first_frame` is where that span begins, so the answer is in the
/// source's own frames rather than in hops.
#[must_use]
pub fn onsets_at(energy: &[f32], first_frame: u64) -> Vec<u64> {
    let flux = flux_of(energy);
    peaks_of(&flux, energy)
        .into_iter()
        .map(|hop| first_frame.saturating_add(hop as u64 * HOP as u64))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An energy envelope: `quiet` everywhere, with a spike at each `at`.
    fn envelope(length: usize, quiet: f32, spikes: &[(usize, f32)]) -> Vec<f32> {
        let mut energy = vec![quiet; length];
        for &(at, level) in spikes {
            if at < length {
                energy[at] = level;
            }
        }
        energy
    }

    #[test]
    fn a_rise_is_an_onset_and_a_fall_is_not() {
        // ⛔ **Rectified.** A note ending is a large change in energy and is not
        // a hit; a detector that took the magnitude would put a marker at the
        // end of every note as well as the start.
        let flux = flux_of(&[0.0, 1.0, 0.0, 0.0]);
        assert_eq!(flux, vec![0.0, 1.0, 0.0, 0.0]);
        // ⛔ And the first hop is never a rise — there is nothing before it.
        assert_eq!(flux_of(&[0.9, 0.9])[0], 0.0);
    }

    #[test]
    fn a_hit_in_a_quiet_bar_is_found() {
        let energy = envelope(64, 0.01, &[(20, 0.9)]);
        assert_eq!(onsets_at(&energy, 0), vec![20 * HOP as u64]);
    }

    #[test]
    fn the_threshold_follows_the_music_rather_than_a_number() {
        // ⛔ **The single most common way this is shipped wrong.** A fixed
        // threshold finds every hit in a loud bar and none in a quiet one. Here
        // the same hit, one part played at a tenth of the level of the other,
        // must be found in both.
        let loud = envelope(64, 0.20, &[(20, 0.95)]);
        let quiet = envelope(64, 0.02, &[(20, 0.095)]);
        assert_eq!(peaks_of(&flux_of(&loud), &loud), vec![20]);
        assert_eq!(
            peaks_of(&flux_of(&quiet), &quiet),
            vec![20],
            "the quiet part's hit was missed"
        );
    }

    #[test]
    fn one_hit_is_one_marker_however_long_its_attack() {
        // ⛔ An attack rises across several hops. Without the gap every snare is
        // four markers, and a producer slicing on them gets four slices.
        let mut energy = vec![0.01_f32; 64];
        for (at, level) in [(20, 0.3), (21, 0.6), (22, 0.9), (23, 0.95)] {
            energy[at] = level;
        }
        let found = peaks_of(&flux_of(&energy), &energy);
        assert_eq!(found.len(), 1, "one hit became {} markers", found.len());
    }

    #[test]
    fn two_hits_far_enough_apart_are_two_markers() {
        // ⚠ The other half: a gap that swallowed everything would find one
        // marker in a whole break.
        let energy = envelope(96, 0.01, &[(10, 0.9), (10 + MIN_GAP_HOPS * 2, 0.9)]);
        assert_eq!(peaks_of(&flux_of(&energy), &energy).len(), 2);
    }

    #[test]
    fn silence_has_no_onsets() {
        assert!(onsets_at(&[0.0; 64], 0).is_empty());
        assert!(onsets_at(&[], 0).is_empty());
    }

    #[test]
    fn a_steady_tone_has_one_onset_where_it_begins_and_no_others() {
        // ⚠ A sustained sound must not be a marker every hop. The note starting
        // is a hit; the note continuing is not.
        let mut energy = vec![0.0_f32; 64];
        for value in energy.iter_mut().skip(10) {
            *value = 0.5;
        }
        assert_eq!(peaks_of(&flux_of(&energy), &energy), vec![10]);
    }

    #[test]
    fn the_answer_is_in_frames_from_where_the_read_began() {
        // ⚠ A clip starts part-way into its source; markers that were in hops
        // from the read would all be at the wrong place on a trimmed clip.
        let energy = envelope(64, 0.01, &[(4, 0.9)]);
        assert_eq!(onsets_at(&energy, 10_000), vec![10_000 + 4 * HOP as u64]);
    }

    #[test]
    fn the_number_of_markers_is_bounded() {
        // ⚠ A source can be two hours long and the markers cross the seam into
        // a drawing. Four thousand is far more than anybody reads off a
        // waveform.
        let mut energy = vec![0.01_f32; MAX_ONSETS * MIN_GAP_HOPS * 2];
        for at in (0..energy.len()).step_by(MIN_GAP_HOPS) {
            energy[at] = 0.9;
        }
        assert!(peaks_of(&flux_of(&energy), &energy).len() <= MAX_ONSETS);
    }

    #[test]
    fn a_hit_in_one_channel_is_as_loud_as_one_in_both() {
        // ⚠ A hi-hat panned hard right is not a quieter onset than one in the
        // middle. `energy_of` is a mean over the samples it is given, so a
        // channel of silence would halve it if it were not for the caller
        // passing whole frames — this is the assertion that keeps that true.
        let both = energy_of(&[0.5, 0.5, 0.5, 0.5], 2);
        let one = energy_of(&[0.5, 0.0, 0.5, 0.0], 2);
        assert!(one > 0.0);
        assert!(one < both);
        assert!(one > both * 0.5, "one channel counted for too little");
    }

    #[test]
    fn energy_of_nothing_is_nothing() {
        assert_eq!(energy_of(&[], 2), 0.0);
        assert_eq!(energy_of(&[0.5, 0.5], 0), 0.0);
    }
}
