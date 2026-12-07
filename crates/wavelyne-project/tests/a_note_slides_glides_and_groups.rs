//! ⛔⛔ **A NOTE'S RELEASE, SLIDE, GLIDE, TWO MODS AND GROUP** — TASK-437T (the piano roll at
//! FL Studio's piano roll's bar: its *release velocity*, *slide* and *portamento* notes, its
//! per-note *Mod X* / *Mod Y*, and *group notes*, each by function).
//!
//! ▶ Release velocity was always a field of `Note` that nothing could write; the other five are
//! new: `Note::expression` and `Note::group`. Each is a `NoteField` of its own — one target per
//! note for the conflict model, one operation per sweep for undo.
//!
//! ⚠ What these hold: a file from before them opens plain and ungrouped (`serde(default)`, no
//! schema bump); a note that never uses them saves without them; a value past either end is
//! refused at `apply`, from a peer or a file alike.

use wavelyne_project::history::History;
use wavelyne_project::id::{MidiSourceId, NoteId};
use wavelyne_project::op::{Edit, NoteField, OpKind, Target, Value};
use wavelyne_project::ops;
use wavelyne_project::project::Project;
use wavelyne_project::source::{MidiSource, Note, NoteExpression};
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
    let mut project = Project::new(author, "Slides and groups", 0);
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
fn a_note_from_before_this_opens_plain_and_ungrouped() {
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
    assert_eq!(
        note.expression,
        NoteExpression::PLAIN,
        "an older note opened sliding"
    );
    assert_eq!(note.group, 0, "an older note opened in a group");
}

#[test]
fn a_plain_note_saves_as_it_always_did() {
    let note = ops::note(AuthorId::nil(), 0, 240, 60, 100);
    let json = match serde_json::to_value(&note) {
        Ok(json) => json,
        Err(error) => panic!("a note no longer saves: {error}"),
    };
    assert!(
        json.get("expression").is_none(),
        "a plain note wrote its expression: {json}"
    );
    assert!(
        json.get("group").is_none(),
        "an ungrouped note wrote its group: {json}"
    );
}

#[test]
fn a_slide_a_glide_two_mods_and_a_group_round_trip() {
    let mut note = ops::note(AuthorId::nil(), 0, 240, 60, 100);
    note.expression = NoteExpression {
        slide: true,
        portamento: true,
        mod_x: 90,
        mod_y: 30,
    };
    note.group = 7;
    let json = match serde_json::to_value(&note) {
        Ok(json) => json,
        Err(error) => panic!("a note no longer saves: {error}"),
    };
    // ⚠ Only what is used: an expression with one flag writes one key.
    let back: Note = match serde_json::from_value(json) {
        Ok(back) => back,
        Err(error) => panic!("it did not open again: {error}"),
    };
    assert_eq!(back, note);

    let mut only_slide = ops::note(AuthorId::nil(), 0, 240, 60, 100);
    only_slide.expression.slide = true;
    let json = serde_json::to_value(&only_slide).unwrap_or_default();
    assert_eq!(
        json.get("expression"),
        Some(&serde_json::json!({ "slide": true })),
        "a slide wrote more than its slide"
    );
}

#[test]
fn each_new_field_is_one_edit_and_one_undo() {
    let (mut project, author, part, id) = one_note();
    let steps: [(NoteField, i64); 6] = [
        (NoteField::ReleaseVelocity, 20),
        (NoteField::Slide, 1),
        (NoteField::Portamento, 1),
        (NoteField::ModX, 90),
        (NoteField::ModY, 30),
        (NoteField::Group, 3),
    ];
    for (at, (field, value)) in steps.into_iter().enumerate() {
        commit(
            &mut project,
            ops::set_note_field(part, field, &[(id, value)]),
            2 + i64::try_from(at).unwrap_or(0),
        );
    }
    let note = the_note(&project, part, id);
    assert_eq!(note.release_velocity, 20);
    assert!(note.expression.slide, "the slide did not land");
    assert!(note.expression.portamento, "the portamento did not land");
    assert_eq!(note.expression.mod_x, 90);
    assert_eq!(note.expression.mod_y, 30);
    assert_eq!(note.group, 3);

    let mut history = History::from_log(project.log().operations());
    match history.undo(&mut project, author, 20) {
        Ok(Some(_)) => {}
        other => panic!("the group did not undo: {other:?}"),
    }
    let note = the_note(&project, part, id);
    assert_eq!(note.group, 0, "one undo, one edit");
    assert_eq!(note.expression.mod_y, 30, "and only the last edit");
}

#[test]
fn a_new_field_past_its_end_is_refused() {
    // ⛔ A peer and a file are untrusted input.
    let (mut project, _, part, id) = one_note();
    for (field, value) in [
        (NoteField::ReleaseVelocity, 128),
        (NoteField::Slide, 2),
        (NoteField::Portamento, -1),
        (NoteField::ModX, 128),
        (NoteField::ModY, -1),
        (NoteField::Group, -1),
        (NoteField::Group, i64::from(u32::MAX) + 1),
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
}
