//! ⛔⛔ **A STOCK DEVICE'S OWN DATA IS ITS OWN EDIT — one undo step, the
//! device's grain, and it crosses a room like any other edit** (TASK-378,
//! stage 2: `Wavelyne Modelled Synth`'s hand-drawn envelopes).
//!
//! ▶ A drawn shape is a list of points and a device's controls are numbers,
//! so the shapes live in `Device::state`, written through
//! `Target::DeviceState`. These hold what that target promises:
//!
//! - it writes the block and nothing else on the track, and undo puts the
//!   block back;
//! - a block past `chain::MAX_DEVICE_STATE` is refused at the edge;
//! - in a room, a peer's rename of the track and its knob on another device
//!   survive a drawing, the drawing survives them, and both machines converge
//!   — the rebase (`patch_value`) knowing a device's data inside a whole track.

use wavelyne_project::history::History;
use wavelyne_project::id::{AuthorId, DeviceId, TrackId};
use wavelyne_project::kumite::Battle;
use wavelyne_project::op::{Operation, Target, Value};
use wavelyne_project::peer::PeerId;
use wavelyne_project::project::Project;
use wavelyne_project::sync::{Permissions, Sync, Verdict};
use wavelyne_project::takeover::Grants;
use wavelyne_project::track::{Device, DeviceKind, Domain, Track};
use wavelyne_project::{chain, ops, TrackKind};

use serde as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

fn stock(type_id: &str, domain: Domain, params: Vec<f64>) -> Device {
    Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: type_id.to_owned(),
        },
        domain,
        enabled: true,
        state: Vec::new(),
        params,
        samples: Vec::new(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    }
}

/// A project with one track: a synth whose shapes are drawn, and another
/// device beside it.
fn a_base(author: AuthorId) -> (Project, TrackId, DeviceId, DeviceId) {
    let mut project = Project::new(author, "Drawn", 0);
    let mut track = Track::new(TrackKind::Midi, "Keys");
    let synth = stock("modelled_synth", Domain::Instrument, vec![0.0, 0.0, 0.0]);
    let other = stock("compressor", Domain::Audio, vec![0.5, 0.5]);
    let (synth_id, other_id) = (synth.id, other.id);
    track.chain.devices.push(synth);
    track.chain.devices.push(other);
    let id = track.id;
    match project.commit(ops::add_track(track), 0) {
        Ok(Some(_)) => {}
        other => panic!("the base did not build: {other:?}"),
    }
    (project, id, synth_id, other_id)
}

fn device_of(project: &Project, track: TrackId, device: DeviceId) -> Device {
    match project
        .track(track)
        .and_then(|found| found.chain.devices.iter().find(|held| held.id == device))
    {
        Some(held) => held.clone(),
        None => panic!("the device is gone"),
    }
}

/// A drawing, as a gesture of its own.
fn drawing(project: &Project, track: TrackId, device: DeviceId, bytes: &[u8]) -> ops::Gesture {
    let Some(found) = project.track(track) else {
        panic!("the track is gone");
    };
    let Some(edit) = chain::set_device_state(found, device, bytes.to_vec()) else {
        panic!("the drawing was refused");
    };
    (wavelyne_project::op::OpKind::EditDeviceParam, vec![edit])
}

#[test]
fn a_drawing_writes_the_device_alone_and_undo_puts_it_back() {
    let author = AuthorId::new();
    let (mut project, track, synth, other) = a_base(author);
    let before = project.track(track).cloned();
    let gesture = drawing(&project, track, synth, b"{\"drawn\":1}");
    match project.commit(gesture, 1) {
        Ok(Some(_)) => {}
        other => panic!("the drawing did not land: {other:?}"),
    }
    assert_eq!(device_of(&project, track, synth).state, b"{\"drawn\":1}");
    assert_eq!(
        project.value_at(&Target::DeviceState {
            track,
            device: synth
        }),
        Value::State(b"{\"drawn\":1}".to_vec())
    );
    // ⚠ Nothing else on the track moved.
    assert_eq!(device_of(&project, track, other).params, vec![0.5, 0.5]);
    assert_eq!(
        device_of(&project, track, synth).params,
        vec![0.0, 0.0, 0.0]
    );
    let mut history = History::from_log(project.log().operations());
    match history.undo(&mut project, author, 2) {
        Ok(Some(_)) => {}
        other => panic!("the undo did not apply: {other:?}"),
    }
    assert_eq!(
        project.track(track).cloned(),
        before,
        "⛔ undo did not put the device back"
    );
}

