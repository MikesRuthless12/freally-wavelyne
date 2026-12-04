//! ⛔⛔ **WHAT A PRODUCER SAVED BEFORE THE RENAME STILL OPENS, SOUNDS THE SAME AND SAVES** —
//! the owner's rename of every stock device, 2026-11-12.
//!
//! ▶ *"do not call my eq Whetstone...give it normal names like Wavelyne EQ"* — and the ids
//! went with the names (`whetstone` is `eq`), the owner's choice, on one condition: old
//! projects still open. So a project is written here the way a build before the rename wrote
//! it — every renamed device on the roster, each with its controls moved off their defaults,
//! under its OLD id — and read back through the real doors:
//!
//! - a `.wavelyne` file, opened by `wavelyne_project::io::open`: every device is on its new
//!   id with the very same controls, renders bit for bit what the same device built by its
//!   new id renders, and is saved back with no old id left in the file;
//! - a chain preset, read by `wavelyne_project::chain_preset::load`;
//! - a recipe line pasted from a chat, read by `wavelyne_app::recipe::read` and previewed
//!   against the device it was pasted onto.

use std::path::PathBuf;

use wavelyne_dsp::device::Status;
use wavelyne_dsp::registry;
use wavelyne_dsp::renamed::RENAMED;
use wavelyne_dsp::testing::{render_stereo, sine, GATE_RATE};
use wavelyne_project::chain_preset;
use wavelyne_project::file::{self, ChunkKind, Directory, Writer};
use wavelyne_project::io;
use wavelyne_project::ops;
use wavelyne_project::track::{Device, DeviceChain, DeviceKind};
use wavelyne_project::{AuthorId, Project, Track, TrackKind};

// ⚠ Workspace dependencies this test does not use.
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
use wavelyne_audio as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

/// Every control of `type_id` moved off its default, in panel order — so a control that came
/// back at its default is a control that was lost.
fn moved(type_id: &str) -> Vec<f64> {
    let spec = registry::find(type_id).unwrap_or_else(|| panic!("{type_id} is on the roster"));
    spec.params
        .iter()
        .map(|param| {
            if param.choices.is_empty() {
                let span = param.max - param.min;
                let first = param.clamp(span.mul_add(0.37, param.min));
                if (first - param.default).abs() > f64::EPSILON {
                    first
                } else {
                    param.clamp(span.mul_add(0.61, param.min))
                }
            } else {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let at = param.default.round().max(0.0) as usize;
                #[allow(clippy::cast_precision_loss)]
                let next = ((at + 1) % param.choices.len()) as f64;
                next
            }
        })
        .collect()
}

/// The renamed device `new` as a project holds it, its controls moved.
fn device(new: &str, template: &Device) -> Device {
    let mut device = wavelyne_app::plugins::stock_device(new).unwrap_or_else(|| {
        // ⚠ A device the roster declares and this build does not make (`reverse_reverb`):
        // a project can still hold one, as a placeholder, and its id still has to move.
        let mut held = template.clone();
        held.kind = DeviceKind::Stock {
            type_id: new.to_owned(),
        };
        held
    });
    device.params = moved(new);
    device
}

/// One track for every renamed device, each under today's id.
fn every_renamed_device() -> Project {
    let mut project = Project::new(AuthorId::nil(), "Saved before the rename", 0);
    let template =
        wavelyne_app::plugins::stock_device("eq").unwrap_or_else(|| panic!("the EQ is stock"));
    for &(_, new) in RENAMED {
        let mut track = Track::new(TrackKind::Audio, new);
        track.chain = DeviceChain {
            devices: vec![device(new, &template)],
        };
        match project.commit(ops::add_track(track), 1) {
            Ok(Some(_)) => {}
            Ok(None) => panic!("⛔ adding {new}'s track changed nothing"),
            Err(error) => panic!("⛔ {new}'s track did not commit: {error}"),
        }
    }
    project
}

/// `json` with every stock device's id put back to the one it had before the rename.
///
/// ⚠ **Swapped as text, byte for byte everything else**: a JSON round trip would rewrite every
/// number in the file too, and a control a parser reads an ulp away is not the migration's.
fn with_old_ids(json: &str) -> (String, usize) {
    let mut text = json.to_owned();
    let mut swapped = 0;
    for &(old, new) in RENAMED {
        let today = format!("\"typeId\":\"{new}\"");
        swapped += text.matches(&today).count();
        text = text.replace(&today, &format!("\"typeId\":\"{old}\""));
    }
    (text, swapped)
}

