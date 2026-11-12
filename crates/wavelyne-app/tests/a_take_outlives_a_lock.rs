//! ⛔⛔ **A TAKE THAT STARTED ON AN UNLOCKED TRACK LANDS ON IT, WHOEVER LOCKS
//! IT MID-TAKE** — R2, the M4 code review (398.2, 2026-11-02).
//!
//! ▶ Record is refused at the press on a locked track (`mixer::record_refusal`),
//! so nothing is recorded only to be refused. ⚠ But a lock that arrived
//! mid-take — the track's header, its strip, the sheet tray's chip, or a peer —
//! refused the whole take when it landed at Stop: the performance reached the
//! disk and never the arrangement. ⛔ **The rule:** a take is judged by the
//! lock at the moment Record was pressed. One that started on an unlocked
//! track lands on that track at Stop (`Session::commit_take`), past a lock
//! that came since; every other track's lock is still asked, and a take whose
//! armed track at Stop is not the one Record was pressed on is asked that
//! track's lock as any edit is. ⚠ The lock is never refused instead: a peer's
//! lock is admitted whatever this machine is doing (R1), so refusing a local
//! one would still have left the peer's case losing the take.

use std::path::{Path, PathBuf};

use wavelyne_app::session::{Session, SessionError};
use wavelyne_app::{mixer, notecapture};
use wavelyne_audio::capture::CapturedNote;
use wavelyne_audio::midi::Message;
use wavelyne_audio::transport::SUBTICKS_PER_TICK;
use wavelyne_project::id::{AuthorId, TrackId};
use wavelyne_project::peer::PeerId;
use wavelyne_project::template::Template;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, ApplyError, AudioSource, AudioSourceId, Edit, OpKind};

// ⚠ Workspace dependencies this test binary does not use directly.
use engine as _;
use freally_extract as _;
use freally_library as _;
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

type Gesture = (OpKind, Vec<Edit>);

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join("wavelyne-take-lock-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// A session of its own, with `name` added as a track of `kind`.
fn alone_with(kind: TrackKind, name: &str) -> (Session, TrackId) {
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let track = Track::new(kind, name);
    let id = track.id;
    match session.commit(ops::add_track(track), 1) {
        Ok(Some(_)) => {}
        other => panic!("the track did not land: {other:?}"),
    }
    (session, id)
}

/// ⛔ **Record pressed**: the armed track, if Record may start on it — what
/// `transport_toggle_record` asks and remembers.
fn press_record(session: &mut Session, track: TrackId) -> Option<TrackId> {
    let arm = mixer::arm_gesture(session.project(), track, true);
    match session.commit(arm, 2) {
        Ok(Some(_)) => {}
        other => panic!("the arm did not land: {other:?}"),
    }
    assert_eq!(
        mixer::record_refusal(session.project()),
        None,
        "Record was refused on an unlocked track"
    );
    mixer::armed_track(session.project())
}

/// A MIDI take of one note at bar 2, planned as Stop plans it.
fn notes_taken(session: &Session, track: TrackId) -> Gesture {
    let at = |ticks: u64| ticks * SUBTICKS_PER_TICK;
    let captured = [
        CapturedNote {
            at_subtick: at(3840),
            message: Message::note_on(60, 100),
        },
        CapturedNote {
            at_subtick: at(4320),
            message: Message::NoteOff {
                note: 60,
                velocity: 64,
            },
        },
    ];
    match notecapture::take_gesture(
        session.project(),
        &captured,
        at(3840),
        at(7680),
        3840,
        track,
        "Take",
        session.project().author(),
    ) {
        Some((gesture, _)) => gesture,
        None => panic!("a take with a note in it plans a gesture"),
    }
}

/// A recorded audio take at bar 2, planned as `place_recording` plans it.
fn audio_taken(session: &Session, track: TrackId) -> Gesture {
    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "take-1".to_owned(),
        path: None,
        embedded: true,
        channels: 1,
        sample_rate: 48_000,
        frames: 96_000,
        peaks_chunk: None,
        sha256: [7; 32],
        need: None,
        recorded: true,
    };
    ops::record_take(session.project(), source, track, 3840, 3840, "take-1")
}

/// ⛔ **Stop: the take lands** — the path `stop_take` and `place_recording`
/// take, told the track Record was pressed on.
fn land(
    session: &mut Session,
    gesture: Gesture,
    track: TrackId,
    pressed_on: Option<TrackId>,
) -> Result<(), SessionError> {
    session
        .commit_take(gesture, 10, track, pressed_on)
        .map(|_| ())
}

fn clips_on(session: &Session, track: TrackId) -> usize {
    session.project().clips_on(track).len()
}

fn locked(session: &Session, track: TrackId) -> bool {
    session
        .project()
        .track(track)
        .is_some_and(|held| held.locked)
}

