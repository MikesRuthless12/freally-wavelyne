//! ⛔⛔ **A WHOLE-ENTITY WRITE AND A FIELD WRITE ON THE SAME ENTITY CONVERGE ON
//! EVERY MACHINE** — CRPA8, RC review of 2026-09-24.
//!
//! ▶ Last-writer-wins was keyed on the EXACT `Target`. ⚠ But `Target::Track{T}`
//! and `Target::TrackField{T, GainDb}` are the same fader: a whole-track write
//! (a device bypassed, a send added, a group folded) carries the gain as well.
//! Two peers — one dragging the fader, one bypassing a plugin — wrote two
//! different targets, neither superseded the other, and each machine ended with
//! whichever it happened to apply LAST. ⛔ **Permanently different projects, with
//! no error anywhere.** The same held for `Clip`/`ClipField` and
//! `TempoMap`/`Tempo`.
//!
//! # ⛔ The rule, precisely
//!
//! Every leaf value takes the newest write that COVERS it — a write to the field
//! itself, or to any entity it sits inside — by `(lamport, author)`.
//!
//! - A field write older than a later whole-entity write loses outright.
//! - A whole-entity write older than a later field write still lands, but the
//!   newer field keeps its value: the incoming entity is rebased onto what this
//!   machine already holds for that field, which is by induction the newest.
//!
//! ▶ Both halves are needed. Dropping the older whole write instead would lose
//! the bypass on one machine and keep it on the other.

use wavelyne_project::id::{AuthorId, DeviceId, TrackId};
use wavelyne_project::kumite::Battle;
use wavelyne_project::op::Operation;
use wavelyne_project::peer::PeerId;
use wavelyne_project::project::Project;
use wavelyne_project::sync::{Permissions, Sync, Verdict};
use wavelyne_project::takeover::Grants;
use wavelyne_project::track::{Device, DeviceKind, Domain, Track};
use wavelyne_project::{chain, ops, TrackKind};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

/// One machine in the room: its project, its last-writer-wins table, and who
/// is sitting at it.
struct Machine {
    project: Project,
    sync: Sync,
    me: AuthorId,
    channel: PeerId,
}

impl Machine {
    fn from(base: &Project, channel: &str) -> Self {
        let me = AuthorId::new();
        let mut project = base.clone();
        project.reauthor(me);
        let mut sync = Sync::new();
        // ⚠ What `Session::set_sharing` does when a room opens.
        for operation in project.log().operations() {
            sync.wrote(operation);
        }
        Self {
            project,
            sync,
            me,
            channel: PeerId::new(channel),
        }
    }

    /// A local gesture: committed, and recorded in the table like the app does.
    fn commit(&mut self, gesture: ops::Gesture) -> Operation {
        let operation = match self.project.commit(gesture, 1) {
            Ok(Some(operation)) => operation,
            other => panic!("the local gesture did not land: {other:?}"),
        };
        self.sync.wrote(&operation);
        operation
    }

