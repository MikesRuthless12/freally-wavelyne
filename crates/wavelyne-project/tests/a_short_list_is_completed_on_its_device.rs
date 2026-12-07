//! ⛔⛔ **A KNOB ON A DEVICE WHOSE LIST WAS NEVER WRITTEN IS ONE UNDO STEP, AND
//! TOUCHES THAT DEVICE ONLY** — review of 2026-09-25 (R3, item 3).
//!
//! ▶ A device saved before its controls were written has a SHORT `params`
//! list. `chain::set_param` refuses a control past it (CRAPP5), so the app
//! completed the list first — with `chain::set_params`, a whole-TRACK write.
//! Two defects followed:
//!
//! - **Undo.** The completion was `EditTrack` and the drag's later frames
//!   `EditDeviceParam`: two operations, so the first press of undo went to the
//!   first frame's value — a value the producer never chose.
//! - **The room.** A whole-track snapshot under last-writer-wins overwrote a
//!   peer's concurrent rename, bypass or other device's edit, on every machine.
//!
//! ⛔ `chain::set_param_completing` writes [`Target::DeviceParams`] — one
//! device's list, inside the track and around its controls — and the knob, in
//! one `EditDeviceParam`; every later frame coalesces into it.

use wavelyne_project::history::History;
use wavelyne_project::id::{AuthorId, DeviceId, TrackId};
use wavelyne_project::kumite::Battle;
use wavelyne_project::op::{Edit, OpKind, Operation, Target, Value};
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

/// What a freshly built compressor holds — what the app hands the builder.
const FULL: [f64; 4] = [2.0, 0.1, -6.0, 20.0];

fn stock(type_id: &str, params: Vec<f64>) -> Device {
    Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: type_id.to_owned(),
        },
        domain: Domain::Audio,
        enabled: true,
        state: Vec::new(),
        params,
        samples: Vec::new(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    }
}

/// A track holding a compressor saved with ONE control written, and a second
/// device beside it; committed by `author`.
fn a_base(author: AuthorId) -> (Project, TrackId, DeviceId, DeviceId) {
    let mut project = Project::new(author, "Short", 0);
    let mut track = Track::new(TrackKind::Audio, "Vocal");
    let short = stock("compressor", vec![3.0]);
    let other = stock("compressor", vec![0.5, 0.5]);
    let (short_id, other_id) = (short.id, other.id);
    track.chain.devices.push(short);
    track.chain.devices.push(other);
    let id = track.id;
    match project.commit(ops::add_track(track), 0) {
        Ok(Some(_)) => {}
        other => panic!("the base did not build: {other:?}"),
    }
    (project, id, short_id, other_id)
}

fn params_of(project: &Project, track: TrackId, device: DeviceId) -> Vec<f64> {
    project
        .track(track)
        .and_then(|found| found.chain.devices.iter().find(|held| held.id == device))
        .map(|held| held.params.clone())
        .unwrap_or_default()
}

/// One frame of a knob drag, as the app builds it: completing while the list
/// is short, the plain control once it is full.
fn frame(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    index: usize,
    value: f64,
) -> ops::Gesture {
    let Some(found) = project.track(track) else {
        panic!("the track is gone");
    };
    let short = found
        .chain
        .devices
        .iter()
        .any(|held| held.id == device && held.params.len() < FULL.len());
    let gesture = if short {
        chain::set_param_completing(found, device, FULL.to_vec(), index, value)
    } else {
        chain::set_param(found, device, index, value)
    };
    match gesture {
        Some(gesture) => gesture,
        None => panic!("the knob was refused"),
    }
}

fn commit(project: &mut Project, gesture: ops::Gesture) -> Operation {
    match project.commit(gesture, 1) {
        Ok(Some(operation)) => operation,
        other => panic!("the gesture did not land: {other:?}"),
    }
}

