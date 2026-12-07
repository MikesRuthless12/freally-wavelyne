//! ⛔⛔ **THE SIX NOTE TOOLS** — B5-4, B5-5 and B5-6.
//!
//! ▶ Owner, 2026-09-16: *"ensure that it has any and all other features that
//! Ableton/FL Studio has for their piano rolls across my DAW"*. FL has
//! arpeggiate, strum, flam and chop as piano-roll **tools**; this product had
//! the first two as *devices* only, which is a different thing — a device
//! changes what passes through it and leaves the written notes alone, so a
//! producer cannot then edit the result. Chord and glue were absent entirely.
//!
//! # ⛔⛔ THE PROPERTY THAT MAKES THESE DIFFERENT FROM THE SEVEN OLDER
//! # TRANSFORMS
//!
//! ⚠ Every transform before these answered the **same notes** with different
//! values, so `ops::write_notes` could commit them. These six change the note
//! SET: *flam*, *chop* and *chord* answer more notes than they were given, and
//! *glue* answers fewer. ▶ That is why `ops::replace_notes` exists, and why the
//! assertions here are about **counts and identities** as much as about pitches
//! and ticks.
//!
//! ⛔ **Identity is the subtle half.** A tool that minted a fresh id for a note
//! it merely moved would leave the producer's original absent from the pattern —
//! so an undo, a peer's edit or anything else referring to it would have nothing
//! to put back. Each tool below says which notes keep theirs.

use wavelyne_project::source::Note;
use wavelyne_project::transform;
use wavelyne_project::{ops, AuthorId, NoteId};

// ⚠ Workspace dependencies this test binary does not use.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

const PPQ: u64 = 960;

fn note(start: u64, length: u64, pitch: u8) -> Note {
    // ⚠ `ops::note` already mints a fresh `NoteId`.
    ops::note(AuthorId::nil(), start, length, pitch, 100)
}

/// A C major triad, all three notes on one tick.
fn chord_at(start: u64, length: u64) -> Vec<Note> {
    vec![
        note(start, length, 60),
        note(start, length, 64),
        note(start, length, 67),
    ]
}

/// `(start, length, pitch)` for each note, in a stable order.
fn shape(notes: &[Note]) -> Vec<(u64, u64, u8)> {
    let mut rows: Vec<(u64, u64, u8)> = notes
        .iter()
        .map(|note| (note.start_tick, note.length_ticks, note.pitch))
        .collect();
    rows.sort_unstable();
    rows
}

// ── Arpeggiate — B5-4 ────────────────────────────────────────────────────

#[test]
fn arpeggiate_rolls_a_chord_out_low_to_high() {
    let made = transform::arpeggiate(&chord_at(0, PPQ), PPQ / 4);
    assert_eq!(
        shape(&made),
        vec![(0, 240, 60), (240, 240, 64), (480, 240, 67)],
    );
}

#[test]
fn arpeggiate_leaves_a_melody_line_exactly_as_it_was() {
    // ⛔⛔ **THE ASSERTION THAT MAKES IT AN ARPEGGIO RATHER THAN A DELAY.** ▶ A
    // tool that spread every note by its index would turn a written melody into
    // a ramp — the notes would drift further and further late as the phrase went
    // on, which is not a gesture anybody asked for.
    let line = vec![note(0, 480, 60), note(480, 480, 62), note(960, 480, 64)];
    let made = transform::arpeggiate(&line, PPQ / 4);
    assert_eq!(shape(&made), shape(&line));
}

#[test]
fn arpeggiate_rolls_each_chord_from_its_own_beat() {
    // ⚠ Two chords a bar apart each start where they were written.
    let mut notes = chord_at(0, PPQ);
    notes.extend(chord_at(PPQ * 4, PPQ));
    let made = transform::arpeggiate(&notes, PPQ / 4);
    let starts: Vec<u64> = {
        let mut s: Vec<u64> = made.iter().map(|note| note.start_tick).collect();
        s.sort_unstable();
        s
    };
    assert_eq!(starts, vec![0, 240, 480, 3840, 4080, 4320]);
}

