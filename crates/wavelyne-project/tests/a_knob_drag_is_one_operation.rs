//! ⛔⛔ **TURNING A KNOB IS ONE OPERATION CARRYING ONE NUMBER.**
//!
//! ▶ Owner report, 2026-09-06: *"playing with the knobs for an instrument did
//! nothing and it froze my app."*
//!
//! ## ⛔ What it used to do, and why that froze the application
//!
//! `chain::set_param` went through `ops::replace_track`, so **every
//! pointermove** produced:
//!
//! - `OpKind::EditTrack`, which **does not coalesce**, so every frame was its
//!   own entry in the undo log; and
//! - `Target::Track` carrying `Value::Track(Box::new(..))` — an **entire cloned
//!   track**, its whole device chain included.
//!
//! ⛔ **And every operation is appended to the crash journal on disk as it
//! happens** (`wavelyne_project::journal`). So one knob drag serialised hundreds of
//! full tracks a second onto the producer's disk, from a **synchronous** Tauri
//! command running on the UI thread. That is the freeze, and it is a disk
//! problem before it is a CPU one.
//!
//! ⚠ **The fader never had this**, which is what makes the diagnosis certain:
//! `ops::set_track_gain` writes `OpKind::Mix` — coalescing — with
//! `Value::Real(f64)`. One number, one entry per drag. The knob was the one
//! continuous gesture in the product that had neither.
//!
//! ## ⚠ Why the target had to get finer, not just the kind
//!
//! Coalescing alone would have been wrong. `Log::append_coalescing` merges only
//! when `same_targets` agrees, and over `Target::Track` **every control of every
//! device on that track is the same target** — so turning the cutoff and then
//! the resonance would have merged into one undo step and one press of `Ctrl+Z`
//! would have taken back both. `Target::DeviceParam` is per control, so a drag
//! is one step and two deliberate turns stay two.

use wavelyne_project::id::DeviceId;
use wavelyne_project::op::{Target, Value};
use wavelyne_project::project::Project;
use wavelyne_project::track::{Device, DeviceKind, Domain, PluginIdentity, Track, TrackKind};
use wavelyne_project::{chain, ops, AuthorId, TrackId};

// ⚠ Workspace dependencies this test does not use.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

