//! ⛔ **Removing a track must not lose its clips, and must not leave the index
//! counting them.**
//!
//! Two rules, found within an hour of each other at Phase Gate 4, both about
//! the same edit — `Target::Track` → `Value::Absent`, a bare track removal.
//!
//! # 1. It has to be undoable
//!
//! `Project::apply` records exactly **one `before` per edit**, and this edit's
//! `before` is the track. The clips that `write` drops out of `self.clips` are
//! captured nowhere — so undoing a bare track removal used to bring the track
//! back **empty**, with its clips gone and no inverse anywhere in the log. On a
//! product whose whole first rung is *it keeps your work*, that is the worst
//! class of bug there is: silent, permanent, and reached by pressing Undo.
//!
//! ⛔ `Staged::check` now refuses it. ⚠ `ops::remove_track` emits a removal per
//! clip **before** the track's own edit, and `Staged` carries the earlier edits
//! of the same operation — so the gesture a producer actually makes still
//! passes, and only a hand-built edit, a hostile file, or a future peer message
//! that skipped the ops layer is turned away.
//!
//! # 2. The index has to come out clean
//!
//! `ClipIndex` keeps three derived structures — the per-track order, a count of
//! clips per pattern, and a multiset of end ticks — behind exactly two doors,
//! `insert` and `remove`, so they cannot fall out of step. The removal arm
//! reached **past both**, dropping the whole `by_track` entry in one go: cheaper
//! than one per clip, and it left `by_source` and `ends` still counting clips
//! that no longer existed. A pattern would read as still placed after the only
//! track holding it was deleted, and the ruler would run to the end of a clip
//! nobody could see.
//!
//! ⚠ Rule 1 now masks rule 2 through every path in the product — which is
//! exactly why rule 2 is asserted here rather than assumed.

use ronin_project::history::History;
use ronin_project::id::AuthorId;
use ronin_project::op::{Edit, OpKind, Operation, Target, Value};
use ronin_project::ops;
use ronin_project::project::ApplyError;
use ronin_project::source::MidiSource;
use ronin_project::track::{Track, TrackKind};
use ronin_project::Project;

// ⚠ Linked, deliberately unnamed — see `every_mutation_is_an_op.rs`.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

const BAR: u64 = 3840;

fn committed(project: &mut Project, gesture: (OpKind, Vec<Edit>), timestamp: i64) -> Operation {
    match project.commit(gesture, timestamp) {
        Ok(Some(operation)) => operation,
        Ok(None) => panic!("the gesture changed nothing, so it was not recorded"),
        Err(error) => panic!("the gesture was refused: {error}"),
    }
}

/// A MIDI track with a pattern placed on it three times.
fn three_placements() -> (
    Project,
    History,
    AuthorId,
    ronin_project::TrackId,
    ronin_project::MidiSourceId,
) {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Index test", 0);

    let track = Track::new(TrackKind::Midi, "Drums");
    let track_id = track.id;
    committed(&mut project, ops::add_track(track), 1);

    let pattern = MidiSource::empty("Verse drums", 4 * BAR);
    let pattern_id = pattern.id;
    committed(&mut project, ops::add_midi_source(pattern), 2);

    for n in 0..3_u64 {
        let gesture = ops::place_pattern(
            track_id,
            pattern_id,
            n * 4 * BAR,
            4 * BAR,
            format!("Verse drums {n}"),
        );
        committed(&mut project, gesture, 3 + n as i64);
    }

    assert_eq!(project.placements_of(pattern_id), 3, "three placements");
    assert_eq!(
        project.content_end_tick(),
        12 * BAR,
        "the ruler runs to the last clip's end"
    );
    (project, History::new(), author, track_id, pattern_id)
}

/// ⛔ The bare edit is refused, because applying it could not be undone.
#[test]
fn a_track_cannot_be_removed_with_its_clips_still_on_it() {
    let (mut project, _history, _author, track_id, _) = three_placements();

    let before = project
        .track(track_id)
        .cloned()
        .unwrap_or_else(|| panic!("the track went missing before it was removed"));
    let edit = Edit::new(
        Target::Track { id: track_id },
        Value::Track(Box::new(before)),
        Value::Absent,
    );

    let refused = project.commit((OpKind::RemoveTrack, vec![edit]), 10);
    assert!(
        matches!(refused, Err(ApplyError::TrackNotEmpty(id)) if id == track_id),
        "⛔ a bare track removal must be refused — it would take three clips with it and \
         leave nothing in the log to bring them back. Got: {refused:?}"
    );

    // ⚠ And the refusal is total: nothing moved.
    assert!(
        project.track(track_id).is_some(),
        "the track is still there"
    );
    assert_eq!(project.clip_count_on(track_id), 3, "and so are its clips");
}

