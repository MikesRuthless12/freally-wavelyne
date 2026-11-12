//! ⛔⛔ **A PEER'S OPERATION IS STRIPPED ON THE WAY IN, NOT ONLY ON THE WAY
//! OUT** — SEC-R1 / SEC-I2, RC review of 2026-09-24.
//!
//! ▶ `Sync::publish` strips an operation before it leaves this machine, and
//! `Session::adopt_snapshot` strips a snapshot on the way in. ⚠ **`Sync::admit`
//! stripped nothing**: it parsed the peer's bytes and handed the operation back
//! exactly as the sender wrote it. A peer running a modified build therefore
//! planted, in one message:
//!
//! - an `AudioSource.path` naming a file on THIS disk — which the arrangement's
//!   peak scan, playback and the audio editor then opened;
//! - `recorded: true`, so this machine listed the peer's file as one of *our*
//!   takes and offered it onward to a third producer;
//! - `embedded` / `peaks_chunk`, promising chunks no room ever carries;
//! - a hosted plugin's opaque `Device.state` blob, handed to the plugin on the
//!   next reload.
//!
//! ⛔ This file is the op-in twin of `wavelyne-app`'s
//! `a_room_never_sends_a_sample.rs`, which covers the snapshot in and both
//! doors out. ▶ **Watch it go red**: [`the_gate_can_see_a_path_when_there_is_one`]
//! runs the same bytes through the parser alone and requires the path to be
//! there, so a change that stopped building the hostile fixture cannot leave
//! this file green.

use wavelyne_project::id::{AudioSourceId, AuthorId, ClipId, DeviceId, TrackId};
use wavelyne_project::kumite::{Battle, ClipSpans};
use wavelyne_project::op::{Edit, OpKind, Operation, Target, Value};
use wavelyne_project::peer::PeerId;
use wavelyne_project::project::Project;
use wavelyne_project::source::AudioSource;
use wavelyne_project::sync::{Permissions, Sync, Verdict};
use wavelyne_project::takeover::{Grants, TrackLookup};
use wavelyne_project::track::{Device, DeviceChain, DeviceKind, Domain, PluginIdentity, Track};
use wavelyne_project::{chain, ops, TrackKind};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

/// ⚠ A path with a real user's name in it — the disclosure the stripping is for.
const PLANTED: &str = "C:\\Users\\miken\\Music\\unreleased\\vocal take 9.wav";

/// A machine that knows no clips — the op carries everything it needs.
struct Nothing;

impl TrackLookup for Nothing {
    fn track_of_clip(&self, _clip: ClipId) -> Option<TrackId> {
        None
    }
}

impl ClipSpans for Nothing {
    fn span_of_clip(&self, _clip: ClipId) -> Option<(u64, u64)> {
        None
    }
}

/// ⛔ **The hostile operation, as raw JSON a modified client would send.**
///
/// ⚠ Built with `serde_json` directly rather than `Sync::publish`, because
/// `publish` strips — and the whole point is a sender that did not.
fn hostile(them: AuthorId) -> (String, AudioSourceId, TrackId) {
    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "Vocal take 9".to_owned(),
        path: Some(PLANTED.to_owned()),
        embedded: true,
        channels: 1,
        sample_rate: 48_000,
        frames: 48_000,
        peaks_chunk: Some(3),
        sha256: [7; 32],
        need: None,
        recorded: true,
    };
    let source_id = source.id;

    let mut track = Track::new(TrackKind::Audio, "Their bus");
    track.chain = DeviceChain {
        devices: vec![Device {
            id: DeviceId::new(),
            kind: DeviceKind::Vst3 {
                identity: PluginIdentity {
                    uid: "com.example.sampler".to_owned(),
                    name: "Sampler".to_owned(),
                    vendor: "Example".to_owned(),
                    version: "1".to_owned(),
                },
            },
            domain: Domain::Audio,
            enabled: true,
            // ⛔ An opaque vendor blob — a sampler's routinely names files.
            state: PLANTED.as_bytes().to_vec(),
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: 0,
        }],
    };
    let track_id = track.id;

    let operation = Operation::new(
        them,
        5,
        OpKind::EditSource,
        vec![
            Edit::new(
                Target::AudioSource { id: source_id },
                Value::Absent,
                Value::AudioSource(Box::new(source)),
            ),
            Edit::new(
                Target::Track { id: track_id },
                Value::Absent,
                Value::Track(Box::new(track)),
            ),
        ],
        0,
    );
    let Ok(text) = serde_json::to_string(&operation) else {
        panic!("an operation serialises");
    };
    (text, source_id, track_id)
}

