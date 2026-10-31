//! The four parts as the shared engine names them, and the notes it writes for
//! each, folded onto the keyboard and numbered.
//!
//! ▶ **What the lessons and the planners kept of Handscore's `generate`**
//! (Phase M1, TASK-315). That module wrote a four-part loop through MIDI
//! Master's `engine::compose`; ⛔ no generator is built into Wavelyne (owner,
//! 2026-10-28: MIDI Master ships with it as its generator), so the loop's
//! writer was left out of the import. These are the pieces of it that write
//! nothing: the song's stage, the arrangers, the Song view's clips and the SMF
//! writer read a song through them. Each is byte for byte the function it was.

use engine::pattern::{Lane, LaneTrack, Note, Part as EnginePart, Pattern};

use crate::model::{Arrangement, Origin, Part, PartKind, PlayedNote, PIANO_HIGH, PIANO_LOW};

/// The label a Bass part carries when the song's 808 plays the bassline.
pub const BASSLINE_808: &str = "Bassline (808)";

/// The engine's part a stage's part plays as.
pub fn engine_part(kind: PartKind) -> EnginePart {
    match kind {
        PartKind::Chords => EnginePart::Chords,
        PartKind::Melody => EnginePart::Melody,
        PartKind::Counter => EnginePart::Counter,
        PartKind::Bass => EnginePart::Bass,
    }
}

/// The engine's lane a stage's part is written on.
#[must_use]
pub fn lane(kind: PartKind) -> Lane {
    match kind {
        PartKind::Chords => Lane::Chords,
        PartKind::Melody => Lane::Melody,
        PartKind::Counter => Lane::Counter,
        PartKind::Bass => Lane::Bass,
    }
}

/// The notes of `lane` in `lanes`, folded onto the piano, sorted, ids from 0.
pub(crate) fn notes_of(lanes: &[LaneTrack], lane: Lane, loop_ticks: u32) -> Vec<PlayedNote> {
    let mut notes: Vec<PlayedNote> = lanes
        .iter()
        .filter(|track| track.lane == lane)
        .flat_map(|track| &track.notes)
        .filter(|n| n.start_tick < loop_ticks && n.len_ticks > 0)
        .map(|n| {
            let mut note = PlayedNote {
                id: 0,
                start_tick: n.start_tick,
                // A note never rings past the loop's end: the next pass starts there.
                len_ticks: n.len_ticks.min(loop_ticks - n.start_tick),
                pitch: n.pitch,
                vel: n.vel.clamp(1, 127),
                // The 808's slides (Handscore's PRD FR-067), the target moved with the
                // note's octave: a bass glides along its string, a keyboard plays MIDI
                // Master's pair (`crate::slides`).
                slide_to: n.slide_to_pitch,
                slide_ms: n.slide_ms,
                slide_overlap_ticks: n.slide_overlap_ticks,
            };
            crate::arrange::moved(&mut note, fold(n.pitch));
            let pitch = note.pitch;
            note.slide_to = note
                .slide_to
                .filter(|to| (PIANO_LOW..=PIANO_HIGH).contains(to) && *to != pitch);
            note
        })
        .collect();
    // Folding can land two copies of one note on one key at one tick.
    crate::model::one_a_moment(&mut notes);
    notes
}

/// A pitch moved by octaves into the piano's 21–108.
pub fn fold(pitch: u8) -> u8 {
    let mut p = pitch;
    while p < PIANO_LOW {
        p += 12;
    }
    while p > PIANO_HIGH {
        p -= 12;
    }
    p
}

/// Each of `parts` keeps the mute, solo, lock and mix its strip has in `previous`.
pub(crate) fn carry_mix(parts: &mut [Part], previous: &Arrangement) {
    for part in parts {
        if let Some(was) = previous.parts.iter().find(|p| p.kind == part.kind) {
            part.muted = was.muted;
            part.solo = was.solo;
            part.locked = part.locked || was.locked;
            part.level = was.level;
            part.pan = was.pan;
            part.sound = was.sound;
            part.compressor = was.compressor;
            part.envelopes.clone_from(&was.envelopes);
        }
    }
}

/// The seed a part of `a` was made at when it says none: a generated record's song seed.
///
/// ▶ This one and the two below came from Handscore's `dream.rs` (Re-Dream,
/// left out of the import): a song's *Send to section* (`song::fill`) still
/// writes a loop's parts as the engine's patterns through them.
fn song_seed_of(a: &Arrangement) -> u64 {
    match a.origin {
        Origin::Generated { song_seed, .. } => song_seed,
        _ => a.id,
    }
}

/// `lanes` of `a` as the engine's pattern of `part`, made at `seed`.
// ⚠ The one `expect` is an invariant, not a failure path: every field the
// engine's `Pattern` requires is written here from a typed value.
#[allow(clippy::expect_used)]
fn pattern_with(
    a: &Arrangement,
    id: &str,
    part: EnginePart,
    seed: u64,
    lanes: Vec<LaneTrack>,
) -> Pattern {
    serde_json::from_value(serde_json::json!({
        "id": id,
        "part": part,
        "artistId": "",
        "seed": seed.to_string(),
        "songSeed": seed.to_string(),
        "bars": a.bars,
        "bpm": a.bpm,
        "timeSigNum": a.time_sig.0,
        "timeSigDen": a.time_sig.1,
        "keyRoot": a.key_root,
        "scale": a.scale,
        "lanes": lanes,
        "ppq": a.ppq,
    }))
    .expect("a part reads as the engine's pattern")
}

/// `part` of `a` as the engine's pattern.
pub(crate) fn pattern_of(a: &Arrangement, part: &Part) -> Pattern {
    let notes: Vec<Note> = part.notes.iter().map(PlayedNote::to_engine).collect();
    pattern_with(
        a,
        // ⚠ The id's `handscore-` stem is kept: songs saved by Handscore name
        // their clips so, and a clip's id is never shown.
        &format!("handscore-{:?}", part.kind).to_lowercase(),
        engine_part(part.kind),
        part.take_seed.unwrap_or_else(|| song_seed_of(a)),
        vec![LaneTrack {
            lane: lane(part.kind),
            notes,
        }],
    )
}

/// Give every note an id, part by part in sheet order, stable for this content.
pub fn number(arrangement: &mut Arrangement) {
    let mut id = 0;
    for part in &mut arrangement.parts {
        for note in &mut part.notes {
            note.id = id;
            id += 1;
        }
    }
    // The drums after the parts: every hit an id of its own too.
    for note in arrangement.drums.iter_mut().flat_map(|d| &mut d.notes) {
        note.id = id;
        id += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ▶ Moved from Handscore's `generate.rs` with `fold` itself (TASK-315): the
    /// module it sat in was the generator, which stayed out of the import.
    #[test]
    fn a_pitch_folds_by_octaves_onto_the_keyboard() {
        assert_eq!(fold(20), 32);
        assert_eq!(fold(21), 21);
        assert_eq!(fold(108), 108);
        assert_eq!(fold(127), 103);
    }
}
