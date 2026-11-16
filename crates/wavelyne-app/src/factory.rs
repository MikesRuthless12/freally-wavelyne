//! ⛔⛔ **THE FACTORY LIBRARIES, AS A FACE LOADS THEM** — Phase M11, TASK-612: a device's own
//! library of presets (`wavelyne_dsp::factory`), listed for its face's picker and put onto it as
//! one undo step.
//!
//! ⚠ Any device whose type has a library is served here, never a list of type ids: a library
//! added to `wavelyne_dsp::factory::FILES` reaches its face with no change in this file. What a
//! preset must leave alone on a device that belongs to something larger is that thing's own rule,
//! asked here — the low-end pair's ([`crate::pair::hold_for_preset`]).

use serde::Serialize;
use ts_rs::TS;

use wavelyne_dsp::factory::{self, FactoryPreset};
use wavelyne_dsp::registry;
use wavelyne_project::chain;
use wavelyne_project::id::DeviceId;
use wavelyne_project::ops::Gesture;
use wavelyne_project::track::{Device, DeviceKind, Track};

use crate::plugins::device_in;

/// One factory preset, as a face's picker lists it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct FactoryEntry {
    /// Its place in its library.
    pub index: u32,
    /// Its name.
    pub name: String,
    /// What it is for, which music, how it sounds.
    pub tags: Vec<String>,
}

/// ⛔ **A library's presets, as a picker lists them** — a device's type id (`sub`, `width`) or a
/// chain's own name (`pair`). An unknown library lists nothing.
#[must_use]
pub fn presets(library: &str) -> Vec<FactoryEntry> {
    factory::library(library).map_or_else(Vec::new, |library| {
        library
            .presets
            .iter()
            .enumerate()
            .map(|(index, preset)| FactoryEntry {
                index: u32::try_from(index).unwrap_or(u32::MAX),
                name: preset.name.clone(),
                tags: preset
                    .tags
                    .kind
                    .iter()
                    .chain(&preset.tags.genre)
                    .chain(&preset.tags.character)
                    .cloned()
                    .collect(),
            })
            .collect()
    })
}

/// A preset's values for one of its parts, completed to the device's whole list.
pub(crate) fn values_for(preset: &FactoryPreset, type_id: &str) -> Result<Vec<f64>, String> {
    let spec = registry::find(type_id).ok_or("that device is not on the roster")?;
    let part = preset
        .parts
        .iter()
        .find(|part| part.type_id == type_id)
        .ok_or("that preset has no part for this device")?;
    let mut values = spec.defaults();
    for (at, value) in part
        .values(&preset.name)
        .map_err(|error| error.to_string())?
    {
        values[at] = value;
    }
    Ok(values)
}

/// The preset at `index` of `library`.
pub(crate) fn preset_at(library: &str, index: usize) -> Result<&'static FactoryPreset, String> {
    factory::library(library)
        .ok_or("there is no such library")?
        .presets
        .get(index)
        .ok_or_else(|| "there is no such preset".to_owned())
}

/// ⛔⛔ **THE FACTORY PRESET A DEVICE WEARS, AND WHETHER IT WAS MOVED SINCE** — TASK-679C (the
/// owner's note on the look's samples, 2026-11-15: *the preset mark is not saved with the
/// project*).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct WornPreset {
    /// The preset's name, as its library has it.
    pub name: String,
    /// ⛔ Whether the device no longer reads as the preset set it: a control moved, or its data
    /// redrawn.
    pub edited: bool,
}

/// ⛔⛔ **What `device` wears** — the preset of its own factory library its
/// `Device::preset_name` names, or `None` (no name, a hosted plugin, or a name its library has
/// not: an instrument's variant, a preset of another build).
///
/// ▶ The mark was the window's memory: a project opened again showed no preset on any device.
/// The NAME is the project's now ([`apply_preset`] writes it in the preset's own edit), and
/// *edited* needs no memory at all: it is whether the device's controls, and its data where the
/// library carries data, still equal what that preset sets — asked of the device as it stands,
/// so an undo, a recipe or a peer's edit all answer truly.
///
/// ⚠ What a preset leaves alone on a device (a pair's own controls, a Lo-Fi's locked modules) is
/// left out of the comparison the same way it is left out of the load.
#[must_use]
pub fn worn(device: &Device) -> Option<WornPreset> {
    let DeviceKind::Stock { type_id } = &device.kind else {
        return None;
    };
    let type_id = type_id.as_str();
    let name = device.preset_name.as_deref()?;
    let preset = factory::library(type_id)?
        .presets
        .iter()
        .find(|preset| preset.name == name)?;
    let spec = registry::find(type_id)?;
    let mut values = values_for(preset, type_id).ok()?;
    crate::pair::hold_for_preset(device, &mut values);
    crate::m13cview::hold_locked_modules(device, &mut values);
    let same_controls = values.iter().enumerate().all(|(at, value)| {
        // ⚠ A short list (an older project) reads its defaults past the end.
        let held = device
            .params
            .get(at)
            .copied()
            .unwrap_or_else(|| spec.params.get(at).map_or(*value, |param| param.default));
        held.to_bits() == value.to_bits()
    });
    let same_data = !carries_data(type_id)
        || preset
            .parts
            .iter()
            .find(|part| part.type_id == type_id)
            .map_or(device.state.is_empty(), |part| part.state == device.state);
    Some(WornPreset {
        name: name.to_owned(),
        edited: !(same_controls && same_data),
    })
}

