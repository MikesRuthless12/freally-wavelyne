//! ⛔⛔ **THE GROUP'S ONE DOT REACHES THE SOUND** — TASK-102.
//!
//! ▶ **Owner, 2026-09-04:** *"when you group the effects/plugins together that
//! it's just one dot that fills and is hollow when it is on and off for the
//! entire group."*
//!
//! ⛔ **The failure this file exists for is the one this project keeps
//! shipping**: a switch that is drawn, stored, undoable, translated into
//! eighteen languages — and never read by the thing that makes the sound. The
//! model tests in `wavelyne_project::groups` prove the *state* changes; this proves
//! the **projection into the engine** changes with it.
//!
//! ⚠ It asserts on the plan rather than on samples for the reason the rest of
//! this crate's seam tests do: what a device does to audio is `wavelyne-dsp`'s
//! business, and what reaches the graph at all is this seam's.

// ⚠ Workspace dependencies this test does not use. ⛔ An integration test binary
// links the whole crate's dependency list, so `unused_crate_dependencies` fires
// on every one it does not name — and CI runs clippy with `-D warnings`.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

use wavelyne_app::mixer::Projection;
use wavelyne_audio::mixer::Mixer;
use wavelyne_project::groups;
use wavelyne_project::id::DeviceId;
use wavelyne_project::ops;
use wavelyne_project::track::{Device, DeviceKind, Domain, Track, TrackKind};
use wavelyne_project::{AuthorId, Project, TrackId};

/// A stock device that really exists, so the projection keeps it.
fn stock(type_id: &str) -> Device {
    Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: type_id.to_owned(),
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

/// One audio track carrying three of Wavelyne's own effects.
fn a_track_with_three() -> (Project, TrackId, Vec<DeviceId>) {
    let mut project = Project::new(AuthorId::new(), "Groups", 0);
    let mut track = Track::new(TrackKind::Audio, "Drums");
    let devices = vec![stock("eq"), stock("compressor"), stock("reverb")];
    let ids = devices.iter().map(|device| device.id).collect();
    track.chain.devices = devices;
    let id = track.id;
    // ⚠ `match` rather than `expect`: `allow-expect-in-tests` in `clippy.toml`
    // covers `#[test]` functions and `#[cfg(test)]` modules, and an integration
    // test's free helper is neither — the same note `the_real_sandbox.rs` carries.
    match project.commit(ops::add_track(track), 0) {
        Ok(_) => {}
        Err(error) => panic!("a track is addable: {error}"),
    }
    (project, id, ids)
}

/// ⛔ **How many devices the ENGINE would run on this track.**
///
/// ⚠ **Counted off the real projection**, not off the project: the whole
/// question this file asks is whether a switch in the model reaches the thing
/// that makes the sound, and reading the model again would answer a different
/// one.
fn rendered(project: &Project, track: TrackId) -> usize {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(48_000.0);
    let mut projection = Projection::default();
    projection.apply(project, &mut mixer);

    let Some(channel) = projection.channel_of(track) else {
        return 0;
    };
    mixer
        .channels()
        .iter()
        .find(|held| held.id == channel)
        .map_or(0, |held| held.chain.len() + held.notes_chain.len())
}

#[test]
fn a_switched_off_group_takes_its_devices_out_of_the_engine() {
    let (mut project, track, ids) = a_track_with_three();
    assert_eq!(
        rendered(&project, track),
        3,
        "the three are not all running"
    );

    let gesture =
        groups::group_devices(&project, track, &[ids[0], ids[1]], "Front").expect("groups");
    project.commit(gesture, 0).expect("it applies");
    assert_eq!(
        rendered(&project, track),
        3,
        "grouping alone changed what runs"
    );

    let id = project.track(track).expect("the track").device_groups[0].id;
    let off = groups::set_group_enabled(&project, track, id, false).expect("switches");
    project.commit(off, 0).expect("it applies");

    assert_eq!(
        rendered(&project, track),
        1,
        "the group's dot did not reach the engine"
    );
}

#[test]
fn switching_it_back_on_brings_exactly_those_devices_back() {
    let (mut project, track, ids) = a_track_with_three();
    let gesture =
        groups::group_devices(&project, track, &[ids[0], ids[1]], "Front").expect("groups");
    project.commit(gesture, 0).expect("it applies");
    let id = project.track(track).expect("the track").device_groups[0].id;

    let off = groups::set_group_enabled(&project, track, id, false).expect("switches");
    project.commit(off, 0).expect("it applies");
    let on = groups::set_group_enabled(&project, track, id, true).expect("switches");
    project.commit(on, 0).expect("it applies");

    assert_eq!(rendered(&project, track), 3);
}

#[test]
fn a_device_bypassed_inside_a_group_stays_bypassed_after_the_group_comes_back() {
    // ⛔⛔ **The reason the group's switch is its own field.** A dot that wrote
    // the members' switches would switch this one back on, and the producer's
    // deliberate bypass would be gone with no way to know it ever existed.
    let (mut project, track, ids) = a_track_with_three();
    let gesture =
        groups::group_devices(&project, track, &[ids[0], ids[1]], "Front").expect("groups");
    project.commit(gesture, 0).expect("it applies");

    let mut with_bypass = project.track(track).expect("the track").clone();
    with_bypass.chain.devices[1].enabled = false;
    project
        .commit(ops::replace_track(with_bypass), 0)
        .expect("it applies");
    assert_eq!(rendered(&project, track), 2, "the bypass did not take");

    let id = project.track(track).expect("the track").device_groups[0].id;
    for enabled in [false, true] {
        let gesture = groups::set_group_enabled(&project, track, id, enabled).expect("switches");
        project.commit(gesture, 0).expect("it applies");
    }

    assert_eq!(
        rendered(&project, track),
        2,
        "the group's switch overwrote a member's own bypass"
    );
}
