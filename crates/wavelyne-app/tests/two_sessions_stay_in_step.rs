//! ⛔⛔ **TWO PRODUCERS, ONE PROJECT — TASK-106, AT THE LEVEL A ROOM USES.**
//!
//! ▶ **Roadmap TASK-106:** *"Operations broadcast on the data channel, applied
//! in Lamport order, last-writer-wins per target. ⛔ **`Ctrl/Cmd+Z` undoes
//! *your* last operation, never somebody else's.**"*
//!
//! ## ⚠ Why this exists when `sync.rs` already has fifteen tests
//!
//! ⛔ **Because those drive `Sync` and this drives `Session`.** This project's
//! most-recorded defect is a mechanism that is correct and reachable by nobody —
//! fourteen instances — and the second most-recorded is *"tests covered the
//! pieces, not the seams"*. ▶ `Sync::admit` returning the right verdict proves
//! nothing about whether `Session::admit` applies it, logs it, journals it, or
//! keeps the peer's author id when it does.
//!
//! ⚠ **The data channel is a function call here**, and that is the honest limit
//! of what CI can answer: `Live-To-Do.md` carries the two-machine, two-network
//! version. What is answerable without a network is everything above the wire,
//! and that is what this drives.

use std::path::{Path, PathBuf};

use wavelyne_app::session::Session;
use wavelyne_project::history::History;
use wavelyne_project::id::AuthorId;
use wavelyne_project::ops;
use wavelyne_project::peer::PeerId;
use wavelyne_project::sync::Sync;
use wavelyne_project::template::Template;

// ⚠ Workspace dependencies this test does not use. An integration-test binary
// links the whole crate's dependency list, and clippy asks for each to be named.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;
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