/// ⛔⛔ **LOCKED FROM ITS OWN HEADER MID-TAKE: THE TAKE IS IN THE
/// ARRANGEMENT** — and the lock holds from then on.
#[test]
fn a_take_locked_mid_take_here_lands_at_stop() {
    let (mut session, keys) = alone_with(TrackKind::Midi, "Keys");
    let pressed_on = press_record(&mut session, keys);
    assert_eq!(pressed_on, Some(keys));

    // ⚠ Mid-take: the producer locks the track they are recording.
    match session.commit(ops::set_track_locked(keys, true), 3) {
        Ok(Some(_)) => {}
        other => panic!("the lock did not land: {other:?}"),
    }

    let take = notes_taken(&session, keys);
    if let Err(error) = land(&mut session, take, keys, pressed_on) {
        panic!("⛔⛔ a lock pressed mid-take threw the performance away at Stop: {error}");
    }
    assert_eq!(
        clips_on(&session, keys),
        1,
        "the take is not in the arrangement"
    );
    assert!(locked(&session, keys), "landing the take took the lock off");

    // ⛔ And from now on the lock holds, the take's own clip included.
    let Some(clip) = session.project().clips_on(keys).first().map(|clip| clip.id) else {
        panic!("the take's clip is there");
    };
    match session.commit(ops::set_clip_muted(clip, true), 11) {
        Err(SessionError::Apply(ApplyError::Locked { .. })) => {}
        other => panic!("⛔⛔ the take passed the lock for good: {other:?}"),
    }
}

/// ⛔⛔ **ONLY THE TRACK RECORD WAS PRESSED ON.** A take whose armed track at
/// Stop is another one — armed mid-take, and locked from before — is asked
/// that track's lock like any edit, and said.
#[test]
fn a_take_lands_past_no_lock_but_its_own() {
    let (mut session, keys) = alone_with(TrackKind::Midi, "Keys");
    let other = Track::new(TrackKind::Midi, "Lead");
    let lead = other.id;
    match session.commit(ops::add_track(other), 2) {
        Ok(Some(_)) => {}
        rest => panic!("the second track did not land: {rest:?}"),
    }
    match session.commit(ops::set_track_locked(lead, true), 3) {
        Ok(Some(_)) => {}
        rest => panic!("the lock did not land: {rest:?}"),
    }
    let pressed_on = press_record(&mut session, keys);

    let take = notes_taken(&session, lead);
    match land(&mut session, take, lead, pressed_on) {
        Err(SessionError::Apply(ApplyError::Locked { name, .. })) => assert_eq!(name, "Lead"),
        other => panic!("⛔⛔ a take landed on a track locked before it began: {other:?}"),
    }
    assert_eq!(clips_on(&session, lead), 0);
}

fn shared_project(dir: &Path) -> PathBuf {
    let path = dir.join("shared.wavelyne");
    let mut maker = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let vocal = Track::new(TrackKind::Audio, "Vocal");
    match maker.commit(ops::add_track(vocal), 1) {
        Ok(Some(_)) => {}
        other => panic!("the track did not land: {other:?}"),
    }
    match maker.save_as(&path, 0) {
        Ok(()) => path,
        Err(error) => panic!("the shared project could not be written: {error}"),
    }
}

fn session_on(path: &Path, dir: &Path) -> Session {
    let mut session = Session::new(
        AuthorId::new(),
        &Template::factory(),
        0,
        Some(dir.join("journals")),
    );
    if let Err(error) = session.open(path, 0) {
        panic!("the shared project could not be opened: {error}");
    }
    session.set_sharing(true);
    session
}

/// Everything `from` queued for the room, admitted by `to`.
fn carry(from: &mut Session, to: &mut Session, peer: &str) {
    for raw in from.drain_outbox() {
        if let Err(error) = to.admit(&PeerId::new(peer), &raw) {
            panic!("⛔⛔ {peer}'s operation was refused: {error}");
        }
    }
}

/// ⛔⛔ **A PEER LOCKS THE TRACK MID-TAKE: THE TAKE STILL LANDS, ON BOTH
/// MACHINES.**
#[test]
fn a_take_locked_mid_take_by_a_peer_lands_on_every_machine() {
    let dir = scratch("peer");
    let shared = shared_project(&dir);
    let mut here = session_on(&shared, &dir.join("here"));
    let mut there = session_on(&shared, &dir.join("there"));
    let Some(vocal) = here
        .project()
        .tracks()
        .iter()
        .find(|track| track.name == "Vocal")
        .map(|track| track.id)
    else {
        panic!("the shared project has its Vocal");
    };

    let pressed_on = press_record(&mut here, vocal);
    carry(&mut here, &mut there, "here");

    // ⚠ Mid-take, the peer locks the Vocal, and the lock reaches here.
    match there.commit(ops::set_track_locked(vocal, true), 5) {
        Ok(Some(_)) => {}
        other => panic!("the peer's lock did not land: {other:?}"),
    }
    carry(&mut there, &mut here, "there");
    assert!(locked(&here, vocal), "the peer's lock did not arrive");

    let take = audio_taken(&here, vocal);
    if let Err(error) = land(&mut here, take, vocal, pressed_on) {
        panic!("⛔⛔ a peer's lock threw the performance away at Stop: {error}");
    }
    assert_eq!(
        clips_on(&here, vocal),
        1,
        "the take is not in the arrangement"
    );

    // ⛔ And the room hears it: the peer, who holds the lock, admits the take.
    carry(&mut here, &mut there, "here");
    assert_eq!(
        clips_on(&there, vocal),
        1,
        "⛔⛔ the room split over the take"
    );
    assert!(locked(&there, vocal) && locked(&here, vocal));
}