fn admitted(raw: &str, me: AuthorId) -> Operation {
    let grants = Grants::default();
    let battle = Battle::default();
    let mut sync = Sync::new();
    let verdict = sync.admit(
        raw,
        &PeerId::new("aaaaaaaaaaaaaaaa"),
        me,
        0,
        Permissions {
            grants: &grants,
            tracks: &Nothing,
            battle: &battle,
            clips: &Nothing,
        },
    );
    match verdict {
        Ok(Verdict::Apply(operation)) => *operation,
        other => panic!("the hostile operation was not admitted at all: {other:?}"),
    }
}

/// ⛔⛔ **NOTHING A PEER SENDS NAMES A FILE ON THIS DISK.**
#[test]
fn an_admitted_peer_operation_carries_no_path_and_no_recorded_claim() {
    let (raw, source_id, _) = hostile(AuthorId::new());
    let operation = admitted(&raw, AuthorId::new());

    let source = operation
        .edits
        .iter()
        .find_map(|edit| match (&edit.target, &edit.after) {
            (Target::AudioSource { id }, Value::AudioSource(source)) if *id == source_id => {
                Some(source)
            }
            _ => None,
        });
    let Some(source) = source else {
        panic!("the source edit did not survive admission at all");
    };
    assert_eq!(
        source.path, None,
        "⛔⛔ a peer's operation arrived with a PATH on it — `Sync::admit` must \
         strip it (`Operation::shared`) before anything reads it"
    );
    assert!(
        !source.recorded,
        "⛔⛔ a peer's source arrived claiming THIS machine recorded it — it would \
         be offered onward to a third producer as one of our takes"
    );
    assert!(
        !source.embedded,
        "⛔ a peer's source promised embedded audio no room ever carries"
    );
    assert_eq!(
        source.peaks_chunk, None,
        "⛔ a peer's source points into a container this machine does not have"
    );
    assert_eq!(
        source.sha256, [7; 32],
        "⚠ the hash is the whole mechanism and must survive the strip"
    );
    // ⚠ A source that CLAIMED to be a recording gets no `Need` from its path
    // either: the strip derives one only for a sample somebody could go and
    // buy, and a take is not one (owner, 2026-09-07 — see
    // `AudioSource::shared`). ▶ This line asserted the opposite when it was
    // first written, and it was the test that was wrong: the fixture is a
    // recording. The bought-sample case is
    // [`a_peers_bought_sample_arrives_as_a_need_and_never_a_path`].
    assert_eq!(
        source.need, None,
        "⚠ a take's folder names must not become a shopping list either"
    );
    // ⚠ And the raw text never reaches anything past the admission.
    let Ok(text) = serde_json::to_string(&operation) else {
        panic!("an operation serialises");
    };
    assert!(
        !text.contains("miken"),
        "⛔⛔ the admitted operation still carries the planted user name: {text}"
    );
}

/// ⛔⛔ **A HOSTED PLUGIN'S BLOB DOES NOT CROSS IN EITHER.**
#[test]
fn an_admitted_peer_operation_carries_no_plugin_state_blob() {
    let (raw, _, track_id) = hostile(AuthorId::new());
    let operation = admitted(&raw, AuthorId::new());

    let track = operation
        .edits
        .iter()
        .find_map(|edit| match (&edit.target, &edit.after) {
            (Target::Track { id }, Value::Track(track)) if *id == track_id => Some(track),
            _ => None,
        });
    let Some(track) = track else {
        panic!("the track edit did not survive admission at all");
    };
    assert_eq!(track.chain.devices.len(), 1, "⚠ the device itself travels");
    assert!(
        track.chain.devices[0].state.is_empty(),
        "⛔⛔ a peer's opaque plugin state reached this machine — it is handed to \
         the plugin on the next reload"
    );
}