#[test]
fn one_drag_on_a_short_list_is_one_operation_and_one_undo() {
    let author = AuthorId::new();
    let (mut project, track, device, _) = a_base(author);
    let before = project.log().len();
    for value in [10.0, 20.0, 30.0] {
        let gesture = frame(&project, track, device, 2, value);
        commit(&mut project, gesture);
    }
    assert_eq!(
        project.log().len() - before,
        1,
        "⛔ one knob drag on a short list is {} operations",
        project.log().len() - before
    );
    // ⚠ The saved control is kept; the rest are what a built device holds.
    assert_eq!(
        params_of(&project, track, device),
        vec![3.0, 0.1, 30.0, 20.0]
    );

    let Some(last) = project.log().last() else {
        panic!("nothing was recorded");
    };
    assert_eq!(last.kind, OpKind::EditDeviceParam);
    assert!(
        last.edits
            .iter()
            .all(|edit| !matches!(edit.target, Target::Track { .. })),
        "⛔ a knob turn wrote the whole track"
    );

    let mut history = History::from_log(project.log().operations());
    let undone = history.undo(&mut project, author, 2);
    assert!(
        matches!(undone, Ok(Some(_))),
        "the undo did not apply: {undone:?}"
    );
    assert_eq!(
        params_of(&project, track, device),
        vec![3.0],
        "⛔ one undo did not put the device back as it was saved"
    );
    let redone = history.redo(&mut project, author, 3);
    assert!(
        matches!(redone, Ok(Some(_))),
        "the redo did not apply: {redone:?}"
    );
    assert_eq!(
        params_of(&project, track, device),
        vec![3.0, 0.1, 30.0, 20.0]
    );
}

#[test]
fn a_different_knob_after_the_completion_is_its_own_undo_step() {
    // ⚠ The negative control: coalescing into a completion is for the knob it
    // completed for. Turning the cutoff and then the resonance stays two
    // decisions.
    let author = AuthorId::new();
    let (mut project, track, device, _) = a_base(author);
    let before = project.log().len();
    let gesture = frame(&project, track, device, 2, 10.0);
    commit(&mut project, gesture);
    let gesture = frame(&project, track, device, 3, 40.0);
    commit(&mut project, gesture);
    assert_eq!(
        project.log().len() - before,
        2,
        "two knobs merged into one step"
    );

    let mut history = History::from_log(project.log().operations());
    let undone = history.undo(&mut project, author, 2);
    assert!(matches!(undone, Ok(Some(_))));
    assert_eq!(
        params_of(&project, track, device),
        vec![3.0, 0.1, 10.0, 20.0]
    );
}

#[test]
fn a_short_list_is_completed_once_and_never_again() {
    let (project, track, device, other) = a_base(AuthorId::new());
    let Some(found) = project.track(track) else {
        panic!("the track is gone");
    };
    // A full list, a control past the defaults, and a device not there.
    assert!(chain::set_param_completing(found, other, vec![0.5, 0.5], 0, 1.0).is_none());
    assert!(chain::set_param_completing(found, device, FULL.to_vec(), 4, 1.0).is_none());
    assert!(chain::set_param_completing(found, DeviceId::new(), FULL.to_vec(), 0, 1.0).is_none());
}

#[test]
fn a_hostile_device_list_is_refused_like_a_hostile_control() {
    // ⛔ `Target::DeviceParams` is reachable from a `.wavelyne` file and from a
    // peer: a NaN would reach the DSP as a coefficient, and a list past the
    // bound is a file claiming a billion controls.
    let (mut project, track, device, _) = a_base(AuthorId::new());
    let target = Target::DeviceParams { track, device };
    for values in [vec![f64::NAN, 0.1], vec![0.0; chain::MAX_DEVICE_PARAMS + 1]] {
        let refused = project.commit(
            (
                OpKind::EditDeviceParam,
                vec![ops::edit(target, Value::Params(values))],
            ),
            2,
        );
        assert!(
            refused.is_err(),
            "⛔ a hostile list was applied: {refused:?}"
        );
    }
    // ⚠ Anything that is not a list lands nowhere, and an empty operation is
    // not recorded.
    let nothing = project.commit(
        (
            OpKind::EditDeviceParam,
            vec![ops::edit(target, Value::Real(1.0))],
        ),
        3,
    );
    assert!(matches!(nothing, Ok(None) | Err(_)), "{nothing:?}");
    assert_eq!(params_of(&project, track, device), vec![3.0]);
}

// ⛔⛔ **THE ROOM** — the same harness `a_whole_write_and_a_field_write_converge`
// uses: `Sync::admit`, then `Project::accept`, exactly as `Session::admit` does.