#[test]
fn a_block_past_the_bound_is_refused_and_a_device_not_there_is_no_edit() {
    let (mut project, track, synth, _) = a_base(AuthorId::new());
    let Some(found) = project.track(track).cloned() else {
        panic!("the track is gone");
    };
    assert!(
        chain::set_device_state(&found, synth, vec![b' '; chain::MAX_DEVICE_STATE + 1]).is_none(),
        "the chain helper took a block past the bound"
    );
    assert!(chain::set_device_state(&found, DeviceId::new(), vec![1]).is_none());
    // ⛔ And the edge itself, against a hostile file or peer that skipped it.
    let hostile = (
        wavelyne_project::op::OpKind::EditDeviceParam,
        vec![ops::edit(
            Target::DeviceState {
                track,
                device: synth,
            },
            Value::State(vec![b' '; chain::MAX_DEVICE_STATE + 1]),
        )],
    );
    assert!(
        project.commit(hostile, 1).is_err(),
        "⛔ a block past the bound was written"
    );
    assert!(device_of(&project, track, synth).state.is_empty());
}

#[test]
fn its_parent_is_the_track_so_a_whole_track_write_meets_it() {
    let (track, device) = (TrackId::new(), DeviceId::new());
    assert_eq!(
        Target::DeviceState { track, device }.parent(),
        Some(Target::Track { id: track })
    );
    assert!(
        !Target::DeviceState { track, device }.is_continuous(),
        "a drawing is a gesture, not a drag frame"
    );
}

// ── Two machines in a room ───────────────────────────────────────────────────

struct Machine {
    project: Project,
    sync: Sync,
    me: AuthorId,
}

impl Machine {
    fn from(base: &Project) -> Self {
        let me = AuthorId::new();
        let mut project = base.clone();
        project.reauthor(me);
        let mut sync = Sync::new();
        for operation in project.log().operations() {
            sync.wrote(operation);
        }
        Self { project, sync, me }
    }

    fn commit(&mut self, gesture: ops::Gesture) -> Operation {
        let committed = match self.project.commit_sending(gesture, 1) {
            Ok(Some(committed)) => committed,
            other => panic!("the gesture did not land: {other:?}"),
        };
        let sent = committed.sent().clone();
        self.sync.wrote(&sent);
        sent
    }

    fn receive(&mut self, operation: &Operation, from: &PeerId) {
        let Ok(raw) = serde_json::to_string(operation) else {
            panic!("an operation serialises");
        };
        self.hear(&raw, from);
    }

    /// ⚠ The bytes as they arrive — what `Sync::publish` put on the wire.
    fn hear(&mut self, raw: &str, from: &PeerId) {
        let grants = Grants::default();
        let battle = Battle::default();
        let clock = self.project.log().lamport();
        let verdict = match self.sync.admit(
            raw,
            from,
            self.me,
            clock,
            Permissions {
                grants: &grants,
                tracks: &self.project,
                battle: &battle,
                clips: &self.project,
            },
        ) {
            Ok(verdict) => verdict,
            Err(error) => panic!("the peer's operation was refused: {error}"),
        };
        self.project.observe(verdict.operation().lamport);
        if let Verdict::Apply(operation) = verdict {
            if let Err(error) = self.project.accept(&operation) {
                panic!("the admitted operation would not apply: {error}");
            }
        }
    }
}

