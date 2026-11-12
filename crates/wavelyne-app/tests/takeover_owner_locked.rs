//! ⛔⛔ **§ F-02's HARDEST SENTENCE, AND THE ONE NOBODY WRITES A TEST FOR.**
//!
//! ▶ *"While held, they are the **only** writer for that scope — **including the
//! owner, who sees their own edits refused**."*
//!
//! ⚠ A grant that bound everybody except the person who gave it would not be a
//! handover; it would be a suggestion. ⛔ So it gets the first test.
//!
//! ⚠ **Every assertion reads the track's NAME**, not the `Result`. A guard that
//! returned the right error and committed anyway would pass a test that only
//! looked at the return value.

use std::path::{Path, PathBuf};

use wavelyne_app::session::{Session, SessionError};
use wavelyne_project::id::{AuthorId, TrackId};
use wavelyne_project::ops;
use wavelyne_project::peer::PeerId;
use wavelyne_project::template::Template;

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

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join("wavelyne-takeover-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn owner_session(dir: &Path) -> Session {
    Session::new(
        AuthorId::new(),
        &Template::factory(),
        0,
        Some(dir.join("journals")),
    )
}

fn two_tracks(session: &Session) -> (TrackId, TrackId) {
    let tracks = session.project().tracks();
    match (tracks.first(), tracks.get(1)) {
        (Some(a), Some(b)) => (a.id, b.id),
        _ => panic!("the factory template needs at least two tracks"),
    }
}

fn name_of(session: &Session, track: TrackId) -> String {
    match session.project().track(track) {
        Some(track) => track.name.clone(),
        None => panic!("that track is not in this project"),
    }
}

/// ⛔⛔ **THE OWNER IS LOCKED OUT OF WHAT THEY GAVE AWAY.**
#[test]
fn the_owner_cannot_edit_a_track_they_handed_over() {
    let dir = scratch("owner-locked");
    let mut owner = owner_session(&dir);
    // ⚠ The track they keep is the next test's business, not this one's.
    let (given, _kept) = two_tracks(&owner);
    let holder = PeerId::new("theholder");

    // ⚠ **THE CONTROL COMES FIRST, IN THE SAME TEST.** Before the grant the
    // identical commit must land — otherwise "refused after" proves nothing
    // about the grant and everything about the fixture.
    if owner
        .commit(
            ops::rename_track(given, "before the handover".to_owned()),
            0,
        )
        .is_err()
    {
        panic!(
            "⛔ THE GATE IS BLIND — the owner could not edit their own track even before granting"
        );
    }
    assert_eq!(name_of(&owner, given), "before the handover");

    owner.grant(given, holder.clone());

    let said = owner.commit(ops::rename_track(given, "after the handover".to_owned()), 0);
    assert!(
        matches!(said, Err(SessionError::HandedOver { .. })),
        "⛔⛔ the owner's own edit was NOT refused — a grant that does not bind \
         the person who gave it is a suggestion, got {said:?}"
    );
    assert_eq!(
        name_of(&owner, given),
        "before the handover",
        "⛔⛔ the refusal was a message, not an enforcement — the project moved"
    );
}

/// ⚠ **THE NEGATIVE CONTROL.** A guard that matched every track would pass the
/// case above and break the product: the owner must keep working everywhere else.
#[test]
fn the_owner_keeps_every_track_they_did_not_hand_over() {
    let dir = scratch("owner-elsewhere");
    let mut owner = owner_session(&dir);
    let (given, kept) = two_tracks(&owner);

    owner.grant(given, PeerId::new("somebodyelse"));

    if owner
        .commit(ops::rename_track(kept, "still my song".to_owned()), 0)
        .is_err()
    {
        panic!("⛔⛔ handing ONE track away locked the owner out of the others");
    }
    assert_eq!(name_of(&owner, kept), "still my song");
}

/// ⛔ **TAKING IT BACK GIVES IT BACK.** ⚠ Otherwise the lock is a one-way door
/// and the producer's only recovery is to close the room.
#[test]
fn revoking_returns_the_track_to_its_owner() {
    let dir = scratch("owner-revoked");
    let mut owner = owner_session(&dir);
    let (given, _kept) = two_tracks(&owner);

    owner.grant(given, PeerId::new("somebodyelse"));
    assert!(
        owner
            .commit(ops::rename_track(given, "denied".to_owned()), 0)
            .is_err(),
        "⛔ THE GATE IS BLIND — the owner was never locked out, so revoking \
         proves nothing"
    );

    owner.revoke(given);

    if owner
        .commit(ops::rename_track(given, "mine again".to_owned()), 0)
        .is_err()
    {
        panic!("⛔⛔ revoking did not give the track back — the owner is stuck");
    }
    assert_eq!(name_of(&owner, given), "mine again");
}

