//! ⛔⛔ **A GRANT KEYED ON A FIELD THE SENDER CHOSE IS NOT A PERMISSION** —
//! TASK-112A.
//!
//! ▶ Until the channel was plumbed through, `Sync::admit` had nothing to key a
//! grant on but `operation.author` — **JSON the sender wrote**.
//! `SyncError::Impersonation` refused only `author == me`; it never stopped a
//! peer stamping a **third party's** `AuthorId` on an operation.
//!
//! ⛔ So Takeover, Kumite and the Split Sheet were all forgeable in one line, and
//! nothing in the tree would have gone red. ⚠ These are the cases that go red
//! now.
//!
//! # ⚠ WHAT THIS DOES NOT CLAIM
//!
//! A room has **no accounts and no signatures**, so a channel that has not
//! spoken yet may claim any author on its first operation. ▶ First-writer-wins
//! stops a peer *changing* who they are and stops them speaking as somebody this
//! machine already knows. That is the honest bound, and the last case here pins
//! it so nobody later mistakes it for more.

use std::path::{Path, PathBuf};

use wavelyne_app::session::{Session, SessionError};
use wavelyne_project::id::{AuthorId, TrackId};
use wavelyne_project::ops;
use wavelyne_project::peer::PeerId;
use wavelyne_project::sync::SyncError;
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