#[test]
fn a_drawing_crosses_the_room_and_a_peers_edits_beside_it_survive() {
    let (base, track, synth, other) = a_base(AuthorId::new());
    let mut ana = Machine::from(&base);
    let mut ben = Machine::from(&base);
    let (from_ana, from_ben) = (PeerId::new("ana"), PeerId::new("ben"));
    // ⚠ Ana's drawing is the newer write, the order in which a whole-track
    // write would have overwritten the peer.
    let later = ana.project.log().lamport() + 10;
    ana.project.observe(later);

    let renamed = ben.commit(ops::rename_track(track, "Lead"));
    let Some(found) = ben.project.track(track) else {
        panic!("the track is gone");
    };
    let Some(knob) = chain::set_param(found, other, 1, 0.9) else {
        panic!("the other device's knob was refused");
    };
    let beside = ben.commit(knob);
    let drawn = ana.commit(drawing(&ana.project, track, synth, b"{\"shape\":2}"));

    ben.receive(&drawn, &from_ana);
    ana.receive(&renamed, &from_ben);
    ana.receive(&beside, &from_ben);

    let (Some(here), Some(there)) = (ana.project.track(track), ben.project.track(track)) else {
        panic!("a machine lost the track");
    };
    assert_eq!(
        here.name, "Lead",
        "⛔ the peer's rename was overwritten by a drawing"
    );
    assert_eq!(device_of(&ana.project, track, other).params, vec![0.5, 0.9]);
    assert_eq!(
        device_of(&ben.project, track, synth).state,
        b"{\"shape\":2}",
        "⛔ the drawing did not cross the room"
    );
    assert_eq!(here, there, "⛔ the two machines hold different tracks");
}

#[test]
fn an_older_whole_track_write_does_not_take_a_newer_drawing_back() {
    // ⛔ `patch_value`: Ben's whole-track write arrives after Ana's newer
    // drawing; the drawing inside the track he sent is rebased to hers.
    let (base, track, synth, _) = a_base(AuthorId::new());
    let mut ana = Machine::from(&base);
    let mut ben = Machine::from(&base);
    let (from_ana, from_ben) = (PeerId::new("ana"), PeerId::new("ben"));
    let Some(mut whole) = ben.project.track(track).cloned() else {
        panic!("the track is gone");
    };
    whole.name = "Whole".to_owned();
    let older = ben.commit(ops::replace_track(whole));
    let later = ana.project.log().lamport() + 10;
    ana.project.observe(later);
    let drawn = ana.commit(drawing(&ana.project, track, synth, b"{\"shape\":3}"));

    ana.receive(&older, &from_ben);
    ben.receive(&drawn, &from_ana);
    for machine in [&ana, &ben] {
        assert_eq!(
            device_of(&machine.project, track, synth).state,
            b"{\"shape\":3}",
            "⛔ an older whole-track write took the drawing back"
        );
    }
    assert_eq!(ana.project.track(track), ben.project.track(track));
}

/// ⚠ A block of `bytes` bytes of printable text — a drum machine's pads block,
/// every pad shaped, is JSON — starting at `from` in the alphabet.
fn a_big_block(bytes: usize, from: usize) -> Vec<u8> {
    (0..bytes)
        .map(|at| b' ' + u8::try_from((at + from) % 95).unwrap_or(0))
        .collect()
}

