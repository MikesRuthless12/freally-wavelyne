//! ⛔⛔ **WAVELYNE STORM, AS ITS FACE SEES AND EDITS IT** — Phase M9, TASK-467–469.
//!
//! The device (`wavelyne_dsp::devices::storm`) keeps its storm map — the listener, up to eight
//! zones, up to four bolts — as its own data, the block `StockDevice::load_state` reads. This is
//! the face's half:
//!
//! - [`view_of`]: the map a device holds, read as the device reads it, with each bolt's branches
//!   as the device draws them from its seed — a block that cannot be read is the default map;
//! - [`set_map`]: a whole new map, **one edit, one undo step**, checked by the device's own reader
//!   before anything is written;
//! - [`presets`] and [`apply_preset`]: the sixty-two, each its controls and its map in **one undo
//!   step**;
//! - [`layer_stems`] and [`write_layers`]: ⛔ **the render option** (TASK-460's answer): the
//!   track's storm rendered three times — its rain, its thunder, its wind — each alone from the
//!   same simulation, so the three sum to the track's own stem.

use std::path::{Path, PathBuf};

use serde::Serialize;
use ts_rs::TS;

use wavelyne_audio::export::{Format, Plan, Range};
use wavelyne_audio::mixer::{ChainSlot, Mixer};
use wavelyne_dsp::devices::storm::map::{self as storm_map, StormMap};
use wavelyne_dsp::devices::storm::{controls, presets as library, Layer};
use wavelyne_project::id::{DeviceId, TrackId};
use wavelyne_project::ops::Gesture;
use wavelyne_project::project::Project;
use wavelyne_project::track::{Device, Track};

use crate::bounce::{self, Plugins, Reading, Stem};
use crate::exporting::ExportSettings;
use crate::mixer::Projection;
use crate::plugins::{is_stock, stock_device_in};

/// Wavelyne Storm's `type_id`.
pub const TYPE_ID: &str = "storm";

/// What a refusal says when the device is not a storm.
const NOT_A_STORM: &str = "that device is not an Wavelyne Storm";

/// ⛔ **What the face draws**: the map, and each bolt's branches as the device draws them.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/", rename = "StormView")]
#[serde(rename_all = "camelCase")]
pub struct StormView {
    /// The map the device plays.
    pub map: StormMap,
    /// Per bolt, its branches (the trunk is the map's own points), each a path seen from above.
    pub branches: Vec<Vec<Vec<storm_map::Point>>>,
}

/// ⛔ **One preset, as the face's list names it.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(
    export,
    export_to = "../../../src/bindings/",
    rename = "StormPresetEntry"
)]
#[serde(rename_all = "camelCase")]
pub struct StormPresetEntry {
    /// Its place in the library.
    pub index: u32,
    /// Its name.
    pub name: String,
    /// Rain, Thunder or Full Storm.
    pub kind: String,
}

/// ⛔ **The map `device` holds**, or `None` for a device that is not a storm. ⚠ A block that
/// cannot be read is the default map, as the device itself plays it.
#[must_use]
pub fn map_of(device: &Device) -> Option<StormMap> {
    is_stock(device, TYPE_ID).then(|| StormMap::read(&device.state).unwrap_or_default())
}

/// ⛔ **The map and its bolts' branches**, for the face.
#[must_use]
pub fn view_of(device: &Device) -> Option<StormView> {
    let map = map_of(device)?;
    let branches = map
        .bolts
        .iter()
        .map(|bolt| {
            storm_map::channel(bolt)
                .into_iter()
                .filter(|path| path.order > 0)
                .map(|path| {
                    path.points
                        .iter()
                        .map(|p| storm_map::Point { x: p[0], y: p[1] })
                        .collect()
                })
                .collect()
        })
        .collect();
    Some(StormView { map, branches })
}

/// The storm `device` on `track`.
fn storm_in(track: &Track, device: DeviceId) -> Result<&Device, String> {
    stock_device_in(track, device, TYPE_ID, NOT_A_STORM)
}

