//! ⛔⛔ **A STEP'S PAN AND FINE PITCH** — TASK-398C (owner, 2026-10-31, over
//! FL Studio's Channel Rack: *"with the ability to see the velocity's, etc.
//! like this one"*).
//!
//! ▶ The rack's graph under the selected row draws each step's velocity, pan,
//! fine pitch, chance and spread. Velocity, chance and spread were already a
//! note's; **pan and fine pitch were not**, so they are two fields of
//! `Note` now, each a `NoteField` of its own: one target per note for the
//! conflict model, one operation per sweep for undo.
//!
//! ⚠ What these hold, and what they cannot: a file from before them opens
//! centred and in tune (`serde(default)`, no schema bump); a value past either
//! end is refused at `apply`, from a peer or a file alike; a whole-file repair
//! clamps one back inside.

use wavelyne_project::history::History;
use wavelyne_project::id::{MidiSourceId, NoteId};
use wavelyne_project::op::{Edit, OpKind, Target, Value};
use wavelyne_project::ops;
use wavelyne_project::project::Project;
use wavelyne_project::source::{MidiSource, Note, MAX_FINE_CENTS, MAX_NOTE_PAN};
use wavelyne_project::AuthorId;

// ⚠ Linked, deliberately unnamed here — see `every_mutation_is_an_op.rs`.
use serde as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

/// A project with one part holding one note.
fn one_note() -> (Project, AuthorId, MidiSourceId, NoteId) {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Pan and tune", 0);
    let mut part = MidiSource::empty("Verse", 3840);
    let part_id = part.id;
    let note = ops::note(author, 0, 240, 60, 100);
    let note_id = note.id;
    part.notes.insert(note.id, note);
    commit(&mut project, ops::add_midi_source(part), 1);
    (project, author, part_id, note_id)
}

/// Commits a gesture, or says exactly what went wrong.
fn commit(project: &mut Project, gesture: (OpKind, Vec<Edit>), timestamp: i64) {
    match project.commit(gesture, timestamp) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("the gesture changed nothing, so it was not recorded"),
        Err(error) => panic!("the gesture was refused: {error}"),
    }
}

/// The note as the project holds it now.
fn the_note(project: &Project, part: MidiSourceId, id: NoteId) -> Note {
    match project
        .midi_source(part)
        .and_then(|found| found.notes.get(&id))
    {
        Some(note) => note.clone(),
        None => panic!("the note is gone"),
    }
}

#[test]
fn a_note_from_before_this_opens_centred_and_in_tune() {
    // ⛔ Through serde, the door an old `.wavelyne` arrives by.
    let json = serde_json::json!({
        "id": "00000000-0000-4000-8000-000000000001",
        "startTick": 0,
        "lengthTicks": 240,
        "pitch": 60,
        "velocity": 100,
        "releaseVelocity": 64,
        "channel": 0,
        "author": "00000000-0000-0000-0000-000000000000",
    });
    let note: Note = match serde_json::from_value(json) {
        Ok(note) => note,
        Err(error) => panic!("an older note no longer opens: {error}"),
    };
    assert_eq!(note.pan, 0, "an older note opened off centre");
    assert_eq!(note.fine, 0, "an older note opened out of tune");
}

#[test]
fn a_sweep_of_pans_is_one_operation_and_one_undo() {
    let (mut project, author, part, id) = one_note();
    commit(&mut project, ops::set_note_pans(part, &[(id, -40)]), 2);
    assert_eq!(the_note(&project, part, id).pan, -40);
    commit(&mut project, ops::set_note_fines(part, &[(id, 25)]), 3);
    assert_eq!(the_note(&project, part, id).fine, 25);

    let mut history = History::from_log(project.log().operations());
    match history.undo(&mut project, author, 4) {
        Ok(Some(_)) => {}
        other => panic!("the fine tune did not undo: {other:?}"),
    }
    assert_eq!(the_note(&project, part, id).fine, 0, "one undo, one sweep");
    assert_eq!(
        the_note(&project, part, id).pan,
        -40,
        "and only the last sweep"
    );
}

#[test]
fn a_pan_or_a_tune_past_its_end_is_refused() {
    // ⛔ A peer and a file are untrusted input: past either end is a value a
    // producer could not have drawn.
    let (mut project, _, part, id) = one_note();
    for (field, value) in [
        (
            wavelyne_project::op::NoteField::Pan,
            i64::from(MAX_NOTE_PAN) + 1,
        ),
        (
            wavelyne_project::op::NoteField::Pan,
            -i64::from(MAX_NOTE_PAN) - 1,
        ),
        (
            wavelyne_project::op::NoteField::Fine,
            i64::from(MAX_FINE_CENTS) + 1,
        ),
        (wavelyne_project::op::NoteField::Fine, -128),
    ] {
        let gesture = (
            OpKind::EditNotes,
            vec![ops::edit(
                Target::NoteField {
                    source: part,
                    id,
                    field,
                },
                Value::Int(value),
            )],
        );
        assert!(
            project.commit(gesture, 5).is_err(),
            "{field:?} at {value} was taken"
        );
    }
    // ⚠ The negative control: the ends themselves.
    commit(
        &mut project,
        ops::set_note_pans(part, &[(id, MAX_NOTE_PAN)]),
        6,
    );
    commit(
        &mut project,
        ops::set_note_fines(part, &[(id, -MAX_FINE_CENTS)]),
        7,
    );
    let note = the_note(&project, part, id);
    assert_eq!((note.pan, note.fine), (MAX_NOTE_PAN, -MAX_FINE_CENTS));
}
