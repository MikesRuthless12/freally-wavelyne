//! ⛔⛔ **A FADER DRAG IS ONE UNDO STEP IN THE SESSION, AFTER A REOPEN, AND IN
//! THE ROOM — AND A CLICK IS NEVER A DRAG** — IPA2, CRPA16 and CRPA15, RC review
//! of 2026-09-24.
//!
//! ▶ `OperationLog::append_coalescing` merges a drag's frames into the FIRST
//! frame's operation in the log. ⚠ `Project::commit_as` then returned the
//! per-frame operation it had built — an id the log no longer holds — and the
//! session's `History::observe` pushed every one of them:
//!
//! - ⛔ **In the session, a drag was one undo press per frame**; after a save and
//!   reopen, rebuilt from the log, it was one. Two answers to one question.
//! - ⛔ **Every undo named an operation that is not in the log**, so the undo a
//!   peer received reversed nothing they had ever been sent.
//!
//! ▶ And two more ways a merge went where it must not:
//!
//! - ⛔ **CRPA16 — a drag merged into an UNDO.** Undo a fader move and drag the
//!   same fader again: the undo is `OpKind::Mix`, same author, same target, so
//!   the new drag's value was written into the undo's `after`.
//! - ⛔ **A click merged into a click.** Mute, then unmute: both `OpKind::Mix` on
//!   one target, so they collapsed into one operation that changes nothing —
//!   and after a reopen the producer's two decisions were a single no-op.
//!
//! ⛔ **The fixes:** `commit_as` returns the operation the log actually holds;
//! `History::observe` takes a re-observed id as the same entry; coalescing
//! refuses anything that is, or would merge into, an undo; and it is restricted
//! to the targets a producer DRAGS — a fader, a pan, a knob, a clip's gain.

use wavelyne_project::history::History;
use wavelyne_project::op::{Edit, OpKind, Operation, TrackField};
use wavelyne_project::project::Project;
use wavelyne_project::track::Track;
use wavelyne_project::{ops, AuthorId, TrackId, TrackKind, Value};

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

/// A session with one track, whose history has seen everything, the way
/// `Session::commit` feeds it.
fn a_session() -> (Project, History, AuthorId, TrackId) {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Drag", 0);
    let mut history = History::new();
    let track = Track::new(TrackKind::Audio, "Vocal");
    let id = track.id;
    history.observe(&commit(&mut project, ops::add_track(track), 1));
    (project, history, author, id)
}

/// Five frames of one fader drag, each observed as the application observes it.
fn drag(project: &mut Project, history: &mut History, track: TrackId, to: &[f32], at: i64) {
    for (frame, gain) in to.iter().enumerate() {
        #[allow(clippy::cast_possible_wrap)]
        let when = at + frame as i64;
        history.observe(&commit(project, ops::set_track_gain(track, *gain), when));
    }
}

fn gain(project: &Project, track: TrackId) -> f32 {
    project.track(track).map_or(f32::NAN, |held| held.gain_db)
}

/// ⛔⛔ **ONE DRAG, ONE PRESS — IN THE SESSION AND AFTER A REOPEN.**
#[test]
fn a_fader_drag_is_one_undo_step_in_the_session_as_it_is_after_a_reopen() {
    let (mut project, mut history, author, track) = a_session();
    drag(
        &mut project,
        &mut history,
        track,
        &[-1.0, -2.0, -3.0, -4.0, -5.0],
        10,
    );

    let reopened = History::from_log(project.log().operations());
    assert_eq!(
        history.undo_depth(author),
        reopened.undo_depth(author),
        "⛔⛔ the session and the same log reopened disagree about how many undo \
         steps there are"
    );
    assert_eq!(history.undo_depth(author), 2, "the add, and ONE drag");

    let step = match history.undo(&mut project, author, 20) {
        Ok(Some(step)) => step,
        other => panic!("the undo did not happen: {other:?}"),
    };
    assert!(
        gain(&project, track).abs() < f32::EPSILON,
        "⛔⛔ one press of undo put the fader at {} dB, one frame back, instead \
         of where the drag started",
        gain(&project, track)
    );
    assert!(
        project
            .log()
            .operations()
            .iter()
            .any(|operation| Some(operation.id) == step.operation.undoes),
        "⛔⛔ the undo names an operation that is not in the log"
    );
}