/// ⛔⛔ **A NEW MAP, ONE UNDO STEP.** ⛔ Checked by the device's own reader first: a map it would
/// refuse — a ninth zone, a fifth bolt, a bolt of one point — is refused here in words.
///
/// # Errors
/// A sentence the face can show.
pub fn set_map(track: &Track, device: DeviceId, map: StormMap) -> Result<Gesture, String> {
    storm_in(track, device)?;
    let map = map
        .checked()
        .ok_or_else(|| "the storm cannot hold that map".to_owned())?;
    let edit = wavelyne_project::chain::set_device_state(track, device, map.encode())
        .ok_or_else(|| "that map is too large".to_owned())?;
    Ok((wavelyne_project::op::OpKind::EditDeviceParam, vec![edit]))
}

/// ⛔ **The library**, in its order: rain, thunder, full storms.
#[must_use]
pub fn presets() -> Vec<StormPresetEntry> {
    library::all()
        .into_iter()
        .enumerate()
        .map(|(index, preset)| StormPresetEntry {
            index: u32::try_from(index).unwrap_or(u32::MAX),
            name: preset.name.to_owned(),
            kind: preset.kind.name().to_owned(),
        })
        .collect()
}

/// ⛔⛔ **A PRESET, ITS CONTROLS AND ITS MAP — ONE UNDO STEP.**
///
/// # Errors
/// A sentence the face can show.
pub fn apply_preset(track: &Track, device: DeviceId, index: usize) -> Result<Gesture, String> {
    storm_in(track, device)?;
    let preset = library::at(index).ok_or_else(|| "there is no such storm preset".to_owned())?;
    let spec = wavelyne_dsp::registry::find(TYPE_ID).ok_or_else(|| NOT_A_STORM.to_owned())?;
    let values = spec.completed(&preset.values(&spec.defaults()));
    let (kind, mut edits) = wavelyne_project::chain::set_params(track, device, values)
        .ok_or_else(|| "that device is not on this track".to_owned())?;
    let map = wavelyne_project::chain::set_device_state(track, device, preset.map.encode())
        .ok_or_else(|| "that map is too large".to_owned())?;
    edits.push(map);
    Ok((kind, edits))
}

/// ⛔ `mixer` with the storm `device` on `channel`'s strip rendering only `layer`. ⚠ Its other
/// controls as they stand: an empty list is the defaults, completed before the one is moved.
/// ⛔ **The strip's instrument slot first**: an instrument is held there, not in the effects'
/// chain — the first version looked only in the chain and rendered the full storm three times
/// (its test's first red).
fn with_layer(
    mixer: &Mixer,
    channel: wavelyne_audio::mixer::ChannelId,
    device: DeviceId,
    layer: Layer,
) -> Mixer {
    let mut copy = mixer.clone();
    let key = device.to_bytes();
    if let (Some(strip), Some(spec)) = (
        copy.get_mut(channel),
        wavelyne_dsp::registry::find(TYPE_ID),
    ) {
        for slot in strip
            .instrument
            .iter_mut()
            .chain(&mut strip.notes_chain)
            .chain(&mut strip.chain)
        {
            if let ChainSlot::Stock(stock) = slot {
                if stock.type_id == TYPE_ID && stock.key == Some(key) {
                    let mut values = spec.completed(&stock.params);
                    values[controls::LAYER] = layer.choice();
                    stock.params = values;
                }
            }
        }
    }
    copy
}

/// ⛔⛔ **THE RENDER OPTION: THE TRACK'S STORM AS ITS THREE LAYERS** — rain, thunder and wind,
/// each the track soloed through its strip and the master chain with the storm rendering that
/// layer alone, mutes cleared (a muted part's stem is its sound, `companion::export`'s rule).
/// ⚠ The same simulation in each, so the three sum to the track's own stem.
///
/// # Errors
/// A sentence the face can show.
#[allow(clippy::too_many_arguments)]
pub fn layer_stems(
    project: &Project,
    mixer: &Mixer,
    projection: &Projection,
    track: TrackId,
    device: DeviceId,
    sample_rate: u32,
    tail_frames: usize,
    plugins: &mut dyn Plugins,
) -> Result<Vec<Stem>, String> {
    let held = project
        .track(track)
        .ok_or_else(|| "that track is not in the project".to_owned())?;
    storm_in(held, device)?;
    let channel = projection
        .channel_of(track)
        .ok_or_else(|| "that track has no strip yet".to_owned())?;
    let mut unmuted = mixer.clone();
    unmuted.clear_mutes();
    let mut stems = Vec::with_capacity(Layer::STEMS.len());
    for layer in Layer::STEMS {
        let soloed = with_layer(&unmuted, channel, device, layer);
        let samples = bounce::render_hosted(
            project,
            &soloed,
            projection,
            sample_rate,
            Some(track),
            Reading::Audible,
            tail_frames,
            plugins,
            &|_| {},
        )
        .map_err(|error| error.to_string())?;
        stems.push(Stem {
            track: Some(track),
            name: format!("{} - {}", held.name, layer.name()),
            samples,
            sample_rate,
        });
    }
    Ok(stems)
}