/// ⛔⛔ **A WHOLE-TRACK GESTURE BESIDE A BIG BLOCK STILL REACHES THE ROOM** —
/// F2-5, the M3 review's second round, 2026-10-31.
///
/// ▶ A stock device's own data travels (R3-2) as a JSON number array — three
/// to four characters a byte — and an edit carries its value twice, `before`
/// and `after`: a 40 KiB pads block put every whole-track gesture on that
/// track (a device added, removed or bypassed) past `Sync::publish`'s
/// 256 KiB, and a drawing over a drawing too. ⚠ `Session::share` applies a
/// gesture it cannot publish anyway, so the room diverged with no error. ⛔
/// The receiver never reads a `before` but to tell an add from a change
/// (`Project::apply` records what it displaced itself), so a stock device's
/// data is left out of `before` on the wire — and the receiver lands the
/// gesture and agrees.
#[test]
fn a_whole_track_gesture_beside_a_big_block_still_reaches_the_room() {
    let (mut base, track, synth, other) = a_base(AuthorId::new());
    let block = a_big_block(40 * 1024, 0);
    match base.commit(drawing(&base, track, synth, &block), 1) {
        Ok(Some(_)) => {}
        other => panic!("the block did not land: {other:?}"),
    }
    let mut ana = Machine::from(&base);
    let mut ben = Machine::from(&base);
    let from_ben = PeerId::new("ben");

    let Some(found) = ben.project.track(track) else {
        panic!("the track is gone");
    };
    let Some(bypass) = chain::set_enabled(found, other, false) else {
        panic!("the bypass was refused");
    };
    let bypassed = ben.commit(bypass);
    let sent = Sync::publish(&bypassed);
    let Ok(raw) = sent else {
        panic!("⛔⛔ a bypass beside a 40 KiB block never reached the room: {sent:?}");
    };
    ana.hear(&raw, &from_ben);
    assert!(
        !device_of(&ana.project, track, other).enabled,
        "⛔ the bypass did not land"
    );
    assert_eq!(
        device_of(&ana.project, track, synth).state,
        block,
        "⛔ the block was lost on the way"
    );
    assert_eq!(
        ana.project.track(track),
        ben.project.track(track),
        "⛔ the two machines hold different tracks"
    );

    // ⚠ And a drawing over a 40 KiB drawing — the block in both halves.
    let redrawn = a_big_block(40 * 1024, 7);
    let drawn = ben.commit(drawing(&ben.project, track, synth, &redrawn));
    let sent = Sync::publish(&drawn);
    let Ok(raw) = sent else {
        panic!("⛔⛔ a 40 KiB drawing over another never reached the room: {sent:?}");
    };
    ana.hear(&raw, &from_ben);
    assert_eq!(device_of(&ana.project, track, synth).state, redrawn);
    assert_eq!(ana.project.track(track), ben.project.track(track));
}

// ── A room carries a stock device's data, and never a plugin's — R3-2 ────────

