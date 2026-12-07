//! ⛔ **WHICH TRACKS ARE PARTS, FOR *MIX IT FOR ME*** — the ones that play (audio or MIDI).
//!
//! ⛔⛔ **The role table is gone, for good** (2026-12-05). It read a track's name against a
//! written list of words (kick, vocal, bass, pad …) and gave each role stored numbers: *Mix it
//! for me*'s target loudness, a high-pass floor, a compressor's reduction, an echo's note value,
//! a room's length, a ducker's depth. That is what Landr's US 9,304,988 B2 claims (in force to
//! 2034-08-30; claims 1, 3 and 16: semantic information, a classification of what the audio is
//! received from the user interface, picking stored records whose production data set the
//! processing), and its own description gives the same example: *"if kick drum is present,
//! then put equalizer on bass guitar at 100 Hz"*. Under the owner's rule (no live patent, ever)
//! it was taken out: every suggestion now comes from the part's own measurement
//! ([`super::rules`]), and *Mix it for me* leaves each part's level to the producer. ⛔ Do not
//! bring back any table that picks settings by what a track is called or classified as.

use wavelyne_project::track::TrackKind;

/// ⛔ **Whether *Mix it for me* sets this track's cards**: a part that plays (audio or MIDI).
#[must_use]
pub const fn is_a_part(kind: TrackKind) -> bool {
    matches!(kind, TrackKind::Audio | TrackKind::Midi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_is_a_track_that_plays() {
        assert!(is_a_part(TrackKind::Audio));
        assert!(is_a_part(TrackKind::Midi));
        assert!(!is_a_part(TrackKind::Group));
        assert!(!is_a_part(TrackKind::Master));
    }
}