/// ⛔ **The three layers, written as WAVs into `folder`** at the export settings' depth — one
/// file each, named for the track and the layer. Answers where each went.
///
/// ⛔⛔ **Through the export's own writer** (`wavelyne_audio::export::FileWriter`, review 425.2's
/// rule) — R5-4 (488.2). ▶ This was `fs::write`, which opens the name and truncates whatever it
/// finds: a link planted at a layer's name (a shared or synced export folder) had the layer
/// written into the file the link names, outside the folder. ⚠ Now a temporary of its own is
/// made new beside it and renamed into place, so a link there is replaced, never followed, and a
/// failed write leaves nothing behind.
///
/// # Errors
/// A sentence the face can show.
pub fn write_layers(
    stems: &[Stem],
    folder: &Path,
    settings: &ExportSettings,
) -> Result<Vec<PathBuf>, String> {
    let delivery = crate::dragout::Delivery::of(settings);
    let mut written = Vec::with_capacity(stems.len());
    for stem in stems {
        let path = folder.join(format!("{}.wav", crate::companion::safe(&stem.name)));
        let plan = Plan {
            path: path.clone(),
            format: Format::Wav,
            depth: delivery.depth,
            sample_rate: stem.sample_rate,
            channels: bounce::CHANNELS,
            range: Range::all(),
            dither: delivery.dither,
        };
        let refused =
            |error: wavelyne_audio::export::ExportError| format!("{}: {error}", path.display());
        let mut writer = wavelyne_audio::export::FileWriter::create(&plan).map_err(refused)?;
        writer.push(&stem.samples).map_err(refused)?;
        writer.finish().map_err(refused)?;
        written.push(path);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch folder of this test's own.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "wavelyne-storm-layers-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        dir
    }

    /// ⛔⛔ **R5-4 (488.2): A LAYER IS WRITTEN BESIDE WHAT HOLDS ITS NAME, NEVER THROUGH IT** —
    /// review 425.2's rule for every export (`wavelyne_audio::export::FileWriter`).
    ///
    /// ▶ `fs::write` opened the layer's name and truncated whatever it found: a link planted
    /// there — a hard link here, which Windows makes without privilege; a symbolic one on macOS
    /// and Linux — had the rain written into the file it names, outside the export folder.
    #[test]
    fn a_layer_is_written_beside_a_link_at_its_name_never_through_it() {
        let dir = scratch("link");
        let folder = dir.join("exports");
        std::fs::create_dir_all(&folder).expect("the export folder");
        let precious = dir.join("precious.wav");
        std::fs::write(&precious, b"the producer's own").expect("written");
        // ⚠ One file, two names: the second where the rain layer will go.
        let at = folder.join("Storm - Rain.wav");
        std::fs::hard_link(&precious, &at).expect("a link");
        let stems = [Stem {
            track: None,
            name: "Storm - Rain".to_owned(),
            samples: vec![0.25; 96],
            sample_rate: 48_000,
        }];
        let written = write_layers(&stems, &folder, &ExportSettings::default()).expect("the layer");
        assert_eq!(written, vec![at.clone()]);
        assert_eq!(
            std::fs::read(&precious).expect("still there"),
            b"the producer's own",
            "⛔ the layer was written through the link into a file outside the folder"
        );
        assert!(std::fs::read(&at).expect("the layer").starts_with(b"RIFF"));
        let left: Vec<_> = std::fs::read_dir(&folder)
            .expect("listed")
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(left.len(), 1, "a temporary was left behind: {left:?}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