/// ⛔ **A device's factory preset — one undo step.** ⚠ Whatever a preset must leave alone on a
/// pair's device stays where the pair has it ([`crate::pair::hold_for_preset`]); a Sub's own
/// crossover is the preset's, and `pair::follow` carries it to the Sub's Widths as the same
/// gesture. ⚠ A Lo-Fi's locked modules keep their controls
/// ([`crate::m13cview::hold_locked_modules`]).
///
/// # Errors
/// A sentence the face can show.
pub fn apply_preset(track: &Track, device: DeviceId, index: usize) -> Result<Gesture, String> {
    let held = device_in(track, device)?;
    let type_id = match &held.kind {
        DeviceKind::Stock { type_id } if factory::library(type_id).is_some() => type_id.as_str(),
        _ => return Err("that device has no factory library here".to_owned()),
    };
    let preset = preset_at(type_id, index)?;
    let mut values = values_for(preset, type_id)?;
    crate::pair::hold_for_preset(held, &mut values);
    // ⛔ And a Lo-Fi's locked modules keep their controls: a lock is a promise about loading.
    crate::m13cview::hold_locked_modules(held, &mut values);
    // ⛔ TASK-679C: **the preset is worn by name, in the project** ([`worn`]) — its controls and
    // its name in the one edit of its track, so one undo takes the sound and the name back
    // together.
    let mut gesture = chain::set_preset(track, device, values, Some(preset.name.clone()))
        .ok_or_else(|| "that device is not on this track".to_owned())?;
    // ⛔ TASK-673: a library whose presets carry device data (a synth's matrix, racks,
    // patterns) puts the preset's data on too — or clears what the last one left, so a preset
    // never plays with another's matrix. In the same gesture: one undo step.
    if carries_data(type_id) {
        let state = preset
            .parts
            .iter()
            .find(|part| part.type_id == type_id)
            .map(|part| part.state.clone())
            .unwrap_or_default();
        let edit = chain::set_device_state(track, device, state)
            .ok_or_else(|| "that preset's data will not fit its device".to_owned())?;
        gesture.1.push(edit);
    }
    Ok(gesture)
}