fn two_tracks(session: &Session) -> (TrackId, TrackId) {
    let tracks = session.project().tracks();
    match (tracks.first(), tracks.get(1)) {
        (Some(a), Some(b)) => (a.id, b.id),
        _ => panic!("the factory template needs at least two tracks"),
    }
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

/// ⛔⛔ **A CHANNEL CANNOT CHANGE WHO IT IS.**
#[test]
fn a_channel_that_has_introduced_itself_cannot_become_somebody_else() {
    let dir = scratch("identity-rename");
    let path = shared_project(&dir);

    let mut owner = session_on(&path, &dir, AuthorId::new());
    let ada_id = AuthorId::new();
    let kai_id = AuthorId::new();
    let mut ada = session_on(&path, &dir, ada_id);
    let mut kai = session_on(&path, &dir, kai_id);
    let track = first_track(&owner);

    // ▶ Ada speaks first down her channel, which binds it.
    let hers = rename(&mut ada, track, "ada was here");
    if let Err(error) = owner.admit(&PeerId::new("adachannel"), &hers) {
        panic!("⛔ THE GATE IS BLIND — an ordinary first operation was refused: {error}");
    }
    assert_eq!(name_of(&owner, track), "ada was here");

    // ⛔ Now Kai's operation is pushed down ADA's channel. That is the forgery:
    // the bytes say Kai, the wire says Ada.
    let his = rename(&mut kai, track, "kai stole the channel");
    let said = owner.admit(&PeerId::new("adachannel"), &his);

    assert!(
        matches!(said, Err(SessionError::Sync(SyncError::WrongAuthor))),
        "⛔⛔ a channel restamped its AuthorId — every grant, turn and credit is \
         forgeable in one line, got {said:?}"
    );
    assert_eq!(
        name_of(&owner, track),
        "ada was here",
        "⛔⛔ the forged operation was APPLIED — the refusal was a message"
    );
}

/// ⚠ **THE NEGATIVE CONTROL.** A check that refused every second author would
/// pass the case above and break every room with two people in it.
#[test]
fn two_channels_are_two_people() {
    let dir = scratch("identity-two");
    let path = shared_project(&dir);

    let mut owner = session_on(&path, &dir, AuthorId::new());
    let mut ada = session_on(&path, &dir, AuthorId::new());
    let mut kai = session_on(&path, &dir, AuthorId::new());
    // ⚠ **Two DIFFERENT tracks.** Two peers renaming one target is a
    // last-writer-wins race — `Verdict::Superseded` — and a test that read the
    // name afterwards would be measuring the Lamport tie-break rather than the
    // binding it is named for.
    let (hers_track, his_track) = two_tracks(&owner);

    let hers = rename(&mut ada, hers_track, "ada");
    if let Err(error) = owner.admit(&PeerId::new("adachannel"), &hers) {
        panic!("⛔ Ada's own operation was refused: {error}");
    }

    // ▶ Kai, down KAI's channel. A different person is not a forgery.
    let his = rename(&mut kai, his_track, "kai");
    if let Err(error) = owner.admit(&PeerId::new("kaichannel"), &his) {
        panic!("⛔⛔ a second peer could not introduce themselves: {error}");
    }
    assert_eq!(name_of(&owner, hers_track), "ada");
    assert_eq!(name_of(&owner, his_track), "kai");
}

/// ⛔⛔ **AND THE SAME CHANNEL, SPEAKING AGAIN, IS STILL WELCOME.**
///
/// ⚠ A binding that refused the second operation from a bound channel would pass
/// both cases above and make every room one-message long.
#[test]
fn a_bound_channel_keeps_talking() {
    let dir = scratch("identity-again");
    let path = shared_project(&dir);

    let mut owner = session_on(&path, &dir, AuthorId::new());
    let mut ada = session_on(&path, &dir, AuthorId::new());
    let track = first_track(&owner);

    for word in ["one", "two", "three"] {
        let raw = rename(&mut ada, track, word);
        if let Err(error) = owner.admit(&PeerId::new("adachannel"), &raw) {
            panic!("⛔⛔ a bound channel was refused on message {word}: {error}");
        }
    }
    assert_eq!(name_of(&owner, track), "three");
}

/// ⛔⛔ **THE FORGERY THAT MATTERS: STEALING A GRANT.**
///
/// ▶ This is what TASK-112A exists for. The owner hands a track to Ada. Kai
/// re-stamps Ada's `AuthorId` on his own operation to write inside her grant. ⚠
/// Keyed on `operation.author` alone this succeeds; keyed on the channel it does
/// not.
///
/// ⛔⛔ **AND IT IS REFUSED TWICE OVER, WHICH IS THE POINT OF DRIVING IT.** The
/// grant names Ada's *channel*, and Kai's bytes arrive on Kai's — so the scope
/// check refuses him without ever reading the author field. ▶ Independently, the
/// binding in `crate::peer` refuses him too, because `ada_id` is already bound
/// to `adachannel`. ⚠ Two mechanisms, one attack: if either is removed this stays
/// green, so **neither may be deleted on the strength of this test alone**.
#[test]
fn a_grant_cannot_be_stolen_by_restamping_the_author() {
    let dir = scratch("identity-grant");
    let path = shared_project(&dir);

    let ada_id = AuthorId::new();
    let mut owner = session_on(&path, &dir, AuthorId::new());
    let mut ada = session_on(&path, &dir, ada_id);
    let mut kai = session_on(&path, &dir, AuthorId::new());
    let track = first_track(&owner);

    // ⛔ The grant names her CHANNEL. It needs no prior operation from her.
    owner.grant(track, PeerId::new("adachannel"));

    // ▶ Ada writes inside her grant, which binds her channel.
    let hers = rename(&mut ada, track, "ada's work");
    if let Err(error) = owner.admit(&PeerId::new("adachannel"), &hers) {
        panic!("⛔ THE GATE IS BLIND — the holder could not write in her own grant: {error}");
    }
    // ⚠ Asserted HERE as well as at the end: if the holder's own write never
    // landed, the final assertion would pass for the wrong reason.
    assert_eq!(
        name_of(&owner, track),
        "ada's work",
        "⛔ THE GATE IS BLIND — the holder's write did not land, so the theft \
         below proves nothing"
    );

    // ⛔ Kai, claiming to be Ada, down Kai's own channel.
    // ⚠ **Kai commits twice**, so his Lamport stamp is above Ada's. ▶ Otherwise a
    // refusal could be `Superseded` rather than the binding, and the test would
    // be green for a reason it does not name.
    let _ = rename(&mut kai, track, "kai warming up");
    let mut forged: serde_json::Value =
        match serde_json::from_str(&rename(&mut kai, track, "kai's theft")) {
            Ok(value) => value,
            Err(error) => panic!("the fixture operation is not JSON: {error}"),
        };
    forged["author"] = serde_json::Value::String(ada_id.to_string());
    let raw = forged.to_string();

    let said = owner.admit(&PeerId::new("kaichannel"), &raw);
    assert!(
        said.is_err(),
        "⛔⛔ A GRANT WAS STOLEN BY EDITING ONE JSON FIELD. got {said:?}"
    );
    assert_eq!(
        name_of(&owner, track),
        "ada's work",
        "⛔⛔ the forged write landed inside somebody else's grant"
    );
}
