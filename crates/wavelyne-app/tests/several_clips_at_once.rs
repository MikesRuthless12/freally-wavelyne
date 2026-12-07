//! ⛔⛔ **ONE TRANSFORM ACROSS SEVERAL CLIPS** — B5-8, the largest of the eight
//! gaps.
//!
//! ▶ Owner, 2026-09-16: *"ensure that it has any and all other features that
//! Ableton/FL Studio has for their piano rolls across my DAW"* — Ableton edits
//! several clips at once. ⚠ The **reading** half of that is B5-1's ghost notes;
//! this is the **editing** half.
//!
//! # ⛔ THE DE-DUPLICATION, AND WHAT IT IS ACTUALLY FOR
//!
//! ⚠ A `MidiSource` can be placed thirty times — that is what it is FOR — so a
//! selection of four clips can name one pattern four times.
//!
//! ⛔⛔ **AND THIS FILE FIRST CLAIMED THAT WOULD TRANSFORM IT FOUR TIMES. IT
//! DOES NOT.** ▶ The seam reads the project, which it never mutates while it
//! plans, so four passes compute the same answer from the same notes and the
//! last write wins. The sabotage — deleting the check — left every behaviour
//! assertion here **green**, which makes a gate written that way decoration.
//!
//! ⛔ **What it really costs is four times the EDITS**: in the operation, in the
//! `.wavelyne`'s log for ever, and on the wire to every peer. ⚠ So that is what
//! is asserted, and the note above stands as the record of a claim that was
//! bigger than the code.
//!
//! # ⛔ AND IT IS ONE OPERATION
//!
//! ⚠ A producer who quantizes eight clips presses undo **once**. Committing per
//! pattern would make it eight, and the first seven presses would leave the song
//! in a state that never existed.

use wavelyne_app::editor::{self, EditorEdit, NoteTransform, MAX_SOURCES_AT_ONCE};
use wavelyne_project::project::Project;
use wavelyne_project::source::MidiSource;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId, ClipId, MidiSourceId};

// ⚠ Workspace dependencies this test binary does not use.
use engine as _;
use freally_extract as _;
use freally_library as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

const BAR: u64 = 3840;

fn commit(
    project: &mut Project,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    at: i64,
) -> wavelyne_project::op::Operation {
    match project.commit(gesture, at) {
        Ok(Some(op)) => op,
        other => panic!("the gesture did not commit: {other:?}"),
    }
}

/// The clip an operation created.
fn clip_of(op: &wavelyne_project::op::Operation) -> ClipId {
    let found = op.edits.iter().find_map(|edit| match &edit.target {
        wavelyne_project::op::Target::Clip { id } => Some(*id),
        _ => None,
    });
    match found {
        Some(id) => id,
        None => panic!("the operation named no clip: {op:?}"),
    }
}

/// A project with `patterns` MIDI patterns, each of two notes, each placed once.
fn session(patterns: usize) -> (Project, Vec<MidiSourceId>, Vec<ClipId>) {
    let author = AuthorId::nil();
    let mut project = Project::new(author, "Many", 0);
    let track = Track::new(TrackKind::Midi, "Keys");
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let mut made = Vec::new();
    let mut placed_clips = Vec::new();
    for index in 0..patterns {
        let mut pattern = MidiSource::empty(format!("Part {index}"), BAR);
        let source_id = pattern.id;
        for (start, pitch) in [(0_u64, 60_u8), (960, 64)] {
            let note = ops::note(author, start, 480, pitch, 100);
            pattern.notes.insert(note.id, note);
        }
        let at = 10 + i64::try_from(index).unwrap_or(0) * 2;
        commit(&mut project, ops::add_midi_source(pattern), at);
        let placed = commit(
            &mut project,
            ops::place_pattern(track_id, source_id, 0, BAR, "Clip"),
            at + 1,
        );
        made.push(source_id);
        placed_clips.push(clip_of(&placed));
    }
    (project, made, placed_clips)
}

/// Runs a transform over several patterns, or says why it refused.
fn many(
    project: &mut Project,
    clips: &[ClipId],
    transform: NoteTransform,
    at: i64,
) -> wavelyne_project::op::Operation {
    // ⚠ **CLIPS, not patterns.** The seam resolves them, because a selection is
    // not windowed and the page's clip list is — see `EditorEdit::TransformMany`.
    let edit = EditorEdit::TransformMany {
        clips: clips.iter().map(ToString::to_string).collect(),
        transform,
    };
    let gesture = match editor::gesture(project, AuthorId::nil(), &edit) {
        Ok(gesture) => gesture,
        Err(why) => panic!("the editor refused the edit: {why}"),
    };
    commit(project, gesture, at)
}