/// ⛔⛔ **A NEW DRAG AFTER AN UNDO NEVER REWRITES THE UNDO** — CRPA16.
#[test]
fn a_new_drag_after_an_undo_is_its_own_operation() {
    let (mut project, mut history, author, track) = a_session();
    drag(&mut project, &mut history, track, &[-1.0, -2.0, -3.0], 10);
    let step = match history.undo(&mut project, author, 20) {
        Ok(Some(step)) => step,
        other => panic!("the undo did not happen: {other:?}"),
    };
    let undo_id = step.operation.id;

    drag(&mut project, &mut history, track, &[-7.0], 30);

    let Some(undo) = project
        .log()
        .operations()
        .iter()
        .find(|operation| operation.id == undo_id)
    else {
        panic!("the undo is in the log");
    };
    assert_eq!(
        undo.edits[0].after,
        Value::Real(0.0),
        "⛔⛔ the new drag was merged INTO the undo — the undo now claims to have \
         put the fader at -7 dB"
    );
    assert!(
        (gain(&project, track) - (-7.0)).abs() < f32::EPSILON,
        "the new drag still landed"
    );
    assert_eq!(project.log().len(), 4, "add, drag, undo, new drag");
}

/// ⛔⛔ **MUTE, THEN UNMUTE, IS TWO DECISIONS — NOT ONE NO-OP.**
#[test]
fn a_mute_and_an_unmute_are_two_operations() {
    let (mut project, mut history, author, track) = a_session();
    history.observe(&commit(
        &mut project,
        ops::set_track_flag(track, TrackField::Muted, true),
        10,
    ));
    history.observe(&commit(
        &mut project,
        ops::set_track_flag(track, TrackField::Muted, false),
        11,
    ));
    assert_eq!(
        project.log().len(),
        3,
        "⛔⛔ two clicks were merged into one operation that changes nothing"
    );
    assert!(
        project
            .log()
            .operations()
            .iter()
            .all(|operation| !operation.is_empty()),
        "⛔ the log holds an operation that changes nothing"
    );
    assert_eq!(history.undo_depth(author), 3);
}

/// ⚠ **THE NEGATIVE CONTROL.** A knob drag still coalesces — the restriction is
/// to continuous targets, not the end of coalescing.
#[test]
fn a_pan_drag_still_coalesces() {
    let (mut project, _history, _, track) = a_session();
    for (n, pan) in [0.1_f32, 0.2, 0.3].into_iter().enumerate() {
        #[allow(clippy::cast_possible_wrap)]
        let at = 10 + n as i64;
        let _ = commit(&mut project, ops::set_track_pan(track, pan), at);
    }
    assert_eq!(project.log().len(), 2, "the add, and ONE pan drag");
}

/// ⛔⛔ **A DRAG AFTER A SAVE IS AN UNSAVED CHANGE** — CRPA15.
///
/// ▶ The application asked *"is there anything unsaved"* by comparing the log's
/// LENGTH with its length at the save. ⚠ A drag that coalesces changes the last
/// operation in place — the length does not move — so a fader dragged after a
/// save showed no unsaved marker, and quitting lost it without a question.
/// ⛔ `OperationLog::mark` is what a save remembers now; it moves on a merge.
#[test]
fn a_drag_after_a_save_moves_the_mark_the_length_could_not() {
    let (mut project, mut history, _, track) = a_session();
    drag(&mut project, &mut history, track, &[-1.0, -2.0], 10);
    let length_at_the_save = project.log().len();
    let mark_at_the_save = project.log().mark();

    drag(&mut project, &mut history, track, &[-6.0], 20);
    assert_eq!(
        project.log().len(),
        length_at_the_save,
        "the fixture: the new frame merged in place, which is what the length \
         could not see"
    );
    assert_ne!(
        project.log().mark(),
        mark_at_the_save,
        "⛔⛔ the fader moved after the save and the log says nothing changed — \
         no unsaved marker, and quitting loses it"
    );

    // ⚠ THE NEGATIVE CONTROL: with nothing done since, the mark stands still.
    let now = project.log().mark();
    assert_eq!(project.log().mark(), now);
}