/// ⛔ **A SAMPLE THE PEER BOUGHT CROSSES AS WHAT TO GET, NEVER AS WHERE IT IS.**
///
/// ⚠ The half of the strip a room needs: the far side is told the pack and the
/// file, so a producer who owns it can relink, and is never told the path.
#[test]
fn a_peers_bought_sample_arrives_as_a_need_and_never_a_path() {
    let them = AuthorId::new();
    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "Vocal take 9".to_owned(),
        path: Some(PLANTED.to_owned()),
        embedded: false,
        channels: 1,
        sample_rate: 48_000,
        frames: 48_000,
        peaks_chunk: None,
        sha256: [9; 32],
        need: None,
        recorded: false,
    };
    let id = source.id;
    let operation = Operation::new(
        them,
        5,
        OpKind::EditSource,
        vec![Edit::new(
            Target::AudioSource { id },
            Value::Absent,
            Value::AudioSource(Box::new(source)),
        )],
        0,
    );
    let Ok(raw) = serde_json::to_string(&operation) else {
        panic!("an operation serialises");
    };
    assert!(raw.contains("miken"), "the fixture lost its planted path");

    let admitted = admitted(&raw, AuthorId::new());
    let Some(landed) = admitted.edits.iter().find_map(|edit| match &edit.after {
        Value::AudioSource(source) => Some(source.clone()),
        _ => None,
    }) else {
        panic!("the source edit did not survive admission");
    };
    assert_eq!(landed.path, None, "⛔⛔ a peer's path reached this machine");
    assert_eq!(
        landed.need.as_ref().map(|need| need.file.as_str()),
        Some("vocal take 9.wav"),
        "⚠ the far side must still be told what to go and get"
    );
}

