//! ⛔ **PATTERN MODE'S COPY CARRIES NO DEVICE'S OWN DATA** — R5A-5, the M3
//! closeout's fifth review round (387.2, 2026-10-31).
//!
//! ▶ `Project::listening_copy` is rebuilt after every edit while pattern mode
//! is on, and `Track::to_listen` kept every stock device's `state` (up to
//! 64 KiB each) through `DeviceChain::shared` — copied on every edit for
//! nothing: what reads the copy is the playback worker (clips, notes, drum
//! maps), the transport's loop and the automation pass (lanes, which the copy
//! has none of). ⚠ The devices that SOUND are built from the song, never from
//! the copy (`Projection::apply` is handed the song). So no device in the copy
//! holds any.

use wavelyne_project::id::{AuthorId, DeviceId};
use wavelyne_project::project::Project;
use wavelyne_project::track::{Device, DeviceKind, Domain, PluginIdentity, Track, TrackKind};
use wavelyne_project::{chain, ops};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

/// A stock device holding `bytes` of its own data — a drawn envelope, a
/// drum machine's shaped pads.
fn a_stock_device(bytes: usize) -> Device {
    Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: "drums".to_owned(),
        },
        domain: Domain::Audio,
        enabled: true,
        state: vec![3; bytes],
        params: vec![0.5; 4],
        samples: Vec::new(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    }
}

#[test]
fn no_device_in_pattern_modes_copy_holds_its_own_data() {
    let mut song = Project::new(AuthorId::new(), "Song", 0);
    let mut track = Track::new(TrackKind::Audio, "Pads");
    track.chain.devices = vec![a_stock_device(chain::MAX_DEVICE_STATE)];
    let id = track.id;
    if let Err(error) = song.commit(ops::add_track(track), 1) {
        panic!("the track is refused: {error}");
    }
    // ⚠ And a hosted plugin's blob, as Save keeps it on this machine.
    let alpha = DeviceKind::Vst3 {
        identity: PluginIdentity {
            uid: "ABCD".to_owned(),
            name: "Alpha".to_owned(),
            vendor: "V".to_owned(),
            version: "1".to_owned(),
        },
    };
    let mut plugin = a_stock_device(0);
    plugin.kind = alpha.clone();
    let plugin_id = plugin.id;
    let Some(held) = song.track(id) else {
        panic!("the track is gone");
    };
    match chain::add_device(held, plugin, 1) {
        Ok(gesture) => {
            if let Err(error) = song.commit(gesture, 2) {
                panic!("the plugin is refused: {error}");
            }
        }
        Err(refusal) => panic!("the chain refused a plugin: {refusal:?}"),
    }
    let kept = song.keep_device_state(id, plugin_id, &alpha, vec![7; 1 << 16]);
    assert!(
        matches!(kept, Ok(true)),
        "the capture was not kept: {kept:?}"
    );
    // ⚠ And the master chain's.
    let mut master = song.master_chain().clone();
    master.devices.push(a_stock_device(4_096));
    if let Err(error) = song.commit(ops::set_master_chain(master), 3) {
        panic!("the master chain is refused: {error}");
    }

    let copy = song.listening_copy(Vec::new(), 3_840);
    let held: Vec<(String, usize)> = copy
        .tracks()
        .iter()
        .flat_map(|track| track.chain.devices.iter())
        .chain(copy.master_chain().devices.iter())
        .filter(|device| !device.state.is_empty())
        .map(|device| (format!("{:?}", device.kind), device.state.len()))
        .collect();
    assert!(
        held.is_empty(),
        "⛔ pattern mode's copy, rebuilt after every edit, carries devices' own data nothing \
         that reads it reads: {held:?}"
    );
    // ⚠ The negative control: the song keeps every byte.
    assert!(
        song.tracks()
            .iter()
            .flat_map(|track| track.chain.devices.iter())
            .all(|device| !device.state.is_empty()),
        "the fixture's devices hold no data, so the copy proved nothing"
    );
}
