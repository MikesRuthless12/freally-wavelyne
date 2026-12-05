//! ⛔ **A synth bass plays the note that is written** (TASK-252; owner,
//! 2026-11-03: *"yes"*). The genre defaults' listening sheet (2026-10-28) found
//! every wavetable bass and every expansion synth bass an octave under the
//! note: a line written at E1 sounded at E0, about 20 Hz. Only the modelled
//! basses played the written pitch.
//!
//! The voice is moved last, on the patch that plays, in the acoustic voice only
//! (`presets::expansion::a_bass_plays_the_written_note`): the classic voice is
//! a sound made before, made again byte for byte.
//!
//! Three things are held here:
//! - every sound of the bass family has its fundamental at the note (read off
//!   the patch, all of them);
//! - played, the basses are heard at the note (read off the sound, a sample);
//! - a modelled bass is tuned to the note in every variation (the 808 Sub's
//!   were up to a semitone and a half off).

use freally_library::library::format_id;
use freally_library::pad_tweaks::PadTweaks;
use freally_library::part_fx::{apply_sound, PartSound};
use freally_library::presets::taxonomy::{Family, Genre, Instrument};
use freally_library::presets::{PianoVoice, PresetId, VARIATIONS_PER_COMBO};
use synth::{Patch, SynthEngine};

#[path = "support/pitch.rs"]
mod pitch;
use pitch::{note_name, sounded, Sounded};

const SR: f32 = 48_000.0;
/// E1, the note the sheet found sounding at E0, and the E above it.
const NOTES: [u8; 2] = [28, 40];
/// How far from the note a bass may be read and still be in its octave.
const NEAR_CENTS: f32 = 200.0;

fn basses() -> impl Iterator<Item = Instrument> {
    Instrument::ALL
        .iter()
        .copied()
        .filter(|instrument| instrument.family() == Family::Bass)
}

/// The patch a part plays for this preset: the preset, then the part's own
/// sound at its defaults (the sheet's `as_played`).
fn as_played(id: &PresetId) -> Patch {
    let mut patch = id.build();
    let sound = PartSound {
        preset: Some(format_id(id)),
        ..PartSound::default()
    };
    apply_sound(&mut patch, &sound, &PadTweaks::default().adsr);
    patch
}

/// One note of `patch`, read. ⚠ A new engine each time: the oscillators and
/// the drift run free, so a reading on a used engine depends on what it played.
fn played(patch: &Patch, note: u8) -> Sounded {
    let mut engine = SynthEngine::new(SR);
    engine.set_patch(patch.clone());
    let (left, right) = engine.render_note(note, 0.8, 0.8, 0.0);
    let mono: Vec<f32> = left
        .iter()
        .zip(&right)
        .map(|(l, r)| 0.5 * (l + r))
        .collect();
    sounded(note, &mono, SR)
}

/// The octave a wavetable voice's fundamental sits at, against the note: its
/// sub oscillator's where the voice is written around one, else its main
/// oscillator's. ⚠ The test's own statement of the rule, not the library's.
fn fundamental(patch: &Patch) -> i32 {
    if patch.sub.enabled && patch.sub.level >= 0.3 * patch.osc_a.level {
        patch.sub.octave
    } else {
        patch.osc_a.octave
    }
}