struct Machine {
    project: Project,
    sync: Sync,
    me: AuthorId,
    /// ⚠ The negative control only: send what the log RECORDED, as
    /// `Session::commit` did before F1 — the whole merged drag at every frame.
    merged_on_the_wire: bool,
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
        Self {
            project,
            sync,
            me,
            merged_on_the_wire: false,
        }
    }

    /// ⚠ What `Session::commit` does: the log keeps what it recorded, and the
    /// table and the wire take what this frame changed — F1, final review of
    /// 2026-09-25. Answers what is SENT.
    fn commit(&mut self, gesture: ops::Gesture) -> Operation {
        let committed = match self.project.commit_sending(gesture, 1) {
            Ok(Some(committed)) => committed,
            other => panic!("the gesture did not land: {other:?}"),
        };
        let sent = if self.merged_on_the_wire {
            committed.recorded().clone()
        } else {
            committed.sent().clone()
        };
        self.sync.wrote(&sent);
        sent
    }

    fn turn(&mut self, track: TrackId, device: DeviceId, index: usize, value: f64) -> Operation {
        let gesture = frame(&self.project, track, device, index, value);
        self.commit(gesture)
    }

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

    /// This producer's undo, sent like `Session::undo` sends it.
    fn undo(&mut self) -> Operation {
        let mut history = History::from_log(self.project.log().operations());
        let step = match history.undo(&mut self.project, self.me, 9) {
            Ok(Some(step)) => step,
            other => panic!("the undo did not apply: {other:?}"),
        };
        self.sync.wrote(&step.operation);
        step.operation
    }
}

#[test]
fn a_peers_rename_and_other_device_survive_a_completing_drag() {
    // ⛔ The completing drag is made the NEWER write on purpose — the order in
    // which the old whole-track completion overwrote the peer.
    let (base, track, device, other) = a_base(AuthorId::new());
    let mut ana = Machine::from(&base);
    let mut ben = Machine::from(&base);
    let (from_ana, from_ben) = (PeerId::new("ana"), PeerId::new("ben"));
    let later = ana.project.log().lamport() + 10;
    ana.project.observe(later);

    let renamed = ben.commit(ops::rename_track(track, "Lead"));
    let Some(found) = ben.project.track(track) else {
        panic!("the track is gone");
    };
    let Some(bypass) = chain::set_param(found, other, 1, 0.9) else {
        panic!("the other device's knob was refused");
    };
    let beside = ben.commit(bypass);
    // Ana, having seen neither, drags a knob on the short device: three frames,
    // every one sent as it happens — the later two as the one merged operation.
    let frames: Vec<Operation> = [10.0, 20.0, 30.0]
        .into_iter()
        .map(|value| ana.turn(track, device, 2, value))
        .collect();
    assert!(
        frames.iter().all(|each| each.id == frames[0].id),
        "the drag was not one operation on the machine that made it"
    );
    for each in &frames {
        ben.receive(each, &from_ana);
    }
    ana.receive(&renamed, &from_ben);
    ana.receive(&beside, &from_ben);

    let (Some(here), Some(there)) = (ana.project.track(track), ben.project.track(track)) else {
        panic!("a machine lost the track");
    };
    assert_eq!(
        here.name, "Lead",
        "⛔ the peer's rename was overwritten by a knob drag"
    );
    assert_eq!(
        params_of(&ana.project, track, other),
        vec![0.5, 0.9],
        "⛔ the peer's edit of another device was overwritten by a knob drag"
    );
    assert_eq!(here, there, "⛔ the two machines hold different tracks");
    assert_eq!(
        params_of(&ana.project, track, device),
        vec![3.0, 0.1, 30.0, 20.0]
    );
    // ⚠ And the two logs agree about what happened: the drag is one entry on
    // each, the frames merged on the way in.
    let count = |machine: &Machine| {
        machine
            .project
            .log()
            .operations()
            .iter()
            .filter(|each| each.id == frames[0].id)
            .count()
    };
    assert_eq!((count(&ana), count(&ben)), (1, 1));
}

