//! ⛔⛔ **REVOKING IS A LAMPORT STAMP, NOT A SWITCH** — TASK-112, § F-02.
//!
//! ▶ *"In-flight operations from the holder **after** the revoke Lamport stamp
//! are rejected."*
//!
//! ⚠ **Both halves of that sentence are load-bearing.** An operation the holder
//! minted *before* they could have known about the revoke is theirs and must
//! land — refusing it would cost them a strike for the speed of light, and three
//! strikes disconnects them. One minted *after* must not.
//!
//! ⛔ **The assertion is the track's NAME**, one computed string. A test that
//! counted refusals would pass over a revoke that does nothing and over one that
//! is too eager, which are the two ways this can be wrong.

use std::path::{Path, PathBuf};

use wavelyne_app::session::Session;
use wavelyne_project::id::{AuthorId, TrackId};
use wavelyne_project::ops;
use wavelyne_project::peer::PeerId;
use wavelyne_project::template::Template;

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

fn first_track(session: &Session) -> TrackId {
    match session.project().tracks().first() {
        Some(track) => track.id,
        None => panic!("the factory template has no tracks"),
    }
}

fn name_of(session: &Session, track: TrackId) -> String {
    match session.project().track(track) {
        Some(track) => track.name.clone(),
        None => panic!("that track is not in this project"),
    }
}

fn mint(session: &mut Session, track: TrackId, to: &str) -> String {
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

/// ⛔⛔ **AN IN-FLIGHT WRITE LANDS; THE ONE AFTER THE REVOKE DOES NOT.**
#[test]
fn the_write_already_on_the_wire_still_lands_and_the_next_one_does_not() {
    let dir = scratch("revoke");
    let path = shared_project(&dir);
    let holder_id = AuthorId::new();

    let mut owner = session_on(&path, &dir, AuthorId::new());
    let mut holder = session_on(&path, &dir, holder_id);
    let track = first_track(&owner);
    let channel = PeerId::new("holderchannel");

    owner.grant(track, channel.clone());

    // ▶ **Both operations are minted BEFORE the revoke**, which is what "in
    // flight" means: the holder could not have known. Only their Lamport stamps
    // separate them.
    let in_flight = mint(&mut holder, track, "already on the wire");
    let after = mint(&mut holder, track, "sent too late");

    // ⛔ The first one arrives, and it is inside the grant.
    if let Err(error) = owner.admit(&channel, &in_flight) {
        panic!("⛔ THE GATE IS BLIND — the holder's first write was refused: {error}");
    }
    assert_eq!(name_of(&owner, track), "already on the wire");

    // ▶ The owner takes it back. The stamp is the project's clock right now,
    // which is above the first operation and below the second.
    owner.revoke(track);

    let said = owner.admit(&channel, &after);
    assert!(
        said.is_err(),
        "⛔⛔ a write minted after the revoke stamp was accepted — revoking did \
         nothing, got {said:?}"
    );

    // ⛔⛔ **THE MEASUREMENT: one computed string.** ▶ A revoke that did nothing
    // leaves "sent too late" here. A revoke that was too eager would have
    // refused the first one and left the factory name. Only the correct
    // behaviour produces this.
    assert_eq!(
        name_of(&owner, track),
        "already on the wire",
        "⛔⛔ the final name is wrong, so the revoke stamp is not being read"
    );
}

/// ⚠ **THE NEGATIVE CONTROL.** Without it, a revoke that refused *everything*
/// would pass the case above's second assertion and quietly cost the holder a
/// strike for an operation that was legitimately theirs.
///
/// # ⚠ WHAT "IN FLIGHT" MEANS IN THE UNITS THIS SYSTEM HAS
///
/// ⛔ There is no wall clock in a room and there never will be — `Sync::admit`
/// must be **pure**, or two machines diverge silently on the same bytes. So
/// *"before the holder could have known"* is expressed the only way it can be:
/// **at or below the revoke's Lamport stamp**.
///
/// ▶ Here the owner has been working, so their clock is well ahead of the
/// holder's. The holder's write is stamped below the revoke and lands, arriving
/// **after** the revoke was issued — which is exactly the race § F-02 protects.
#[test]
fn a_write_stamped_below_the_revoke_lands_even_when_it_arrives_after() {
    let dir = scratch("revoke-backwards");
    let path = shared_project(&dir);
    let holder_id = AuthorId::new();

    let mut owner = session_on(&path, &dir, AuthorId::new());
    let mut holder = session_on(&path, &dir, holder_id);
    let track = first_track(&owner);
    let other = match owner.project().tracks().get(1) {
        Some(track) => track.id,
        None => panic!("the factory template needs two tracks"),
    };
    let channel = PeerId::new("holderchannel");

    owner.grant(track, channel.clone());

    // ▶ The holder mints one write, low-stamped, and it sits on the wire.
    let in_flight = mint(&mut holder, track, "minted while they still held it");

    // ▶ Meanwhile the owner keeps working on their own track, so their clock
    // runs ahead of the holder's.
    for word in ["a", "b", "c", "d"] {
        if owner
            .commit(ops::rename_track(other, word.to_owned()), 0)
            .is_err()
        {
            panic!("the owner could not work on their own track");
        }
    }

    // ▶ Now they take the track back. The stamp is above the holder's write.
    owner.revoke(track);

    if let Err(error) = owner.admit(&channel, &in_flight) {
        panic!(
            "⛔⛔ a write stamped BELOW the revoke was refused — that costs the \
             holder a strike for the speed of light, and three disconnects \
             them: {error}"
        );
    }
    assert_eq!(
        name_of(&owner, track),
        "minted while they still held it",
        "⛔⛔ the in-flight write was swallowed"
    );
}

/// ⛔ **AND ONCE REVOKED, IT STAYS REVOKED.**
///
/// ⚠ A stamp comparison that used `>=` somewhere would let the holder keep
/// writing at exactly the revoke stamp for ever.
#[test]
fn a_revoked_holder_does_not_get_another_turn() {
    let dir = scratch("revoke-stays");
    let path = shared_project(&dir);
    let holder_id = AuthorId::new();

    let mut owner = session_on(&path, &dir, AuthorId::new());
    let mut holder = session_on(&path, &dir, holder_id);
    let track = first_track(&owner);
    let channel = PeerId::new("holderchannel");

    owner.grant(track, channel.clone());
    owner.revoke(track);

    for word in ["one", "two", "three"] {
        let raw = mint(&mut holder, track, word);
        assert!(
            owner.admit(&channel, &raw).is_err(),
            "⛔⛔ a revoked holder wrote again ({word}) — the revoke wore off"
        );
    }
    assert_ne!(name_of(&owner, track), "three");
}
