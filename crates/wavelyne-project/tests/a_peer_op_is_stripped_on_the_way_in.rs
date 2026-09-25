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
use wavelyne_project::source::AudioSource;
use wavelyne_project::sync::{Permissions, Sync, Verdict};
use wavelyne_project::takeover::{Grants, TrackLookup};
use wavelyne_project::track::{Device, DeviceChain, DeviceKind, Domain, PluginIdentity, Track};
use wavelyne_project::TrackKind;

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
