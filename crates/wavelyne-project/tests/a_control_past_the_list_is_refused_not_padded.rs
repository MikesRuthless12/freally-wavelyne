//! ⛔⛔ **A CONTROL PAST A DEVICE'S LIST IS REFUSED, NEVER PADDED WITH ZEROS** —
//! CRAPP5's root, RC review of 2026-09-24 (found by D2).
//!
//! ▶ `Target::DeviceParam` grew a short `params` list to fit the index it named,
//! filling the gap with `0.0`. ⚠ The model cannot know a device's defaults, and
//! zero is rarely one: on a factory instrument saved with an empty list, turning
//! control 3 wrote controls 0..2 as zero — **Engine 0, so the Cello became a
//! Wavetable** — and undo restored only control 3, so the damage outlived the
//! undo.
//!
//! ⛔ **The fix is at the model:** a `DeviceParam` whose index is past the
//! device's current list is refused with a clear error and changes nothing. A
//! short list is completed WHOLE, once, by whoever knows the defaults
//! (`chain::set_params`, which `wavelyne_app::panel::set_param` does).

use wavelyne_project::chain;
use wavelyne_project::id::{AuthorId, DeviceId, TrackId};
use wavelyne_project::op::{OpKind, Target, Value};
use wavelyne_project::ops;
use wavelyne_project::project::Project;
use wavelyne_project::track::{Device, DeviceKind, Domain, Track, TrackKind};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

/// A factory instrument saved before its defaults were seeded: NO params.
fn a_session_with_an_unseeded_instrument() -> (Project, TrackId, DeviceId) {
    let mut project = Project::new(AuthorId::new(), "Cello", 0);
    let mut track = Track::new(TrackKind::Midi, "Strings");
    let device = Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: "cello".to_owned(),
        },
        domain: Domain::Instrument,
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
    match project.commit(ops::add_track(track), 1) {
        Ok(Some(_)) => {}
        other => panic!("the fixture did not land: {other:?}"),
    }
    (project, id, device_id)
}

fn params(project: &Project, track: TrackId, device: DeviceId) -> Vec<f64> {
    project
        .track(track)
        .and_then(|held| held.chain.devices.iter().find(|found| found.id == device))
        .map(|found| found.params.clone())
        .unwrap_or_default()
}

/// ⛔⛔ **A HAND-BUILT `DeviceParam` PAST THE LIST — a peer, a file's log — IS
/// REFUSED, AND NOTHING CHANGES.**
#[test]
fn a_control_past_the_list_is_refused_and_nothing_changes() {
    let (mut project, track, device) = a_session_with_an_unseeded_instrument();
    let gesture = (
        OpKind::EditDeviceParam,
        vec![ops::edit(
            Target::DeviceParam {
                track,
                device,
                index: 3,
            },
            Value::Real(40.0),
        )],
    );
    let result = project.commit(gesture, 2);
    assert!(
        result.is_err(),
        "⛔⛔ a control past the device's list was written — and the gap below it \
         padded with zeros: {result:?} → {:?}",
        params(&project, track, device)
    );
    assert!(
        params(&project, track, device).is_empty(),
        "⛔ and nothing changed"
    );
}

/// ⛔ **The builder does not produce what the model refuses.**
#[test]
fn the_builder_will_not_build_a_control_past_the_list() {
    let (project, track, device) = a_session_with_an_unseeded_instrument();
    let Some(found) = project.track(track) else {
        panic!("the track is there");
    };
    assert!(
        chain::set_param(found, device, 3, 40.0).is_none(),
        "⛔ `chain::set_param` built a write past the list"
    );
}

/// ⚠ **THE NEGATIVE CONTROL.** A list completed whole first — what the panel
/// does — then takes a single-control turn as before, and undo of that turn
/// puts back that one control.
#[test]
fn a_completed_list_still_takes_a_turn() {
    let (mut project, track, device) = a_session_with_an_unseeded_instrument();
    let Some(found) = project.track(track) else {
        panic!("the track is there");
    };
    let Some(complete) = chain::set_params(found, device, vec![2.0, 0.1, -6.0, 20.0]) else {
        panic!("the device is there");
    };
    match project.commit(complete, 2) {
        Ok(Some(_)) => {}
        other => panic!("the whole list did not land: {other:?}"),
    }
    let Some(found) = project.track(track) else {
        panic!("the track is there");
    };
    let Some(turn) = chain::set_param(found, device, 3, 40.0) else {
        panic!("a control inside the list was refused");
    };
    match project.commit(turn, 3) {
        Ok(Some(_)) => {}
        other => panic!("the turn did not land: {other:?}"),
    }
    assert_eq!(params(&project, track, device), vec![2.0, 0.1, -6.0, 40.0]);
}
