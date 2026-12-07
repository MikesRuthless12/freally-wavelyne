//! ⛔⛔ **SEVERAL ARRANGEMENTS IN ONE PROJECT, AND MERGING THEM** — TASK-437S
//! (FL Studio's playlist arrangements, by function).
//!
//! What a producer would do: lay out a song, make a second arrangement, lay
//! that out, switch between them, merge one into the other, undo in each, save
//! and reopen — and open a file written before any of this existed.

use wavelyne_project::arrangements::{self, ArrangementError};
use wavelyne_project::history::History;
use wavelyne_project::id::{AuthorId, ClipId, MidiSourceId, TrackId};
use wavelyne_project::op::{Edit, OpKind, Operation};
use wavelyne_project::ops;
use wavelyne_project::project::{Marker, MarkerAction};
use wavelyne_project::source::MidiSource;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{file, ArrangementId, Project};

// ⚠ Linked, deliberately unnamed here — see `every_mutation_is_an_op.rs`.
use serde as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

const BAR: u64 = 3_840;

/// Commits a gesture into the project and its history, or says why not.
fn commit(project: &mut Project, history: &mut History, gesture: (OpKind, Vec<Edit>)) -> Operation {
    match project.commit(gesture, 1) {
        Ok(Some(operation)) => {
            history.observe(&operation);
            operation
        }
        Ok(None) => panic!("the gesture changed nothing, so it was not recorded"),
        Err(error) => panic!("the gesture was refused: {error}"),
    }
}

/// A song of one MIDI track with a one-bar part placed at bars 1 and 3, and a
/// marker at bar 2.
struct Song {
    project: Project,
    history: History,
    author: AuthorId,
    keys: TrackId,
    part: MidiSourceId,
}

fn a_song() -> Song {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Song", 0);
    let mut history = History::new();
    let keys = Track::new(TrackKind::Midi, "Keys");
    let id = keys.id;
    commit(&mut project, &mut history, ops::add_track(keys));
    let part = MidiSource::empty("Verse", BAR);
    let source = part.id;
    commit(&mut project, &mut history, ops::add_midi_source(part));
    for at in [0, 2 * BAR] {
        commit(
            &mut project,
            &mut history,
            ops::place_pattern(id, source, at, BAR, "Verse"),
        );
    }
    commit(
        &mut project,
        &mut history,
        ops::set_markers(vec![Marker {
            tick: BAR,
            name: "Hook".to_owned(),
            color: 0,
            action: MarkerAction::default(),
        }]),
    );
    Song {
        project,
        history,
        author,
        keys: id,
        part: source,
    }
}

fn starts(project: &Project, track: TrackId) -> Vec<u64> {
    project
        .clips_on(track)
        .iter()
        .map(|clip| clip.start_tick)
        .collect()
}

fn id_of(project: &Project, name: &str) -> ArrangementId {
    match project.arrangements().iter().find(|each| each.name == name) {
        Some(found) => found.id,
        None => panic!("no arrangement called {name}"),
    }
}

/// ⛔ **A new arrangement is empty and on the timeline; the first keeps its
/// clips and markers, parked, and gets them back on a switch — exactly.**
#[test]
fn a_new_arrangement_starts_empty_and_the_first_comes_back_whole() {
    let mut song = a_song();
    let before: Vec<_> = song.project.all_clips().cloned().collect();
    let gesture = match arrangements::add(&song.project, "Live", "Album") {
        Ok(gesture) => gesture,
        Err(error) => panic!("{error}"),
    };
    commit(&mut song.project, &mut song.history, gesture);

    assert_eq!(
        song.project.arrangements().len(),
        2,
        "the first and the new"
    );
    assert_eq!(
        arrangements::current(&song.project).map(|each| each.name.as_str()),
        Some("Live")
    );
    assert_eq!(song.project.clip_count(), 0, "a new arrangement is empty");
    assert!(song.project.markers().is_empty(), "and has no markers");
    assert_eq!(
        song.project.placements_of(song.part),
        2,
        "⛔ the parked clips still play the part, so it cannot be removed"
    );
    assert!(
        song.project
            .commit(
                ops::place_pattern(song.keys, song.part, 4 * BAR, BAR, "Live one"),
                2
            )
            .is_ok(),
        "the shared tracks and parts are there to use"
    );

    let album = id_of(&song.project, "Album");
    let gesture = match arrangements::switch_to(&song.project, album) {
        Ok(gesture) => gesture,
        Err(error) => panic!("{error}"),
    };
    commit(&mut song.project, &mut song.history, gesture);
    let after: Vec<_> = song.project.all_clips().cloned().collect();
    assert_eq!(after, before, "⛔ the first arrangement came back changed");
    assert_eq!(song.project.markers().len(), 1);
    assert_eq!(song.project.markers()[0].name, "Hook");
    assert_eq!(
        arrangements::switch_to(&song.project, album),
        Err(ArrangementError::AlreadyCurrent)
    );
    assert_eq!(song.project.validate(), Ok(()));
}

