//! ⛔ **The editor seam** — TASK-055.
//!
//! The arrangement edits a clip's *placement*; this edits what is **inside**
//! one. ⚠ Every assertion here is about the seam rather than the model: the
//! model's note builders have been tested since Phase 3 and were reachable from
//! nothing, which is the shape this whole phase keeps finding.

use ronin_app::editor::{self, EditorEdit, NewNote, NoteMove, NotePitch, NoteVelocity};
use ronin_project::project::{Project, ScaleKind};
use ronin_project::source::MidiSource;
use ronin_project::track::{Track, TrackKind};
use ronin_project::{ops, AuthorId, MidiSourceId};

// ⚠ Workspace dependencies this test does not use.
use ronin_audio as _;
use ronin_explorer as _;
use serde as _;
use serde_json as _;
use thiserror as _;
use ts_rs as _;

const BAR: u64 = 3840;

fn commit(
    project: &mut Project,
    gesture: (ronin_project::OpKind, Vec<ronin_project::Edit>),
    at: i64,
) -> ronin_project::op::Operation {
    match project.commit(gesture, at) {
        Ok(Some(op)) => op,
        other => panic!("the gesture did not commit: {other:?}"),
    }
}

/// The clip an operation created.
///
///  A `match` and a `panic!`, not `expect`: `allow-expect-in-tests` covers a
/// `#[test]` function and not a helper beside one, and a fixture that cannot be
/// built should say what it could not build.
fn clip_of(op: &ronin_project::op::Operation) -> String {
    let found = op.edits.iter().find_map(|edit| match &edit.target {
        ronin_project::op::Target::Clip { id } => Some(id.to_string()),
        _ => None,
    });
    match found {
        Some(id) => id,
        None => panic!("the operation named no clip: {op:?}"),
    }
}

/// A project with one MIDI track carrying one placed pattern of two notes.
fn session() -> (Project, MidiSourceId, String) {
    let author = AuthorId::nil();
    let mut project = Project::new(author, "Roll", 0);

    let track = Track::new(TrackKind::Midi, "Keys");
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let mut pattern = MidiSource::empty("Verse", BAR);
    let source_id = pattern.id;
    for (start, pitch) in [(0_u64, 60_u8), (960, 64)] {
        let note = ops::note(author, start, 480, pitch, 100);
        pattern.notes.insert(note.id, note);
    }
    commit(&mut project, ops::add_midi_source(pattern), 2);

    let placed = commit(
        &mut project,
        ops::place_pattern(track_id, source_id, 0, BAR, "Verse 1"),
        3,
    );
    (project, source_id, clip_of(&placed))
}

/// Applies an editor edit, or says why it refused.
fn apply(project: &mut Project, edit: &EditorEdit, at: i64) {
    let gesture = match editor::gesture(project, AuthorId::nil(), edit) {
        Ok(gesture) => gesture,
        Err(error) => panic!("the editor refused the edit: {error}"),
    };
    commit(project, gesture, at);
}

#[test]
fn the_view_carries_the_notes_and_the_sessions_scale() {
    let (project, source, clip) = session();
    let view = editor::view(&project, &clip).expect("a MIDI clip opens");

    assert_eq!(view.source_id, source.to_string());
    assert_eq!(view.notes.len(), 2);
    // ⚠ In time order, because a roll that drew them in map order would draw
    // the same pattern differently on two machines.
    assert!(view.notes[0].start_tick <= view.notes[1].start_tick);
    assert_eq!(view.notes[0].pitch, 60);
    assert!(!view.truncated);
    // ⛔ The scale comes from the PROJECT, which is the whole point of it living
    // there — see `Scale`.
    assert_eq!(view.scale, project.settings().scale);
    assert_eq!(view.ppq, project.ppq());
}

