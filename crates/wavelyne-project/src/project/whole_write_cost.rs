//! ⛔⛔ **A PEER'S WHOLE WRITES COST ONE LOOK AT EACH DEVICE HERE, NOT ONE PER
//! DEVICE THEY CARRY** — S-3, the M3 closeout's security review, sized by its
//! fifth round (387.2, 2026-10-31).
//!
//! ▶ H1's rule — one device id is one device (`Staged::check_device_ids`) —
//! asked, for every device a whole track or the master chain carries, whether
//! it stood in any other chain, by walking every device of every track. ⚠ A
//! 248 KB message of 18 whole tracks (1,152 devices), refused by its last edit
//! (no strike, so free to repeat), cost 367 ms over 102,400 devices here
//! against 2.6 ms over 1,024. ⛔ Where each device stands is now looked up:
//! the project's devices are listed once per operation, at the first whole
//! write that asks, and what the operation has staged is kept beside them.
//!
//! ⚠ **Counted, not timed** — `ID_WORK` counts every device of this project
//! looked at on the way, and the gate holds it to one look at each device
//! here plus a constant per device the message carries.

use super::ID_WORK;
use crate::id::{AuthorId, DeviceId};
use crate::kumite::Battle;
use crate::op::{Edit, OpKind, Operation, ProjectField, Target, Value};
use crate::peer::PeerId;
use crate::sync::{Permissions, Sync, SyncError, MAX_MESSAGE_BYTES};
use crate::takeover::Grants;
use crate::track::{Device, DeviceKind, Domain, Track, TrackKind, MAX_CHAIN_LENGTH};
use crate::Project;

/// The work counted on this thread since the last call; the count starts again.
fn work_since() -> usize {
    ID_WORK.with(|work| work.replace(0))
}

/// A stock device with nothing in it.
fn a_device() -> Device {
    Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: "eq".to_owned(),
        },
        domain: Domain::Audio,
        enabled: true,
        state: Vec::new(),
        params: Vec::new(),
        samples: Vec::new(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    }
}

/// A track of full chains, named `name`.
fn a_full_track(name: String) -> Track {
    let mut track = Track::new(TrackKind::Audio, name);
    track.chain.devices = (0..MAX_CHAIN_LENGTH).map(|_| a_device()).collect();
    track
}

/// ▶ `tracks` tracks of full chains — built through a snapshot's door
/// (`repaired`), which is where a joiner's project comes from, and quicker
/// than operations: before this fix each added track walked every one before.
fn a_room_of(tracks: usize) -> Project {
    let project = Project::new(AuthorId::new(), "Room", 0);
    let Ok(mut value) = serde_json::to_value(&project) else {
        panic!("a project serialises");
    };
    for at in 0..tracks {
        let track = a_full_track(format!("T{at}"));
        let id = track.id.to_string();
        let Ok(track) = serde_json::to_value(&track) else {
            panic!("a track serialises");
        };
        value["tracks"][id.as_str()] = track;
        if let Some(order) = value["trackOrder"].as_array_mut() {
            order.push(serde_json::Value::String(id));
        }
    }
    let project: Project = match serde_json::from_value(value) {
        Ok(project) => project,
        Err(error) => panic!("the room does not read: {error}"),
    };
    let (project, said) = match project.repaired() {
        Ok(read) => read,
        Err(error) => panic!("the room is not one a file could hold: {error}"),
    };
    assert!(said.is_empty(), "the room needed repairs: {said:?}");
    project
}

/// `count` new whole tracks, then a last edit the project refuses — so every
/// track is checked, and the message is refused, which is no strike.
fn whole_writes(count: usize) -> Vec<Edit> {
    let mut edits: Vec<Edit> = (0..count)
        .map(|at| {
            crate::ops::add_track(a_full_track(format!("W{at}")))
                .1
                .remove(0)
        })
        .collect();
    edits.push(Edit::new(
        Target::ProjectField {
            field: ProjectField::Length,
        },
        Value::Absent,
        Value::Ticks(0),
    ));
    edits
}

/// `operation` arriving from its author, as `Session::admit` hands it over.
fn admitted(project: &Project, operation: &Operation) -> Result<crate::sync::Verdict, SyncError> {
    let raw = match serde_json::to_string(operation) {
        Ok(raw) => raw,
        Err(error) => panic!("an operation serialises: {error}"),
    };
    assert!(
        raw.len() <= MAX_MESSAGE_BYTES,
        "the fixture's message is {} bytes",
        raw.len()
    );
    let grants = Grants::default();
    let battle = Battle::default();
    Sync::new().admit(
        &raw,
        &PeerId::new(&operation.author.to_string()),
        project.log().author(),
        project.log().lamport(),
        Permissions {
            grants: &grants,
            tracks: project,
            battle: &battle,
            clips: project,
        },
    )
}

/// ⛔⛔ **THE SAME MESSAGE OF WHOLE TRACKS, OVER 1,024 DEVICES AND OVER
/// 102,400: ONE LOOK AT EACH DEVICE HERE, AND A CONSTANT PER DEVICE SENT.**
#[test]
fn whole_writes_from_a_peer_look_at_each_device_here_once() {
    let author = AuthorId::new();
    // ⚠ As many whole tracks as one message carries.
    let mut count = 1;
    loop {
        let probe = Operation::new(author, 1, OpKind::AddTrack, whole_writes(count + 1), 0);
        let Ok(raw) = serde_json::to_string(&probe) else {
            panic!("an operation serialises");
        };
        if raw.len() > MAX_MESSAGE_BYTES {
            break;
        }
        count += 1;
    }
    let sent = count * MAX_CHAIN_LENGTH;
    for tracks in [16, 1_600] {
        let project = a_room_of(tracks);
        let here = tracks * MAX_CHAIN_LENGTH;
        let operation = Operation::new(
            author,
            project.log().lamport() + 1,
            OpKind::AddTrack,
            whole_writes(count),
            0,
        );
        let _ = work_since();
        let answer = admitted(&project, &operation);
        let spent = work_since();
        assert!(
            matches!(&answer, Err(error @ SyncError::Refused(_)) if !error.is_hostile()),
            "the fixture's last edit did not refuse it: {answer:?}"
        );
        eprintln!("{count} whole tracks ({sent} devices) over {here} devices here: {spent} steps");
        let bound = here + 2 * sent;
        assert!(
            spent <= bound,
            "⛔⛔ {count} whole tracks ({sent} devices) cost {spent} looks at this project's \
             devices over {here} here — past {bound}, one look at each device here and a \
             constant per device sent"
        );
    }
}