/// ⛔ **A CHANNEL, FOR GATES THAT ARE NOT ABOUT CHANNELS** — TASK-112A.
///
/// ⚠ Every case in this file predates `Session::admit` carrying the sender, and
/// none of them is about identity or permission. ▶ The channel is derived from
/// the operation's **own** declared author, so two authors never collide down one
/// peer id and these gates keep measuring what they were written to measure.
/// `takeover_identity.rs` is where the binding rule is actually driven.
///
/// ⚠ Rubbish that is not an operation gets a channel anyway — it is refused at
/// the parse, long before anything looks at who sent it.
fn from_whoever_signed_it(raw: &str) -> PeerId {
    let said = serde_json::from_str::<serde_json::Value>(raw)
        .ok()
        .and_then(|body| {
            body.get("author")
                .and_then(|who| who.as_str())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "unparseable".to_owned());
    PeerId::new(&said)
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("wavelyne-sync-tests").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// ⛔⛔ **BOTH SESSIONS OPEN THE SAME FILE, AND THAT IS NOT A TEST SHORTCUT.**
///
/// ⚠ **The first draft of this gave each session its own `Template::factory()`
/// and every test failed with `NoSuchTarget`.** A template mints a fresh
/// `TrackId` per track *per open*, so two producers who each pressed *New
/// Project* are not editing the same arrangement — they are editing two
/// arrangements that look alike, and an operation naming a track id from one
/// means nothing in the other.
///
/// ⛔⛔ **THAT IS A REAL GAP AND IT IS RECORDED RATHER THAN PAPERED OVER.** A
/// joiner has to receive the host's project before operations can mean anything,
/// and nothing in Phase 9 sends one — that is TASK-106A in the roadmap.
/// ▶ What TASK-106 owns is what happens *once both machines hold the same
/// project*, and that is what these tests drive: one project, saved, opened
/// twice, by two different authors.
///
/// ⚠ **`match` rather than `expect` here and in the two helpers below.**
/// `expect_used` is a workspace warning and CI runs `-D warnings`;
/// `clippy.toml`'s `allow-expect-in-tests` covers `#[test]` bodies and not the
/// functions beside them, which is the convention
/// `an_arranged_song_renders_to_audio.rs` already follows.
fn shared_project(dir: &Path) -> PathBuf {
    let path = dir.join("shared.wavelyne");
    let mut maker = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    match maker.save_as(&path, 0) {
        Ok(()) => path,
        Err(error) => panic!("the shared project could not be written: {error}"),
    }
}

fn session_on(path: &Path, dir: &Path, author: AuthorId) -> Session {
    let mut session = Session::new(author, &Template::factory(), 0, Some(dir.join("journals")));
    if let Err(error) = session.open(path, 0) {
        panic!("the shared project could not be opened: {error}");
    }
    // ⛔ Without this the outbox stays empty on purpose — see `Session::outbox`.
    session.set_sharing(true);
    session
}

/// The first track's id. ⚠ The same on both machines because both opened the
/// same file — see [`shared_project`].
fn first_track(session: &Session) -> wavelyne_project::id::TrackId {
    match session.project().tracks().first() {
        Some(track) => track.id,
        None => panic!("the factory template has no tracks"),
    }
}

/// ⛔⛔ **AN EDIT ON ONE MACHINE LANDS ON THE OTHER.**
///
/// ⚠ **Through the outbox, not by handing the operation over.** The queue is
/// what the page actually broadcasts, so a `commit` that applied and never
/// queued would pass a test that took the operation from `commit`'s own return
/// value and fail here.
#[test]
fn an_edit_on_one_machine_reaches_the_other() {
    let dir = scratch("reaches");
    let shared = shared_project(&dir);
    let mine = AuthorId::new();
    let theirs = AuthorId::new();
    let mut here = session_on(&shared, &dir.join("here"), mine);
    let mut there = session_on(&shared, &dir.join("there"), theirs);

    let track = first_track(&here);
    here.commit(ops::rename_track(track, "Drums"), 1)
        .expect("commits");

    let outbox = here.drain_outbox();
    assert_eq!(outbox.len(), 1, "the gesture was not queued for the room");

    for operation in &outbox {
        there
            .admit(&from_whoever_signed_it(operation), operation)
            .expect("admits");
    }

    assert_eq!(
        there
            .project()
            .tracks()
            .first()
            .map(|track| track.name.as_str()),
        Some("Drums"),
        "the other machine did not see the edit"
    );
}

/// ⛔ **Draining empties.** A second broadcast of the same operation would apply
/// it twice on every peer.
#[test]
fn the_outbox_is_emptied_by_draining_it() {
    let dir = scratch("drain");
    let shared = shared_project(&dir);
    let mut here = session_on(&shared, &dir, AuthorId::new());
    let track = first_track(&here);

    here.commit(ops::rename_track(track, "Bass"), 1)
        .expect("commits");
    assert_eq!(here.drain_outbox().len(), 1);
    assert!(here.drain_outbox().is_empty(), "the queue was not drained");
}

/// ⚠ A producer working alone queues nothing at all. See `Session::outbox`.
#[test]
fn a_session_with_no_room_queues_nothing() {
    let dir = scratch("alone");
    let mut alone = Session::new(
        AuthorId::new(),
        &Template::factory(),
        0,
        Some(dir.join("journals")),
    );
    let track = first_track(&alone);

    alone
        .commit(ops::rename_track(track, "Nobody is listening"), 1)
        .expect("commits");
    assert!(
        alone.drain_outbox().is_empty(),
        "a producer working alone filled a queue nobody drains"
    );
}

/// ⛔⛔ **`Ctrl+Z` NEVER REACHES A PEER'S OPERATION.** TASK-106's whole promise.
#[test]
fn undo_here_takes_back_my_edit_and_not_theirs() {
    let dir = scratch("undo");
    let shared = shared_project(&dir);
    let mine = AuthorId::new();
    let theirs = AuthorId::new();
    let mut here = session_on(&shared, &dir.join("here"), mine);
    let mut there = session_on(&shared, &dir.join("there"), theirs);

    let track = first_track(&here);

    // They rename it, and it arrives here.
    there
        .commit(ops::rename_track(track, "Theirs"), 1)
        .expect("commits");
    for operation in &there.drain_outbox() {
        here.admit(&from_whoever_signed_it(operation), operation)
            .expect("admits");
    }
    assert_eq!(
        here.project().tracks().first().map(|t| t.name.as_str()),
        Some("Theirs")
    );

    // ⛔ **Undo, here, with nothing of my own to undo.** It must do nothing at
    // all rather than take back the other producer's rename.
    let step = here.undo(2).expect("undo does not fail");
    assert!(step.is_none(), "Ctrl+Z reached somebody else's operation");
    assert_eq!(
        here.project().tracks().first().map(|t| t.name.as_str()),
        Some("Theirs"),
        "undo changed a track this producer never touched"
    );

    // ⚠ And with something of my own, it takes back mine.
    here.commit(ops::rename_track(track, "Mine"), 3)
        .expect("commits");
    assert!(here.undo(4).expect("undoes").is_some());
    assert_eq!(
        here.project().tracks().first().map(|t| t.name.as_str()),
        Some("Theirs"),
        "undo did not return to the peer's value"
    );
}

/// ⛔ **An undo is an operation, and the room has to hear it.**
///
/// ⚠ The case that is easy to miss, because an undo does not go through
/// `commit`: without it, a peer keeps showing a change that was taken back.
#[test]
fn an_undo_is_broadcast_like_any_other_operation() {
    let dir = scratch("undo-shared");
    let shared = shared_project(&dir);
    let mine = AuthorId::new();
    let mut here = session_on(&shared, &dir.join("here"), mine);
    let mut there = session_on(&shared, &dir.join("there"), AuthorId::new());

    let track = first_track(&here);
    here.commit(ops::rename_track(track, "Guitar"), 1)
        .expect("commits");
    for operation in &here.drain_outbox() {
        there
            .admit(&from_whoever_signed_it(operation), operation)
            .expect("admits");
    }

    here.undo(2).expect("undoes");
    let after_undo = here.drain_outbox();
    assert_eq!(
        after_undo.len(),
        1,
        "the undo was never queued for the room"
    );

    for operation in &after_undo {
        there
            .admit(&from_whoever_signed_it(operation), operation)
            .expect("admits");
    }
    assert_ne!(
        there.project().tracks().first().map(|t| t.name.as_str()),
        Some("Guitar"),
        "the peer still shows a change that was taken back"
    );
}

/// ⛔⛔ **A PEER CANNOT CLAIM TO BE THIS MACHINE.**
///
/// ⚠ Accepting one would put their edit on this producer's undo stack.
#[test]
fn an_operation_forged_with_this_machines_author_is_refused() {
    let dir = scratch("forged");
    let shared = shared_project(&dir);
    let mine = AuthorId::new();
    let mut here = session_on(&shared, &dir.join("here"), mine);

    // ⚠ Built by a session that happens to use the same author id — which is
    // exactly what a hostile peer would send.
    let mut forger = session_on(&shared, &dir.join("forger"), mine);
    let track = first_track(&forger);
    forger
        .commit(ops::rename_track(track, "Forged"), 1)
        .expect("commits");
    let forged = forger.drain_outbox();

    for operation in &forged {
        assert!(
            here.admit(&from_whoever_signed_it(operation), operation)
                .is_err(),
            "an operation claiming to be from this machine was accepted"
        );
    }
    assert_ne!(
        here.project().tracks().first().map(|t| t.name.as_str()),
        Some("Forged")
    );
}

/// ⛔ **Rubbish from a peer is an error and not a panic**, so the caller can
/// count it as a strike.
#[test]
fn rubbish_from_a_peer_is_refused_without_taking_the_session_down() {
    let dir = scratch("rubbish");
    let shared = shared_project(&dir);
    let mut here = session_on(&shared, &dir, AuthorId::new());

    for hostile in ["", "null", "{}", "[1,2,3]", "\u{1F600}", &"x".repeat(4096)] {
        assert!(
            here.admit(&from_whoever_signed_it(hostile), hostile)
                .is_err(),
            "{hostile:?} was accepted"
        );
    }

    // ⚠ And the session still works afterwards, which is the half a test that
    // only checked the error would miss.
    let track = first_track(&here);
    assert!(here
        .commit(ops::rename_track(track, "Still here"), 9)
        .is_ok());
}

/// ⛔⛔ **TWO MACHINES END AT THE SAME VALUE WHATEVER ORDER THEY HEAR THINGS.**
///
/// ⚠ **The convergence claim, at session level.** Both producers rename the same
/// track at once; each hears the other's operation. Without last-writer-wins
/// each keeps whichever arrived last and the two projects silently disagree.
#[test]
fn two_machines_editing_at_once_end_at_the_same_value() {
    let dir = scratch("converge");
    let shared = shared_project(&dir);
    let mine = AuthorId::new();
    let theirs = AuthorId::new();
    let mut here = session_on(&shared, &dir.join("here"), mine);
    let mut there = session_on(&shared, &dir.join("there"), theirs);

    let track = first_track(&here);

    here.commit(ops::rename_track(track, "Mine"), 1)
        .expect("commits");
    there
        .commit(ops::rename_track(track, "Theirs"), 1)
        .expect("commits");

    let from_here = here.drain_outbox();
    let from_there = there.drain_outbox();

    for operation in &from_there {
        here.admit(&from_whoever_signed_it(operation), operation)
            .expect("admits");
    }
    for operation in &from_here {
        there
            .admit(&from_whoever_signed_it(operation), operation)
            .expect("admits");
    }

    let ours = here.project().tracks().first().map(|t| t.name.clone());
    let mirrored = there.project().tracks().first().map(|t| t.name.clone());
    assert_eq!(ours, mirrored, "the two projects diverged");
    assert!(ours.is_some());
}

/// ⚠ Everything a peer sends is in the log, so the history index agrees with it.
#[test]
fn a_peers_operation_is_in_the_log_under_their_own_name() {
    let dir = scratch("logged");
    let shared = shared_project(&dir);
    let mine = AuthorId::new();
    let theirs = AuthorId::new();
    let mut here = session_on(&shared, &dir.join("here"), mine);
    let mut there = session_on(&shared, &dir.join("there"), theirs);

    let track = first_track(&there);
    there
        .commit(ops::rename_track(track, "Theirs"), 1)
        .expect("commits");
    for operation in &there.drain_outbox() {
        here.admit(&from_whoever_signed_it(operation), operation)
            .expect("admits");
    }

    let history = History::from_log(here.project().log().operations());
    assert_eq!(history.undo_depth(theirs), 1, "not on the peer's stack");
    assert_eq!(history.undo_depth(mine), 0, "it landed on my stack");
}

/// ⚠ `Sync::publish` and `Session::admit` agree about what an operation is.
#[test]
fn what_publish_writes_is_what_admit_reads() {
    let dir = scratch("symmetry");
    let shared = shared_project(&dir);
    let mut here = session_on(&shared, &dir.join("here"), AuthorId::new());
    let mut there = session_on(&shared, &dir.join("there"), AuthorId::new());

    let track = first_track(&here);
    let operation = here
        .commit(ops::rename_track(track, "Symmetry"), 1)
        .expect("commits")
        .expect("something changed");

    let published = Sync::publish(&operation).expect("publishes");
    assert_eq!(
        here.drain_outbox(),
        vec![published.clone()],
        "the queue holds something other than what `publish` writes"
    );
    assert!(there
        .admit(&from_whoever_signed_it(&published), &published)
        .is_ok());
}

/// ⛔⛔ **UNDO WORKS AFTER OPENING A SAVED PROJECT — AND IT DID NOT.**
///
/// ▶ **A real, shipping defect, found by TASK-106 and fixed with it.** Every
/// launch minted `AuthorId::new()`, and a project carries the author id of
/// whoever saved it. `commit` attributes an operation to the *log's* author and
/// `undo` asks `History` for the *session's* — so after any open the two were
/// different people, `can_undo` was false, and `Ctrl+Z` did nothing at all with
/// no error anywhere.
///
/// ⚠ **Nothing else could have caught it.** Every other test builds its session
/// from a template, where the two ids are the same by construction; the bug
/// needed a *saved file* and a *second launch*, which is the one shape a unit
/// test never has. ▶ This is the shape `Live-To-Do.md` calls a seam.
#[test]
fn undo_still_works_after_opening_a_saved_project() {
    let dir = scratch("undo-after-open");
    let shared = shared_project(&dir);

    let me = AuthorId::new();
    let mut session = Session::new(me, &Template::factory(), 0, Some(dir.join("journals")));
    session.open(&shared, 0).expect("opens");

    let track = first_track(&session);
    session
        .commit(ops::rename_track(track, "After opening"), 1)
        .expect("commits");

    assert!(
        session.summary().can_undo,
        "a project opened from disk reports nothing to undo"
    );
    assert!(
        session.undo(2).expect("undoes").is_some(),
        "Ctrl+Z did nothing after opening a saved project"
    );
    assert_ne!(
        session.project().tracks().first().map(|t| t.name.as_str()),
        Some("After opening"),
        "undo ran and changed nothing"
    );
}

/// ⛔ **And the id survives a restart**, which is what makes the undo stack in a
/// reopened project this producer's own.
///
/// ⚠ Driven through `read_author` rather than asserted about a constant: what
/// matters is that two calls agree, which is the property every later launch
/// depends on.
#[test]
fn this_machines_author_id_is_the_same_every_launch() {
    let first = wavelyne_app::session::read_author();
    let second = wavelyne_app::session::read_author();
    assert_eq!(
        first, second,
        "a producer is a different person every launch"
    );
}
