//! ⛔⛔ **THE AUDIO ↔ MIDI BALANCE IS THE PROJECT'S, SAVED, ONE UNDO PRESS A
//! DRAG, AND NEVER WRITTEN INTO A TRACK'S FADER** — TASK-393B (owner,
//! 2026-11-02, TASK-390: the tray's slider blends the project's audio tracks
//! against its MIDI tracks — left only the audio, right only the MIDI, the
//! centre both at full).
//!
//! ▶ What it SOUNDS like is the engine's (`wavelyne-audio`'s
//! `the_audio_midi_balance_is_heard.rs`); this holds what the model owes it:
//! one number, −1 to +1, saved with the project, read back by an old file as
//! both at full, clamped at the builder, refused when it is not a number, a
//! drag coalesced into one press, and no track's own gain touched.

use wavelyne_project::history::History;
use wavelyne_project::id::{AuthorId, TrackId};
use wavelyne_project::op::{OpKind, Operation, ProjectField};
use wavelyne_project::ops::{self, Gesture};
use wavelyne_project::project::Project;
use wavelyne_project::track::Track;
use wavelyne_project::{file, Target, TrackKind};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

fn commit(project: &mut Project, gesture: Gesture, at: i64) -> Operation {
    match project.commit(gesture, at) {
        Ok(Some(operation)) => operation,
        other => panic!("the gesture did not land: {other:?}"),
    }
}

/// A session with an audio track and a MIDI track, each at its own fader.
fn a_session() -> (Project, History, AuthorId, [TrackId; 2]) {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Balance", 0);
    let mut history = History::new();
    let mut vocal = Track::new(TrackKind::Audio, "Vocal");
    vocal.gain_db = -3.0;
    let mut keys = Track::new(TrackKind::Midi, "Keys");
    keys.gain_db = -9.0;
    let ids = [vocal.id, keys.id];
    history.observe(&commit(&mut project, ops::add_track(vocal), 1));
    history.observe(&commit(&mut project, ops::add_track(keys), 2));
    (project, history, author, ids)
}

/// ⛔ **Both at full by default, and a drag is ONE press of undo.**
#[test]
fn a_drag_of_the_balance_is_one_undo_press() {
    let (mut project, mut history, author, _) = a_session();
    assert!(
        project.audio_midi_balance() == 0.0,
        "a new project did not open with both kinds at full"
    );
    let target = Target::ProjectField {
        field: ProjectField::AudioMidiBalance,
    };
    assert!(
        target.is_continuous(),
        "a slider drag would be a press a frame"
    );
    assert_eq!(ops::set_audio_midi_balance(0.5).0, OpKind::Mix);

    let depth = history.undo_depth(author);
    for (frame, value) in [-0.2_f32, -0.6, -1.0].iter().enumerate() {
        #[allow(clippy::cast_possible_wrap)]
        history.observe(&commit(
            &mut project,
            ops::set_audio_midi_balance(*value),
            10 + frame as i64,
        ));
    }
    assert!((project.audio_midi_balance() + 1.0).abs() < f32::EPSILON);
    assert_eq!(
        history.undo_depth(author),
        depth + 1,
        "a drag of the balance was more than one undo press"
    );
    match history.undo(&mut project, author, 20) {
        Ok(Some(_)) => {}
        other => panic!("the drag did not undo: {other:?}"),
    }
    assert!(
        project.audio_midi_balance() == 0.0,
        "one press did not put the balance back where the drag started"
    );
}

/// ⛔ **Clamped to its travel at the builder; not a number, refused.**
#[test]
fn the_balance_is_clamped_and_a_non_number_is_refused() {
    let (mut project, _, _, _) = a_session();
    let _ = commit(&mut project, ops::set_audio_midi_balance(1.5), 10);
    assert!((project.audio_midi_balance() - 1.0).abs() < f32::EPSILON);
    let _ = commit(&mut project, ops::set_audio_midi_balance(-7.0), 11);
    assert!((project.audio_midi_balance() + 1.0).abs() < f32::EPSILON);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let before = project.log().operations().len();
        assert!(
            project
                .commit(ops::set_audio_midi_balance(bad), 12)
                .is_err(),
            "the balance accepted {bad}"
        );
        assert_eq!(project.log().operations().len(), before);
        assert!((project.audio_midi_balance() + 1.0).abs() < f32::EPSILON);
    }
}