#[test]
fn an_audio_clip_is_refused_with_a_sentence_naming_the_other_editor() {
    // ⚠ Not a failure of the producer's: an audio clip has an editor too, it is
    // just a different one — TASK-055A.
    let mut project = Project::new(AuthorId::nil(), "Roll", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let source = ronin_project::AudioSource {
        id: ronin_project::AudioSourceId::new(),
        name: "Take".to_owned(),
        path: Some("/takes/one.wav".to_owned()),
        embedded: false,
        channels: 1,
        sample_rate: 48_000,
        frames: 48_000,
        peaks_chunk: None,
        sha256: [0; 32],
    };
    let op = commit(
        &mut project,
        ops::import_audio(source, track_id, 0, BAR, "Take"),
        2,
    );

    let refused = editor::view(&project, &clip_of(&op)).expect_err("audio is not notes");
    assert!(
        refused.contains("audio"),
        "the sentence says what it is: {refused}"
    );
}

#[test]
fn drawing_a_chord_is_one_operation_and_one_undo_press() {
    // ⚠ FR-021: every item in its list is one undo step. Three notes drawn
    // together must not be three presses to take back.
    let (mut project, source, clip) = session();
    apply(
        &mut project,
        &EditorEdit::AddNotes {
            source: source.to_string(),
            notes: vec![
                NewNote {
                    start_tick: 1920,
                    length_ticks: 480,
                    pitch: 60,
                    velocity: 90,
                },
                NewNote {
                    start_tick: 1920,
                    length_ticks: 480,
                    pitch: 64,
                    velocity: 90,
                },
                NewNote {
                    start_tick: 1920,
                    length_ticks: 480,
                    pitch: 67,
                    velocity: 90,
                },
            ],
        },
        4,
    );
    let view = editor::view(&project, &clip).expect("still opens");
    assert_eq!(view.notes.len(), 5);
}

#[test]
fn a_note_drawn_off_the_end_of_the_keyboard_lands_at_the_end_of_it() {
    // ⚠ Clamped rather than refused: a producer who dragged past the top of the
    // keyboard asked for the top, and a roll that draws pitch 200 has a bug of
    // its own that a refusal would only hide.
    let (mut project, source, clip) = session();
    apply(
        &mut project,
        &EditorEdit::AddNotes {
            source: source.to_string(),
            notes: vec![NewNote {
                start_tick: 0,
                length_ticks: 0,
                pitch: 250,
                velocity: 0,
            }],
        },
        4,
    );
    let view = editor::view(&project, &clip).expect("still opens");
    let fresh = view
        .notes
        .iter()
        .find(|note| note.pitch == 127)
        .expect("clamped to 127");
    assert!(
        fresh.length_ticks >= 1,
        "a note of no length is refused on apply"
    );
    assert!(
        fresh.velocity >= 1,
        "and a velocity of zero is a note nobody hears"
    );
}

#[test]
fn notes_move_transpose_and_change_velocity_through_the_seam() {
    let (mut project, source, clip) = session();
    let before = editor::view(&project, &clip).expect("opens");
    let first = before.notes[0].id.clone();

    apply(
        &mut project,
        &EditorEdit::MoveNotes {
            source: source.to_string(),
            moves: vec![NoteMove {
                note: first.clone(),
                start_tick: 240,
            }],
        },
        4,
    );
    apply(
        &mut project,
        &EditorEdit::TransposeNotes {
            source: source.to_string(),
            pitches: vec![NotePitch {
                note: first.clone(),
                pitch: 72,
            }],
        },
        5,
    );
    apply(
        &mut project,
        &EditorEdit::SetVelocities {
            source: source.to_string(),
            velocities: vec![NoteVelocity {
                note: first.clone(),
                velocity: 40,
            }],
        },
        6,
    );

    let after = editor::view(&project, &clip).expect("opens");
    let moved = after
        .notes
        .iter()
        .find(|note| note.id == first)
        .expect("still there");
    assert_eq!(moved.start_tick, 240);
    assert_eq!(moved.pitch, 72);
    assert_eq!(moved.velocity, 40);
}

#[test]
fn removing_a_note_takes_it_out_of_the_view() {
    let (mut project, source, clip) = session();
    let before = editor::view(&project, &clip).expect("opens");
    let doomed = before.notes[0].id.clone();

    apply(
        &mut project,
        &EditorEdit::RemoveNotes {
            source: source.to_string(),
            notes: vec![doomed.clone()],
        },
        4,
    );
    let after = editor::view(&project, &clip).expect("opens");
    assert_eq!(after.notes.len(), 1);
    assert!(after.notes.iter().all(|note| note.id != doomed));
}

#[test]
fn the_scale_picker_writes_through_to_the_project() {
    // ⛔ FR-021, and Build Philosophy § 5. A scale held in the panel would not
    // be saved, would not be undoable, and would disagree with the session the
    // moment a second editor opened.
    let (mut project, _, clip) = session();

    // ⛔ **Something to lose first.** A new project opens with snap at zero and
    // the metronome off, which is exactly what `Default` gives — so asserting
    // those after the write proves nothing at all. Found by sabotaging the
    // `..project.settings()` spread and watching this stay green.
    let settings = ronin_project::project::ProjectSettings {
        snap_ticks: 480,
        metronome: true,
        ..project.settings().clone()
    };
    match project.commit(ops::set_settings(settings), 4) {
        Ok(Some(_)) => {}
        other => panic!("the settings did not commit: {other:?}"),
    }

    apply(
        &mut project,
        &EditorEdit::SetScale {
            root: 9,
            kind: ScaleKind::Minor,
        },
        5,
    );

    assert_eq!(project.settings().scale.root, 9);
    assert_eq!(project.settings().scale.kind, ScaleKind::Minor);
    // ⚠ And the view reports it, so the roll draws what the project says.
    assert_eq!(editor::view(&project, &clip).expect("opens").scale.root, 9);
    // ⛔ The rest survived: a whole-entity write that dropped the snap grid
    // would be a scale picker that turned snapping off on its way past.
    assert_eq!(project.settings().snap_ticks, 480);
    assert!(project.settings().metronome);
}

#[test]
fn a_root_outside_an_octave_wraps_rather_than_being_refused() {
    // ⚠ A picker that sent 12 means C. Saying no to it helps nobody.
    let (mut project, _, _) = session();
    apply(
        &mut project,
        &EditorEdit::SetScale {
            root: 14,
            kind: ScaleKind::Major,
        },
        4,
    );
    assert_eq!(project.settings().scale.root, 2);
}

#[test]
fn an_identifier_that_is_not_one_is_refused_with_a_sentence() {
    let (project, _, _) = session();
    let refused = editor::view(&project, "not-a-clip").expect_err("refused");
    assert!(refused.contains("identifier"), "{refused}");

    let bad = editor::gesture(
        &project,
        AuthorId::nil(),
        &EditorEdit::RemoveNotes {
            source: "nonsense".to_owned(),
            notes: vec![],
        },
    )
    .expect_err("refused");
    assert!(bad.contains("pattern"), "{bad}");
}
