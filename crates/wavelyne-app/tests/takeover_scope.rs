//! ⛔⛔ **A GRANT IS THE ONLY WRITER, AND THAT INCLUDES THE OWNER** — TASK-112,
//! FR-C10, § F-02.
//!
//! ▶ Two real `Session`s opened from **one `.wavelyne` file**, which is what makes
//! the track ids the same on both — see `two_sessions_stay_in_step.rs`, whose
//! header explains why two `Template::factory()` calls do not work.
//!
//! ⛔ **Every assertion here reads the PROJECT, not the `Result`.** A refusal
//! that returned the right error and applied the edit anyway would pass a test
//! that only looked at the return value, and that is the failure this feature
//! could most easily have.

use std::path::{Path, PathBuf};

use wavelyne_app::session::{Session, SessionError};
use wavelyne_project::id::{AuthorId, TrackId};
use wavelyne_project::ops;
use wavelyne_project::peer::PeerId;
use wavelyne_project::sync::SyncError;
use wavelyne_project::template::Template;

// ⚠ Workspace dependencies this test does not use — an integration-test binary
// links the whole crate's list and clippy asks for each to be named.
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
    session.set_sharing(true);
    session
}

/// The first two tracks. ⚠ The same ids on both machines — both opened one file.
fn two_tracks(session: &Session) -> (TrackId, TrackId) {
    let tracks = session.project().tracks();
    match (tracks.first(), tracks.get(1)) {
        (Some(a), Some(b)) => (a.id, b.id),
        _ => panic!("the factory template needs at least two tracks"),
    }
}

/// The name a track carries right now. ⚠ **This is what every case asserts on.**
fn name_of(session: &Session, track: TrackId) -> String {
    match session.project().track(track) {
        Some(track) => track.name.clone(),
        None => panic!("that track is not in this project"),
    }
}

/// One rename, minted on `who`'s machine and taken off the wire as a peer sends it.
fn rename(session: &mut Session, track: TrackId, to: &str) -> String {
    if session
        .commit(ops::rename_track(track, to.to_owned()), 0)
        .is_err()
    {
        panic!("the fixture rename did not commit");
    }
    match session.drain_outbox().into_iter().next() {
        Some(raw) => raw,
        None => panic!("the fixture rename did not reach the outbox"),
    }
}

/// ⛔⛔ **A WRITE OUTSIDE THE GRANT IS REFUSED, AND THE PROJECT DOES NOT MOVE.**
#[test]
fn a_peer_cannot_write_outside_the_track_they_were_handed() {
    let dir = scratch("scope");
    let path = shared_project(&dir);
    let holder_id = AuthorId::new();
    let channel = PeerId::new("holderchannel");

    let mut owner = session_on(&path, &dir, AuthorId::new());
    let mut holder = session_on(&path, &dir, holder_id);
    let (granted, other) = two_tracks(&owner);
    let before = name_of(&owner, other);

    owner.grant(granted, channel.clone());

    // ▶ The holder writes to the track they were NOT given.
    let raw = rename(&mut holder, other, "taken without asking");
    let said = owner.admit(&channel, &raw);

    assert!(
        matches!(said, Err(SessionError::Sync(SyncError::OutsideYourScope))),
        "⛔⛔ a write outside the grant must be refused by name, got {said:?}"
    );
    // ⛔ **The measurement.** A refusal that still applied the edit would pass an
    // assertion on the `Result` alone.
    assert_eq!(
        name_of(&owner, other),
        before,
        "⛔⛔ the project MOVED — the refusal was a message, not an enforcement"
    );
}

/// ⚠ **THE NEGATIVE CONTROL, IN THE SAME FILE.** Delete the scope call in
/// `Sync::admit` and the case above goes red while this stays green. Delete the
/// grant and this goes red. Neither can be satisfied by a stub.
#[test]
fn the_gate_can_see_a_write_the_scope_allows() {
    let dir = scratch("scope-control");
    let path = shared_project(&dir);
    let holder_id = AuthorId::new();
    let channel = PeerId::new("holderchannel");

    let mut owner = session_on(&path, &dir, AuthorId::new());
    let mut holder = session_on(&path, &dir, holder_id);
    let (granted, _other) = two_tracks(&owner);

    owner.grant(granted, channel.clone());

    // ▶ The identical operation, against the track the holder WAS given.
    let raw = rename(&mut holder, granted, "the holder's own work");
    if let Err(error) = owner.admit(&channel, &raw) {
        panic!("⛔ the holder's write inside their own grant was refused: {error}");
    }
    assert_eq!(
        name_of(&owner, granted),
        "the holder's own work",
        "⛔ a grant that refuses the holder is not a handover"
    );
}

