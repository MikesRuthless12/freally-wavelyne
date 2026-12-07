//! ⛔⛔ **A HOSTED PLUGIN'S STATE BELONGS TO THIS MACHINE, AND ONE DEVICE IS ONE
//! DEVICE** — H1, review items 14 and 15 (2026-09-25).
//!
//! ▶ **Item 14.** A plugin's state never crosses a room — `Device::shared`
//! strips it, on the way out and on the way in. ⚠ So every whole-track write a
//! peer sends carries EMPTY states, and applying one replaced this machine's
//! stored states on that track with nothing: a peer bypassing a reverb wiped the
//! sampler settings of everybody else in the room.
//!
//! ▶ **Item 15.** Nothing refused two tracks carrying the same `DeviceId`. A
//! hostile file or a peer's whole-track write could do it, and the application
//! keys its sandboxes and voices by that id — two plan nodes sharing one voice,
//! one plugin processing two tracks' audio.

use wavelyne_project::id::{AuthorId, DeviceId, TrackId};
use wavelyne_project::kumite::Battle;
use wavelyne_project::op::{Edit, OpKind, Operation, Target, Value};
use wavelyne_project::peer::PeerId;
use wavelyne_project::sync::{Permissions, Sync, Verdict};
use wavelyne_project::takeover::Grants;
use wavelyne_project::track::{Device, DeviceKind, Domain, PluginIdentity, Track};
use wavelyne_project::{ops, Project, TrackKind};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