/// ⛔⛔ **EACH ARRANGEMENT KEEPS ITS OWN UNDO STEPS, AND A SWITCH IS NONE.**
#[test]
fn undo_in_each_arrangement_undoes_only_its_own_steps() {
    let mut song = a_song();
    // A step in the first arrangement: the clip at bar 3 moves to bar 5.
    let moved: ClipId = song.project.clips_on(song.keys)[1].id;
    commit(
        &mut song.project,
        &mut song.history,
        ops::move_clips(&[(moved, 4 * BAR)]),
    );
    let gesture = match arrangements::add(&song.project, "Live", "Album") {
        Ok(gesture) => gesture,
        Err(error) => panic!("{error}"),
    };
    commit(&mut song.project, &mut song.history, gesture);
    // A step in the second: a clip at bar 2.
    commit(
        &mut song.project,
        &mut song.history,
        ops::place_pattern(song.keys, song.part, BAR, BAR, "Live"),
    );

    // ⛔ Undo here undoes the second's step, and then nothing of the first's.
    let stepped = song
        .history
        .undo(&mut song.project, song.author, 3)
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(stepped.is_some(), "the second arrangement's step undid");
    assert_eq!(song.project.clip_count(), 0);
    let next = song.history.peek_undo(song.author).map(|op| op.kind);
    assert_ne!(
        next,
        Some(OpKind::MoveClips),
        "⛔⛔ undo in the second arrangement would reach into the first"
    );
    assert_ne!(
        next,
        Some(OpKind::SwitchArrangement),
        "⛔ a switch is nobody's undo step"
    );
    // ⚠ Redo is the second's too.
    assert!(song.history.can_redo(song.author));

    // Back in the first: its step undoes, the clip at bar 3 again.
    let album = id_of(&song.project, "Album");
    let gesture = match arrangements::switch_to(&song.project, album) {
        Ok(gesture) => gesture,
        Err(error) => panic!("{error}"),
    };
    commit(&mut song.project, &mut song.history, gesture);
    assert!(
        !song.history.can_redo(song.author),
        "⛔ the second arrangement's redo reached the first"
    );
    assert_eq!(starts(&song.project, song.keys), vec![0, 4 * BAR]);
    assert_eq!(
        song.history.peek_undo(song.author).map(|op| op.kind),
        Some(OpKind::MoveClips)
    );
    let _ = song
        .history
        .undo(&mut song.project, song.author, 4)
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(starts(&song.project, song.keys), vec![0, 2 * BAR]);

    // ⚠ And the history rebuilt from the log alone says the same.
    let rebuilt = History::from_log(song.project.log().operations());
    assert_eq!(
        rebuilt.peek_undo(song.author).map(|op| op.id),
        song.history.peek_undo(song.author).map(|op| op.id)
    );
    assert_eq!(
        rebuilt.can_redo(song.author),
        song.history.can_redo(song.author)
    );
}