    /// A peer's operation arriving, exactly as `Session::admit` handles it.
    fn receive(&mut self, operation: &Operation, from: &PeerId) {
        let Ok(raw) = serde_json::to_string(operation) else {
            panic!("an operation serialises");
        };
        let grants = Grants::default();
        let battle = Battle::default();
        let clock = self.project.log().lamport();
        let verdict = self.sync.admit(
            &raw,
            from,
            self.me,
            clock,
            Permissions {
                grants: &grants,
                tracks: &self.project,
                battle: &battle,
                clips: &self.project,
            },
        );
        let verdict = match verdict {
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

fn a_base() -> (Project, TrackId, DeviceId) {
    let mut project = Project::new(AuthorId::new(), "Room", 0);
    let mut track = Track::new(TrackKind::Audio, "Vocal");
    let device = Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: "compressor".to_owned(),
        },
        domain: Domain::Audio,
        enabled: true,
        state: Vec::new(),
        params: Vec::new(),
        samples: Vec::new(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    };
    let device_id = device.id;
    track.chain.devices.push(device);
    let id = track.id;
    match project.commit(ops::add_track(track), 0) {
        Ok(Some(_)) => {}
        other => panic!("the base did not build: {other:?}"),
    }
    (project, id, device_id)
}

fn bypass(machine: &Machine, track: TrackId, device: DeviceId) -> ops::Gesture {
    let Some(held) = machine.project.track(track) else {
        panic!("the track is there");
    };
    match chain::set_enabled(held, device, false) {
        Some(gesture) => gesture,
        None => panic!("the device is there"),
    }
}

fn state(machine: &Machine, track: TrackId) -> (f32, bool) {
    let Some(held) = machine.project.track(track) else {
        panic!("the track is there");
    };
    (held.gain_db, held.chain.devices[0].enabled)
}

/// ⛔⛔ **THE FADER IS NEWER THAN THE BYPASS.** Both machines keep the fader
/// AND the bypass — the older whole-track write lands, rebased.
#[test]
fn a_newer_fader_and_an_older_bypass_converge_on_both_machines() {
    let (base, track, device) = a_base();
    let mut ada = Machine::from(&base, "aaaaaaaaaaaaaaaa");
    let mut kai = Machine::from(&base, "bbbbbbbbbbbbbbbb");

    let gesture = bypass(&kai, track, device);
    let bypassed = kai.commit(gesture);
    // ⚠ Ada's clock is further on, so her fader is the newer write.
    ada.project.observe(bypassed.lamport + 5);
    let fader = ada.commit(ops::set_track_gain(track, -9.0));
    assert!(fader.lamport > bypassed.lamport);

    let (from_ada, from_kai) = (ada.channel.clone(), kai.channel.clone());
    ada.receive(&bypassed, &from_kai);
    kai.receive(&fader, &from_ada);

    assert_eq!(
        state(&ada, track),
        state(&kai, track),
        "⛔⛔ the two machines disagree about the track — permanently"
    );
    assert_eq!(
        state(&ada, track),
        (-9.0, false),
        "⚠ the newer fader AND the bypass both stand"
    );
}

/// ⛔⛔ **THE BYPASS IS NEWER THAN THE FADER.** The older fader loses outright
/// on the machine where it arrives second, and on the other it was overwritten.
#[test]
fn an_older_fader_and_a_newer_bypass_converge_on_both_machines() {
    let (base, track, device) = a_base();
    let mut ada = Machine::from(&base, "aaaaaaaaaaaaaaaa");
    let mut kai = Machine::from(&base, "bbbbbbbbbbbbbbbb");

    let fader = ada.commit(ops::set_track_gain(track, -9.0));
    kai.project.observe(fader.lamport + 5);
    let gesture = bypass(&kai, track, device);
    let bypassed = kai.commit(gesture);
    assert!(bypassed.lamport > fader.lamport);

    let (from_ada, from_kai) = (ada.channel.clone(), kai.channel.clone());
    ada.receive(&bypassed, &from_kai);
    kai.receive(&fader, &from_ada);

    assert_eq!(
        state(&ada, track),
        state(&kai, track),
        "⛔⛔ the two machines disagree about the track — permanently"
    );
    assert_eq!(
        state(&ada, track),
        (0.0, false),
        "⚠ the newer whole-track write carried the gain it saw, and it wins"
    );
}

/// ⛔ **The same rule one entity along: a clip's length and its colour.**
#[test]
fn a_newer_trim_and_an_older_recolour_converge_on_both_machines() {
    let (mut base, track, _) = a_base();
    let source = wavelyne_project::source::MidiSource::empty("Loop", 3840);
    let source_id = source.id;
    let _ = base.commit(ops::add_midi_source(source), 0);
    let placed = match base.commit(ops::place_pattern(track, source_id, 0, 7680, "Loop"), 0) {
        Ok(Some(operation)) => operation,
        other => panic!("the clip did not land: {other:?}"),
    };
    let Some(clip) = placed.edits.iter().find_map(|edit| match &edit.after {
        wavelyne_project::Value::Clip(clip) => Some(clip.id),
        _ => None,
    }) else {
        panic!("the operation placed a clip");
    };

    let mut ada = Machine::from(&base, "aaaaaaaaaaaaaaaa");
    let mut kai = Machine::from(&base, "bbbbbbbbbbbbbbbb");

    let recolour = match ops::set_clip_color(&kai.project, clip, Some(0x00FF_0000)) {
        Some(gesture) => gesture,
        None => panic!("the clip is there"),
    };
    let recoloured = kai.commit(recolour);
    ada.project.observe(recoloured.lamport + 5);
    let trimmed = ada.commit(ops::trim_clip(&ada.project, clip, 0, 3840, 0));

    let (from_ada, from_kai) = (ada.channel.clone(), kai.channel.clone());
    ada.receive(&recoloured, &from_kai);
    kai.receive(&trimmed, &from_ada);

    let read = |machine: &Machine| {
        machine
            .project
            .clip(clip)
            .map(|clip| (clip.length_ticks, clip.color))
    };
    assert_eq!(read(&ada), read(&kai), "⛔⛔ the two machines disagree");
    assert_eq!(read(&ada), Some((3840, Some(0x00FF_0000))));
}
