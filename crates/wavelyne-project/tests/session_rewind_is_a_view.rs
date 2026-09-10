//! ⛔ **Session Rewind and Branch** — TASK-063, FR-024, § F-10.
//!
//! ⛔ **SCRUBBING IS A VIEW, NEVER A MUTATION**, and **A BRANCH DISCARDS
//! NOTHING**. Those are the two sentences § F-10 leads with, and they are the
//! first two tests here. The other three are its own named ones: replay
//! equivalence, snapshot equivalence, and the fork point.

use wavelyne_project::log::OperationLog;
use wavelyne_project::project::Project;
use wavelyne_project::rewind::{
    moments, replay_to, snapshot_before, snapshot_points, SNAPSHOT_EVERY,
};
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId};

// ⚠ Workspace dependencies this test does not use.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

/// A project and its log, with `count` tracks added one at a time.
fn session(count: usize) -> (Project, OperationLog) {
    let author = AuthorId::nil();
    let mut project = Project::new(author, "Session", 0);
    let mut log = OperationLog::new(author);
    for at in 0..count {
        let track = Track::new(TrackKind::Audio, format!("Track {at}"));
        match project.commit(ops::add_track(track), 100 + at as i64) {
            Ok(Some(op)) => log.append(op),
            other => panic!("the gesture did not commit: {other:?}"),
        }
    }
    (project, log)
}

#[test]
fn scrubbing_leaves_the_log_exactly_as_it_was() {
    // ⛔ § F-10: *"Never mutate the log while scrubbing. Scrubbing is a view."*
    let (project, log) = session(6);
    let before = log.operations().to_vec();
    let ops_list = log.operations().to_vec();

    for lamport in 0..12 {
        let _ = replay_to(AuthorId::nil(), "Session", 0, &ops_list, lamport, None);
    }
    assert_eq!(log.operations(), before.as_slice());
    // ⚠ And the live project is untouched too: a scrub that rebuilt in place
    // would leave a producer's session half-built the first time one failed.
    assert_eq!(project.tracks().len(), 6);
}

#[test]
fn replaying_to_a_stamp_gives_the_state_that_stopped_there() {
    // ⛔ *"rewind_replay.rs — replaying to any Lamport stamp produces
    // byte-identical state to having stopped there."*
    let (_, log) = session(8);
    let ops_list = log.operations().to_vec();

    for stop in 1..=8_usize {
        // ⚠ The state that really stopped there: a session that only ever had
        // `stop` tracks added.
        let (stopped, _) = session(stop);
        let target = ops_list[stop - 1].lamport;
        let replayed = replay_to(AuthorId::nil(), "Session", 0, &ops_list, target, None);
        assert_eq!(
            replayed.tracks().len(),
            stopped.tracks().len(),
            "replaying to {target} gave the wrong number of tracks"
        );
        let names: Vec<&str> = replayed.tracks().iter().map(|t| t.name.as_str()).collect();
        let wanted: Vec<&str> = stopped.tracks().iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, wanted);
    }
}

#[test]
fn replaying_to_zero_is_an_empty_session() {
    // ⚠ Before the first operation there is nothing, which is what "drag it all
    // the way back" has to mean.
    let (_, log) = session(4);
    let replayed = replay_to(AuthorId::nil(), "Session", 0, log.operations(), 0, None);
    assert!(replayed.tracks().is_empty());
}

#[test]
fn replaying_past_the_end_is_the_whole_session() {
    let (project, log) = session(4);
    let replayed = replay_to(
        AuthorId::nil(),
        "Session",
        0,
        log.operations(),
        u64::MAX,
        None,
    );
    assert_eq!(replayed.tracks().len(), project.tracks().len());
}

#[test]
fn a_snapshot_plus_a_replay_equals_a_full_replay() {
    // ⛔ *"rewind_snapshot.rs — snapshot + replay equals full replay."* This is
    // the claim the whole feature's interactivity rests on: if the two ever
    // disagreed, a scrub would show a session that never existed.
    let (_, log) = session(12);
    let ops_list = log.operations().to_vec();
    let target = ops_list[10].lamport;

    let full = replay_to(AuthorId::nil(), "Session", 0, &ops_list, target, None);

    // ⚠ A snapshot taken partway, then replayed forward from it.
    let midpoint = ops_list[5].lamport;
    let snapshot = replay_to(AuthorId::nil(), "Session", 0, &ops_list, midpoint, None);
    let stepped = replay_to(
        AuthorId::nil(),
        "Session",
        0,
        &ops_list,
        target,
        Some((&snapshot, midpoint)),
    );

    let a: Vec<&str> = full.tracks().iter().map(|t| t.name.as_str()).collect();
    let b: Vec<&str> = stepped.tracks().iter().map(|t| t.name.as_str()).collect();
    assert_eq!(a, b);
}