/// ⛔⛔ **CLOSING THE ROOM RELEASES EVERYTHING** — TASK-112.
///
/// ▶ A grant means nothing once the holder is gone. ⚠ Without this the producer
/// is locked out of their own track for the rest of the session **by somebody
/// who has left and cannot give it back**.
#[test]
fn closing_the_room_gives_every_track_back() {
    let dir = scratch("owner-room-closed");
    let mut owner = owner_session(&dir);
    let (given, _kept) = two_tracks(&owner);

    owner.set_sharing(true);
    owner.grant(given, PeerId::new("somebodyelse"));
    assert!(
        owner
            .commit(ops::rename_track(given, "denied".to_owned()), 0)
            .is_err(),
        "⛔ THE GATE IS BLIND — nothing was ever locked"
    );

    owner.set_sharing(false);

    if owner
        .commit(ops::rename_track(given, "the room is over".to_owned()), 0)
        .is_err()
    {
        panic!("⛔⛔ a grant outlived the room and locked the owner out of their own project");
    }
    assert_eq!(name_of(&owner, given), "the room is over");
}

/// ⛔⛔ **A HOLDER WHO DISCONNECTS HOLDS NOTHING** — § F-02: *"never leave a
/// grant live after the holder disconnects."*
#[test]
fn a_holder_who_leaves_gives_the_track_back() {
    let dir = scratch("owner-holder-gone");
    let mut owner = owner_session(&dir);
    let (given, _kept) = two_tracks(&owner);
    let holder = PeerId::new("theholder");

    owner.grant(given, holder.clone());
    assert!(
        owner
            .commit(ops::rename_track(given, "denied".to_owned()), 0)
            .is_err(),
        "⛔ THE GATE IS BLIND — nothing was ever locked"
    );

    owner.release_peer(&holder);

    if owner
        .commit(ops::rename_track(given, "they left".to_owned()), 0)
        .is_err()
    {
        panic!("⛔⛔ the holder disconnected and the owner stayed locked out");
    }
    assert_eq!(name_of(&owner, given), "they left");
}

/// ⚠ **THE NEGATIVE CONTROL FOR THE ONE ABOVE.** Releasing a DIFFERENT peer must
/// not hand the track back — a `release_peer` that emptied the table would
/// pass the case above and quietly delete every grant in the room.
#[test]
fn releasing_somebody_else_leaves_the_grant_alone() {
    let dir = scratch("owner-other-gone");
    let mut owner = owner_session(&dir);
    let (given, _kept) = two_tracks(&owner);

    owner.grant(given, PeerId::new("somebodyelse"));
    owner.release_peer(&PeerId::new("adifferentpeer"));

    assert!(
        owner
            .commit(ops::rename_track(given, "should not land".to_owned()), 0)
            .is_err(),
        "⛔⛔ releasing an unrelated peer dropped somebody else's grant"
    );
}

/// ⛔⛔ **`Ctrl+Z` IS A WRITE, AND IT REACHED PAST THE LOCK.**
///
/// ▶ `refuse_if_handed_over` was called from `commit` alone — and undo does not
/// go through `commit`. ⚠ So the owner pressed undo and the handed-over track
/// was renamed, journalled **and broadcast to the holder**, who cannot refuse it:
/// a grant binds only the machine that issued it, correctly.
///
/// ⛔ Every destination `commit`'s own comment names — the log, the journal, the
/// outbox — was reached by a path with no permission check on it.
#[test]
fn undo_cannot_reach_a_track_that_was_handed_over() {
    let dir = scratch("owner-undo");
    let mut owner = owner_session(&dir);
    let (given, _kept) = two_tracks(&owner);
    let holder = PeerId::new("theholder");

    // ▶ An edit that lands, so there is something on the undo stack.
    if owner
        .commit(
            ops::rename_track(given, "before the handover".to_owned()),
            0,
        )
        .is_err()
    {
        panic!("⛔ THE GATE IS BLIND — the owner could not edit their own track");
    }

    owner.grant(given, holder);

    let said = owner.undo(0);
    assert!(
        matches!(said, Err(SessionError::HandedOver { .. })),
        "⛔⛔ Ctrl+Z WROTE A TRACK THE PRODUCER HANDED AWAY, and broadcast it to \
         the person holding it, got {said:?}"
    );
    assert_eq!(
        name_of(&owner, given),
        "before the handover",
        "⛔⛔ the refusal was a message, not an enforcement — the project moved"
    );
}

/// ⚠ **THE NEGATIVE CONTROL.** ▶ Without it, an undo guard that refused
/// everything would pass the case above and break `Ctrl+Z` for the whole
/// project the moment anything was handed over.
#[test]
fn undo_still_works_on_every_other_track() {
    let dir = scratch("owner-undo-elsewhere");
    let mut owner = owner_session(&dir);
    let (given, kept) = two_tracks(&owner);

    if owner
        .commit(ops::rename_track(kept, "my own work".to_owned()), 0)
        .is_err()
    {
        panic!("⛔ THE GATE IS BLIND");
    }
    owner.grant(given, PeerId::new("somebodyelse"));

    if owner.undo(0).is_err() {
        panic!("⛔⛔ handing ONE track away broke undo for the whole project");
    }
    assert_ne!(name_of(&owner, kept), "my own work");
}
