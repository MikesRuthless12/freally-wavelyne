//! ⛔ **The editor seam** — TASK-055.
//!
//! The arrangement edits a clip's *placement*; this edits what is **inside**
//! one. ⚠ Every assertion here is about the seam rather than the model: the
//! model's note builders have been tested since Phase 3 and were reachable from
//! nothing, which is the shape this whole phase keeps finding.

use wavelyne_app::editor::{
    self, EditorEdit, NewNote, NoteMove, NotePitch, NoteTransform, NoteVelocity,
};
use wavelyne_project::project::{Project, ScaleKind};
use wavelyne_project::source::MidiSource;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId, MidiSourceId};

// ⚠ Workspace dependencies this test does not use.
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
///
///  A `match` and a `panic!`, not `expect`: `allow-expect-in-tests` covers a
/// `#[test]` function and not a helper beside one, and a fixture that cannot be
/// built should say what it could not build.
fn clip_of(op: &wavelyne_project::op::Operation) -> String {
    let found = op.edits.iter().find_map(|edit| match &edit.target {
        wavelyne_project::op::Target::Clip { id } => Some(id.to_string()),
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
    let view =
        editor::view(&project, &clip, &editor::GhostSource::None).expect("a MIDI clip opens");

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

    let source = wavelyne_project::AudioSource {
        id: wavelyne_project::AudioSourceId::new(),
        name: "Take".to_owned(),
        path: Some("/takes/one.wav".to_owned()),
        embedded: false,
        channels: 1,
        sample_rate: 48_000,
        frames: 48_000,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    let op = commit(
        &mut project,
        ops::import_audio(source, track_id, 0, BAR, "Take"),
        2,
    );

    let refused = editor::view(&project, &clip_of(&op), &editor::GhostSource::None)
        .expect_err("audio is not notes");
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
    let view = editor::view(&project, &clip, &editor::GhostSource::None).expect("still opens");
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
    let view = editor::view(&project, &clip, &editor::GhostSource::None).expect("still opens");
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
    let before = editor::view(&project, &clip, &editor::GhostSource::None).expect("opens");
    let first = before.notes[0].id.clone();

    apply(
        &mut project,
        &EditorEdit::MoveNotes {
            source: source.to_string(),
            moves: vec![NoteMove {
                note: first.clone(),
                start_tick: 240,
                pitch: None,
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

    let after = editor::view(&project, &clip, &editor::GhostSource::None).expect("opens");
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
    let before = editor::view(&project, &clip, &editor::GhostSource::None).expect("opens");
    let doomed = before.notes[0].id.clone();

    apply(
        &mut project,
        &EditorEdit::RemoveNotes {
            source: source.to_string(),
            notes: vec![doomed.clone()],
        },
        4,
    );
    let after = editor::view(&project, &clip, &editor::GhostSource::None).expect("opens");
    assert_eq!(after.notes.len(), 1);
    assert!(after.notes.iter().all(|note| note.id != doomed));
}

#[test]
fn the_scale_picker_writes_through_to_the_project() {
    // ⛔ FR-021, and Build Philosophy § 5. A scale held in the panel would not
    // be saved, would not be undoable, and would disagree with the session the
    // moment a second editor opened.
    let (mut project, _, clip) = session();

    // ⛔ **Something to lose first.** A new project opens with an empty snap and
    // the metronome off, which is exactly what `Default` gives — so asserting
    // those after the write proves nothing at all. Found by sabotaging the
    // `..project.settings()` spread and watching this stay green.
    let settings = wavelyne_project::project::ProjectSettings {
        snap: "sixteenth".to_owned(),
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
    assert_eq!(
        editor::view(&project, &clip, &editor::GhostSource::None)
            .expect("opens")
            .scale
            .root,
        9
    );
    // ⛔ The rest survived: a whole-entity write that dropped the snap grid
    // would be a scale picker that turned snapping off on its way past.
    assert_eq!(project.settings().snap, "sixteenth");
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
    let refused =
        editor::view(&project, "not-a-clip", &editor::GhostSource::None).expect_err("refused");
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

/// The notes of a pattern, in time order.
fn notes_of(project: &Project, source: MidiSourceId) -> Vec<wavelyne_project::source::Note> {
    let mut held: Vec<wavelyne_project::source::Note> = match project.midi_source(source) {
        Some(pattern) => pattern.notes.values().cloned().collect(),
        None => panic!("the pattern went away"),
    };
    held.sort_by_key(|note| (note.start_tick, note.pitch));
    held
}

#[test]
fn a_transform_over_the_whole_pattern_is_one_operation() {
    // ⛔ *"Each is one undo step"* — FR-021. Two notes, one operation, and the
    // count is the assertion rather than a comment.
    let (mut project, source, _) = session();
    let gesture = match editor::gesture(
        &project,
        AuthorId::nil(),
        &EditorEdit::Transform {
            source: source.to_string(),
            notes: Vec::new(),
            transform: NoteTransform::Invert { axis: Some(60) },
        },
    ) {
        Ok(gesture) => gesture,
        Err(error) => panic!("the editor refused it: {error}"),
    };
    let op = commit(&mut project, gesture, 4);
    assert_eq!(op.edits.len(), 2, "one edit per note, in ONE operation");

    let pitches: Vec<u8> = notes_of(&project, source)
        .iter()
        .map(|note| note.pitch)
        .collect();
    assert_eq!(pitches, vec![60, 56]);
}

#[test]
fn an_empty_selection_means_the_whole_pattern() {
    // ⛔ A producer who presses Quantize with nothing selected means *this
    // phrase*. A refusal there is a refusal for the commonest case.
    let (mut project, source, _) = session();
    apply(
        &mut project,
        &EditorEdit::Transform {
            source: source.to_string(),
            notes: Vec::new(),
            transform: NoteTransform::Stretch { factor: 2.0 },
        },
        4,
    );
    let starts: Vec<u64> = notes_of(&project, source)
        .iter()
        .map(|note| note.start_tick)
        .collect();
    assert_eq!(starts, vec![0, 1920]);
}

#[test]
fn a_transform_over_a_selection_leaves_the_rest_alone() {
    // ⚠ The SECOND note, not the first: the first sits at pitch 60 and an
    // inversion about 60 leaves it exactly where it was — so the gesture would
    // commit nothing and this test would be asserting on an edit that never
    // happened.
    let (mut project, source, _) = session();
    let second = notes_of(&project, source)[1].id;
    apply(
        &mut project,
        &EditorEdit::Transform {
            source: source.to_string(),
            notes: vec![second.to_string()],
            transform: NoteTransform::Invert { axis: Some(60) },
        },
        4,
    );
    let pitches: Vec<u8> = notes_of(&project, source)
        .iter()
        .map(|note| note.pitch)
        .collect();
    assert_eq!(
        pitches,
        vec![60, 56],
        "the first note should be untouched and the second inverted"
    );
}

#[test]
fn to_scale_uses_the_projects_own_scale() {
    // ⛔ The scale is a project setting — that is the whole reason it lives
    // there rather than in a panel. A transform with its own copy would drift.
    let (mut project, source, _) = session();
    apply(
        &mut project,
        &EditorEdit::SetScale {
            root: 2,
            kind: ScaleKind::Major,
        },
        4,
    );
    apply(
        &mut project,
        &EditorEdit::Transform {
            source: source.to_string(),
            notes: Vec::new(),
            transform: NoteTransform::ToScale,
        },
        5,
    );
    // ⚠ D major has no C natural (60); the nearest degree above is C#(61).
    let pitches: Vec<u8> = notes_of(&project, source)
        .iter()
        .map(|note| note.pitch)
        .collect();
    assert_eq!(pitches, vec![61, 64]);
}

#[test]
fn a_transform_naming_a_note_that_is_not_there_is_refused() {
    // ⚠ Rather than quietly transforming the ones it could find: a producer
    // whose selection went stale should be told, not given a partial edit.
    let (project, source, _) = session();
    let refused = editor::gesture(
        &project,
        AuthorId::nil(),
        &EditorEdit::Transform {
            source: source.to_string(),
            notes: vec![wavelyne_project::NoteId::new().to_string()],
            transform: NoteTransform::Reverse,
        },
    );
    assert!(refused.is_err());
}

#[test]
fn a_transform_with_arguments_that_mean_nothing_is_refused() {
    // ⛔ These cross the seam, so they are untrusted input. A stretch of zero
    // and a `NaN` strength or swing are each a gesture that cannot be carried
    // out, and a refusal names it rather than silently doing nothing.
    // ⚠ C10 (488.2): a quantize grid of zero is no longer one of them — it is
    // the bar snap, the bars alone (`a_quantize_grid_of_zero_is_the_bars`).
    let (project, source, _) = session();
    for transform in [
        NoteTransform::Quantize {
            grid: 480,
            offset: 0,
            strength: f64::NAN,
            swing: 0.0,
        },
        NoteTransform::Quantize {
            grid: 480,
            offset: 0,
            strength: 1.0,
            swing: f64::INFINITY,
        },
        NoteTransform::Stretch { factor: 0.0 },
        NoteTransform::Stretch {
            factor: f64::INFINITY,
        },
    ] {
        assert!(
            editor::gesture(
                &project,
                AuthorId::nil(),
                &EditorEdit::Transform {
                    source: source.to_string(),
                    notes: Vec::new(),
                    transform: transform.clone(),
                },
            )
            .is_err(),
            "{transform:?} should have been refused"
        );
    }
}

#[test]
fn a_quantize_grid_of_zero_is_the_bars() {
    // ⛔ C10 (488.2): the bar snap sends a grid of 0, the bars alone — a bar
    // being the metre's where the note is — so the notes at 0 and 960, both
    // before half a 4/4 bar, land on bar 1's line. It is not a refusal.
    let (mut project, source, clip) = session();
    apply(
        &mut project,
        &EditorEdit::Transform {
            source: source.to_string(),
            notes: Vec::new(),
            transform: NoteTransform::Quantize {
                grid: 0,
                offset: 0,
                strength: 1.0,
                swing: 0.0,
            },
        },
        10,
    );
    let view = editor::view(&project, &clip, &editor::GhostSource::None).expect("the clip opens");
    let starts: Vec<u64> = view.notes.iter().map(|note| note.start_tick).collect();
    assert_eq!(
        starts,
        vec![0, 0],
        "both notes are before half a bar: bar 1"
    );
}

#[test]
fn a_transform_on_a_pattern_that_is_not_there_is_refused() {
    let (project, _, _) = session();
    assert!(editor::gesture(
        &project,
        AuthorId::nil(),
        &EditorEdit::Transform {
            source: MidiSourceId::new().to_string(),
            notes: Vec::new(),
            transform: NoteTransform::Legato,
        },
    )
    .is_err());
}

#[test]
fn a_transform_over_an_empty_pattern_is_refused_rather_than_committing_nothing() {
    let mut project = Project::new(AuthorId::nil(), "Roll", 0);
    let pattern = MidiSource::empty("Empty", BAR);
    let source = pattern.id;
    commit(&mut project, ops::add_midi_source(pattern), 1);

    assert!(editor::gesture(
        &project,
        AuthorId::nil(),
        &EditorEdit::Transform {
            source: source.to_string(),
            notes: Vec::new(),
            transform: NoteTransform::Reverse,
        },
    )
    .is_err());
}

/// The track a clip sits on. ⚠ Read from the view, which is the seam's answer.
fn track_of(project: &Project, clip: &str) -> String {
    match editor::view(project, clip, &editor::GhostSource::None) {
        Ok(view) => view.track,
        Err(error) => panic!("the clip did not open: {error}"),
    }
}

#[test]
fn a_track_becomes_a_drum_kit_through_the_editor_and_the_view_says_so() {
    // ⛔ Trap 8: the flag, the operation and the routing rule are all built,
    // and this is the only assertion that a producer can turn it on.
    let (mut project, _, clip) = session();
    let track = track_of(&project, &clip);
    assert!(!editor::view(&project, &clip, &editor::GhostSource::None)
        .map(|view| view.drum_kit)
        .unwrap_or(true));

    apply(
        &mut project,
        &EditorEdit::SetDrumKit {
            track: track.clone(),
            on: true,
        },
        4,
    );
    match editor::view(&project, &clip, &editor::GhostSource::None) {
        Ok(view) => assert!(view.drum_kit),
        Err(error) => panic!("{error}"),
    }
}

#[test]
fn a_lane_written_through_the_editor_comes_back_in_the_view() {
    let (mut project, _, clip) = session();
    let track = track_of(&project, &clip);
    apply(
        &mut project,
        &EditorEdit::SetDrumLane {
            track,
            pitch: 42,
            name: "Hat".to_owned(),
            muted: true,
            choke_group: Some(1),
            soloed: true,
        },
        4,
    );
    let view = match editor::view(&project, &clip, &editor::GhostSource::None) {
        Ok(view) => view,
        Err(error) => panic!("{error}"),
    };
    assert_eq!(view.drum_lanes.len(), 1);
    assert_eq!(view.drum_lanes[0].pitch, 42);
    assert_eq!(view.drum_lanes[0].name, "Hat");
    assert!(view.drum_lanes[0].muted);
    assert_eq!(view.drum_lanes[0].choke_group, Some(1));
    // ⛔ TASK-380A: the lane's solo comes back with it.
    assert!(view.drum_lanes[0].soloed, "the lane's solo was dropped");
}

#[test]
fn removing_a_lane_takes_it_back_out_of_the_view() {
    let (mut project, _, clip) = session();
    let track = track_of(&project, &clip);
    apply(
        &mut project,
        &EditorEdit::SetDrumLane {
            track: track.clone(),
            pitch: 42,
            name: "Hat".to_owned(),
            muted: true,
            choke_group: None,
            soloed: false,
        },
        4,
    );
    apply(
        &mut project,
        &EditorEdit::RemoveDrumLane { track, pitch: 42 },
        5,
    );
    match editor::view(&project, &clip, &editor::GhostSource::None) {
        Ok(view) => assert!(view.drum_lanes.is_empty()),
        Err(error) => panic!("{error}"),
    }
}

#[test]
fn a_kit_edit_for_a_track_that_is_not_there_is_refused() {
    // ⚠ Rather than committing an operation against nothing and reporting
    // success — which is what a parse-and-trust would do.
    let (project, _, _) = session();
    let gone = wavelyne_project::TrackId::new().to_string();
    for edit in [
        EditorEdit::SetDrumKit {
            track: gone.clone(),
            on: true,
        },
        EditorEdit::SetDrumLane {
            track: gone.clone(),
            pitch: 42,
            name: String::new(),
            muted: true,
            choke_group: None,
            soloed: false,
        },
        EditorEdit::RemoveDrumLane {
            track: gone.clone(),
            pitch: 42,
        },
    ] {
        assert!(
            editor::gesture(&project, AuthorId::nil(), &edit).is_err(),
            "{edit:?} should have been refused"
        );
    }
    assert!(editor::gesture(
        &project,
        AuthorId::nil(),
        &EditorEdit::SetDrumKit {
            track: "not-an-identifier".to_owned(),
            on: true,
        },
    )
    .is_err());
}

#[test]
fn the_view_names_the_track_so_a_kit_edit_can_address_it() {
    // ⛔ The kit lives on the TRACK and the editor opens a CLIP. Without the
    // track on the view, every kit control would have to look it up itself —
    // which is a second answer to "which track is this".
    let (project, _, clip) = session();
    let view = match editor::view(&project, &clip, &editor::GhostSource::None) {
        Ok(view) => view,
        Err(error) => panic!("{error}"),
    };
    assert!(!view.track.is_empty());
    assert!(wavelyne_project::TrackId::parse(&view.track).is_some());
}

#[test]
fn glue_takes_the_swallowed_notes_out_of_the_pattern() {
    // ⛔⛔ **THE HALF `write_notes` COULD NOT DO, ASSERTED AT THE SEAM** — B5-6.
    //
    // ▶ `the_note_tools.rs` proves `transform::glue` answers one note; this
    // proves the pattern actually ENDS UP with one. ⚠ A gesture built with
    // `write_notes` would answer the glued note and leave the swallowed ones
    // exactly where they were — so the producer would see one long note lying
    // on top of two short ones, all three sounding.
    let (mut project, source, _) = session();
    apply(
        &mut project,
        &EditorEdit::AddNotes {
            source: source.to_string(),
            notes: vec![
                NewNote {
                    start_tick: 0,
                    length_ticks: 480,
                    pitch: 72,
                    velocity: 100,
                },
                NewNote {
                    start_tick: 480,
                    length_ticks: 480,
                    pitch: 72,
                    velocity: 100,
                },
            ],
        },
        10,
    );
    let before = match project.midi_source(source) {
        Some(found) => found.notes.len(),
        None => panic!("the pattern is gone"),
    };

    // ⚠ The two notes on pitch 72 only — the fixture's own two notes must be
    // left alone, which is the second thing this asserts. ⛔ Gathered BEFORE
    // the call, so the read does not overlap the commit's mutable borrow.
    let theirs = gathered(&project, source, 72);
    apply(
        &mut project,
        &EditorEdit::Transform {
            source: source.to_string(),
            notes: theirs,
            transform: NoteTransform::Glue { gap: 0 },
        },
        11,
    );

    let after = match project.midi_source(source) {
        Some(found) => found,
        None => panic!("the pattern is gone"),
    };
    assert_eq!(
        after.notes.len(),
        before - 1,
        "glue did not remove the note it swallowed",
    );
    let glued: Vec<(u64, u64)> = after
        .notes_in_time_order()
        .iter()
        .filter(|note| note.pitch == 72)
        .map(|note| (note.start_tick, note.length_ticks))
        .collect();
    assert_eq!(glued, vec![(0, 960)]);
}

#[test]
fn a_tool_can_never_remove_a_note_the_producer_did_not_select() {
    // ⛔⛔ **THE GUARD ON `replace_notes`, AND IT IS A SAFETY PROPERTY.** ▶ The
    // seam works out what to remove by comparing the transform's answer against
    // what it was GIVEN — so the only notes that can disappear are ones that
    // were in the selection. ⚠ Without that, a tool with a bug could take out
    // notes elsewhere in a pattern that may be playing in thirty other places.
    let (mut project, source, _) = session();
    apply(
        &mut project,
        &EditorEdit::AddNotes {
            source: source.to_string(),
            notes: vec![
                NewNote {
                    start_tick: 0,
                    length_ticks: 480,
                    pitch: 72,
                    velocity: 100,
                },
                NewNote {
                    start_tick: 480,
                    length_ticks: 480,
                    pitch: 72,
                    velocity: 100,
                },
            ],
        },
        10,
    );
    let untouched: Vec<u8> = match project.midi_source(source) {
        Some(found) => found
            .notes_in_time_order()
            .iter()
            .filter(|note| note.pitch != 72)
            .map(|note| note.pitch)
            .collect(),
        None => panic!("the pattern is gone"),
    };

    let theirs = gathered(&project, source, 72);
    apply(
        &mut project,
        &EditorEdit::Transform {
            source: source.to_string(),
            notes: theirs,
            transform: NoteTransform::Glue { gap: 0 },
        },
        11,
    );

    let left: Vec<u8> = match project.midi_source(source) {
        Some(found) => found
            .notes_in_time_order()
            .iter()
            .filter(|note| note.pitch != 72)
            .map(|note| note.pitch)
            .collect(),
        None => panic!("the pattern is gone"),
    };
    assert_eq!(
        left, untouched,
        "a tool removed notes outside the selection"
    );
}

#[test]
fn a_chord_stamp_is_one_undoable_operation() {
    // ⛔ **One gesture, however many notes it made.** ▶ A stamp that committed
    // a note at a time would need three presses of undo to take back one press
    // of the control, and the producer would watch their chord come apart.
    let (project, source, _) = session();
    // ⚠ **The GESTURE is inspected rather than the undo stack**, because "one
    // operation" is exactly what a gesture is: one `OpKind` and however many
    // edits. ▶ A stamp that committed a note at a time would need three presses
    // of undo to take back one press of the control, and the producer would
    // watch their chord come apart.
    let (kind, edits) = match editor::gesture(
        &project,
        AuthorId::nil(),
        &EditorEdit::Transform {
            source: source.to_string(),
            notes: Vec::new(),
            transform: NoteTransform::Chord {
                intervals: vec![0, 4, 7],
            },
        },
    ) {
        Ok(gesture) => gesture,
        Err(why) => panic!("the chord stamp was refused: {why}"),
    };
    assert_eq!(kind, wavelyne_project::OpKind::EditNotes);
    // ⚠ The fixture has two notes, and each becomes a triad: six writes, and
    // nothing removed.
    assert_eq!(edits.len(), 6);
}

/// The ids of every note on one pitch. ⚠ A helper, so a case can name the
/// notes it means without knowing what the fixture called them.
fn gathered(project: &Project, source: MidiSourceId, pitch: u8) -> Vec<String> {
    match project.midi_source(source) {
        Some(found) => found
            .notes_in_time_order()
            .iter()
            .filter(|note| note.pitch == pitch)
            .map(|note| note.id.to_string())
            .collect(),
        None => panic!("the pattern is gone"),
    }
}