#[test]
fn arpeggiate_keeps_every_note_identity() {
    // ⛔ These are the SAME notes moved. A fresh id would leave the producer's
    // originals absent from the pattern.
    let chord = chord_at(0, PPQ);
    let before: Vec<NoteId> = {
        let mut ids: Vec<NoteId> = chord.iter().map(|note| note.id).collect();
        ids.sort_unstable();
        ids
    };
    let made = transform::arpeggiate(&chord, PPQ / 4);
    let after: Vec<NoteId> = {
        let mut ids: Vec<NoteId> = made.iter().map(|note| note.id).collect();
        ids.sort_unstable();
        ids
    };
    assert_eq!(before, after);
}

// ── Strum — B5-4 ─────────────────────────────────────────────────────────

#[test]
fn a_strum_moves_the_attacks_and_leaves_the_chord_ending_together() {
    // ⛔⛔ **THE DIFFERENCE FROM AN ARPEGGIO, AND IT IS THE WHOLE TOOL.** ▶ An
    // arpeggio gives every note the step as its length; a strum spreads only the
    // attack, so the chord still lands together. A tool that did the first and
    // was called the second would turn a held chord into a row of ticks.
    let made = transform::strum(&chord_at(0, PPQ), 60);
    let mut ends: Vec<u64> = made.iter().map(Note::end_tick).collect();
    ends.sort_unstable();
    assert_eq!(
        ends,
        vec![PPQ, PPQ, PPQ],
        "the chord stopped landing together"
    );

    let mut starts: Vec<u64> = made.iter().map(|note| note.start_tick).collect();
    starts.sort_unstable();
    assert_eq!(starts, vec![0, 60, 120]);
}

#[test]
fn a_negative_spread_strums_downwards() {
    // ⚠ High note first — the other half of the gesture on a real instrument.
    let made = transform::strum(&chord_at(0, PPQ), -60);
    let mut rows: Vec<(u64, u8)> = made
        .iter()
        .map(|note| (note.start_tick, note.pitch))
        .collect();
    rows.sort_unstable();
    assert_eq!(rows, vec![(0, 67), (60, 64), (120, 60)]);
}

#[test]
fn a_strum_never_makes_a_note_of_no_length() {
    // ⚠ A spread wider than the chord's own length would otherwise push a start
    // past its own end — and `check` refuses a zero-length note, so the whole
    // gesture would be refused rather than the one note clamped.
    let made = transform::strum(&chord_at(0, 100), 10_000);
    assert!(made.iter().all(|note| note.length_ticks >= 1));
}

// ── Flam — B5-4 ──────────────────────────────────────────────────────────

#[test]
fn a_flam_adds_a_quieter_grace_note_before_each_one() {
    let made = transform::flam(&[note(480, 480, 38)], 120, AuthorId::nil());
    assert_eq!(made.len(), 2);
    let grace = match made.iter().find(|note| note.start_tick == 360) {
        Some(found) => found,
        None => panic!("no grace note was made: {:?}", shape(&made)),
    };
    // ⛔ **Quieter, or it is a doubled note** — the one thing a flam must not
    // sound like.
    assert!(grace.velocity < 100);
    assert!(grace.velocity >= 1, "a grace note at zero is a note-off");
    assert_eq!(grace.length_ticks, 120);
}

#[test]
fn a_flam_at_the_very_start_of_a_pattern_makes_no_grace_note() {
    // ⚠ **Dropped rather than clamped to zero.** A grace note piled onto tick
    // zero would land ON its principal, which is the doubled note again.
    let made = transform::flam(&[note(0, 480, 38)], 120, AuthorId::nil());
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].start_tick, 0);
}

// ── Chop — B5-4 ──────────────────────────────────────────────────────────

#[test]
fn a_chop_cuts_one_note_into_pieces_that_end_where_it_did() {
    let made = transform::chop(&[note(0, PPQ, 60)], PPQ / 4, AuthorId::nil());
    assert_eq!(
        shape(&made),
        vec![(0, 240, 60), (240, 240, 60), (480, 240, 60), (720, 240, 60)],
    );
}