/// ⛔⛔ **MERGE COPIES ONE ARRANGEMENT'S CLIPS AND MARKERS INTO THE CURRENT
/// ONE, AS ONE UNDO.**
#[test]
fn merging_copies_the_clips_in_and_one_undo_takes_them_out() {
    let mut song = a_song();
    let gesture = match arrangements::add(&song.project, "Live", "Album") {
        Ok(gesture) => gesture,
        Err(error) => panic!("{error}"),
    };
    commit(&mut song.project, &mut song.history, gesture);
    commit(
        &mut song.project,
        &mut song.history,
        ops::place_pattern(song.keys, song.part, 6 * BAR, BAR, "Live"),
    );
    let album = id_of(&song.project, "Album");
    let gesture = match arrangements::merge_into_current(&song.project, album) {
        Ok(gesture) => gesture,
        Err(error) => panic!("{error}"),
    };
    let merged = commit(&mut song.project, &mut song.history, gesture);
    assert_eq!(merged.kind, OpKind::MergeArrangements);
    assert_eq!(starts(&song.project, song.keys), vec![0, 2 * BAR, 6 * BAR]);
    assert_eq!(
        song.project.markers().len(),
        1,
        "the first's marker came too"
    );
    // ⚠ Copies, not the parked clips themselves: the first keeps its own.
    let parked = &arrangements::find(&song.project, album)
        .unwrap_or_else(|| panic!("the first is still there"))
        .clips;
    assert_eq!(
        parked.len(),
        2,
        "⛔ merging emptied the arrangement it read"
    );
    assert!(song
        .project
        .all_clips()
        .all(|clip| parked.iter().all(|kept| kept.id != clip.id)));

    let _ = song
        .history
        .undo(&mut song.project, song.author, 5)
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        starts(&song.project, song.keys),
        vec![6 * BAR],
        "⛔ one undo took the merge back"
    );
    assert!(song.project.markers().is_empty());
    let live = id_of(&song.project, "Live");
    assert_eq!(
        arrangements::merge_into_current(&song.project, live),
        Err(ArrangementError::IsCurrent)
    );
}

/// ⛔ **A rename and a delete are undo steps from anywhere; the one on the
/// timeline cannot be deleted; a delete's undo brings every parked clip back.**
#[test]
fn rename_and_delete_undo_and_the_current_one_stays() {
    let mut song = a_song();
    let gesture = match arrangements::add(&song.project, "Live", "Album") {
        Ok(gesture) => gesture,
        Err(error) => panic!("{error}"),
    };
    commit(&mut song.project, &mut song.history, gesture);
    let album = id_of(&song.project, "Album");
    let live = id_of(&song.project, "Live");

    let gesture = arrangements::rename(&song.project, album, "Record")
        .unwrap_or_else(|error| panic!("{error}"));
    commit(&mut song.project, &mut song.history, gesture);
    assert_eq!(id_of(&song.project, "Record"), album);

    assert_eq!(
        arrangements::remove(&song.project, live),
        Err(ArrangementError::IsCurrent)
    );
    // ⛔ And the model refuses it from anywhere, not only the builder.
    let forced = (
        OpKind::EditArrangements,
        vec![ops::edit(
            wavelyne_project::op::Target::Arrangement { id: live },
            wavelyne_project::Value::Absent,
        )],
    );
    assert!(
        song.project.commit(forced, 9).is_err(),
        "⛔ the arrangement on the timeline was deleted"
    );

    let gesture =
        arrangements::remove(&song.project, album).unwrap_or_else(|error| panic!("{error}"));
    commit(&mut song.project, &mut song.history, gesture);
    assert_eq!(song.project.arrangements().len(), 1);
    assert_eq!(
        song.project.placements_of(song.part),
        0,
        "the deleted arrangement's clips no longer count"
    );

    let _ = song
        .history
        .undo(&mut song.project, song.author, 6)
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(song.project.arrangements().len(), 2, "the delete undid");
    assert_eq!(
        arrangements::find(&song.project, album).map(|each| each.clips.len()),
        Some(2),
        "⛔ with every parked clip"
    );
    assert_eq!(song.project.placements_of(song.part), 2);
    let _ = song
        .history
        .undo(&mut song.project, song.author, 7)
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(id_of(&song.project, "Album"), album, "the rename undid");
}

/// ⛔ **A copy is a placement of the same material under new ids.**
#[test]
fn a_duplicate_copies_the_clips_under_new_ids() {
    let mut song = a_song();
    let first: Vec<ClipId> = song.project.all_clips().map(|clip| clip.id).collect();
    let gesture = arrangements::duplicate(&song.project, ArrangementId::nil(), "Copy", "Album")
        .unwrap_or_else(|error| panic!("{error}"));
    commit(&mut song.project, &mut song.history, gesture);
    assert_eq!(starts(&song.project, song.keys), vec![0, 2 * BAR]);
    assert!(song
        .project
        .all_clips()
        .all(|clip| !first.contains(&clip.id)));
    assert_eq!(song.project.markers().len(), 1);
    assert_eq!(song.project.placements_of(song.part), 4);
}

