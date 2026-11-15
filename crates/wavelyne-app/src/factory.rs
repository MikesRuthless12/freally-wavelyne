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
use wavelyne_project::track::{DeviceKind, Track};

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
    let mut values = values_for(preset_at(type_id, index)?, type_id)?;
    crate::pair::hold_for_preset(held, &mut values);
    // ⛔ And a Lo-Fi's locked modules keep their controls: a lock is a promise about loading.
    crate::m13cview::hold_locked_modules(held, &mut values);
    chain::set_params(track, device, values)
        .ok_or_else(|| "that device is not on this track".to_owned())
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
}