#[test]
fn two_peers_completing_the_same_device_at_once_converge() {
    // ⚠ Both lists are short and both producers reach for a knob: two
    // completions of one device race. Last-writer-wins decides the list, and
    // whichever it is, every machine agrees.
    let (base, track, device, _) = a_base(AuthorId::new());
    let mut ana = Machine::from(&base);
    let mut ben = Machine::from(&base);
    let (from_ana, from_ben) = (PeerId::new("ana"), PeerId::new("ben"));

    let ana_first = ana.turn(track, device, 2, 10.0);
    let ben_first = ben.turn(track, device, 3, 40.0);
    ana.receive(&ben_first, &from_ben);
    ben.receive(&ana_first, &from_ana);
    // And each drags on, the other's completion already in.
    let ana_next = ana.turn(track, device, 2, 11.0);
    let ben_next = ben.turn(track, device, 3, 41.0);
    ana.receive(&ben_next, &from_ben);
    ben.receive(&ana_next, &from_ana);

    let (Some(here), Some(there)) = (ana.project.track(track), ben.project.track(track)) else {
        panic!("a machine lost the track");
    };
    assert_eq!(
        here, there,
        "⛔ two completions of one device left the room divided"
    );
    // ⚠ Which knob survives is the stamps' decision, and it is the same one on
    // both machines; the list is complete either way, never padded.
    let params = params_of(&ana.project, track, device);
    assert_eq!(params.len(), FULL.len());
    assert!(
        (params[0] - 3.0).abs() < 1e-9,
        "the saved control was lost: {params:?}"
    );
}

#[test]
fn a_peers_knob_on_the_same_device_mid_drag_converges() {
    // ⚠ Ben turns ANOTHER knob of the device Ana is completing, while her drag
    // is still coming in. Whatever last-writer-wins keeps, both machines keep.
    let (base, track, device, _) = a_base(AuthorId::new());
    let mut ana = Machine::from(&base);
    let mut ben = Machine::from(&base);
    let (from_ana, from_ben) = (PeerId::new("ana"), PeerId::new("ben"));

    let first = ana.turn(track, device, 2, 10.0);
    ben.receive(&first, &from_ana);
    let bens = ben.turn(track, device, 1, 0.7);
    let second = ana.turn(track, device, 2, 20.0);
    ben.receive(&second, &from_ana);
    ana.receive(&bens, &from_ben);
    let third = ana.turn(track, device, 2, 30.0);
    ben.receive(&third, &from_ana);

    let (Some(here), Some(there)) = (ana.project.track(track), ben.project.track(track)) else {
        panic!("a machine lost the track");
    };
    assert_eq!(
        here, there,
        "⛔ a knob turned mid-drag left the room divided"
    );
    assert!((params_of(&ana.project, track, device)[2] - 30.0).abs() < 1e-9);
}

/// ⛔⛔ **ANA DRAGS KNOB 2 ON A SHORT LIST WHILE BEN TURNS KNOB 1 OF THE SAME
/// DEVICE; CLEO LISTENS** — F1, final review of 2026-09-25 (A #1).
///
/// ▶ Every later frame of Ana's drag used to go out as the whole merged drag,
/// its completed list re-stamped at that frame's newer stamp — so Ben's knob,
/// turned AFTER he had received the completion, was covered by a list nobody
/// had rewritten: it snapped back to the device's default on Ben's machine and
/// Cleo's, and Ana dropped it on the way in. ⛔ The list is stamped once, at the
/// frame that completed it; every later frame carries only Ana's knob.
///
/// Answers the room: a Cleo per arrival order — Ana's channel in its order,
/// Ben's knob after the completion it was turned on, at every point after
/// that. ⚠ Every machine is checked here to hold the same track.
fn beside_a_completing_drag(merged_on_the_wire: bool) -> Room {
    let (base, track, device, _) = a_base(AuthorId::new());
    let mut ana = Machine::from(&base);
    ana.merged_on_the_wire = merged_on_the_wire;
    let mut ben = Machine::from(&base);
    let (from_ana, from_ben) = (PeerId::new("ana"), PeerId::new("ben"));

    let first = ana.turn(track, device, 2, 10.0);
    ben.receive(&first, &from_ana);
    let bens = ben.turn(track, device, 1, 0.7);
    // ⚠ Ana's clock has run on — other work of hers — so every later frame of
    // her drag is stamped ABOVE Ben's knob, whatever the two author ids are.
    ana.project.observe(ben.project.log().lamport() + 5);
    let later: Vec<Operation> = [20.0, 30.0]
        .into_iter()
        .map(|value| ana.turn(track, device, 2, value))
        .collect();
    assert!(
        later.iter().all(|frame| frame.id == first.id),
        "the drag was not one operation on the machine that made it"
    );
    for frame in &later {
        ben.receive(frame, &from_ana);
    }
    ana.receive(&bens, &from_ben);

    let anas: Vec<&Operation> = std::iter::once(&first).chain(&later).collect();
    let mut cleos = Vec::new();
    for at in 1..=anas.len() {
        let mut cleo = Machine::from(&base);
        for (index, operation) in anas.iter().enumerate() {
            if index == at {
                cleo.receive(&bens, &from_ben);
            }
            cleo.receive(operation, &from_ana);
        }
        if at == anas.len() {
            cleo.receive(&bens, &from_ben);
        }
        cleos.push(cleo);
    }

    let mut seen = vec![
        ("Ana".to_owned(), params_of(&ana.project, track, device)),
        ("Ben".to_owned(), params_of(&ben.project, track, device)),
    ];
    for (at, cleo) in cleos.iter().enumerate() {
        seen.push((
            format!("Cleo, Ben's knob after Ana's frame {}", at + 1),
            params_of(&cleo.project, track, device),
        ));
    }
    let (Some(here), Some(there)) = (ana.project.track(track), ben.project.track(track)) else {
        panic!("a machine lost the track");
    };
    assert_eq!(here, there, "⛔ Ana and Ben hold different tracks");
    for cleo in &cleos {
        assert_eq!(
            cleo.project.track(track),
            Some(here),
            "⛔ Cleo holds a different track"
        );
    }
    Room {
        seen,
        ana,
        ben,
        cleos,
        track,
        device,
    }
}