/// One pattern's notes as `(start, pitch)`, in time order.
///
/// ⛔⛔ **THE PITCH IS HERE BECAUSE THE FIRST DRAFT LEFT IT OUT AND THE TEST
/// LIED.** ▶ The fixture's two notes are symmetric under *reverse*: the phrase
/// runs 0..1440, so the note at 0 lands at 960 and the note at 960 lands at 0 —
/// the same two START TICKS, with the pitches swapped. A comparison of starts
/// alone therefore reported *"nothing was touched"* over a reverse that had
/// worked perfectly. ⚠ A test that watches too little of the state is the same
/// failure as a gate that matches its own text.
fn shape(project: &Project, source: MidiSourceId) -> Vec<(u64, u8)> {
    match project.midi_source(source) {
        Some(found) => found
            .notes_in_time_order()
            .iter()
            .map(|note| (note.start_tick, note.pitch))
            .collect(),
        None => panic!("the pattern is gone"),
    }
}

#[test]
fn every_chosen_pattern_is_transformed() {
    let (mut project, sources, clips) = session(3);
    let before: Vec<Vec<(u64, u8)>> = sources.iter().map(|id| shape(&project, *id)).collect();

    many(&mut project, &clips, NoteTransform::Reverse, 100);

    for (index, source) in sources.iter().enumerate() {
        assert_ne!(
            shape(&project, *source),
            before[index],
            "pattern {index} was not touched",
        );
    }
}

#[test]
fn a_pattern_that_was_not_chosen_is_left_alone() {
    // The negative control. Without it every assertion here passes on an
    // implementation that transforms every pattern in the project.
    let (mut project, sources, clips) = session(3);
    let untouched = shape(&project, sources[2]);

    many(&mut project, &clips[..2], NoteTransform::Reverse, 100);

    assert_eq!(shape(&project, sources[2]), untouched);
}

#[test]
fn one_pattern_named_four_times_costs_one_patterns_worth_of_edits() {
    // ⛔⛔ **THE ASSERTION THE DE-DUPLICATION ACTUALLY EARNS.** ▶ Four names of
    // one pattern produce the same music either way — see the module note — but
    // without the check the operation carries **four writes per note**, and that
    // operation lives in the `.wavelyne`'s log for the life of the project and
    // is sent to every peer. ⚠ Watched red under sabotage: deleting the check
    // makes this eight rather than two.
    let (mut project, sources, clips) = session(1);
    let named = vec![clips[0], clips[0], clips[0], clips[0]];
    let operation = many(&mut project, &named, NoteTransform::Reverse, 100);
    assert_eq!(
        operation.edits.len(),
        2,
        "one pattern of two notes cost {} edits",
        operation.edits.len(),
    );

    // ⚠ **And the music is the same as reversing it once**, which is the
    // property a producer would notice if it ever stopped being true.
    let (mut once, one, one_clips) = session(1);
    many(&mut once, &one_clips, NoteTransform::Reverse, 100);
    assert_eq!(shape(&project, sources[0]), shape(&once, one[0]));
}

#[test]
fn eight_patterns_are_one_press_of_undo() {
    // ⛔ **One operation, however many patterns.** ▶ Committing per pattern would
    // make this eight presses, and the first seven would leave the song in a
    // state that never existed.
    let (mut project, _sources, clips) = session(8);
    let operation = many(&mut project, &clips, NoteTransform::Reverse, 100);

    assert_eq!(operation.kind, wavelyne_project::OpKind::EditNotes);
    // ⚠ Two notes per pattern, eight patterns, nothing removed.
    assert_eq!(operation.edits.len(), 16);
}

#[test]
fn a_tool_that_adds_notes_works_across_the_selection_too() {
    // ⚠ B5-4 and B5-5 compose with B5-8 rather than being a separate path — the
    // same `transformed` helper runs for one pattern and for many.
    let (mut project, sources, clips) = session(2);
    let before: usize = sources.iter().map(|id| shape(&project, *id).len()).sum();

    many(
        &mut project,
        &clips,
        NoteTransform::Chord {
            intervals: vec![0, 4, 7],
        },
        100,
    );

    let after: usize = sources.iter().map(|id| shape(&project, *id).len()).sum();
    assert_eq!(after, before * 3, "the chord stamp did not reach both");
}