/// ⛔ **A locked track does not refuse a switch** — its clips are parked, not
/// changed — **but it still refuses a merge onto it.**
#[test]
fn a_lock_lets_a_switch_through_and_refuses_a_merge() {
    let mut song = a_song();
    commit(
        &mut song.project,
        &mut song.history,
        ops::set_track_locked(song.keys, true),
    );
    let gesture =
        arrangements::add(&song.project, "Live", "Album").unwrap_or_else(|error| panic!("{error}"));
    commit(&mut song.project, &mut song.history, gesture);
    assert_eq!(song.project.clip_count(), 0);
    let album = id_of(&song.project, "Album");
    let gesture = arrangements::merge_into_current(&song.project, album)
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(
        song.project.commit(gesture, 3).is_err(),
        "⛔ a merge wrote onto a locked track"
    );
}

/// ⛔⛔ **SAVED AND REOPENED, EVERY ARRANGEMENT IS WHERE IT WAS.**
#[test]
fn every_arrangement_survives_a_save_and_a_reopen() {
    let mut song = a_song();
    let gesture =
        arrangements::add(&song.project, "Live", "Album").unwrap_or_else(|error| panic!("{error}"));
    commit(&mut song.project, &mut song.history, gesture);
    commit(
        &mut song.project,
        &mut song.history,
        ops::place_pattern(song.keys, song.part, 3 * BAR, BAR, "Live"),
    );
    let bytes = file::to_bytes(&song.project, &serde_json::Map::new());
    let opened = file::from_bytes(&bytes).unwrap_or_else(|error| panic!("{error}"));
    assert!(opened.repairs.is_empty(), "{:?}", opened.repairs);
    assert_eq!(opened.project, song.project, "⛔ a round trip changed it");
    let album = id_of(&opened.project, "Album");
    assert_eq!(
        arrangements::find(&opened.project, album).map(|each| each.clips.len()),
        Some(2)
    );
}

/// ⛔⛔ **A FILE FROM BEFORE ARRANGEMENTS OPENS AS ONE, UNCHANGED, AND SAVES
/// THE SAME BUT FOR WHAT IT GAINS.**
#[test]
fn a_file_from_before_opens_as_one_arrangement_unchanged() {
    let song = a_song();
    let bytes = file::to_bytes(&song.project, &serde_json::Map::new());
    let opened = file::from_bytes(&bytes).unwrap_or_else(|error| panic!("{error}"));
    let mut manifest = match serde_json::to_value(&opened.project) {
        Ok(serde_json::Value::Object(map)) => map,
        other => panic!("not an object: {other:?}"),
    };
    assert_eq!(
        manifest.remove("arrangements"),
        Some(serde_json::Value::Array(Vec::new())),
        "the list is written, empty, for a project of one"
    );
    // A manifest exactly as yesterday's build wrote it: no key at all.
    let old = serde_json::Value::Object(manifest.clone());
    let read: Project = serde_json::from_value(old).unwrap_or_else(|error| panic!("{error}"));
    assert!(read.arrangements().is_empty(), "one arrangement, no list");
    assert_eq!(
        read.all_clips().cloned().collect::<Vec<_>>(),
        song.project.all_clips().cloned().collect::<Vec<_>>()
    );
    assert_eq!(read.markers(), song.project.markers());
    assert_eq!(read.validate(), Ok(()));
    // ⚠ Saved again: the same keys and values, plus the empty list.
    let mut again = match serde_json::to_value(&read) {
        Ok(serde_json::Value::Object(map)) => map,
        other => panic!("not an object: {other:?}"),
    };
    assert_eq!(
        again.remove("arrangements"),
        Some(serde_json::Value::Array(Vec::new()))
    );
    assert_eq!(again, manifest, "⛔ an old file came back different");
}

/// ⛔ **A file whose arrangements break the rules is refused** — two on the
/// timeline.
#[test]
fn a_file_with_two_arrangements_on_the_timeline_is_refused() {
    let mut song = a_song();
    let gesture =
        arrangements::add(&song.project, "Live", "Album").unwrap_or_else(|error| panic!("{error}"));
    commit(&mut song.project, &mut song.history, gesture);
    let mut manifest = match serde_json::to_value(&song.project) {
        Ok(value) => value,
        Err(error) => panic!("{error}"),
    };
    if let Some(serde_json::Value::Array(list)) = manifest.get_mut("arrangements") {
        for entry in list {
            entry["current"] = serde_json::Value::Bool(true);
        }
    }
    let read: Project = serde_json::from_value(manifest).unwrap_or_else(|error| panic!("{error}"));
    assert!(
        read.validate().is_err(),
        "⛔ two arrangements on one timeline"
    );
}