/// What [`beside_a_completing_drag`] leaves.
struct Room {
    /// Each machine's name and the device's list there.
    seen: Vec<(String, Vec<f64>)>,
    ana: Machine,
    ben: Machine,
    cleos: Vec<Machine>,
    track: TrackId,
    device: DeviceId,
}

#[test]
fn a_knob_turned_beside_a_completing_drag_survives_on_all_three_machines() {
    let Room {
        seen,
        mut ana,
        mut ben,
        mut cleos,
        track,
        device,
    } = beside_a_completing_drag(false);
    for (who, params) in &seen {
        assert_eq!(
            params,
            &vec![3.0, 0.7, 30.0, 20.0],
            "⛔⛔ Ben's knob, turned after the completion, snapped back on {who}"
        );
    }
    // ⚠ The drag is one entry, and one undo step, on the machine that made it.
    let Some(drag) = ana.project.log().operations().iter().find(|operation| {
        operation
            .edits
            .iter()
            .any(|edit| matches!(edit.target, Target::DeviceParams { .. }))
    }) else {
        panic!("the completion is not in Ana's log");
    };
    let drag = drag.id;
    assert_eq!(
        ana.project
            .log()
            .operations()
            .iter()
            .filter(|operation| operation.id == drag)
            .count(),
        1
    );

    // ⛔ And one undo puts the device back as it was saved, on every machine.
    let undo = ana.undo();
    let from_ana = PeerId::new("ana");
    ben.receive(&undo, &from_ana);
    for cleo in &mut cleos {
        cleo.receive(&undo, &from_ana);
    }
    for (who, machine) in [("Ana", &ana), ("Ben", &ben)]
        .into_iter()
        .chain(cleos.iter().map(|cleo| ("Cleo", cleo)))
    {
        assert_eq!(
            params_of(&machine.project, track, device),
            vec![3.0],
            "⛔ one undo did not put the device back as it was saved, on {who}"
        );
    }
}

/// ⚠ **The negative control**: the same room, with each later frame sent as
/// the merged drag — what `Session::commit` did before F1. ▶ If this stops
/// losing Ben's knob, the fixture above no longer reaches the defect.
#[test]
fn sending_the_merged_drag_is_what_lost_the_knob() {
    let seen = beside_a_completing_drag(true).seen;
    assert!(
        seen.iter().all(|(_, params)| params.get(1) == Some(&0.1)),
        "the fixture no longer reaches the re-stamped completion: {seen:?}"
    );
}

#[test]
fn a_control_sits_inside_its_devices_list_and_the_list_inside_its_track() {
    // ⚠ What last-writer-wins walks: a whole-track write covers the list, and
    // the list covers each control — so a completion never covers the track.
    let (project, track, device, _) = a_base(AuthorId::new());
    let edit = Edit::new(
        Target::DeviceParams { track, device },
        Value::Absent,
        Value::Params(FULL.to_vec()),
    );
    assert_eq!(
        Target::DeviceParam {
            track,
            device,
            index: 0
        }
        .parent(),
        Some(edit.target),
        "a control does not sit inside its device's list"
    );
    assert_eq!(edit.target.parent(), Some(Target::Track { id: track }));
    let _ = project;
}