#[test]
fn an_empty_selection_is_refused_in_words() {
    let (project, _, _clips) = session(1);
    let refused = editor::gesture(
        &project,
        AuthorId::nil(),
        &EditorEdit::TransformMany {
            clips: Vec::new(),
            transform: NoteTransform::Reverse,
        },
    )
    .expect_err("nothing was chosen");
    assert!(refused.contains("clips"), "{refused}");
}

#[test]
fn too_many_patterns_at_once_is_refused_with_the_number() {
    // ⛔ **A bound, because the edits are one `Vec` in one operation.** ▶ Every
    // clip of a 400 000-clip project would otherwise build a single operation
    // with millions of edits — held in memory, written into the `.wavelyne`,
    // and sent to every peer. ⚠ The refusal says the number, so it is a sentence
    // rather than a hang.
    let (project, _sources, clips) = session(1);
    let refused = editor::gesture(
        &project,
        AuthorId::nil(),
        &EditorEdit::TransformMany {
            clips: vec![clips[0].to_string(); MAX_SOURCES_AT_ONCE + 1],
            transform: NoteTransform::Reverse,
        },
    )
    .expect_err("that is too many");
    assert!(
        refused.contains(&MAX_SOURCES_AT_ONCE.to_string()),
        "the refusal does not say the limit: {refused}",
    );
}

#[test]
fn a_clip_that_is_not_there_is_skipped_and_the_rest_are_transformed() {
    // ⛔⛔ **ALL-OR-NOTHING WAS THE BUG, NOT THE RULE.**
    //
    // ▶ The first draft propagated any per-pattern refusal with `?`, so ONE
    // clip that could not be transformed refused all of them — and the commonest
    // case is entirely ordinary: a MIDI clip a producer drew and has not written
    // notes into yet, caught in a marquee with seven that are full. The message
    // named neither the clip nor the seven that were fine.
    //
    // ⚠ So a clip that has gone, holds audio, or holds no notes is **skipped**,
    // and the gesture is refused only when nothing at all could be done.
    let (mut project, sources, clips) = session(2);
    let before: Vec<Vec<(u64, u8)>> = sources.iter().map(|id| shape(&project, *id)).collect();

    let mut named: Vec<ClipId> = clips.clone();
    named.push(ClipId::new());
    many(&mut project, &named, NoteTransform::Reverse, 100);

    for (index, source) in sources.iter().enumerate() {
        assert_ne!(
            shape(&project, *source),
            before[index],
            "pattern {index} was refused because of a clip that is not there",
        );
    }
}

#[test]
fn an_empty_pattern_among_full_ones_does_not_refuse_them() {
    // ⚠ The case above, with the shape a producer actually hits: a real clip
    // that simply has nothing in it yet.
    let (mut project, sources, clips) = session(1);
    let before = shape(&project, sources[0]);

    let track = Track::new(TrackKind::Midi, "Empty");
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 90);
    let blank = MidiSource::empty("Blank", BAR);
    let blank_id = blank.id;
    commit(&mut project, ops::add_midi_source(blank), 91);
    let placed = commit(
        &mut project,
        ops::place_pattern(track_id, blank_id, 0, BAR, "Blank"),
        92,
    );

    many(
        &mut project,
        &[clips[0], clip_of(&placed)],
        NoteTransform::Reverse,
        100,
    );
    assert_ne!(
        shape(&project, sources[0]),
        before,
        "an empty clip in the selection refused the full one",
    );
}

#[test]
fn a_selection_with_nothing_transformable_in_it_is_refused_in_words() {
    // ⛔ **The other half.** ▶ Skipping everything and reporting success would
    // be worse than a refusal: the producer would press the button, see no
    // error, and find nothing changed.
    let (project, _, _) = session(1);
    let refused = editor::gesture(
        &project,
        AuthorId::nil(),
        &EditorEdit::TransformMany {
            clips: vec![ClipId::new().to_string()],
            transform: NoteTransform::Reverse,
        },
    )
    .expect_err("nothing in that selection holds notes");
    assert!(refused.contains("notes"), "{refused}");
}
