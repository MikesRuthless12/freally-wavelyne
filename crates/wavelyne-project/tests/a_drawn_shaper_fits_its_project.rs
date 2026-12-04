//! ⛔ **A heavily drawn Wavelyne Shaper fits its project** (TASK-654's
//! follow-up, 2026-11-15). The Shaper's own reader takes up to 512 KiB of
//! drawn curves (`wavelyne_dsp::devices::shaper::state::MAX_STATE_BYTES`),
//! but the project refused any stock device's data past 64 KiB, so a busy
//! drawing was turned away with "the curves are too large to keep" while the
//! device itself would have read it whole. The project's bound is now the
//! largest any stock device reads (each device's own reader still refuses
//! what it cannot read); this pins both edges.

use wavelyne_project::id::{AuthorId, DeviceId, TrackId};
use wavelyne_project::project::Project;
use wavelyne_project::track::{Device, DeviceKind, Domain, Track};
use wavelyne_project::{chain, ops, TrackKind};

use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

fn a_shaper_on_a_track() -> (Project, TrackId, DeviceId) {
    let mut project = Project::new(AuthorId::new(), "Drawn", 0);
    let mut track = Track::new(TrackKind::Audio, "Drums");
    let shaper = Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: "shaper".to_owned(),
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
    let id = shaper.id;
    track.chain.devices.push(shaper);
    let track_id = track.id;
    match project.commit(ops::add_track(track), 0) {
        Ok(Some(_)) => {}
        other => panic!("the base did not build: {other:?}"),
    }
    (project, track_id, id)
}

#[test]
fn a_shapers_three_hundred_kilobyte_drawing_lands() {
    let (mut project, track, shaper) = a_shaper_on_a_track();
    let block = vec![b' '; 300 * 1024];
    let Some(found) = project.track(track) else {
        panic!("the track is gone");
    };
    let Some(edit) = chain::set_device_state(found, shaper, block.clone()) else {
        panic!("a 300 KiB drawing was refused, though the Shaper reads up to 512 KiB");
    };
    match project.commit(
        (wavelyne_project::op::OpKind::EditDeviceParam, vec![edit]),
        1,
    ) {
        Ok(Some(_)) => {}
        other => panic!("the drawing did not land: {other:?}"),
    }
    let kept = project
        .track(track)
        .and_then(|found| found.chain.devices.iter().find(|held| held.id == shaper))
        .map(|held| held.state.len());
    assert_eq!(kept, Some(300 * 1024));
}

#[test]
fn a_block_past_what_any_stock_device_reads_is_still_refused() {
    let (project, track, shaper) = a_shaper_on_a_track();
    let Some(found) = project.track(track) else {
        panic!("the track is gone");
    };
    const { assert!(chain::MAX_DEVICE_STATE >= 512 * 1024) };
    assert!(
        chain::set_device_state(found, shaper, vec![b' '; chain::MAX_DEVICE_STATE + 1]).is_none(),
        "a block past the bound must be refused at the edge"
    );
}