/// `bytes` — a container with a JSON manifest — rewritten as a build before the rename wrote
/// it: the same file, every stock id the old one. ⚠ Every other chunk is carried as it was.
fn written_before_the_rename(bytes: &[u8]) -> Vec<u8> {
    let directory =
        Directory::parse(bytes).unwrap_or_else(|error| panic!("not a container: {error}"));
    let mut writer = Writer::new();
    let mut swapped = 0;
    for entry in &directory.entries {
        let payload = directory
            .payload(bytes, entry)
            .unwrap_or_else(|| panic!("a chunk outside the file"));
        if entry.kind == ChunkKind::Manifest {
            let (text, count) = with_old_ids(
                std::str::from_utf8(payload)
                    .unwrap_or_else(|error| panic!("not UTF-8 JSON: {error}")),
            );
            swapped += count;
            writer.push(entry.kind, entry.id, text.into_bytes());
        } else {
            writer.push(entry.kind, entry.id, payload.to_vec());
        }
    }
    assert!(swapped > 0, "nothing in the file was a renamed device");
    writer.finish()
}

/// The stock ids in a file's manifest that are an old one.
fn old_ids_in(bytes: &[u8]) -> Vec<String> {
    let directory =
        Directory::parse(bytes).unwrap_or_else(|error| panic!("not a container: {error}"));
    let entry = directory
        .manifest_entry()
        .unwrap_or_else(|error| panic!("no manifest: {error}"));
    let text = String::from_utf8_lossy(
        directory
            .payload(bytes, entry)
            .unwrap_or_else(|| panic!("a chunk outside the file")),
    )
    .into_owned();
    RENAMED
        .iter()
        .filter(|(old, _)| text.contains(&format!("\"typeId\":\"{old}\"")))
        .map(|(old, _)| (*old).to_owned())
        .collect()
}

/// A short stereo render of `type_id` with `params` — a different tone in each ear, so a
/// device that mixes or swaps the channels cannot pass by accident.
fn rendered(type_id: &str, params: &[f64]) -> Option<(Vec<u64>, Vec<u64>)> {
    let settings: Vec<(usize, f64)> = params.iter().copied().enumerate().collect();
    let mut device = registry::build_with(type_id, &settings, GATE_RATE, 256)?;
    let left = sine(220.0, 0.5, 4_096, GATE_RATE);
    let right = sine(330.0, 0.25, 4_096, GATE_RATE);
    let (left, right) = render_stereo(device.as_mut(), &left, &right, 256);
    let bits = |side: Vec<f64>| side.into_iter().map(f64::to_bits).collect();
    Some((bits(left), bits(right)))
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavelyne-rename-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap_or_else(|error| panic!("no scratch folder: {error}"));
    dir.join(name)
}

/// `bytes` written to a scratch file and opened through the real door.
fn opened(name: &str, bytes: &[u8]) -> wavelyne_project::file::Opened {
    let path = scratch(name);
    std::fs::write(&path, bytes).unwrap_or_else(|error| panic!("not written: {error}"));
    io::open(&path).unwrap_or_else(|error| panic!("⛔ {name} did not open: {error}"))
}