#[test]
fn a_chop_that_does_not_divide_evenly_still_ends_where_the_note_did() {
    // ⚠ The last piece is whatever is left. A tool that made every piece the
    // full step would lengthen the note a producer chopped.
    let made = transform::chop(&[note(0, 1_000, 60)], 300, AuthorId::nil());
    let end = made.iter().map(Note::end_tick).max();
    assert_eq!(end, Some(1_000));
}

#[test]
fn a_note_shorter_than_one_piece_is_left_alone() {
    // ⚠ Not shortened to the piece size: a chop is a division, and a note with
    // nothing to divide has already been chopped.
    let one = note(0, 100, 60);
    let made = transform::chop(std::slice::from_ref(&one), 240, AuthorId::nil());
    assert_eq!(shape(&made), shape(&[one]));
}

#[test]
fn a_chop_keeps_the_first_pieces_identity_and_is_bounded() {
    // ⛔ **The first piece IS the note.** A chop that minted an id for every
    // piece would leave the original absent, so an undo would have nothing to
    // put back.
    let one = note(0, PPQ * 64, 60);
    let made = transform::chop(std::slice::from_ref(&one), 1, AuthorId::nil());
    assert!(made.iter().any(|note| note.id == one.id));
    // ⛔ And bounded, or a one-tick piece size over a long note is tens of
    // thousands of notes from one gesture.
    assert!(made.len() <= transform::MAX_MADE_PER_NOTE);
}

// ── Chord — B5-5 ─────────────────────────────────────────────────────────

#[test]
fn a_chord_stamp_builds_from_the_note_upwards() {
    let one = note(0, PPQ, 60);
    let made = transform::chord(std::slice::from_ref(&one), &[0, 4, 7], AuthorId::nil());
    assert_eq!(shape(&made), vec![(0, PPQ, 60), (0, PPQ, 64), (0, PPQ, 67)]);
    // ⚠ **The root keeps its identity**, so the note the producer clicked is
    // still theirs — with its velocity, its chance and its deviation.
    assert!(made
        .iter()
        .any(|note| note.id == one.id && note.pitch == 60));
}

#[test]
fn a_chord_interval_that_lands_off_the_keyboard_is_dropped_not_wrapped() {
    // ⚠ The same rule `playback`, the ghosts and the audition follow.
    let made = transform::chord(&[note(0, PPQ, 120)], &[0, 12], AuthorId::nil());
    assert_eq!(shape(&made), vec![(0, PPQ, 120)]);
}

#[test]
fn a_chord_whose_every_interval_is_off_the_keyboard_keeps_the_note() {
    // ⛔ **Never a silent deletion.** A stamp that answered nothing would take
    // the producer's note away and give them a chord they cannot hear.
    let one = note(0, PPQ, 127);
    let made = transform::chord(std::slice::from_ref(&one), &[12, 24], AuthorId::nil());
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].id, one.id);
}

// ── Glue — B5-6 ──────────────────────────────────────────────────────────

#[test]
fn glue_joins_notes_that_touch_on_one_pitch() {
    let made = transform::glue(&[note(0, 480, 60), note(480, 480, 60)], 0);
    assert_eq!(made.len(), 1);
    assert_eq!(shape(&made), vec![(0, 960, 60)]);
}

#[test]
fn glue_keeps_the_first_notes_identity() {
    // ⛔ The survivor is the FIRST note, grown. ▶ That is what lets
    // `ops::replace_notes` work out which ids to remove: anything the transform
    // did not answer for.
    let first = note(0, 480, 60);
    let second = note(480, 480, 60);
    let made = transform::glue(&[first.clone(), second], 0);
    assert_eq!(made[0].id, first.id);
}

#[test]
fn glue_does_not_join_across_a_gap() {
    // ⛔⛔ **A note the producer never played.** ▶ Gluing across silence would
    // invent one, and it is the mistake a naive implementation makes first.
    let apart = vec![note(0, 480, 60), note(1_920, 480, 60)];
    let made = transform::glue(&apart, 0);
    assert_eq!(made.len(), 2, "two notes a bar apart were glued");
}