/// A hosted plugin carrying `state` — the vendor blob that must not travel.
fn hosted(state: &[u8]) -> Device {
    Device {
        id: DeviceId::new(),
        kind: DeviceKind::Vst3 {
            identity: wavelyne_project::track::PluginIdentity {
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

/// ⛔⛔ **A JOINING PEER HEARS THE DRAWING; A PLUGIN'S BLOB STAYS HERE** — R3-2,
/// the M3 review of 2026-10-31.
///
/// ▶ `Device::shared` cleared `state` for EVERY kind, so a room's snapshot and
/// every whole track or chain on its way out carried a stock device at its
/// defaults: a joining peer heard Wavelyne Modelled Synth's factory envelopes where the
/// producer had drawn their own, and the drum machine's pads unshaped. ⚠ A
/// stock device's state is a block this build wrote and reads back whole —
/// numbers, shapes and kit names, never a path (the samples are
/// `Device::samples`, by id) — and `Target::DeviceState` already sends the
/// same block live. ⛔ Only a HOSTED plugin's opaque blob is stripped.
#[test]
fn a_room_carries_a_stock_devices_own_data_and_strips_a_plugins() {
    const VENDOR: &[u8] = b"VENDOR-BLOB C:\\Users\\me\\Samples\\kit.wav";
    let author = AuthorId::new();
    let (mut project, track, synth, _) = a_base(author);
    let Some(mut whole) = project.track(track).cloned() else {
        panic!("the track is gone");
    };
    let plugin = hosted(VENDOR);
    let plugin_id = plugin.id;
    whole.chain.devices.push(plugin);
    match project.commit(ops::replace_track(whole), 1) {
        Ok(Some(_)) => {}
        other => panic!("the plugin did not land: {other:?}"),
    }
    match project.commit(drawing(&project, track, synth, b"{\"drawn\":1}"), 2) {
        Ok(Some(_)) => {}
        other => panic!("the drawing did not land: {other:?}"),
    }

    // ⛔ The snapshot a joiner adopts.
    let shared = project.shared();
    assert_eq!(
        device_of(&shared, track, synth).state,
        b"{\"drawn\":1}",
        "⛔⛔ a joining peer gets the synth at its default envelopes"
    );
    assert!(
        device_of(&shared, track, plugin_id).state.is_empty(),
        "⛔⛔ a hosted plugin's blob left this machine in the snapshot"
    );

    // ⛔ And a whole track on its way out, live.
    let Some(held) = project.track(track).cloned() else {
        panic!("the track is gone");
    };
    let outgoing = Operation::new(
        author,
        9,
        wavelyne_project::op::OpKind::EditTrack,
        vec![wavelyne_project::op::Edit::new(
            Target::Track { id: track },
            Value::Absent,
            Value::Track(Box::new(held)),
        )],
        0,
    )
    .shared();
    let Some(Value::Track(sent)) = outgoing.edits.first().map(|edit| edit.after.clone()) else {
        panic!("the whole-track edit is gone");
    };
    let state_of = |id: DeviceId| {
        sent.chain
            .devices
            .iter()
            .find(|each| each.id == id)
            .map(|each| each.state.clone())
    };
    assert_eq!(
        state_of(synth),
        Some(b"{\"drawn\":1}".to_vec()),
        "⛔ a whole track sent to the room lost the synth's drawing"
    );
    assert_eq!(
        state_of(plugin_id),
        Some(Vec::new()),
        "⛔⛔ a whole track sent to the room carried a plugin's blob"
    );
}

// ── The files a device plays — R3-5, R3-6 ────────────────────────────────────

/// A sample set somebody pointed a pad at.
fn a_kick() -> wavelyne_project::AudioSource {
    wavelyne_project::AudioSource {
        id: wavelyne_project::id::AudioSourceId::new(),
        name: "kick".to_owned(),
        path: Some("C:/kick.wav".to_owned()),
        embedded: false,
        channels: 1,
        sample_rate: 48_000,
        frames: 100,
        peaks_chunk: None,
        sha256: [1; 32],
        need: None,
        recorded: false,
    }
}

/// A project with a drum machine on one track, and nothing on its pads.
fn a_kit() -> (Project, TrackId, DeviceId) {
    let mut project = Project::new(AuthorId::new(), "Pads", 0);
    let mut track = Track::new(TrackKind::Midi, "Drums");
    let pads = stock("drums", Domain::Instrument, Vec::new());
    let pads_id = pads.id;
    track.chain.devices.push(pads);
    let id = track.id;
    match project.commit(ops::add_track(track), 0) {
        Ok(Some(_)) => {}
        other => panic!("the kit did not build: {other:?}"),
    }
    (project, id, pads_id)
}

/// ⛔⛔ **A SOURCE A PAD PLAYS DOES NOT LEAVE** — R3-5, the M3 review of
/// 2026-10-31: CRPA12's rule, for the second kind of user.
///
/// ▶ `source_in_use` counted the clips that play a source and nothing else, so
/// a sample only a pad or a sampler slot played could be removed — by a peer,
/// or by a per-author undo of the gesture that added it — and the slot was
/// left naming nothing: a pad that sounds nothing, with nothing to say why.
/// ⚠ Counted through the staged view: a gesture that clears the slot and
/// removes the source together is one gesture, and undoing the assignment
/// (the source and the slot, in one operation) still works.
#[test]
fn a_source_a_pad_plays_does_not_leave() {
    let author = AuthorId::new();
    let (mut project, track, pads) = a_kit();
    project.reauthor(author);
    let kick = a_kick();
    let kick_id = kick.id;
    let mut edits = ops::add_audio_source(kick).1;
    let Some(held) = project.track(track).cloned() else {
        panic!("the track is gone");
    };
    let Some(assign) = chain::set_device_samples(&held, pads, vec![Some(kick_id)]) else {
        panic!("the assignment was refused");
    };
    edits.push(assign);
    match project.commit((wavelyne_project::op::OpKind::EditDeviceParam, edits), 1) {
        Ok(Some(_)) => {}
        other => panic!("the pad did not take its sample: {other:?}"),
    }

    let removal = ops::edit(Target::AudioSource { id: kick_id }, Value::Absent);
    let removed = project.commit(
        (
            wavelyne_project::op::OpKind::EditSource,
            vec![removal.clone()],
        ),
        2,
    );
    assert!(
        matches!(removed, Err(wavelyne_project::ApplyError::InUse(_))),
        "⛔⛔ the sample a pad plays was removed: {removed:?}"
    );
    assert!(
        project.audio_source(kick_id).is_some(),
        "the source is gone"
    );
    assert_eq!(
        device_of(&project, track, pads).samples,
        vec![Some(kick_id)]
    );

    // ⚠ Clearing the slot and removing the source is one gesture.
    let Some(held) = project.track(track).cloned() else {
        panic!("the track is gone");
    };
    let Some(clear) = chain::set_device_samples(&held, pads, vec![None]) else {
        panic!("the clearing was refused");
    };
    let mut probe = project.clone();
    assert!(
        probe
            .commit(
                (
                    wavelyne_project::op::OpKind::EditDeviceParam,
                    vec![clear, removal]
                ),
                3
            )
            .is_ok(),
        "⛔ a gesture that clears the pad and removes its sample was refused"
    );

    // ⚠ And undoing the assignment takes the slot back before the source.
    let mut history = History::from_log(project.log().operations());
    match history.undo(&mut project, author, 4) {
        Ok(Some(_)) => {}
        other => panic!("the undo of the assignment did not apply: {other:?}"),
    }
    assert!(project.audio_source(kick_id).is_none());
    assert!(device_of(&project, track, pads).samples.is_empty());
}

/// ⛔⛔ **A WHOLE TRACK OR CHAIN IS HELD TO THE SLOT RULES `DeviceSamples` IS**
/// — R3-6, the M3 review of 2026-10-31 (a bound against untrusted input).
///
/// ▶ `MAX_DEVICE_SAMPLES` and "every source a slot names is in the project"
/// were checked on `Target::DeviceSamples` alone, so a whole track — a peer's,
/// a recipe's, a loaded `.wavelyne`'s log — carried five thousand slots
/// naming sources nobody had. ⛔ Checked wherever a device arrives whole now:
/// the bound in `check_chain`, the sources in the staged Track and master
/// chain arms.
#[test]
fn a_whole_track_is_held_to_the_slot_bound_and_its_sources() {
    let a_track = |slots: Vec<Option<wavelyne_project::id::AudioSourceId>>| {
        let mut track = Track::new(TrackKind::Midi, "Drums");
        let mut pads = stock("drums", Domain::Instrument, Vec::new());
        pads.samples = slots;
        track.chain.devices.push(pads);
        track
    };
    let mut project = Project::new(AuthorId::new(), "Pads", 0);
    let kick = a_kick();
    let kick_id = kick.id;
    match project.commit(ops::add_audio_source(kick), 0) {
        Ok(Some(_)) => {}
        other => panic!("the source did not land: {other:?}"),
    }

    assert!(
        project
            .commit(
                ops::add_track(a_track(vec![None; chain::MAX_DEVICE_SAMPLES + 1])),
                1
            )
            .is_err(),
        "⛔ a whole track carried more slots than a device keeps"
    );
    assert!(
        project
            .commit(
                ops::add_track(a_track(vec![Some(
                    wavelyne_project::id::AudioSourceId::new()
                )])),
                1
            )
            .is_err(),
        "⛔ a whole track carried a slot naming a source nobody has"
    );
    let mut master = wavelyne_project::track::DeviceChain::default();
    let mut sampler = stock("sampler", Domain::Audio, Vec::new());
    sampler.samples = vec![Some(wavelyne_project::id::AudioSourceId::new())];
    master.devices.push(sampler);
    assert!(
        project.commit(ops::set_master_chain(master), 1).is_err(),
        "⛔ the master chain carried a slot naming a source nobody has"
    );

    // ⚠ The honest cases still land: the bound exactly, and a source that is
    // here — or added first by the same gesture.
    let mut slots = vec![None; chain::MAX_DEVICE_SAMPLES];
    slots[0] = Some(kick_id);
    match project.commit(ops::add_track(a_track(slots)), 2) {
        Ok(Some(_)) => {}
        other => {
            panic!("⛔ a whole track at the bound, naming a source here, was refused: {other:?}")
        }
    }
    let later = a_kick();
    let later_id = later.id;
    let (kind, mut edits) = ops::add_audio_source(later);
    edits.extend(ops::add_track(a_track(vec![Some(later_id)])).1);
    match project.commit((kind, edits), 3) {
        Ok(Some(_)) => {}
        other => panic!(
            "⛔ a source and the track that plays it, in one gesture, was refused: {other:?}"
        ),
    }
}