/// Whether any preset of `type_id`'s library carries its device's own data.
fn carries_data(type_id: &str) -> bool {
    factory::library(type_id).is_some_and(|library| {
        library
            .presets
            .iter()
            .flat_map(|preset| &preset.parts)
            .any(|part| part.type_id == type_id && !part.state.is_empty())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::stock_device;
    use wavelyne_project::track::TrackKind;

    #[test]
    fn a_library_lists_its_presets_and_an_unknown_one_lists_nothing() {
        let subs = presets("sub");
        assert!(!subs.is_empty());
        assert_eq!(subs[0].index, 0);
        assert!(!subs[0].tags.is_empty());
        assert!(presets("no such library").is_empty());
    }

    /// ⛔ Served by whether the type has a library, never a list of ids: a device with none is
    /// refused in words.
    #[test]
    fn a_device_without_a_library_is_refused_and_one_with_a_library_takes_its_preset() {
        let mut track = Track::new(TrackKind::Audio, "Bass");
        let sub = stock_device("sub").expect("on the roster");
        let sub_id = sub.id;
        track.chain.devices.push(sub);
        let (_, edits) = apply_preset(&track, sub_id, 0).expect("a preset");
        assert_eq!(edits.len(), 1, "one undo step, one write");
        assert_eq!(
            apply_preset(&track, sub_id, 100_000).err().as_deref(),
            Some("there is no such preset")
        );
        let other = registry::ALL
            .iter()
            .filter(|spec| factory::library(spec.type_id).is_none())
            .find_map(|spec| stock_device(spec.type_id))
            .expect("a device with no library");
        let other_id = other.id;
        track.chain.devices.push(other);
        assert_eq!(
            apply_preset(&track, other_id, 0).err().as_deref(),
            Some("that device has no factory library here")
        );
    }

    /// ⛔ TASK-673: a preset that carries its device's data puts it on in the same gesture —
    /// one undo step — and a library that carries none (the Sub's) writes only its controls.
    #[test]
    fn a_preset_with_device_data_puts_it_on_in_the_same_gesture() {
        let mut track = Track::new(TrackKind::Midi, "Synth");
        let synth = stock_device("wavetable").expect("on the roster");
        let synth_id = synth.id;
        track.chain.devices.push(synth);
        let library = factory::library("wavetable").expect("the wavetable's library");
        let index = library
            .presets
            .iter()
            .position(|preset| !preset.parts[0].state.is_empty())
            .expect("a preset with data");
        let (_, edits) = apply_preset(&track, synth_id, index).expect("a preset");
        assert_eq!(edits.len(), 2, "its controls and its data, one gesture");
        assert!(carries_data("wavetable"));
        assert!(!carries_data("sub"));
    }

    /// ⛔⛔ **A FACTORY PRESET IS WORN IN THE PROJECT, AND SAYS WHEN IT WAS EDITED** — TASK-679C,
    /// the owner's note on the look's samples: the mark was the window's memory, so a project
    /// opened again showed no preset on any device. The name is written with the preset (one
    /// operation, one undo step), and *edited* is read from the device as it stands.
    #[test]
    fn a_factory_preset_is_worn_in_the_project_and_says_when_it_was_edited() {
        use wavelyne_project::id::AuthorId;
        use wavelyne_project::ops;
        use wavelyne_project::Project;

        let mut project = Project::new(AuthorId::nil(), "Worn", 0);
        let track = Track::new(TrackKind::Audio, "Vocal");
        let track_id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("valid")
            .expect("changed");
        let device = stock_device("reverb").expect("on the roster");
        let id = device.id;
        let added =
            chain::add_device(project.track(track_id).expect("there"), device, 0).expect("added");
        project.commit(added, 2).expect("valid").expect("changed");
        let held = |project: &Project| -> Device {
            project.track(track_id).expect("there").chain.devices[0].clone()
        };
        assert_eq!(worn(&held(&project)), None, "a new device wears nothing");

        let operations = project.log().len();
        let preset =
            apply_preset(project.track(track_id).expect("there"), id, 3).expect("a preset");
        project.commit(preset, 3).expect("valid").expect("changed");
        assert_eq!(
            project.log().len(),
            operations + 1,
            "one operation: one undo step"
        );
        let name = factory::library("reverb").expect("its library").presets[3]
            .name
            .clone();
        assert_eq!(held(&project).preset_name.as_deref(), Some(name.as_str()));
        let unchanged = WornPreset {
            name: name.clone(),
            edited: false,
        };
        assert_eq!(worn(&held(&project)), Some(unchanged.clone()));

        // ⛔ A control moved: the same preset, edited. Moved back: unchanged again.
        let mix = registry::find("reverb")
            .expect("on the roster")
            .index_of("mix")
            .expect("a Mix");
        let set = held(&project).params[mix];
        let moved = chain::set_param(project.track(track_id).expect("there"), id, mix, set + 1.0)
            .expect("a knob");
        project.commit(moved, 4).expect("valid").expect("changed");
        assert_eq!(
            worn(&held(&project)),
            Some(WornPreset {
                name: name.clone(),
                edited: true,
            })
        );
        // ⛔⛔ **Saved and opened again, the project still says it** — the note itself: the file
        // carries the name, and *edited* is read from the device the file holds.
        let file = wavelyne_project::file::manifest::write(&project, &serde_json::Map::new());
        let opened = wavelyne_project::file::manifest::read(&file)
            .expect("its own file")
            .project;
        assert_eq!(
            worn(&held(&opened)),
            Some(WornPreset {
                name: name.clone(),
                edited: true,
            }),
            "a project opened again"
        );
        let back = chain::set_param(project.track(track_id).expect("there"), id, mix, set)
            .expect("a knob");
        project.commit(back, 5).expect("valid").expect("changed");
        assert_eq!(worn(&held(&project)), Some(unchanged));

        // ⚠ A name its library has not (an instrument's variant, another build's preset) is
        // worn by nothing here; a hosted plugin wears nothing.
        let mut stranger = held(&project);
        stranger.preset_name = Some("No Such Preset".to_owned());
        assert_eq!(worn(&stranger), None);
    }
}