#[test]
fn a_snapshot_is_not_re_applied_over_itself() {
    // ⛔ Re-applying what a snapshot already holds is not merely slow, it is
    // WRONG: an *add* twice is a duplicate. The stamp is what stops it.
    let (_, log) = session(6);
    let ops_list = log.operations().to_vec();
    let midpoint = ops_list[3].lamport;
    let snapshot = replay_to(AuthorId::nil(), "Session", 0, &ops_list, midpoint, None);
    let again = replay_to(
        AuthorId::nil(),
        "Session",
        0,
        &ops_list,
        midpoint,
        Some((&snapshot, midpoint)),
    );
    assert_eq!(again.tracks().len(), snapshot.tracks().len());
}

#[test]
fn a_snapshot_is_chosen_from_at_or_before_the_stamp() {
    // ⚠ A snapshot AFTER the stamp holds operations the producer has scrubbed
    // past, and replaying forward cannot take them back.
    let snapshots = [(100_u64, 0_usize), (200, 1), (300, 2)];
    assert_eq!(snapshot_before(&snapshots, 250), Some(1));
    assert_eq!(snapshot_before(&snapshots, 200), Some(1));
    assert_eq!(snapshot_before(&snapshots, 199), Some(0));
    assert_eq!(snapshot_before(&snapshots, 50), None);
    assert_eq!(snapshot_before(&[], 1_000), None);
}

#[test]
fn the_snapshot_path_is_actually_taken_by_the_seam() {
    // ⛔ **The module's headline claim, checked where it is USED.** This file
    // proved a snapshot plus a replay equals a full replay; it did not prove
    // anybody built one. `session_rewind` passed `from: None` and replayed from
    // operation zero on every frame of every drag, so a ten-thousand-operation
    // session scrubbed at ten thousand operations a frame — and every test here
    // was green. Found by the Phase Gate 5 review.
    //
    // ⚠ A source gate, because the caller is `src-tauri` and this crate
    // cannot reach it: what is asserted is that the command hands `replay_to` a
    // snapshot rather than `None`.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/src/main.rs");
    let source = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!("src-tauri/src/main.rs could not be read: {error}"),
    };
    let at = match source.find("fn session_rewind(") {
        Some(at) => at,
        None => panic!("`session_rewind` is gone — the command this is about"),
    };
    let body = &source[at..source[at..]
        .find(
            "
fn ",
        )
        .map_or(source.len(), |n| at + n)];
    assert!(
        body.contains("snapshot_before"),
        "the scrub does not look for a snapshot; it replays from zero every frame"
    );
    assert!(
        body.contains("snapshot_points"),
        "the scrub does not know where the snapshots are"
    );
}

#[test]
fn snapshots_are_taken_every_two_hundred_and_fifty_operations() {
    // ⛔ § F-10 names the number, and it is what makes a scrub bounded: the
    // worst replay is the same at ten operations and at ten thousand.
    let (_, log) = session(4);
    assert!(
        snapshot_points(log.operations()).is_empty(),
        "a short session needs no snapshot"
    );
    assert_eq!(SNAPSHOT_EVERY, 250);
}

#[test]
fn every_moment_carries_what_the_strip_draws() {
    // ⚠ *"clustered by time, coloured by author, labelled by kind on hover"* —
    // three fields, and a strip cannot draw one it was not given.
    let (_, log) = session(3);
    let drawn = moments(&log);
    assert_eq!(drawn.len(), 3);
    for moment in &drawn {
        assert!(!moment.author.is_empty());
        assert!(!moment.kind.is_empty());
        assert!(!moment.id.is_empty());
    }
    // ⚠ Oldest first, and by LAMPORT — never by the wall clock, which is not
    // monotonic and goes backwards twice a year.
    for pair in drawn.windows(2) {
        assert!(pair[0].lamport < pair[1].lamport);
    }
}

