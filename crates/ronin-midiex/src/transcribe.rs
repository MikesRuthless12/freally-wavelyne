//! ⛔⛔ **AUDIO INTO NOTES** — TASK-099A, the half a producer sees.
//!
//! ▶ **Owner, 2026-09-03:** *"i just need to do audio to midi and midi to audio
//! that contains an instrument within the arrangement view when the audio/midi
//! clip is right clicked."*
//!
//! [`onset`](crate::onset) says **where** a note starts and
//! [`pitch`](crate::pitch) says **what** it is; this joins them into notes with
//! lengths, in **seconds** — the project turns seconds into ticks against its own
//! tempo map, exactly as a dropped `.mid` does.
//!
//! # ⛔ FR-054: it will be imperfect and it must SAY so
//!
//! ⚠ A chord, a reverb tail and a rolled strum all defeat monophonic tracking.
//! ▶ So this reports **how much of the clip it could not read** — see
//! [`Transcription::unpitched`] — and the product tells the producer rather than
//! handing them a confident wrong answer. **The conversion is a starting point
//! somebody edits.**

use crate::onset;
use crate::pitch;

/// One note, in seconds from the start of the clip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// When it starts.
    pub start: f64,
    /// How long it lasts. ⚠ Never zero — see [`MIN_NOTE_SECONDS`].
    pub duration: f64,
    /// MIDI note number.
    pub key: u8,
    /// MIDI velocity, 1–127.
    pub velocity: u8,
}

/// What a clip turned out to hold.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Transcription {
    /// The notes, in time order.
    pub notes: Vec<Note>,
    /// ⛔ **How many onsets had no pitch this could read.**
    ///
    /// ⚠ **Reported, not hidden.** A drum loop transcribes to *nothing* and that
    /// is the honest answer; a producer who is told *"six of eight were
    /// unpitched"* knows why, and one who is handed two notes does not.
    pub unpitched: usize,
}

/// ⛔ **The shortest note this will emit.** ⚠ Below this the model refuses it on
/// apply, and a note shorter than a fast attack is a click rather than a pitch.
pub const MIN_NOTE_SECONDS: f64 = 0.03;

/// ⛔ **How much audio after an onset is used to decide its pitch.**
///
/// ⚠ **93 ms at 48 kHz**, and the number is forced from both sides: it must hold
/// **two periods of the lowest note** this looks for (40 Hz is 50 ms) or the
/// difference function has nothing to compare, and it must be short enough to
/// end before the *next* note in a moderately fast line.
pub const PITCH_WINDOW_SECONDS: f64 = 0.093;

/// ⛔ **How far past an onset the attack is skipped before pitching.**
///
/// ⚠ **A real instrument's first few milliseconds are noise** — a pick, a
/// hammer, a breath — and pitching them reads the transient rather than the
/// note. ▶ Skipping the attack is the difference between a bass line and a list
/// of unpitched thuds.
pub const ATTACK_SKIP_SECONDS: f64 = 0.02;