#[test]
fn glue_does_not_join_across_pitches() {
    // ⛔ That would be a truncation, not a glue — the same argument `legato`
    // makes about following one pitch.
    let melody = vec![note(0, 480, 60), note(480, 480, 62)];
    let made = transform::glue(&melody, 0);
    assert_eq!(made.len(), 2);
    assert_eq!(shape(&made), shape(&melody));
}

#[test]
fn glue_joins_a_whole_run_into_one_note() {
    let run: Vec<Note> = (0..8).map(|n| note(n * 240, 240, 60)).collect();
    let made = transform::glue(&run, 0);
    assert_eq!(made.len(), 1);
    assert_eq!(shape(&made), vec![(0, 1_920, 60)]);
}

#[test]
fn glue_does_not_shorten_a_note_that_already_covers_the_next() {
    // ⚠ An overlapping pair: the long note already reaches past the short one,
    // and a glue that took the LAST note's end would shorten it.
    let made = transform::glue(&[note(0, 1_920, 60), note(240, 240, 60)], 0);
    assert_eq!(shape(&made), vec![(0, 1_920, 60)]);
}

// ── The gesture the tools commit through ─────────────────────────────────

#[test]
fn replace_notes_removes_before_it_writes() {
    // ⛔ **`Project::apply` walks the edits in order**, so a tool that reused an
    // id would delete what it had just written if the removals came last.
    let gone = NoteId::new();
    let made = note(0, 480, 60);
    let (_, edits) = ops::replace_notes(
        wavelyne_project::MidiSourceId::new(),
        &[gone],
        vec![made.clone()],
    );
    assert_eq!(edits.len(), 2);
    assert!(
        matches!(&edits[0].after, wavelyne_project::op::Value::Absent),
        "the removal is not first",
    );
}

#[test]
fn replace_notes_with_nothing_to_remove_is_just_a_write() {
    let (_, edits) = ops::replace_notes(
        wavelyne_project::MidiSourceId::new(),
        &[],
        vec![note(0, 480, 60)],
    );
    assert_eq!(edits.len(), 1);
}

#[test]
fn a_chop_past_the_cap_keeps_every_tick_of_the_note() {
    // ⛔⛔ **THE SILENT DELETION THIS FILE DID NOT SEE.**
    //
    // ▶ `pieces` is capped at `MAX_MADE_PER_NOTE`. When the cap bites, the loop
    // stops early — and because piece 0 carries the ORIGINAL note's id with a
    // short length, the material past the last piece was **gone**, not merely
    // unchopped. ⚠ A one-bar note chopped at a 10-tick piece lost everything
    // past tick 640. At `piece = 1` over four bars it lost 98% of the note.
    //
    // ⚠ The old gate asserted only `made.len() <= MAX_MADE_PER_NOTE`, which is
    // true of the broken version too — a bound is not an outcome.
    let one = note(0, 1_920, 60);
    let made = transform::chop(std::slice::from_ref(&one), 10, AuthorId::nil());

    assert!(made.len() <= transform::MAX_MADE_PER_NOTE);
    assert_eq!(
        made.iter().map(Note::end_tick).max(),
        Some(1_920),
        "the chop threw away the end of the note",
    );
    // ⛔ **And it is CONTIGUOUS** — no silent hole in the middle either.
    let mut spans: Vec<(u64, u64)> = made
        .iter()
        .map(|note| (note.start_tick, note.end_tick()))
        .collect();
    spans.sort_unstable();
    for pair in spans.windows(2) {
        assert_eq!(pair[0].1, pair[1].0, "the chop left a gap: {spans:?}");
    }
    assert_eq!(spans.first().map(|span| span.0), Some(0));
}

#[test]
fn a_chop_inside_the_cap_is_still_even() {
    // ⚠ The negative control: the fix must not turn every ordinary chop into
    // "n-1 pieces and a long tail".
    let made = transform::chop(&[note(0, PPQ, 60)], PPQ / 4, AuthorId::nil());
    assert_eq!(
        shape(&made),
        vec![(0, 240, 60), (240, 240, 60), (480, 240, 60), (720, 240, 60)],
    );
}