#[test]
fn a_project_saved_before_the_rename_opens_on_the_renamed_devices() {
    let today_file = file::to_bytes(&every_renamed_device(), &serde_json::Map::new());
    let old_file = written_before_the_rename(&today_file);
    assert_eq!(
        old_file_ids(&old_file),
        RENAMED.len(),
        "the old file should name every renamed device by its old id"
    );
    // ⚠ The same project saved today, opened beside it: what the old file must open as.
    let today = opened("today.wavelyne", &today_file);
    let old = opened("before-the-rename.wavelyne", &old_file);
    let (wanted, tracks) = (today.project.tracks(), old.project.tracks());
    assert_eq!(tracks.len(), RENAMED.len());
    assert_eq!(wanted.len(), tracks.len());
    let mut heard = 0;
    for (track, want) in tracks.iter().zip(&wanted) {
        let [device] = track.chain.devices.as_slice() else {
            panic!("{} lost its device", track.name);
        };
        let [want] = want.chain.devices.as_slice() else {
            panic!("today's {} lost its device", want.name);
        };
        let new = track.name.as_str();
        let DeviceKind::Stock { type_id } = &device.kind else {
            panic!("{new} is no longer a stock device");
        };
        assert_eq!(type_id, new, "a file naming the old id opened on {type_id}");
        assert_eq!(device.kind, want.kind);
        let bits = |params: &[f64]| {
            params
                .iter()
                .map(|value| value.to_bits())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            bits(&device.params),
            bits(&want.params),
            "{new} came back with other settings"
        );
        let spec = registry::find(new).expect("on the roster");
        // ⚠ Its controls really were moved, so a control lost to its default would show.
        if !spec.params.is_empty() {
            let defaults: Vec<f64> = spec.params.iter().map(|param| param.default).collect();
            assert_ne!(device.params, defaults, "{new} was saved at its defaults");
        }
        // ⛔ It plays what the same device saved under today's id plays, bit for bit.
        if spec.status == Status::Built {
            let wanted = rendered(new, &want.params).expect("a built device builds");
            let got = rendered(type_id, &device.params).expect("a built device builds");
            assert!(
                got == wanted,
                "{new}, opened from its old id, renders differently"
            );
            heard += 1;
        }
    }
    assert!(
        heard > 60,
        "only {heard} of the renamed devices were rendered"
    );
    let opened = old;

    // ⛔ And saved back, the file names no old id at all.
    let resaved = scratch("after-the-rename.wavelyne");
    io::save(&opened.project, &resaved, &opened.unknown_keys).expect("saved");
    let bytes = std::fs::read(&resaved).expect("read back");
    assert_eq!(old_ids_in(&bytes), Vec::<String>::new());
    let reopened = io::open(&resaved).expect("it opens again");
    assert_eq!(reopened.project.tracks().len(), RENAMED.len());
}

/// How many stock devices in a file's manifest are named by an old id.
fn old_file_ids(bytes: &[u8]) -> usize {
    old_ids_in(bytes).len()
}

#[test]
fn a_chain_preset_saved_before_the_rename_loads_on_the_renamed_devices() {
    let template = wavelyne_app::plugins::stock_device("eq").expect("the EQ is stock");
    // ⚠ A chain the way a producer saves one: an EQ, a compressor, a delay and a reverb.
    let chain = DeviceChain {
        devices: ["eq", "compressor", "delay", "reverb"]
            .iter()
            .map(|new| device(new, &template))
            .collect(),
    };
    let today = chain_preset::save("Vocal", &chain, &|_| None);
    let old = written_before_the_rename(&today);
    let loaded = chain_preset::load(&old, &|_| None)
        .unwrap_or_else(|error| panic!("⛔ the preset did not load: {error}"));
    let wanted = chain_preset::load(&today, &|_| None).expect("today's preset loads");
    let ids: Vec<&str> = loaded
        .chain
        .devices
        .iter()
        .map(|device| match &device.kind {
            DeviceKind::Stock { type_id } => type_id.as_str(),
            DeviceKind::Vst3 { .. } | DeviceKind::Clap { .. } => "a plugin",
        })
        .collect();
    assert_eq!(ids, ["eq", "compressor", "delay", "reverb"]);
    for ((device, want), new) in loaded.chain.devices.iter().zip(&wanted.chain.devices).zip([
        "eq",
        "compressor",
        "delay",
        "reverb",
    ]) {
        let bits = |params: &[f64]| {
            params
                .iter()
                .map(|value| value.to_bits())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            bits(&device.params),
            bits(&want.params),
            "{new} lost its settings"
        );
    }
}

#[test]
fn a_recipe_line_from_before_the_rename_pastes_onto_its_device() {
    let template = wavelyne_app::plugins::stock_device("eq").expect("the EQ is stock");
    let compressor = device("compressor", &template);
    let line = wavelyne_app::recipe::of(&compressor).expect("a stock device has a line");
    assert!(line.contains(":compressor:"), "{line}");
    // ⚠ The line a producer copied into a chat before the rename.
    let old_line = line.replacen(":compressor:", ":vise:", 1);
    let (type_id, values) = wavelyne_app::recipe::read(&old_line)
        .unwrap_or_else(|error| panic!("⛔ {old_line} was refused: {error}"));
    assert_eq!(type_id, "compressor");
    assert_eq!(values, moved("compressor"));
    let preview = wavelyne_app::recipe::preview(&old_line, Some(&compressor))
        .unwrap_or_else(|error| panic!("⛔ {old_line} would not paste: {error:?}"));
    assert_eq!(preview.type_id, "compressor");
    assert!(preview.matches, "the old line is for this very compressor");
    assert_eq!(
        wavelyne_app::recipe::values_for(&old_line, &compressor),
        Ok(moved("compressor"))
    );
}
