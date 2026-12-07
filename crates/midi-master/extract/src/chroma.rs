//! ⛔⛔ **No chord and no key named from a recording — retired 2026-12-05, the owner's word.**
//!
//! This module (TASK-058F) read a recording's chroma with a Goertzel bank and named the
//! progression against twenty-four chord templates, and the key against key profiles: the
//! extractor's chords part, the intake's key, the Reference reading's key and chord per bar.
//! Sunhouse's US 10,283,101 B2 (in force to 2035-09-25) claims an audio event classified by
//! comparing its features with expected ones, stored
//! profiles among them; naming a chord or a key from a chroma is that shape, so it was taken
//! out (`docs/legal-review.md`, *Patents*). A chords part still comes from a MIDI file, whose
//! notes say what was played; a key from a recording comes from nowhere.
//!
//! What stays: the Goertzel bin and the Hann table the counter-line's pitch measurement
//! ([`crate::counter`]) shares. ⛔ Do not bring back a chord or key classifier before the
//! patent ends, and only after a new search.

/// The energy of one frequency in one frame, from its Goertzel coefficient.
///
/// ⚠ **The frame arrives Hann-windowed** ([`hann`], applied once for every bin). A *rectangular* window would leak a strong note
/// across five or six neighbouring bins, and five neighbouring semitones is most
/// of a chord, so an un-windowed bank finds every triad in every sustained note.
pub(crate) fn goertzel(windowed: &[f32], coefficient: f32) -> f32 {
    let (mut previous, mut older) = (0.0_f32, 0.0_f32);
    for sample in windowed {
        let value = sample + coefficient * previous - older;
        older = previous;
        previous = value;
    }
    (previous * previous + older * older - coefficient * previous * older).max(0.0)
}

/// A Hann window `window` samples long — the table every frame is multiplied
/// by (built once, never per bin).
pub(crate) fn hann(window: usize) -> Vec<f32> {
    (0..window)
        .map(|at| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * at as f32 / window as f32).cos())
        .collect()
}
