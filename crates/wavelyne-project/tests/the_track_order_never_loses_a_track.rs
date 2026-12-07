//! ⛔⛔ **A WHOLE-VALUE TRACK ORDER NEVER HIDES A TRACK THAT EXISTS** — CRPA2,
//! RC review of 2026-09-24.
//!
//! ▶ `ProjectField::TrackOrder` is written whole: the list a reorder carries
//! REPLACES the one that stood. ⚠ `Project::tracks()` walks that list, so a
//! track the list does not name is still in the project — counted, saved,
//! playing — and **drawn nowhere**. Two ordinary sequences produced exactly that:
//!
//! 1. ⛔ **Redo after an add.** Reorder, undo, add a track, redo: the redo writes
//!    the order the reorder carried, which predates the new track.
//! 2. ⛔ **A room.** A peer's reorder, built before this machine's new track
//!    reached them, lands after it.
//!
//! ▶ And the mirror, which made two machines disagree for ever: a peer's
//! reorder naming a track this machine had just deleted was **refused**, so the
//! peer's order changed and this one's did not.
//!
//! ⛔ **The write arm now owns the rule**: an incoming order is deduplicated,
//! loses ids that are not tracks, and gains every existing track it omits — in
//! the order they stood — so the list is always exactly the project's tracks.

use wavelyne_project::history::History;
use wavelyne_project::op::{Edit, OpKind, Operation};
use wavelyne_project::project::Project;
use wavelyne_project::track::Track;
use wavelyne_project::{ops, AuthorId, TrackId, TrackKind};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

fn commit(project: &mut Project, gesture: (OpKind, Vec<Edit>), at: i64) -> Operation {
    match project.commit(gesture, at) {
        Ok(Some(operation)) => operation,
        other => panic!("the gesture did not land: {other:?}"),
    }
}

fn add(project: &mut Project, history: &mut History, name: &str, at: i64) -> TrackId {
    let track = Track::new(TrackKind::Audio, name);
    let id = track.id;
    let operation = commit(project, ops::add_track(track), at);
    history.observe(&operation);
    id
}

fn drawn(project: &Project) -> Vec<TrackId> {
    project.tracks().iter().map(|track| track.id).collect()
}

/// ⛔⛔ **THE REDO THAT HID A TRACK.**
#[test]
fn a_redo_after_adding_a_track_keeps_the_new_track_on_screen() {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Order", 0);
    let mut history = History::new();
    let a = add(&mut project, &mut history, "A", 1);
    let b = add(&mut project, &mut history, "B", 2);

    let reorder = commit(&mut project, ops::reorder_tracks(vec![b, a]), 3);
    history.observe(&reorder);
    assert_eq!(drawn(&project), vec![b, a]);

    match history.undo(&mut project, author, 4) {
        Ok(Some(_)) => {}
        other => panic!("the undo did not happen: {other:?}"),
    }
    assert_eq!(drawn(&project), vec![a, b]);

    let c = add(&mut project, &mut history, "C", 5);
    assert_eq!(drawn(&project), vec![a, b, c]);

    match history.redo(&mut project, author, 6) {
        Ok(Some(_)) => {}
        other => panic!("the redo did not happen: {other:?}"),
    }
    assert_eq!(
        project.track_count(),
        3,
        "the track is still in the project"
    );
    assert_eq!(
        drawn(&project),
        vec![b, a, c],
        "⛔⛔ the redo wrote an order that predates C, and C vanished from the \
         arrangement while it went on playing"
    );
}

/// ⛔ **A peer's reorder built before this machine's new track reached them.**
#[test]
fn a_peers_reorder_never_hides_a_track_it_had_not_heard_of() {
    let mut here = Project::new(AuthorId::new(), "Room", 0);
    let mut history = History::new();
    let a = add(&mut here, &mut history, "A", 1);
    let b = add(&mut here, &mut history, "B", 2);
    let mut there = here.clone();
    there.reauthor(AuthorId::new());

    // ⚠ This machine adds C; the peer, not having heard of it, reorders.
    let c = add(&mut here, &mut history, "C", 3);
    let reorder = commit(&mut there, ops::reorder_tracks(vec![b, a]), 4);

    if let Err(error) = here.accept(&reorder) {
        panic!("the peer's reorder was refused: {error}");
    }
    assert_eq!(
        drawn(&here),
        vec![b, a, c],
        "⛔⛔ a peer's reorder hid a track it had never heard of"
    );
}

/// ⛔⛔ **A peer's reorder naming a track this machine just deleted still lands**
/// — or the two machines disagree about the order for ever.
#[test]
fn a_peers_reorder_naming_a_deleted_track_lands_without_it() {
    let mut here = Project::new(AuthorId::new(), "Room", 0);
    let mut history = History::new();
    let a = add(&mut here, &mut history, "A", 1);
    let b = add(&mut here, &mut history, "B", 2);
    let c = add(&mut here, &mut history, "C", 3);
    let mut there = here.clone();
    there.reauthor(AuthorId::new());

    // ⚠ This machine deletes B; the peer, not having heard, reorders all three.
    let removal = ops::remove_track(&here, b);
    let _ = commit(&mut here, removal, 4);
    let reorder = commit(&mut there, ops::reorder_tracks(vec![c, b, a]), 5);

    if let Err(error) = here.accept(&reorder) {
        panic!(
            "⛔⛔ the peer's reorder was refused because it named a track this \
             machine had deleted — so their order changed and this one did not: \
             {error}"
        );
    }
    assert_eq!(drawn(&here), vec![c, a]);
}

/// ⚠ **An order naming a track twice is one row, not two.**
#[test]
fn an_order_naming_a_track_twice_draws_it_once() {
    let mut project = Project::new(AuthorId::new(), "Order", 0);
    let mut history = History::new();
    let a = add(&mut project, &mut history, "A", 1);
    let b = add(&mut project, &mut history, "B", 2);
    let _ = project.commit(ops::reorder_tracks(vec![b, a, b]), 3);
    assert_eq!(drawn(&project), vec![b, a]);
}