/// One device in a chain. ⚠ The shape `chain.rs`'s own fixtures use.
fn a_device(domain: Domain, name: &str) -> Device {
    Device {
        id: DeviceId::new(),
        kind: DeviceKind::Clap {
            identity: PluginIdentity {
                uid: format!("com.example.{name}"),
                name: name.to_owned(),
                vendor: "Example".to_owned(),
                version: "1".to_owned(),
            },
        },
        domain,
        enabled: true,
        state: Vec::new(),
        // ⚠ **Eight controls, where it held none** — CRAPP5, RC review of
        // 2026-09-24. A single-control write past a device's list is refused
        // now rather than padded with zeros (see
        // `a_control_past_the_list_is_refused_not_padded.rs`), and every case
        // in this file is about a turn of a control the device HAS.
        params: vec![0.0; 8],
        samples: Vec::new(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    }
}

/// A project with one track carrying two devices.
fn session() -> (Project, TrackId, DeviceId, DeviceId) {
    let mut project = Project::new(AuthorId::nil(), "Knobs", 0);
    let mut track = Track::new(TrackKind::Midi, "Lead");
    let first = a_device(Domain::Instrument, "modelled_synth");
    let second = a_device(Domain::Audio, "compressor");
    let (a, b) = (first.id, second.id);
    track.chain.devices.push(first);
    track.chain.devices.push(second);
    let id = track.id;
    match project.commit(ops::add_track(track), 1) {
        Ok(Some(_)) => {}
        other => panic!("the track did not commit: {other:?}"),
    }
    (project, id, a, b)
}

/// Turns one control, and answers what the log holds afterwards.
fn turn(
    project: &mut Project,
    track: TrackId,
    device: DeviceId,
    index: usize,
    value: f64,
    at: i64,
) {
    // ⚠ **Matched rather than `expect`ed.** `clippy.toml`'s
    // `allow-unwrap-in-tests` covers a `#[test]` function and not a helper
    // beside one — the same note `an_arrangement_plays.rs` carries.
    let Some(found) = project.track(track) else {
        panic!("the track is not in the project");
    };
    let Some(gesture) = chain::set_param(found, device, index, value) else {
        panic!("that control does not exist on that device");
    };
    match project.commit(gesture, at) {
        Ok(Some(_)) | Ok(None) => {}
        Err(error) => panic!("the turn did not commit: {error:?}"),
    }
}

#[test]
fn one_move_writes_one_number_rather_than_a_whole_track() {
    // ⛔⛔ **THE FREEZE, AS AN ASSERTION ABOUT WHAT REACHES THE DISK.**
    let (mut project, track, device, _) = session();
    let found = project.track(track).expect("the track is there");
    let (kind, edits) = chain::set_param(found, device, 2, 0.75).expect("the control exists");

    assert_eq!(kind, wavelyne_project::OpKind::EditDeviceParam);
    assert_eq!(edits.len(), 1, "a knob turn is one edit");
    assert_eq!(
        edits[0].target,
        Target::DeviceParam {
            track,
            device,
            index: 2,
        },
        "⛔ a knob must address the CONTROL — over a coarser target a drag \
         either cannot coalesce or merges two different knobs"
    );
    assert!(
        matches!(edits[0].after, Value::Real(v) if (v - 0.75).abs() < f64::EPSILON),
        "⛔ a knob turn wrote {:?} rather than one number. If this is a whole \
         track again, every pointermove is serialising the entire device chain \
         into the crash journal — which is what froze the application.",
        edits[0].after
    );

    let _ = &mut project;
}

#[test]
fn a_whole_drag_is_a_single_undo_step() {
    // ⛔ **The producer's half of the same fix.** A drag emits an operation per
    // frame; undoing it one frame at a time is not a feature.
    let (mut project, track, device, _) = session();
    let before = project.log().operations().len();

    // ⚠ A drag: many moves of ONE control, as a pointer produces them.
    for step in 0..64 {
        turn(
            &mut project,
            track,
            device,
            2,
            f64::from(step) / 64.0,
            10 + i64::from(step),
        );
    }

    let after = project.log().operations().len();
    assert_eq!(
        after - before,
        1,
        "⛔ a 64-move knob drag became {} log entries. Each one is a journal \
         write on the UI thread, and each is its own press of Ctrl+Z.",
        after - before
    );
}

#[test]
fn two_different_knobs_stay_two_undo_steps() {
    // ⛔⛔ **THE HALF THAT COALESCING ALONE WOULD HAVE BROKEN.** Over
    // `Target::Track` these would have merged, because every control of every
    // device on a track is the same target — so one press of Ctrl+Z would have
    // taken back a change the producer made separately and deliberately.
    let (mut project, track, device, _) = session();
    let before = project.log().operations().len();

    turn(&mut project, track, device, 1, 0.4, 20);
    turn(&mut project, track, device, 2, 0.6, 21);

    assert_eq!(
        project.log().operations().len() - before,
        2,
        "⛔ turning two different controls merged into one undo step"
    );
}

#[test]
fn two_devices_stay_two_undo_steps() {
    // ⚠ The same rule across devices: the compressor's threshold and the
    // instrument's glide are not one gesture.
    let (mut project, track, first, second) = session();
    let before = project.log().operations().len();

    turn(&mut project, track, first, 1, 0.4, 30);
    turn(&mut project, track, second, 1, 0.6, 31);

    assert_eq!(project.log().operations().len() - before, 2);
}

#[test]
fn undo_puts_the_control_back_where_it_was() {
    // ⛔ **A finer target is only correct if it inverts.** The `apply` arm
    // answers the value that was there, and that is what undo writes back — so
    // this is the assertion that the new target did not quietly become
    // one-directional.
    let (mut project, track, device, _) = session();
    let before = project.log().operations().len();
    turn(&mut project, track, device, 3, 0.25, 40);
    // ⛔⛔ **TWO SEPARATE TURNS OF ONE CONTROL, SECONDS APART, ARE TWO UNDO
    // STEPS** — S1, review of 2026-09-25 (item 9).
    //
    // ▶ This test used to turn a DIFFERENT control in between, so the second
    // turn would be a gesture of its own. ⚠ That dodged the defect it should
    // have caught: coalescing had no time boundary at all, so two deliberate
    // turns of one knob — a minute apart, or either side of a save and reopen —
    // merged into ONE undo step, and Ctrl+Z took back both. The dodge is gone;
    // the second turn comes five seconds later, as a producer's would.
    let operation = {
        let found = project.track(track).expect("the track is there");
        let gesture = chain::set_param(found, device, 3, 0.9).expect("the control exists");
        match project.commit(gesture, 40 + 5_000) {
            Ok(Some(op)) => op,
            other => panic!("the second turn did not commit: {other:?}"),
        }
    };
    assert_eq!(
        project.log().operations().len() - before,
        2,
        "⛔⛔ two separate turns of one control merged into one undo step"
    );

    let value = |project: &Project| {
        project
            .track(track)
            .and_then(|track| track.chain.devices.iter().find(|held| held.id == device))
            .and_then(|held| held.params.get(3).copied())
            .expect("the control has a value")
    };
    assert!((value(&project) - 0.9).abs() < f64::EPSILON);

    project
        .accept(&operation.inverse(AuthorId::nil(), 99, 42))
        .expect("the inverse applies");
    assert!(
        (value(&project) - 0.25).abs() < f64::EPSILON,
        "⛔ undoing a knob turn left it at {} rather than 0.25",
        value(&project)
    );
}

#[test]
fn a_control_on_a_device_that_is_not_there_is_refused() {
    // ⚠ **A `.wavelyne` file is untrusted**, and so is anything that reaches this
    // through a command. A device that is not in the chain must be a refusal
    // rather than an edit that lands nowhere.
    let (project, track, _, _) = session();
    let found = project.track(track).expect("the track is there");
    assert!(chain::set_param(found, DeviceId::new(), 0, 0.5).is_none());
    assert!(
        chain::set_param(found, found.chain.devices[0].id, usize::MAX, 0.5).is_none(),
        "⛔ an index past the bound must be refused, not resized to"
    );
}