/// ⛔⛔ **AND THE DEVICE'S OWN DOORS: A STOCK DEVICE'S, NEVER A PLUGIN'S** —
/// R3-1, the M3 review of 2026-10-31 (SEC-R1 brought back by TASK-378).
///
/// ▶ TASK-378 gave one stock device's own data a target of its own,
/// `Target::DeviceState`, and its check asked only that the track was there.
/// ⚠ `Value::State` is a drawing a producer made, so `Value::shared` passes it
/// whole — and a peer running a modified build aimed one at a HOSTED plugin:
/// the vendor blob on THIS machine was replaced, round the strip `Sync::admit`
/// makes of a whole track, and handed to the plugin at its next reload.
/// `Target::DeviceSamples` (TASK-380D) is the same door one field along. ⛔ Both
/// are refused at the edge now unless the device is a stock one, and this
/// machine's blob is untouched.
#[test]
fn a_peers_device_door_never_reaches_a_hosted_plugin() {
    const LOCAL: &[u8] = b"LOCAL-VENDOR-BLOB C:\\Users\\me\\Samples\\kit.wav";
    let me = AuthorId::new();
    let mut project = Project::new(AuthorId::new(), "Room", 0);
    let mut track = Track::new(TrackKind::Audio, "Their bus");
    let plugin = Device {
        id: DeviceId::new(),
        kind: DeviceKind::Vst3 {
            identity: PluginIdentity {
                uid: "com.example.sampler".to_owned(),
                name: "Sampler".to_owned(),
                vendor: "Example".to_owned(),
                version: "1".to_owned(),
            },
        },
        domain: Domain::Audio,
        enabled: true,
        state: LOCAL.to_vec(),
        params: Vec::new(),
        samples: Vec::new(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    };
    let device = plugin.id;
    track.chain.devices.push(plugin);
    let track_id = track.id;
    if let Err(error) = project.commit(ops::add_track(track), 0) {
        panic!("the base did not build: {error}");
    }
    project.reauthor(me);
    let held = |project: &Project| {
        project
            .track(track_id)
            .and_then(|found| found.chain.devices.iter().find(|each| each.id == device))
            .cloned()
    };
    let Some(found) = project.track(track_id).cloned() else {
        panic!("the track is gone");
    };
    // ⚠ An honest build cannot even make the edit.
    assert!(
        chain::set_device_state(&found, device, PLANTED.as_bytes().to_vec()).is_none(),
        "⛔ the chain helper builds a state edit for a hosted plugin"
    );
    assert!(
        chain::set_device_samples(&found, device, vec![None]).is_none(),
        "⛔ the chain helper builds a samples edit for a hosted plugin"
    );
    // ⛔ And a modified one's raw bytes are refused at the edge.
    for (target, value) in [
        (
            Target::DeviceState {
                track: track_id,
                device,
            },
            Value::State(PLANTED.as_bytes().to_vec()),
        ),
        (
            Target::DeviceSamples {
                track: track_id,
                device,
            },
            Value::Samples(vec![None]),
        ),
    ] {
        let operation = Operation::new(
            AuthorId::new(),
            project.log().lamport() + 5,
            OpKind::EditDeviceParam,
            vec![Edit::new(target, Value::Absent, value)],
            0,
        );
        let Ok(raw) = serde_json::to_string(&operation) else {
            panic!("an operation serialises");
        };
        let grants = Grants::default();
        let battle = Battle::default();
        let mut sync = Sync::new();
        for written in project.log().operations() {
            sync.wrote(written);
        }
        let verdict = sync.admit(
            &raw,
            &PeerId::new("bbbbbbbbbbbbbbbb"),
            me,
            project.log().lamport(),
            Permissions {
                grants: &grants,
                tracks: &project,
                battle: &battle,
                clips: &project,
            },
        );
        // ⚠ Admitted or refused at admission, never applied.
        if let Ok(Verdict::Apply(admitted)) = verdict {
            assert!(
                project.accept(&admitted).is_err(),
                "⛔⛔ a peer's {target:?} reached a hosted plugin"
            );
        }
        let Some(now) = held(&project) else {
            panic!("the plugin is gone");
        };
        assert_eq!(
            now.state,
            LOCAL,
            "⛔⛔ a peer replaced this machine's plugin state: {:?}",
            String::from_utf8_lossy(&now.state)
        );
        assert!(
            now.samples.is_empty(),
            "⛔ a peer gave a plugin sample slots"
        );
    }
}

// ── F2-1: a device that changes kind keeps nothing of the one it was ─────────

/// ⚠ What a modified build plants as a STOCK device's own data — which does
/// cross a room (R3-2), so the plant itself is not refused.
const PLANTED_STATE: &[u8] = b"PLANTED-BY-PEER";

/// ⚠ This machine's plugin's opaque blob — what must never leave it.
const MY_BLOB: &[u8] = b"MY-VENDOR-BLOB C:\\Users\\me\\Samples\\kit.wav";

fn a_plugin_kind() -> DeviceKind {
    DeviceKind::Vst3 {
        identity: PluginIdentity {
            uid: "com.example.sampler".to_owned(),
            name: "Sampler".to_owned(),
            vendor: "Example".to_owned(),
            version: "1".to_owned(),
        },
    }
}

fn a_stock_kind() -> DeviceKind {
    DeviceKind::Stock {
        type_id: "modelled_synth".to_owned(),
    }
}

fn a_device(id: DeviceId, kind: DeviceKind, state: &[u8]) -> Device {
    Device {
        id,
        kind,
        domain: Domain::Instrument,
        enabled: true,
        state: state.to_vec(),
        params: Vec::new(),
        samples: Vec::new(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    }
}

/// A peer's whole-track write, as raw bytes would carry it.
fn whole(author: AuthorId, lamport: u64, track: &Track) -> Operation {
    Operation::new(
        author,
        lamport,
        OpKind::EditTrack,
        vec![Edit::new(
            Target::Track { id: track.id },
            Value::Absent,
            Value::Track(Box::new(track.clone())),
        )],
        0,
    )
}

/// A peer's drawing on one device — `Target::DeviceState`.
fn drawing_on(
    author: AuthorId,
    lamport: u64,
    track: TrackId,
    device: DeviceId,
    bytes: &[u8],
) -> Operation {
    Operation::new(
        author,
        lamport,
        OpKind::EditDeviceParam,
        vec![Edit::new(
            Target::DeviceState { track, device },
            Value::Absent,
            Value::State(bytes.to_vec()),
        )],
        0,
    )
}

/// ⛔ **A peer's operation, raw, down `Session::admit`'s road**: `Sync::admit`
/// against THIS machine's project, then `Project::accept`. The table is
/// rebuilt from the log each time, as everything this machine holds is in it.
fn a_peer_sends(project: &mut Project, me: AuthorId, operation: &Operation) -> Result<(), String> {
    let Ok(raw) = serde_json::to_string(operation) else {
        panic!("an operation serialises");
    };
    let grants = Grants::default();
    let battle = Battle::default();
    let mut sync = Sync::new();
    for written in project.log().operations() {
        sync.wrote(written);
    }
    let verdict = sync.admit(
        &raw,
        &PeerId::new(&operation.author.to_string()),
        me,
        project.log().lamport(),
        Permissions {
            grants: &grants,
            tracks: &*project,
            battle: &battle,
            clips: &*project,
        },
    );
    match verdict {
        Ok(Verdict::Apply(admitted)) => project
            .accept(&admitted)
            .map(|_| ())
            .map_err(|error| format!("refused by accept: {error}")),
        other => Err(format!("not applied: {other:?}")),
    }
}

fn held_device(project: &Project, track: TrackId, id: DeviceId) -> Device {
    match project
        .track(track)
        .and_then(|found| found.chain.devices.iter().find(|each| each.id == id))
    {
        Some(found) => found.clone(),
        None => panic!("the device is gone"),
    }
}

/// ⛔⛔ **A PEER'S STOCK BYTES NEVER REACH A PLUGIN BY A KIND SWAP** — F2-1
/// (SEC-R1 by a third road), the M3 review's second round, 2026-10-31.
///
/// ▶ `keep_local_states` copied a held device's state into ANY incoming
/// device of the same id whose state was empty — "not carried" — whatever
/// the kinds. ⚠ A stock device's state crosses a room (R3-2), so a peer
/// planted bytes as one, then sent the same device id back as a VST3: its
/// state arrived empty (stripped, as every plugin's is), and the planted
/// bytes were copied into the hosted plugin, which is handed them at its
/// next load.
#[test]
fn a_peers_stock_bytes_never_reach_a_plugin_by_a_kind_swap() {
    let (me, them) = (AuthorId::new(), AuthorId::new());
    let mut project = Project::new(me, "Room", 0);
    let x = DeviceId::new();
    let mut track = Track::new(TrackKind::Midi, "Their keys");
    track
        .chain
        .devices
        .push(a_device(x, a_stock_kind(), PLANTED_STATE));
    let at = project.log().lamport();
    a_peer_sends(&mut project, me, &whole(them, at + 1, &track))
        .unwrap_or_else(|why| panic!("the peer's track did not land: {why}"));
    assert_eq!(
        held_device(&project, track.id, x).state,
        PLANTED_STATE,
        "⚠ the fixture: a stock device's own data does cross a room"
    );

    track.chain.devices[0] = a_device(x, a_plugin_kind(), b"");
    a_peer_sends(&mut project, me, &whole(them, at + 2, &track))
        .unwrap_or_else(|why| panic!("the kind swap did not land: {why}"));
    let now = held_device(&project, track.id, x);
    assert!(
        matches!(now.kind, DeviceKind::Vst3 { .. }),
        "⚠ the swap itself lands"
    );
    assert!(
        now.state.is_empty(),
        "⛔⛔ a peer's bytes reached a HOSTED plugin's state by a kind swap: {:?}",
        String::from_utf8_lossy(&now.state)
    );
}

/// ⛔⛔ **MY PLUGIN'S BLOB NEVER BECOMES A STOCK DEVICE'S DATA** — F2-1, the
/// other way round.
///
/// ▶ A peer turned MY hosted plugin into a stock device with an empty
/// state, and `keep_local_states` copied my vendor blob into it: a stock
/// device's state is what `Device::shared` SENDS, so the blob went to the
/// room with the next snapshot or whole track — and past 64 KiB it broke
/// the stock bound, so my own saved project no longer passed its checks. ⚠
/// And the app's late capture of the plugin it had been
/// (`Project::keep_device_state`) wrote the blob into the stock device too.
#[test]
fn my_plugins_blob_never_becomes_a_stock_devices_data() {
    for size in [1_000_usize, 100_000] {
        let (me, them) = (AuthorId::new(), AuthorId::new());
        let mut project = Project::new(me, "Room", 0);
        let x = DeviceId::new();
        let mut track = Track::new(TrackKind::Midi, "My keys");
        let blob = vec![b'V'; size];
        track
            .chain
            .devices
            .push(a_device(x, a_plugin_kind(), &blob));
        project
            .commit(ops::add_track(track.clone()), 0)
            .expect("mine lands");

        track.chain.devices[0] = a_device(x, a_stock_kind(), b"");
        let at = project.log().lamport();
        a_peer_sends(&mut project, me, &whole(them, at + 1, &track))
            .unwrap_or_else(|why| panic!("[{size}] the kind swap did not land: {why}"));
        let now = held_device(&project, track.id, x);
        assert!(now.kind.is_stock(), "⚠ [{size}] the swap itself lands");
        assert!(
            now.state.is_empty(),
            "⛔⛔ [{size}] this machine's plugin blob was copied into a stock device \
             ({} bytes of it)",
            now.state.len()
        );
        assert!(
            held_device(&project.shared(), track.id, x).state.is_empty(),
            "⛔⛔ [{size}] this machine's plugin blob would go to the room"
        );
        assert!(
            project.validate().is_ok(),
            "⛔ [{size}] this machine's project no longer passes its own checks: {:?}",
            project.validate()
        );

        // ⚠ The capture of the plugin the device WAS, arriving late.
        assert!(
            matches!(
                project.keep_device_state(track.id, x, &a_plugin_kind(), blob.clone()),
                Ok(false)
            ),
            "⛔⛔ [{size}] a plugin's report was kept on a stock device"
        );
        assert!(
            held_device(&project, track.id, x).state.is_empty(),
            "⛔⛔ [{size}] a plugin's report became a stock device's data"
        );
        assert!(project.validate().is_ok());
    }
}

/// ⛔⛔ **THE REBASE NEVER HANDS A DRAWING TO A PLUGIN** — F2-1, through
/// `patch_value`.
///
/// ▶ Ana draws on stock device X; Ben, who had not seen it, sends an OLDER
/// whole track in which X is a VST3. ⚠ The older write still lands (nothing
/// newer wrote the track whole), and is rebased onto every field a newer
/// write decided — X's own data among them — so the drawing was written into
/// the hosted plugin's state: a peer's bytes, handed to the plugin.
#[test]
fn the_rebase_never_hands_a_drawing_to_a_plugin() {
    let (me, ana, ben) = (AuthorId::new(), AuthorId::new(), AuthorId::new());
    let mut project = Project::new(me, "Room", 0);
    let x = DeviceId::new();
    let mut track = Track::new(TrackKind::Midi, "Keys");
    track.chain.devices.push(a_device(x, a_stock_kind(), b""));
    project
        .commit(ops::add_track(track.clone()), 0)
        .expect("lands");
    let at = project.log().lamport();

    a_peer_sends(
        &mut project,
        me,
        &drawing_on(ana, at + 20, track.id, x, PLANTED_STATE),
    )
    .unwrap_or_else(|why| panic!("Ana's drawing did not land: {why}"));
    track.chain.devices[0] = a_device(x, a_plugin_kind(), b"");
    a_peer_sends(&mut project, me, &whole(ben, at + 10, &track))
        .unwrap_or_else(|why| panic!("Ben's older track did not land: {why}"));

    let now = held_device(&project, track.id, x);
    assert!(
        matches!(now.kind, DeviceKind::Vst3 { .. }),
        "⚠ the kind is in the whole write alone, so it stands"
    );
    assert!(
        now.state.is_empty(),
        "⛔⛔ the rebase handed a peer's drawing to a hosted plugin: {:?}",
        String::from_utf8_lossy(&now.state)
    );
}

/// ⛔⛔ **AND NEVER HANDS A PLUGIN'S BLOB TO A STOCK DEVICE** — F2-1, through
/// `Project::value_at`.
///
/// ▶ What stands at a device's own-data target was read off the device
/// whatever its kind, so once X had become a plugin here and this machine
/// had kept that plugin's report, an older whole track turning X back into
/// a stock device was rebased onto Ana's newer drawing with MY blob as its
/// value — and a stock device's state goes to the room.
#[test]
fn the_rebase_never_hands_a_plugins_blob_to_a_stock_device() {
    let (me, ana, ben, cy) = (
        AuthorId::new(),
        AuthorId::new(),
        AuthorId::new(),
        AuthorId::new(),
    );
    let mut project = Project::new(me, "Room", 0);
    let x = DeviceId::new();
    let mut track = Track::new(TrackKind::Midi, "Keys");
    track.chain.devices.push(a_device(x, a_stock_kind(), b""));
    project
        .commit(ops::add_track(track.clone()), 0)
        .expect("lands");
    let at = project.log().lamport();

    a_peer_sends(
        &mut project,
        me,
        &drawing_on(ana, at + 30, track.id, x, PLANTED_STATE),
    )
    .unwrap_or_else(|why| panic!("Ana's drawing did not land: {why}"));
    track.chain.devices[0] = a_device(x, a_plugin_kind(), b"");
    a_peer_sends(&mut project, me, &whole(ben, at + 10, &track))
        .unwrap_or_else(|why| panic!("Ben's track did not land: {why}"));
    // ⚠ This machine loads the plugin and keeps what it reports.
    assert!(
        matches!(
            project.keep_device_state(track.id, x, &a_plugin_kind(), MY_BLOB.to_vec()),
            Ok(true)
        ),
        "⚠ the fixture: a plugin's report is kept on the plugin"
    );

    track.chain.devices[0] = a_device(x, a_stock_kind(), b"");
    a_peer_sends(&mut project, me, &whole(cy, at + 20, &track))
        .unwrap_or_else(|why| panic!("Cy's track did not land: {why}"));
    let now = held_device(&project, track.id, x);
    assert!(now.kind.is_stock(), "⚠ the swap back lands");
    assert_ne!(
        now.state, MY_BLOB,
        "⛔⛔ the rebase handed this machine's plugin blob to a stock device"
    );
    assert_ne!(
        held_device(&project.shared(), track.id, x).state,
        MY_BLOB,
        "⛔⛔ this machine's plugin blob would go to the room"
    );
}

/// ⚠ **THE NEGATIVE CONTROL.** The fixture really does carry a path and a
/// `recorded` claim, so the two gates above cannot pass on a fixture that
/// forgot to plant them.
#[test]
fn the_gate_can_see_a_path_when_there_is_one() {
    let (raw, _, _) = hostile(AuthorId::new());
    assert!(raw.contains("miken"), "the fixture lost its planted path");
    assert!(
        raw.contains("\"recorded\":true"),
        "the fixture lost its recorded claim"
    );
}

// ── F3-3: a plugin's capture lands on that plugin alone ─────────────────────

/// A VST3 whose format id is `uid`.
fn a_plugin_called(uid: &str) -> DeviceKind {
    DeviceKind::Vst3 {
        identity: PluginIdentity {
            uid: uid.to_owned(),
            name: uid.to_owned(),
            vendor: "Example".to_owned(),
            version: "1".to_owned(),
        },
    }
}

/// ⛔⛔ **A CAPTURE OF ONE PLUGIN NEVER LANDS ON ANOTHER** — F3-3, the M3
/// review's third round (2026-10-31; F2-1 not fully closed).
///
/// ▶ F2-1 kept a peer's kind swap from carrying a state across, and refused a
/// capture on a STOCK device — but `keep_device_state` asked nothing else. A
/// peer sends my plugin X (plugin one, my blob) back as plugin TWO with the
/// same id: the project rightly keeps nothing, while the sandbox still running
/// plugin one under X (the reconcile is keyed by the device id) is captured on
/// the next Save — and plugin one's blob became plugin two's state, handed to
/// plugin two at its next load. ⛔ A capture names the plugin it was taken
/// from, and lands only on a device of that plugin
/// (`DeviceKind::reads_the_state_of`).
#[test]
fn a_capture_of_one_plugin_never_lands_on_another_after_a_swap() {
    let (me, them) = (AuthorId::new(), AuthorId::new());
    let mut project = Project::new(me, "Room", 0);
    let x = DeviceId::new();
    let mut track = Track::new(TrackKind::Midi, "Keys");
    track
        .chain
        .devices
        .push(a_device(x, a_plugin_called("com.vendor.one"), MY_BLOB));
    project
        .commit(ops::add_track(track.clone()), 0)
        .expect("mine lands");

    track.chain.devices[0] = a_device(x, a_plugin_called("com.vendor.two"), b"");
    let at = project.log().lamport();
    a_peer_sends(&mut project, me, &whole(them, at + 1, &track))
        .unwrap_or_else(|why| panic!("the swap did not land: {why}"));
    assert!(
        held_device(&project, track.id, x).state.is_empty(),
        "⚠ F2-1: a device that became another plugin keeps nothing of the one it was"
    );

    // The capture of plugin one's sandbox, still running under X.
    let kept = project.keep_device_state(
        track.id,
        x,
        &a_plugin_called("com.vendor.one"),
        MY_BLOB.to_vec(),
    );
    assert!(
        matches!(kept, Ok(false)),
        "⛔⛔ plugin one's capture was kept on plugin two: {kept:?}"
    );
    assert!(
        held_device(&project, track.id, x).state.is_empty(),
        "⛔⛔ plugin one's blob is plugin two's state: {:?}",
        String::from_utf8_lossy(&held_device(&project, track.id, x).state)
    );

    // ⚠ The control: plugin two's own report lands.
    assert!(
        matches!(
            project.keep_device_state(
                track.id,
                x,
                &a_plugin_called("com.vendor.two"),
                b"TWO".to_vec()
            ),
            Ok(true)
        ),
        "⚠ a plugin's own report must still be kept"
    );
}

// ── F3-4: a hosted plugin holds no sample slots ─────────────────────────────

/// A sample set this machine holds.
fn a_sample_here() -> AudioSource {
    AudioSource {
        id: AudioSourceId::new(),
        name: "Kick".to_owned(),
        path: None,
        embedded: false,
        channels: 1,
        sample_rate: 48_000,
        frames: 4_800,
        peaks_chunk: None,
        sha256: [3; 32],
        need: None,
        recorded: false,
    }
}

/// ⛔⛔ **NO DOOR PUTS A SAMPLE ON A HOSTED PLUGIN'S SLOT** — F3-4, the M3
/// review's third round (2026-10-31).
///
/// ▶ `Target::DeviceSamples` opens on a stock device only (R3-1), but a whole
/// track or chain was checked for its slot COUNT and its sources, never for
/// whose slots they were. ⚠ So a peer pinned a sample on a hosted plugin: no
/// pad plays it, nothing can empty it (the one-device door refuses a hosted
/// device, and so does the mend), and the sample could never be removed
/// again — while a peer's concurrent removal of it was refused here and
/// landed elsewhere, splitting the room. ⛔ A producer's own whole track or
/// chain carrying one is refused; a peer's is mended — its hosted slots
/// emptied — so the room converges.
#[test]
fn no_door_puts_a_sample_on_a_hosted_plugins_slot() {
    let (me, them) = (AuthorId::new(), AuthorId::new());
    let mut project = Project::new(me, "Room", 0);
    let sample = a_sample_here();
    project
        .commit(ops::add_audio_source(sample.clone()), 0)
        .expect("the sample lands");
    let x = DeviceId::new();
    let mut track = Track::new(TrackKind::Midi, "Keys");
    let mut plugin = a_device(x, a_plugin_kind(), b"");
    plugin.samples = vec![Some(sample.id)];
    track.chain.devices.push(plugin.clone());

    // A producer's own: refused, by the track and by the master chain.
    let mine = project.clone().commit(ops::add_track(track.clone()), 1);
    assert!(
        mine.is_err(),
        "⛔⛔ a producer's whole track put a sample on a hosted plugin: {mine:?}"
    );
    plugin.domain = Domain::Audio;
    let master = DeviceChain {
        devices: vec![plugin],
    };
    let mine = project.clone().commit(ops::set_master_chain(master), 1);
    assert!(
        mine.is_err(),
        "⛔⛔ a producer's master chain put a sample on a hosted plugin: {mine:?}"
    );

    // A peer's: mended, not refused.
    let at = project.log().lamport();
    a_peer_sends(&mut project, me, &whole(them, at + 1, &track))
        .unwrap_or_else(|why| panic!("⛔ the peer's track was refused, not mended: {why}"));
    assert!(
        held_device(&project, track.id, x).samples.is_empty(),
        "⛔⛔ a peer pinned a sample on a hosted plugin: {:?}",
        held_device(&project, track.id, x).samples
    );
    // ⚠ So nothing holds the sample, and the peer's removal of it lands.
    let removal = Operation::new(
        them,
        at + 2,
        OpKind::EditSource,
        vec![Edit::new(
            Target::AudioSource { id: sample.id },
            Value::AudioSource(Box::new(sample.clone())),
            Value::Absent,
        )],
        0,
    );
    a_peer_sends(&mut project, me, &removal)
        .unwrap_or_else(|why| panic!("⛔ the sample could not be removed: {why}"));
    assert!(project.audio_source(sample.id).is_none());
}