/// Every sound in the bass family: none has its fundamental under the note,
/// the oscillators moved together (a Reese's two saws still beat), and nothing
/// moved that was not under.
#[test]
fn no_bass_has_its_fundamental_under_the_note() {
    let mut under = Vec::new();
    let mut moved = 0usize;
    for instrument in basses() {
        for &genre in Genre::ALL {
            for variation in 0..VARIATIONS_PER_COMBO {
                let id = PresetId::new(instrument, genre, variation);
                let plays = id.build();
                if plays.engine.is_modelled() {
                    continue;
                }
                let classic = id.build_with(PianoVoice::Classic);
                let up = plays.osc_a.octave - classic.osc_a.octave;
                assert_eq!(
                    (
                        plays.osc_b.octave - classic.osc_b.octave,
                        plays.sub.octave - classic.sub.octave
                    ),
                    (up, up),
                    "{}: its oscillators moved apart",
                    id.name()
                );
                if fundamental(&plays) < 0 {
                    under.push(format!("{} ({})", id.name(), fundamental(&plays)));
                }
                if up != 0 {
                    moved += 1;
                    assert!(up > 0, "{} moved down", id.name());
                    assert_eq!(fundamental(&plays), 0, "{} moved past the note", id.name());
                }
            }
        }
    }
    // The classic voice is the sound as it was: these sat under the note.
    assert!(moved > 100_000, "only {moved} bass sounds were moved");
    assert!(
        under.is_empty(),
        "{} bass sounds sit under the note, the first: {}",
        under.len(),
        under[0]
    );
}

/// Played, a bass is heard at the note. The signature sound and one from the
/// bass grid (TASK-235), in a genre whose weight adds a layer under the bass
/// (Trap) and one whose does not, at both notes.
///
/// ⚠ Within two semitones of the note, or where the reader places it (over a
/// sub layer, on a strong second harmonic): the question here is the octave.
/// The reader's own 50 cents is for a clean tone, and these are not: an analog
/// row's main oscillator drifts by up to 33 cents against its sub, a Reese
/// beats, and a second oscillator a tenth or a twelfth over the first bends the
/// period that is found (a sixth of the notes read 50 to 200 cents away).
///
/// ⚠ One note in fifty may be unplaced, and 13 of 1,680 are: a neuro bass
/// folding its own wave, and the contra voices' fourteenth sounds, whose
/// oscillator two octaves under the sub is nearly as loud as the sub. Before
/// the fix eight notes in nine were read under the note.
#[test]
fn a_bass_is_heard_at_the_note_that_is_written() {
    let mut heard = 0usize;
    let mut elsewhere = Vec::new();
    for instrument in basses() {
        for genre in [Genre::Trap, Genre::House] {
            for variation in [0, 13] {
                let id = PresetId::new(instrument, genre, variation);
                let patch = as_played(&id);
                for note in NOTES {
                    let found = played(&patch, note);
                    heard += 1;
                    let near = found.cents().is_some_and(|off| off.abs() <= NEAR_CENTS);
                    if !near && !found.tracking().plays_the_note() {
                        elsewhere.push(format!("{}: {}", id.name(), found.words()));
                    }
                }
            }
        }
    }
    assert!(heard > 1_000, "only {heard} notes were played");
    assert!(
        elsewhere.len() * 50 <= heard,
        "{} of {heard} notes are not heard at the written {} or {}:\n{}",
        elsewhere.len(),
        note_name(NOTES[0]),
        note_name(NOTES[1]),
        elsewhere.join("\n")
    );
}

/// A modelled bass is tuned to the note it is given, in every variation: the
/// tour that moves a drum's tuning by up to a semitone and a half moved the
/// 808 Sub's too, and it is played as a bass line.
#[test]
fn a_modelled_bass_is_in_tune_in_every_variation() {
    let mut off = Vec::new();
    let mut heard = 0usize;
    for instrument in basses() {
        for variation in 0..VARIATIONS_PER_COMBO {
            let id = PresetId::new(instrument, Genre::Trap, variation);
            let patch = as_played(&id);
            if !patch.engine.is_modelled() {
                break;
            }
            let found = played(&patch, NOTES[1]);
            heard += 1;
            if !found.tracking().plays_the_note() {
                off.push(format!("{}: {}", id.name(), found.words()));
            }
        }
    }
    assert!(
        heard >= 4 * VARIATIONS_PER_COMBO,
        "only {heard} notes were played"
    );
    assert!(
        off.is_empty(),
        "{} of {heard}:\n{}",
        off.len(),
        off.join("\n")
    );
}