/// ⛔⛔ **AND A PEER WHO WAS GIVEN NOTHING IS NOT THEREBY LOCKED OUT.**
///
/// ⚠ A check that refused every peer while any grant existed would pass both
/// cases above. ▶ This is what stops one handover freezing the whole room.
#[test]
fn a_grant_on_one_track_does_not_lock_the_rest_of_the_room() {
    let dir = scratch("scope-elsewhere");
    let path = shared_project(&dir);
    let channel = PeerId::new("holderchannel");
    let bystander_id = AuthorId::new();

    let mut owner = session_on(&path, &dir, AuthorId::new());
    let mut bystander = session_on(&path, &dir, bystander_id);
    let (granted, other) = two_tracks(&owner);

    owner.grant(granted, channel.clone());

    // ▶ Somebody who holds nothing, writing to a track nobody was given.
    let raw = rename(&mut bystander, other, "ordinary collaboration");
    if let Err(error) = owner.admit(&PeerId::new("bystanderchannel"), &raw) {
        panic!("⛔⛔ a grant on one track froze an unrelated one: {error}");
    }
    assert_eq!(name_of(&owner, other), "ordinary collaboration");
}

/// ⛔⛔ **A GRANT SOMEBODY ELSE ISSUED BINDS NOTHING HERE.**
///
/// ▶ This is the denial of service the design removes. ⚠ If any peer's grant
/// bound every machine, peer C could hand peer O's track to themselves and lock
/// O out of their own project — and with no accounts, nothing could tell C's
/// claim from O's.
///
/// ⛔⛔ **THE PROPERTY IS STRUCTURAL, AND THAT IS WHY THIS TEST STILL EARNS ITS
/// PLACE.** Nothing decodes a grant off the wire, so a foreign grant can never
/// enter this machine's table — there is no comparison to get wrong. ⚠ **A gate
/// over an invariant is exactly the gate that rots**: the day somebody adds a
/// `grant` wire kind, the enforcing row this test forbids is one `if` away, and
/// this is what goes red.
#[test]
fn a_stranger_cannot_hand_away_a_track_on_this_machine() {
    let dir = scratch("scope-foreign");
    let path = shared_project(&dir);
    let attacker = AuthorId::new();

    let mut owner = session_on(&path, &dir, AuthorId::new());
    let mut peer = session_on(&path, &dir, attacker);
    let (track, _other) = two_tracks(&owner);

    // ▶ The attacker grants the owner's track to themselves — on THEIR machine.
    peer.grant(track, PeerId::new("attackerchannel"));

    // ⚠ The owner's own edit must still land: the attacker's grant is not theirs.
    if owner
        .commit(ops::rename_track(track, "still mine".to_owned()), 0)
        .is_err()
    {
        panic!("⛔⛔ a stranger's grant locked this producer out of their own track");
    }
    assert_eq!(name_of(&owner, track), "still mine");
}
/// ⛔⛔ **A HOLDER GIVEN TWO TRACKS MAY WRITE BOTH OF THEM.**
///
/// ▶ **Confinement was `Option<TrackId>` and took `find`** — which over a
/// `BTreeMap` is the grant with the lowest `TrackId`, a UUID. ⚠ So a peer handed
/// two tracks could write **whichever happened to sort lower**, and the other
/// came back *"that track is handed over and somebody else is holding it"* —
/// false, they were holding it.
///
/// ⛔ Their machine applied the edit and the owner's did not: two projects,
/// quietly different, and which of the two tracks worked changed run to run
/// because the ids are random.
#[test]
fn a_holder_given_two_tracks_can_write_both() {
    let dir = scratch("two-grants");
    let path = shared_project(&dir);
    let mut owner = session_on(&path, &dir, AuthorId::new());
    let mut peer = session_on(&path, &dir, AuthorId::new());
    let (first, second) = two_tracks(&owner);
    let holder = PeerId::new("theholder");

    owner.grant(first, holder.clone());
    owner.grant(second, holder.clone());
    for (track, name) in [(first, "one"), (second, "two")] {
        if peer
            .commit(ops::rename_track(track, name.to_owned()), 0)
            .is_err()
        {
            panic!("the fixture rename did not commit");
        }
        let raw = match peer.drain_outbox().into_iter().next() {
            Some(raw) => raw,
            None => panic!("the fixture rename did not reach the outbox"),
        };
        if let Err(error) = owner.admit(&holder, &raw) {
            panic!(
                "⛔⛔ a holder given BOTH tracks was refused one of them ({name}): \
                 {error}"
            );
        }
    }
}