/// ⛔ The real gesture works, and leaves every index clean behind it.
#[test]
fn removing_a_track_properly_takes_its_clips_out_of_every_index() {
    let (mut project, _history, _author, track_id, pattern_id) = three_placements();

    // ⚠ Built before the commit borrows the project mutably.
    let gesture = ops::remove_track(&project, track_id);
    committed(&mut project, gesture, 10);

    assert!(
        project.track(track_id).is_none(),
        "the track itself is gone"
    );
    assert_eq!(
        project.clip_count_on(track_id),
        0,
        "and so are the clips that were on it"
    );

    // ⛔ These two are the index drift. Before the fix `by_source` still held 3
    // and `ends` still held the last clip's end tick, so a pattern nothing
    // placed read as placed three times and the ruler still ran twelve bars.
    assert_eq!(
        project.placements_of(pattern_id),
        0,
        "⛔ the pattern is placed nowhere — `by_source` must not still count the removed clips"
    );
    assert_eq!(
        project.content_end_tick(),
        0,
        "⛔ there is no content left — `ends` must not still hold the removed clips"
    );
}

/// ⛔ And the gesture is reversible, which is the point of refusing the other one.
#[test]
fn undoing_the_removal_brings_the_clips_back_too() {
    let (mut project, mut history, author, track_id, pattern_id) = three_placements();

    let gesture = ops::remove_track(&project, track_id);
    let operation = committed(&mut project, gesture, 10);
    history.observe(&operation);
    assert_eq!(project.clip_count_on(track_id), 0);

    history
        .undo(&mut project, author, 11)
        .unwrap_or_else(|error| panic!("undo was refused: {error}"));

    assert!(project.track(track_id).is_some(), "the track came back");
    assert_eq!(
        project.clip_count_on(track_id),
        3,
        "⛔ and its three clips came back with it — a track restored empty is the bug"
    );
    assert_eq!(project.placements_of(pattern_id), 3, "the index agrees");
    assert_eq!(
        project.content_end_tick(),
        12 * BAR,
        "and so does the ruler"
    );
}

/// ⛔ **Deleting a group must not leave its children pointing at it.**
///
/// ⚠ Nothing crashed when it did — `Projection::apply` falls back to the master
/// when a route fails, so the audio stayed right — and **both views drew a group
/// hierarchy that was not in the model**. `arrangement::depth_of` walks one step,
/// finds nothing and reports depth 1, so the headers stayed indented under a
/// group the producer had just deleted, and the mixer reported the same phantom
/// parent. Found by the Phase Gate 4 code review.
#[test]
fn removing_a_group_lifts_its_children_out_of_it() {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Groups", 0);

    let outer = Track::new(TrackKind::Group, "Band");
    let outer_id = outer.id;
    committed(&mut project, ops::add_track(outer), 1);

    let inner = Track::new(TrackKind::Group, "Drums");
    let inner_id = inner.id;
    committed(&mut project, ops::add_track(inner), 2);

    let kick = Track::new(TrackKind::Audio, "Kick");
    let kick_id = kick.id;
    committed(&mut project, ops::add_track(kick), 3);

    for (child, parent) in [(inner_id, outer_id), (kick_id, inner_id)] {
        let gesture = ops::set_track_parent(&project, child, Some(parent))
            .unwrap_or_else(|| panic!("the model refused a legal grouping"));
        committed(&mut project, gesture, 4);
    }
    assert_eq!(
        project.track(kick_id).and_then(|t| t.parent_id),
        Some(inner_id)
    );

    // Delete the middle group.
    let gesture = ops::remove_track(&project, inner_id);
    committed(&mut project, gesture, 5);

    assert!(project.track(inner_id).is_none(), "the group is gone");
    assert_eq!(
        project.track(kick_id).and_then(|track| track.parent_id),
        Some(outer_id),
        "⛔ the kick was lifted into the group the deleted one was in — not left \
         pointing at a track that no longer exists, and not dumped at the top"
    );
}