/// ⛔⛔ **NEVER WRITTEN INTO A TRACK'S OWN FADER.** Both ends, and the tracks'
/// gains are exactly what the producer set.
#[test]
fn the_balance_never_moves_a_tracks_fader() {
    let (mut project, _, _, [vocal, keys]) = a_session();
    for balance in [-1.0_f32, 1.0, 0.25] {
        let operation = commit(&mut project, ops::set_audio_midi_balance(balance), 10);
        assert!(
            operation.edits.iter().all(|edit| matches!(
                edit.target,
                Target::ProjectField {
                    field: ProjectField::AudioMidiBalance
                }
            )),
            "the balance wrote somewhere else: {:?}",
            operation.edits
        );
        let gain = |id: TrackId| project.track(id).map(|track| track.gain_db);
        assert_eq!(gain(vocal), Some(-3.0), "the Vocal's fader moved");
        assert_eq!(gain(keys), Some(-9.0), "the Keys' fader moved");
    }
}

/// ⛔⛔ **SAVED WITH THE PROJECT, AND AN OLD FILE OPENS WITH BOTH AT FULL.**
#[test]
fn the_balance_is_saved_and_an_old_file_opens_at_the_centre() {
    let (mut project, _, _, _) = a_session();
    let _ = commit(&mut project, ops::set_audio_midi_balance(-0.4), 10);
    let bytes = file::to_bytes(&project, &serde_json::Map::new());
    let opened = match file::from_bytes(&bytes) {
        Ok(opened) => opened,
        Err(error) => panic!("the saved project did not reopen: {error}"),
    };
    assert!((opened.project.audio_midi_balance() + 0.4).abs() < 1e-6);

    let mut manifest: serde_json::Value =
        match serde_json::from_slice(&file::manifest::write(&project, &serde_json::Map::new())) {
            Ok(value) => value,
            Err(error) => panic!("the manifest is JSON: {error}"),
        };
    assert!(
        manifest
            .as_object_mut()
            .and_then(|header| header.remove("audioMidiBalance"))
            .is_some(),
        "the manifest did not carry `audioMidiBalance`"
    );
    let bytes = serde_json::to_vec(&manifest).unwrap_or_default();
    let old = match file::manifest::read(&bytes) {
        Ok(opened) => opened,
        Err(error) => panic!("⛔⛔ a project from before the balance did not open: {error}"),
    };
    assert!(old.repairs.is_empty(), "an honest old file was repaired");
    assert!(old.project.audio_midi_balance() == 0.0);
}

/// ⛔ **A file holding a balance past its travel is clamped and SAID**, never
/// refused whole.
#[test]
fn a_file_with_a_balance_past_its_travel_is_repaired_and_says_so() {
    let (project, _, _, _) = a_session();
    let mut manifest: serde_json::Value =
        match serde_json::from_slice(&file::manifest::write(&project, &serde_json::Map::new())) {
            Ok(value) => value,
            Err(error) => panic!("the manifest is JSON: {error}"),
        };
    if let Some(header) = manifest.as_object_mut() {
        header.insert("audioMidiBalance".to_owned(), serde_json::json!(7.0));
    }
    let bytes = serde_json::to_vec(&manifest).unwrap_or_default();
    let opened = match file::manifest::read(&bytes) {
        Ok(opened) => opened,
        Err(error) => panic!("a file with the balance out of range was refused: {error}"),
    };
    assert!((opened.project.audio_midi_balance() - 1.0).abs() < f32::EPSILON);
    assert!(
        opened
            .repairs
            .iter()
            .any(|said| said.contains("Audio ↔ MIDI")),
        "the clamp was not named: {:?}",
        opened.repairs
    );
}