#[test]
fn a_branch_records_where_it_forked_and_discards_nothing() {
    // ⛔ *"rewind_branch.rs — both branches independently valid, and the fork
    // point is recorded."* § F-10: *"Never silently discard the future when a
    // branch is made."*
    let (mut project, log) = session(6);
    let forked_at = log.operations()[2].lamport;
    let (made, gesture) = ops::branch("Before I ruined the drums", forked_at, 500);
    match project.commit(gesture, 500) {
        Ok(Some(_)) => {}
        other => panic!("the branch did not commit: {other:?}"),
    }

    assert_eq!(project.branches().len(), 1);
    assert_eq!(project.branches()[0].forked_from_lamport, forked_at);
    assert_eq!(project.branches()[0].id, made.id);
    // ⛔ **The future survives.** Every track added after the fork is still
    // there, which is what *"still have the ruined version to compare"* means.
    assert_eq!(project.tracks().len(), 6);
    assert_eq!(log.operations().len(), 6, "the log was not touched");
}

#[test]
fn both_sides_of_a_branch_are_independently_valid() {
    let (mut project, log) = session(6);
    let ops_list = log.operations().to_vec();
    let forked_at = ops_list[2].lamport;
    let (_, gesture) = ops::branch("Alternate", forked_at, 500);
    let _ = project.commit(gesture, 500);

    // ⚠ The branch's own side: the session as it stood at the fork.
    let forked = replay_to(AuthorId::nil(), "Session", 0, &ops_list, forked_at, None);
    assert_eq!(forked.tracks().len(), 3);
    // ⚠ And the side it forked FROM, unchanged.
    assert_eq!(project.tracks().len(), 6);
}

#[test]
fn a_branch_is_one_press_of_undo() {
    let (mut project, _) = session(3);
    let mut history = wavelyne_project::history::History::new();
    let (_, gesture) = ops::branch("Alternate", 1, 500);
    let op = match project.commit(gesture, 500) {
        Ok(Some(op)) => op,
        other => panic!("the branch did not commit: {other:?}"),
    };
    history.observe(&op);
    match history.undo(&mut project, AuthorId::nil(), 501) {
        Ok(Some(_)) => {}
        other => panic!("one press of undo did not take it back: {other:?}"),
    }
    assert!(project.branches().is_empty());
}

#[test]
fn a_branch_whose_id_disagrees_with_where_it_lands_is_refused() {
    let (mut project, _) = session(1);
    let (made, _) = ops::branch("One", 1, 500);
    let refused = project.commit(
        (
            wavelyne_project::OpKind::EditProject,
            vec![ops::edit(
                wavelyne_project::op::Target::Branch {
                    id: wavelyne_project::BranchId::new(),
                },
                wavelyne_project::op::Value::Branch(Box::new(made)),
            )],
        ),
        501,
    );
    assert!(refused.is_err());
}

#[test]
fn a_branch_survives_a_save_and_a_reload() {
    // ⛔ § F-10: *"the branch list is part of the file."* A branch a producer
    // made and could not find after reopening is one they will not trust the
    // feature enough to make again.
    let (mut project, _) = session(2);
    let (_, gesture) = ops::branch("Alternate", 1, 500);
    let _ = project.commit(gesture, 500);

    let written = wavelyne_project::file::to_bytes(&project, &serde_json::Map::new());
    let reopened = match wavelyne_project::file::from_bytes(&written) {
        Ok(opened) => opened.project,
        Err(error) => panic!("the project did not open: {error}"),
    };
    assert_eq!(reopened.branches().len(), 1);
    assert_eq!(reopened.branches()[0].name, "Alternate");
}

#[test]
fn a_project_written_before_branches_still_opens() {
    let project = Project::new(AuthorId::nil(), "Older", 0);
    let mut written = match serde_json::to_value(&project) {
        Ok(serde_json::Value::Object(map)) => map,
        other => panic!("a project should serialise to an object: {other:?}"),
    };
    assert!(
        written.remove("branches").is_some(),
        "the field this test is about should have been there to remove"
    );
    let older: Project = match serde_json::from_value(serde_json::Value::Object(written)) {
        Ok(project) => project,
        Err(error) => panic!("an older project should still parse: {error}"),
    };
    assert!(older.branches().is_empty());
}
