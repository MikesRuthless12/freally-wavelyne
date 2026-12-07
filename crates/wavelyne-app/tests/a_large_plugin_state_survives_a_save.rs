//! ⛔⛔ **A HOSTED PLUGIN'S LARGE STATE SURVIVES A SAVE AND A REOPEN, BYTE
//! FOR BYTE** — TASK-361, TASK-361F, TASK-361H: *"its state is saved in the
//! project"*.
//!
//! ▶ The three plugins Wavelyne ships keep more than knob positions: MIDI
//! Master a song's worth of parts, Flipcopy the bars it scanned from a track
//! (sixteen bars of stereo audio is megabytes), Takelight a whole chain. The
//! sandbox carries a state up to `MAX_STATE_BYTES` as raw frames
//! (`wavelyne-hostproc`'s gates hold that at the limit); this holds the other
//! half — the `.wavelyne` file — at the same order of size, through the
//! same `io::save` and `io::open` the application's Save and Open call.
//!
//! ⚠ The state is not a pattern a writer could compress or truncate and still
//! get right: every byte differs from its neighbours.

use wavelyne_project::id::{AuthorId, DeviceId, TrackId};
use wavelyne_project::track::{Device, DeviceKind, Domain, PluginIdentity, Track, TrackKind};
use wavelyne_project::{io, ops, Project};

// ⚠ An integration test binary links the whole crate's dependency list — see
// the note in `wavelyne-audio`'s `audio_thread.rs`.
use engine as _;
use freally_extract as _;
use freally_library as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_app as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

/// ⚠ **Sixteen mebibytes** — sixteen bars of stereo float audio at 48 kHz
/// and 120 bpm is about twelve, which is what a scan Flipcopy keeps can be.
const STATE_BYTES: usize = 16 * 1024 * 1024;

/// Bytes no two neighbours of which agree — an xorshift, seeded.
fn a_state() -> Vec<u8> {
    let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
    (0..STATE_BYTES)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed.to_le_bytes()[3]
        })
        .collect()
}

/// A project with one vocal track carrying Takelight, holding `state`.
fn a_project(state: Vec<u8>) -> (Project, TrackId, DeviceId) {
    let mut project = Project::new(AuthorId::new(), "Vocal", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let track_id = track.id;
    if !matches!(project.commit(ops::add_track(track), 0), Ok(Some(_))) {
        panic!("the track did not commit");
    }
    let device = Device {
        id: DeviceId::new(),
        kind: DeviceKind::Clap {
            identity: PluginIdentity {
                uid: "com.freallyproducts.takelight".to_owned(),
                name: "Freally Takelight".to_owned(),
                vendor: "Freally".to_owned(),
                version: "0.6.1".to_owned(),
            },
        },
        domain: Domain::Audio,
        enabled: true,
        state,
        params: Vec::new(),
        samples: Vec::new(),
        preset_name: None,
        group: None,
        latency_samples: 0,
    };
    let device_id = device.id;
    let Some(found) = project.track(track_id) else {
        panic!("the track that was just added is not there");
    };
    let Ok(gesture) = wavelyne_project::chain::add_device(found, device, 0) else {
        panic!("the chain refused the plugin");
    };
    if !matches!(project.commit(gesture, 1), Ok(Some(_))) {
        panic!("the plugin did not commit");
    }
    (project, track_id, device_id)
}

/// ⛔⛔ **THE GATE: SAVED, OPENED, AND THE SAME BYTES.**
#[test]
fn a_large_plugin_state_comes_back_byte_for_byte() {
    let state = a_state();
    let (project, track, device) = a_project(state.clone());
    let folder = std::env::temp_dir().join(format!("wavelyne-large-state-{}", DeviceId::new()));
    std::fs::create_dir_all(&folder).expect("a scratch folder");
    let path = folder.join("Vocal.wavelyne");

    let started = std::time::Instant::now();
    io::save(&project, &path, &serde_json::Map::new()).expect("⛔ the project did not save");
    let opened = io::open(&path).expect("⛔ the project did not open again");
    let took = started.elapsed();

    let held = opened
        .project
        .track(track)
        .and_then(|found| found.chain.devices.iter().find(|held| held.id == device))
        .map(|held| held.state.clone());
    let _ = std::fs::remove_dir_all(&folder);
    let Some(held) = held else {
        panic!("⛔ the plugin is not on its track after the reopen");
    };
    assert_eq!(
        held.len(),
        state.len(),
        "⛔ the state came back a different size"
    );
    assert!(
        held == state,
        "⛔ the state came back with different bytes in it"
    );
    // ⚠ Not a benchmark — a ceiling a hang or a quadratic would cross.
    assert!(
        took < std::time::Duration::from_secs(60),
        "a {STATE_BYTES}-byte state took {took:?} to save and open"
    );
}