/// A hosted plugin carrying `state`.
fn a_plugin(state: &[u8]) -> Device {
    Device {
        id: DeviceId::new(),
        kind: DeviceKind::Clap {
            identity: PluginIdentity {
                uid: "com.example.sampler".to_owned(),
                name: "Sampler".to_owned(),
                vendor: "Example".to_owned(),
                version: "1".to_owned(),
            },
        },
        domain: Domain::Audio,
        enabled: true,
        state: state.to_vec(),
        params: Vec::new(),
        samples: Vec::new(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    }
}

/// A project holding one track with one plugin on it.
fn a_project_with_a_plugin(state: &[u8]) -> (Project, TrackId, DeviceId) {
    a_project_holding(a_plugin(state))
}

/// A project holding one track with `device` on it.
fn a_project_holding(device: Device) -> (Project, TrackId, DeviceId) {
    let mut project = Project::new(AuthorId::new(), "Room", 0);
    let mut track = Track::new(TrackKind::Audio, "Keys");
    let device_id = device.id;
    track.chain.devices.push(device);
    let track_id = track.id;
    // ⚠ `match` rather than `expect`: `allow-expect-in-tests` covers `#[test]`
    // functions, and an integration test's free helper is not one.
    match project.commit(ops::add_track(track), 1) {
        Ok(Some(_)) => {}
        other => panic!("a track with a plugin is valid and changes something: {other:?}"),
    }
    (project, track_id, device_id)
}

/// ⛔⛔ **A PEER BYPASSING A PLUGIN DOES NOT WIPE ITS SETTINGS HERE** — item 14.
#[test]
fn a_peers_whole_track_write_keeps_this_machines_plugin_state() {
    let (mut project, track_id, device_id) = a_project_with_a_plugin(b"my sampler, dialled in");
    let them = AuthorId::new();

    // ⚠ What an honest peer sends: their copy of the track, bypassed — and
    // stripped by `Sync::publish` on the way out, as every op in a room is.
    let mut theirs = project.track(track_id).expect("the track").clone();
    theirs.chain.devices[0].enabled = false;
    let operation = Operation::new(
        them,
        5,
        OpKind::EditTrack,
        vec![Edit::new(
            Target::Track { id: track_id },
            Value::Absent,
            Value::Track(Box::new(theirs)),
        )],
        0,
    );
    let raw = Sync::publish(&operation).expect("publishes");

    let grants = Grants::default();
    let battle = Battle::default();
    let mut sync = Sync::new();
    // ⚠ This machine's own project is what the permission check reads.
    let verdict = sync
        .admit(
            &raw,
            &PeerId::new("bbbbbbbbbbbbbbbb"),
            project.log().author(),
            0,
            Permissions {
                grants: &grants,
                tracks: &project,
                battle: &battle,
                clips: &project,
            },
        )
        .expect("an honest peer's edit is admitted");
    let Verdict::Apply(admitted) = verdict else {
        panic!("nothing newer wrote this track, so it applies");
    };
    project.accept(&admitted).expect("applies");

    let held = &project.track(track_id).expect("the track").chain.devices[0];
    assert_eq!(held.id, device_id);
    assert!(!held.enabled, "the peer's bypass landed");
    assert_eq!(
        held.state.as_slice(),
        b"my sampler, dialled in",
        "a peer's whole-track write wiped this machine's stored plugin state"
    );
}

/// ⛔ **A PLUGIN A PEER RELOCATED KEEPS THIS MACHINE'S STATE; ANOTHER PLUGIN
/// DOES NOT** — F2-1, the M3 review's second round (2026-10-31).
///
/// ▶ The state is kept for the same device of the same kind only
/// (`DeviceKind::reads_the_state_of`). ⚠ *Locate…* (`device_locate`) rebinds a
/// device to the file the producer picked, matching the uid without regard to
/// case and taking the version from the file: on every other machine that is
/// the same plugin, and its stored state must survive. A different plugin
/// under the same id is not, and starts at its defaults.
#[test]
fn a_relocated_plugin_keeps_this_machines_state_and_another_does_not() {
    let identity = |uid: &str, version: &str| PluginIdentity {
        uid: uid.to_owned(),
        name: "Sampler".to_owned(),
        vendor: "Example".to_owned(),
        version: version.to_owned(),
    };

    let (mut project, track_id, _) = a_project_with_a_plugin(b"my sampler, dialled in");
    let at = project.log().lamport();
    a_peers_whole_track_write(
        &mut project,
        track_id,
        DeviceKind::Clap {
            identity: identity("COM.EXAMPLE.SAMPLER", "2"),
        },
        at + 1,
    );
    assert_eq!(
        project.track(track_id).expect("the track").chain.devices[0]
            .state
            .as_slice(),
        b"my sampler, dialled in",
        "⛔ a plugin a peer relocated lost this machine's stored state"
    );

    a_peers_whole_track_write(
        &mut project,
        track_id,
        DeviceKind::Clap {
            identity: identity("com.example.another", "1"),
        },
        at + 2,
    );
    assert!(
        project.track(track_id).expect("the track").chain.devices[0]
            .state
            .is_empty(),
        "⛔⛔ another plugin under the same id was handed this machine's state"
    );
}

/// ⛔⛔ **A PLUGIN A PEER RENAMED TO ANOTHER STARTS AT ITS DEFAULTS** — S-2,
/// the M3 closeout's security review (387.2, 2026-10-31).
///
/// ▶ The uid was all `reads_the_state_of` asked, and `identity::resolve`
/// falls back to the name and vendor. So my Alpha — not installed here, its
/// card *Missing*, its state kept — sent back by a peer as Charlie under
/// Alpha's uid kept Alpha's state, `resolve` found the Charlie this machine
/// has, and Charlie's sandbox was handed Alpha's blob. SECURITY.md: *"a
/// project or a peer naming another plugin under the same device never makes
/// one plugin parse another's."* ⛔ The same plugin is the same uid, name and
/// vendor, each without regard to ASCII case.
#[test]
fn a_plugin_a_peer_renamed_to_another_does_not_keep_this_machines_state() {
    let vst3 = |name: &str, vendor: &str| DeviceKind::Vst3 {
        identity: PluginIdentity {
            uid: "A1B2C3D4E5F60718293A4B5C6D7E8F90".to_owned(),
            name: name.to_owned(),
            vendor: vendor.to_owned(),
            version: "1".to_owned(),
        },
    };
    let mut alpha = a_plugin(b"ALPHA-OWN-BLOB");
    alpha.kind = vst3("Alpha", "VendorA");
    let (mut project, track_id, _) = a_project_holding(alpha);
    let at = project.log().lamport();
    let state = |project: &Project| {
        project.track(track_id).expect("the track").chain.devices[0]
            .state
            .clone()
    };

    // ⚠ The control: the same plugin, its name and vendor said in another
    // case, is still the same plugin.
    a_peers_whole_track_write(&mut project, track_id, vst3("alpha", "VENDORA"), at + 1);
    assert_eq!(
        state(&project),
        b"ALPHA-OWN-BLOB",
        "⛔ the same plugin, named in another case, lost this machine's stored state"
    );

    a_peers_whole_track_write(&mut project, track_id, vst3("Charlie", "VendorC"), at + 2);
    assert!(
        state(&project).is_empty(),
        "⛔⛔ a peer renamed my plugin to another under its uid, and this machine kept the \
         state it stored for mine — the one `resolve` would hand to the other: {:?}",
        String::from_utf8_lossy(&state(&project))
    );
}

/// ⚠ A peer's whole-track write of `track_id` with its first device made
/// `kind`, admitted and applied here as a room would — its states stripped
/// on the way.
fn a_peers_whole_track_write(
    project: &mut Project,
    track_id: TrackId,
    kind: DeviceKind,
    stamp: u64,
) {
    let Some(mut theirs) = project.track(track_id).cloned() else {
        panic!("the track is there");
    };
    theirs.chain.devices[0].kind = kind;
    let operation = Operation::new(
        AuthorId::new(),
        stamp,
        OpKind::EditTrack,
        vec![Edit::new(
            Target::Track { id: track_id },
            Value::Absent,
            Value::Track(Box::new(theirs)),
        )],
        0,
    );
    let raw = match Sync::publish(&operation) {
        Ok(raw) => raw,
        Err(error) => panic!("an operation publishes: {error}"),
    };
    let grants = Grants::default();
    let battle = Battle::default();
    let mut sync = Sync::new();
    for written in project.log().operations() {
        sync.wrote(written);
    }
    let verdict = sync.admit(
        &raw,
        &PeerId::new("cccccccccccccccc"),
        project.log().author(),
        project.log().lamport(),
        Permissions {
            grants: &grants,
            tracks: &*project,
            battle: &battle,
            clips: &*project,
        },
    );
    let admitted = match verdict {
        Ok(Verdict::Apply(admitted)) => admitted,
        other => panic!("nothing newer wrote this track, so it applies: {other:?}"),
    };
    if let Err(error) = project.accept(&admitted) {
        panic!("the peer's track applies: {error}");
    }
}

/// ⛔⛔ **ONE DEVICE ID ON TWO TRACKS IS REFUSED AS AN EDIT** — item 15.
#[test]
fn a_device_id_already_on_another_track_is_refused() {
    let (mut project, track_id, _) = a_project_with_a_plugin(b"one");
    let original = project.track(track_id).expect("the track").chain.devices[0].clone();
    let mut copy = Track::new(TrackKind::Audio, "Copy");
    copy.chain.devices.push(original);

    let landed = project.commit(ops::add_track(copy), 2);
    assert!(
        landed.is_err(),
        "two tracks now carry one device id — two plan nodes would share one voice: {landed:?}"
    );
}

/// ⛔ **AND ONE DEVICE ID TWICE IN ONE CHAIN.**
#[test]
fn a_device_id_twice_in_one_chain_is_refused() {
    let mut project = Project::new(AuthorId::new(), "Room", 0);
    let device = a_plugin(b"one");
    let mut track = Track::new(TrackKind::Audio, "Twice");
    track.chain.devices.push(device.clone());
    track.chain.devices.push(device);
    let landed = project.commit(ops::add_track(track), 1);
    assert!(
        landed.is_err(),
        "one chain carries one device id twice: {landed:?}"
    );
}

/// ⛔⛔ **AND AS A FILE** — a project that arrives whole is held to the same
/// rule (`Project::repaired`, which every open and every snapshot goes through).
#[test]
fn a_file_with_one_device_id_on_two_tracks_is_refused() {
    let (mut project, track_id, device_id) = a_project_with_a_plugin(b"one");
    let mut other = Track::new(TrackKind::Audio, "Other");
    other.chain.devices.push(a_plugin(b"two"));
    let other_id = other.id;
    project
        .commit(ops::add_track(other), 2)
        .expect("valid")
        .expect("changed");

    // ⚠ Rewritten in the JSON, the way a hostile file would carry it.
    let mut value = serde_json::to_value(&project).expect("serialises");
    let forged = serde_json::to_value(device_id).expect("an id serialises");
    value["tracks"][other_id.to_string()]["chain"][0]["id"] = forged;
    let forged: Project = serde_json::from_value(value).expect("still a project");
    assert_eq!(
        forged.track(other_id).expect("there").chain.devices[0].id,
        forged.track(track_id).expect("there").chain.devices[0].id,
        "the fixture did not forge the duplicate, so this gate checks nothing"
    );

    assert!(
        forged.repaired().is_err(),
        "a file with one device on two tracks opened"
    );
}