/// ⛔⛔ **TURN ONE CHANNEL OF AUDIO INTO NOTES.**
///
/// ⚠ **Mono in.** How to fold a stereo clip is a question about the material,
/// and the caller answers it.
#[must_use]
pub fn transcribe(samples: &[f32], sample_rate: f64) -> Transcription {
    if sample_rate <= 0.0 {
        return Transcription::default();
    }
    let onsets = onset::detect(samples, sample_rate);
    let mut notes: Vec<Note> = Vec::new();
    let mut unpitched = 0_usize;

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let skip = (ATTACK_SKIP_SECONDS * sample_rate) as usize;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let window = (PITCH_WINDOW_SECONDS * sample_rate) as usize;

    for (index, onset) in onsets.iter().enumerate() {
        let from = onset.frame.saturating_add(skip).min(samples.len());
        // ⛔ **Stop at the NEXT onset**, so a fast line does not pitch the note
        // after the one being measured.
        let ceiling = onsets
            .get(index + 1)
            .map_or(samples.len(), |next| next.frame.min(samples.len()));
        let to = from.saturating_add(window).min(ceiling).min(samples.len());
        if to <= from {
            unpitched += 1;
            continue;
        }

        let Some(found) = pitch::of(&samples[from..to], sample_rate) else {
            unpitched += 1;
            continue;
        };
        let Some(key) = pitch::note_of(found.hz) else {
            unpitched += 1;
            continue;
        };

        #[allow(clippy::cast_precision_loss)]
        let start = onset.frame as f64 / sample_rate;
        #[allow(clippy::cast_precision_loss)]
        let end = ceiling as f64 / sample_rate;
        notes.push(Note {
            start,
            // ⚠ **Up to the next onset**, which is what a monophonic line
            // actually does — a note ends when the next one starts.
            duration: (end - start).max(MIN_NOTE_SECONDS),
            key,
            // ⛔ **The onset's own strength**, floored at 1: a zero-velocity note
            // is a note-OFF in MIDI and would vanish.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            velocity: ((onset.strength * 126.0).round() as u8).saturating_add(1),
        });
    }

    Transcription { notes, unpitched }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A note at `hz` for `seconds`, with a noisy attack like a real one.
    fn played(hz: f64, seconds: f64, sample_rate: f64) -> Vec<f32> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let length = (seconds * sample_rate) as usize;
        let mut state = 0x1234_5678_9abc_def0_u64;
        (0..length)
            .map(|index| {
                #[allow(clippy::cast_precision_loss)]
                let time = index as f64 / sample_rate;
                let tone = (std::f64::consts::TAU * hz * time).sin();
                // ⚠ The first 10 ms are a transient, which is what an onset
                // detector needs to see and a pitch tracker must skip.
                let attack = if time < 0.01 {
                    state ^= state << 13;
                    state ^= state >> 7;
                    state ^= state << 17;
                    #[allow(clippy::cast_precision_loss)]
                    let noise = ((state >> 40) as f64 / 8_388_608.0) - 1.0;
                    noise * (1.0 - time / 0.01)
                } else {
                    0.0
                };
                #[allow(clippy::cast_possible_truncation)]
                {
                    ((tone * 0.7 + attack * 0.6) * 0.8) as f32
                }
            })
            .collect()
    }

    /// Two notes back to back.
    fn phrase(sample_rate: f64) -> Vec<f32> {
        let mut samples = played(220.0, 0.5, sample_rate);
        samples.extend(played(330.0, 0.5, sample_rate));
        samples
    }

    #[test]
    fn a_played_note_becomes_a_note_of_the_right_pitch() {
        let found = transcribe(&played(220.0, 0.6, 48_000.0), 48_000.0);
        assert_eq!(found.notes.len(), 1, "{found:?}");
        assert_eq!(found.notes[0].key, 57, "220 Hz is A3");
        assert!(found.notes[0].velocity >= 1);
    }

    #[test]
    fn two_notes_are_two_notes_and_the_first_ends_where_the_second_starts() {
        let found = transcribe(&phrase(48_000.0), 48_000.0);
        assert_eq!(found.notes.len(), 2, "{found:?}");
        assert_eq!(found.notes[0].key, 57);
        assert_eq!(found.notes[1].key, 64, "330 Hz is E4");

        let first = found.notes[0];
        let gap = (first.start + first.duration - found.notes[1].start).abs();
        assert!(gap < 0.05, "the first note does not run up to the second");
    }

    /// ⛔⛔ **A DRUM LOOP TRANSCRIBES TO NOTHING, AND SAYS SO.**
    ///
    /// ▶ FR-054. The failure this guards is the tempting one: falling back to
    /// *some* pitch for an unpitched onset, which hands a producer a melody
    /// their drum loop does not contain.
    #[test]
    fn unpitched_hits_are_counted_rather_than_given_notes() {
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let mut samples = vec![0.0_f32; 48_000];
        for start in [4_000_usize, 16_000, 28_000] {
            for offset in 0..600 {
                let index = start + offset;
                if index >= samples.len() {
                    break;
                }
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                #[allow(clippy::cast_precision_loss)]
                let noise = ((state >> 40) as f32 / 8_388_608.0) - 1.0;
                #[allow(clippy::cast_precision_loss)]
                let decay = 1.0 - offset as f32 / 600.0;
                samples[index] = noise * decay * 0.9;
            }
        }

        let found = transcribe(&samples, 48_000.0);
        assert!(
            found.notes.is_empty(),
            "noise was given {} notes: {found:?}",
            found.notes.len()
        );
        assert!(found.unpitched > 0, "and it did not say so");
    }

    #[test]
    fn silence_transcribes_to_nothing_at_all() {
        let found = transcribe(&vec![0.0; 48_000], 48_000.0);
        assert!(found.notes.is_empty());
        assert_eq!(found.unpitched, 0);
    }

    #[test]
    fn a_rate_of_zero_is_answered_rather_than_divided_by() {
        assert_eq!(
            transcribe(&played(220.0, 0.5, 48_000.0), 0.0),
            Transcription::default()
        );
    }

    #[test]
    fn a_velocity_is_never_zero_because_that_is_a_note_off() {
        let found = transcribe(&phrase(48_000.0), 48_000.0);
        assert!(found.notes.iter().all(|note| note.velocity >= 1));
        assert!(found
            .notes
            .iter()
            .all(|note| note.duration >= MIN_NOTE_SECONDS));
    }
}
