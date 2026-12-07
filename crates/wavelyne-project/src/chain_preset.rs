//! ⛔ **Chain presets — a whole rack saved and recalled** — TASK-084A.
//!
//! ▶ **Owner's question, 2026-08-25:** *"can we save groups of VST3s and their
//! settings as presets — or groups of stock plugins?"* Yes, and nothing covered
//! it: TASK-084 is **one device's** state as a pasteable line, and a vocal chain
//! of four devices had no way to be saved at all. This is Ableton's *Audio
//! Effect Rack* and FL's *mixer state*, and it is the most-used preset feature
//! in both.
//!
//! ## ⛔ A chain preset is a FILE, and that distinction is load-bearing
//!
//! A stock device's state is a handful of numbers, which is why
//! [`wavelyne_dsp::preset`] can put it in a line somebody pastes into Discord. **A
//! hosted plugin's `state` is an opaque vendor blob and is routinely
//! megabytes.** A serialiser that tried to make one pasteable would either
//! truncate it — a preset that loads and sounds wrong — or emit something
//! nobody can send. Two features, two formats.
//!
//! ## ⛔ It is the SAME container as `.wavelyne`, deliberately
//!
//! [`crate::file`] already carries every rule about reading a file somebody
//! else wrote: the magic, the version refusal, `MAX_CHUNKS` checked **before**
//! the directory is reserved, and `checked_add` on every offset because
//! `offset = u64::MAX` with `length = 1` wraps to zero in release. ⚠ A second
//! container here would be a second place for all of that to be got right, and
//! the one that is used less is the one that would be got wrong. A chain preset
//! is that container with a different manifest inside it.
//!
//! ## ⛔ A preset naming a plugin this machine does not have STILL LOADS
//!
//! Keeping its state, its settings and its **position in the chain**, as the
//! missing-device placeholder from TASK-073 — which then offers *Locate…*.
//! ▶ Refusing the whole preset because one device is missing is how a shared
//! preset becomes useless, and a producer who receives a vocal chain with a
//! compressor they do not own should get the other three devices in the right
//! order rather than an error.
//!
//! ## ⛔ A rack's SAMPLES travel as paths, because an id would not survive
//!
//! ▶ A device's sample slots hold an [`AudioSourceId`](crate::id::AudioSourceId),
//! which identifies a source **inside one project** — carrying that into a
//! shared file would name nothing on the machine that opened it, and a drum
//! rack preset would load with sixteen empty pads and no explanation. So a
//! preset records the **path** each slot pointed at, and [`Loaded::sample_paths`]
//! hands them back for the project to register as sources of its own.
//!
//! ⚠ **The paths are untrusted like everything else in the file.**
//! [`MAX_PRESET_SAMPLES`] and [`MAX_PATH_BYTES`] are checked before anything is
//! kept, and a slot that fails either is dropped rather than the preset being
//! refused — a rack with fifteen good pads is worth more than an error.
//!
//! ## ⚠ It records what it cannot promise
//!
//! A preset carries the plugin **version** it was saved with. Loading it against
//! a different version of the same plugin restores the state and **says so**
//! ([`Loaded::warnings`]), because a vendor is free to change its state format
//! between releases and silently loading a mangled state is worse than a
//! warning. ⛔ Wavelyne cannot know whether a given vendor did; it can only know
//! that the number changed, and saying that is the honest amount.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::file::{ChunkError, ChunkKind, Directory, Writer};
use crate::id::DeviceId;
use crate::track::{Device, DeviceChain, DeviceKind, Domain, PluginIdentity};

/// ⛔ **What a chain preset is called on disk.**
///
/// ⚠ **Its own extension, not `.wavelyne`.** A producer's file manager should be
/// able to tell a rack from a project, and a picker that offered a project file
/// as a chain would be offering something this module cannot read.
///
/// ⛔⛔ **`.wavelynerack` since 2026-12-05** (the legal register's row *The old name inside file
/// formats*): it was `.oscillaterack`, the product's old name, which a registered mark lists, in
/// a file name a producer reads. A rack saved before still opens ([`OPENS`]); its content was
/// never named, so nothing inside it changes.
pub const EXTENSION: &str = "wavelynerack";

/// What the rack picker offers: the new extension, and the old one so earlier racks still open.
pub const OPENS: [&str; 2] = [EXTENSION, "oscillaterack"];

/// ⛔ **The preset schema this build writes and reads.**
///
/// ⚠ Separate from the container's own version — the envelope and what is
/// inside it are two different things, exactly as `.wavelyne` keeps them.
pub const PRESET_VERSION: u32 = 1;

/// ⛔ **The most devices one preset may declare.**
///
/// ⛔ **A bound against untrusted input, not a product limit.** A shared preset
/// is a file somebody else wrote (HANDOFF trap 3), and without this a file
/// claiming four billion devices is an allocation nothing survives. ⚠ It is
/// [`crate::track::MAX_CHAIN_LENGTH`], because a preset that could not be loaded
/// into a chain is a preset that should not be written.
pub const MAX_PRESET_DEVICES: usize = crate::track::MAX_CHAIN_LENGTH;

/// ⛔ **The most sample slots one device in a preset may declare.**
///
/// ⚠ A bound against untrusted input, not a product limit. The widest slot list
/// on the roster is `Wavelyne Drum Machine`'s and `Wavelyne Folder Kit`'s sixteen pads; sixty-four leaves
/// room and still refuses a file claiming four billion.
pub const MAX_PRESET_SAMPLES: usize = 64;

/// ⛔ **The longest path a preset may carry for one slot.**
///
/// ⚠ Longer than any real path on any of the three platforms, and short enough
/// that a file cannot spend a producer's memory on one string.
pub const MAX_PATH_BYTES: usize = 4_096;

/// What went wrong with a preset file.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PresetError {
    /// The container itself is wrong. ⚠ Its own message, not a rewrite of it.
    #[error("{0}")]
    Container(#[from] ChunkError),
    /// The manifest is not the JSON this build expects.
    #[error("that preset's contents could not be read: {0}")]
    Unreadable(String),
    /// ⛔ A newer Wavelyne wrote it, and this one says so rather than guessing.
    #[error("that preset is version {found} and this Wavelyne reads version {PRESET_VERSION} — update to open it")]
    FromTheFuture {
        /// The version the file claims.
        found: u32,
    },
    /// ⛔ Too many devices to be a chain. Checked before anything is reserved.
    #[error("that preset declares {found} devices and a chain holds {MAX_PRESET_DEVICES}")]
    TooManyDevices {
        /// How many it claims.
        found: usize,
    },
}

/// ⛔ **One device, as a preset records it.**
///
/// ⚠ **Not [`Device`] itself, and the difference is the point.** A `Device`
/// carries a [`DeviceId`], which identifies it *in one project*; carrying that
/// into a preset would mean loading the same preset twice produced two devices
/// claiming to be the same one. A fresh id is minted on load.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PresetDevice {
    /// What it is — a stock type id, or a plugin's identity.
    pub kind: DeviceKind,
    /// What it consumes and produces.
    pub domain: Domain,
    /// Whether it was switched on. ⚠ Saved, because a bypassed device in a
    /// chain is a decision somebody made.
    pub enabled: bool,
    /// A stock device's controls.
    #[serde(default)]
    pub params: Vec<f64>,
    /// Which preset the device itself was showing, when it knew.
    #[serde(default)]
    pub preset_name: Option<String>,
    /// ⛔ **The plugin's own opaque state lives in its OWN CHUNK**, not in this
    /// JSON. A megabyte of vendor blob encoded as a JSON number array is four
    /// megabytes of text that has to be parsed before anything else in the file
    /// can be read. ⚠ This is the index of that chunk, or `None`.
    #[serde(default)]
    pub state_chunk: Option<u32>,
    /// ⛔ **The plugin version this was saved against**, for the warning.
    #[serde(default)]
    pub saved_version: Option<String>,
    /// ⛔ **Where each sample slot's audio was**, by slot index — see the module
    /// header for why this is a path and not an id.
    ///
    /// ⚠ `None` is a slot nobody filled, and a list shorter than the device's
    /// slots is ordinary rather than an error.
    #[serde(default)]
    pub samples: Vec<Option<String>>,
}

/// ⛔ **A whole rack, saved.**
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ChainPreset {
    /// The schema version. ⚠ Checked before anything else is trusted.
    pub version: u32,
    /// What the producer called it.
    pub name: String,
    /// The chain, in order.
    pub devices: Vec<PresetDevice>,
}

/// ⛔ **A preset that has been read**, and what could not be promised about it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Loaded {
    /// What the producer called it.
    pub name: String,
    /// The chain, ready to put on a track. ⚠ Fresh [`DeviceId`]s.
    pub chain: DeviceChain,
    /// ⛔ **What the preset could not promise** — one sentence per device whose
    /// plugin is at a different version than it was saved against. ⚠ Empty is
    /// the ordinary case and the interface shows nothing.
    pub warnings: Vec<String>,
    /// ⛔ **The sample paths each device wants**, parallel to
    /// [`Self::chain`]`.devices` and in slot order.
    ///
    /// ▶ **Handed back rather than resolved here**, because turning a path into
    /// an [`AudioSourceId`](crate::id::AudioSourceId) means reading the file to
    /// hash it and this module does no IO. The caller registers each one as a
    /// source and writes the id into the device's own `samples`. ⚠ A path this
    /// machine does not have becomes the same missing-source state a moved clip
    /// already has, which is the behaviour that exists rather than a new one.
    pub sample_paths: Vec<Vec<Option<String>>>,
}

/// ⛔ **Save a chain.**
///
/// ▶ Every device's kind, domain, enabled state, controls and preset name go
/// into the manifest, in order; every hosted plugin's opaque state goes into a
/// chunk of its own.
///
/// ⛔ **`source_path` turns a sample slot's id into somewhere on disk.** The
/// project owns the source table and this module owns the format, so the lookup
/// is passed in rather than this module reaching for a project it does not
/// have. ⚠ Answering `None` — an embedded source, or one whose file has moved —
/// writes an empty slot, which is honest: a preset cannot carry audio that lives
/// inside a project file somebody else does not have.
#[must_use]
pub fn save(
    name: &str,
    chain: &DeviceChain,
    source_path: &dyn Fn(crate::id::AudioSourceId) -> Option<String>,
) -> Vec<u8> {
    let mut writer = Writer::new();
    let mut devices = Vec::with_capacity(chain.devices.len());
    let mut states = Vec::new();

    for device in &chain.devices {
        // ⚠ An empty state is *no* state, not an empty chunk — a device that has
        // never been opened has nothing to save and writing a zero-length chunk
        // for it would make "never opened" and "opened and empty" the same file.
        let state_chunk = if device.state.is_empty() {
            None
        } else {
            let index = u32::try_from(states.len()).unwrap_or(u32::MAX);
            states.push(device.state.clone());
            Some(index)
        };
        devices.push(PresetDevice {
            kind: device.kind.clone(),
            domain: device.domain,
            enabled: device.enabled,
            params: device.params.clone(),
            preset_name: device.preset_name.clone(),
            state_chunk,
            saved_version: identity_of(&device.kind).map(|id| id.version.clone()),
            // ⛔ The path, not the id — see the module header. ⚠ A slot whose
            // source has no path (an embedded one) writes `None` rather than a
            // path that names nothing, because a shared preset cannot carry
            // audio that lives inside somebody else's project file.
            samples: device
                .samples
                .iter()
                .take(MAX_PRESET_SAMPLES)
                .map(|slot| slot.and_then(source_path))
                .collect(),
        });
    }

    let preset = ChainPreset {
        version: PRESET_VERSION,
        name: name.to_owned(),
        devices,
    };
    // ⚠ Serialising a struct of owned values cannot fail; the `Result` is
    // `serde_json`'s and there is nothing to report.
    let manifest = serde_json::to_vec(&preset).unwrap_or_default();
    writer.push(ChunkKind::Manifest, 0, manifest);
    for (index, state) in states.into_iter().enumerate() {
        writer.push(
            ChunkKind::PluginState,
            u32::try_from(index).unwrap_or(u32::MAX),
            state,
        );
    }
    writer.finish()
}

/// ⛔ **Read a preset somebody else wrote.**
///
/// ▶ `installed` answers what version of a plugin this machine actually has, by
/// its uid — `None` for one it does not have at all, which is **not** an error
/// (see the module note on why a missing plugin still loads).
///
/// # Errors
/// [`PresetError`], each of which names what is wrong.
pub fn load(
    bytes: &[u8],
    installed: &dyn Fn(&str) -> Option<String>,
) -> Result<Loaded, PresetError> {
    // ⛔ The container's own checks run first and they are the ones that matter:
    // magic, version, chunk count before any reservation, and every offset
    // proven inside the file with checked arithmetic.
    let directory = Directory::parse(bytes)?;
    let entry = directory.manifest_entry()?;
    let manifest = directory
        .payload(bytes, entry)
        .ok_or(ChunkError::Truncated { what: "manifest" })?;

    let preset: ChainPreset = serde_json::from_slice(manifest)
        .map_err(|error| PresetError::Unreadable(error.to_string()))?;
    // ⛔ **The version is checked before the device list is walked**, so a file
    // from a newer Wavelyne is refused by name rather than half-understood.
    if preset.version > PRESET_VERSION {
        return Err(PresetError::FromTheFuture {
            found: preset.version,
        });
    }
    // ⛔ **And the count before anything is reserved for it.**
    if preset.devices.len() > MAX_PRESET_DEVICES {
        return Err(PresetError::TooManyDevices {
            found: preset.devices.len(),
        });
    }

    let mut devices = Vec::with_capacity(preset.devices.len());
    let mut warnings = Vec::new();
    // ⚠ How many bytes of plugin state this preset has already handed back.
    let mut copied = 0_usize;
    let mut sample_paths = Vec::with_capacity(preset.devices.len());
    for saved in preset.devices {
        // ⚠ A chunk index that names nothing is an empty state rather than an
        // error: the manifest and the chunks are two halves of one file and a
        // half-written one should give back what it has.
        // ⛔⛔ **BOUNDED BEFORE IT IS COPIED, AND SUMMED ACROSS THE CHAIN.**
        //
        // ▶ Found by the TASK-141 parser audit. Two things were wrong and both
        // are attacker-chosen: the blob's own length came from the file, and
        // **nothing required the chunk indices to be distinct** — so 64 devices
        // all naming one large chunk produced 64 owned copies of it.
        //
        // ⚠ A state past the bound is dropped and **said**, not an error: a
        // preset naming a plugin this machine does not have already loads with a
        // placeholder, and a producer is better served by the rest of the chain
        // than by a refusal. See `track::MAX_STATE_BYTES`.
        let found = saved
            .state_chunk
            .and_then(|index| chunk_payload(&directory, bytes, index));
        let state = match found {
            Some(blob)
                if blob.len() <= crate::track::MAX_STATE_BYTES
                    && copied.saturating_add(blob.len()) <= crate::track::MAX_STATE_BYTES =>
            {
                copied = copied.saturating_add(blob.len());
                blob.to_vec()
            }
            Some(_) => {
                warnings.push(format!(
                    "one device's saved settings were larger than Wavelyne will load ({} MB), so it came back with its defaults",
                    crate::track::MAX_STATE_BYTES / (1024 * 1024)
                ));
                Vec::new()
            }
            None => Vec::new(),
        };

        if let (Some(identity), Some(saved_version)) =
            (identity_of(&saved.kind), saved.saved_version.as_ref())
        {
            match installed(&identity.uid) {
                // ⛔ **Restored, and SAID.** A vendor is free to change its state
                // format between releases; silently loading a mangled state is
                // worse than a warning nobody has to act on.
                // ⚠ An empty version is one nothing has read (a bundled
                // plugin before its scan), which says nothing about a change.
                Some(have) if !have.is_empty() && &have != saved_version => warnings.push(format!(
                    "{} was saved with version {saved_version} and this machine has {have} — its settings were restored, and a plugin is free to change what they mean between versions",
                    identity.name
                )),
                // ⚠ Not having the plugin is not a warning about a version. The
                // rack draws it as a missing device and offers *Locate…*, which
                // says more than a sentence here would.
                _ => {}
            }
        }

        // ⛔ **Untrusted, and bounded before anything is kept.** A slot list
        // longer than any device has is truncated and a path longer than any
        // real one is dropped — rather than the whole preset being refused,
        // because a rack with fifteen good pads is worth more than an error.
        let paths: Vec<Option<String>> = saved
            .samples
            .into_iter()
            .take(MAX_PRESET_SAMPLES)
            .map(|slot| slot.filter(|path| !path.is_empty() && path.len() <= MAX_PATH_BYTES))
            .collect();

        devices.push(Device {
            // ⛔ A fresh id: a preset loaded twice is two devices.
            id: DeviceId::new(),
            kind: saved.kind,
            domain: saved.domain,
            enabled: saved.enabled,
            // ⛔⛔ **A LOADED PRESET IS UNGROUPED** — TASK-102. A group id is
            // meaningful only inside the chain that defines it, so carrying one
            // across a preset would put a device in a group that does not exist
            // here. ⚠ Saving a GROUP as a preset is a different feature and it
            // is the roadmap's *"save the groups"*; this is the whole-chain
            // preset, and it lands as plain devices.
            group: None,
            state,
            params: saved.params,
            // ⚠ Empty, and filled by the caller from `sample_paths`. This module
            // does no IO, and turning a path into a source id means reading the
            // file to hash it.
            samples: Vec::new(),
            preset_name: saved.preset_name,
            // ⚠ Zero, because latency is what a device REPORTS when it loads,
            // not what a file claims. A preset that could set it would let a
            // shared file misalign somebody else's whole project.
            latency_samples: 0,
        });
        sample_paths.push(paths);
    }

    Ok(Loaded {
        name: preset.name,
        chain: DeviceChain { devices },
        warnings,
        sample_paths,
    })
}

/// The payload of the `PluginState` chunk with this id, if there is one.
fn chunk_payload<'a>(directory: &Directory, bytes: &'a [u8], id: u32) -> Option<&'a [u8]> {
    let entry = directory
        .entries
        .iter()
        .find(|entry| entry.kind == ChunkKind::PluginState && entry.id == id)?;
    directory.payload(bytes, entry)
}

/// A hosted plugin's identity, or `None` for one of Wavelyne's own devices.
const fn identity_of(kind: &DeviceKind) -> Option<&PluginIdentity> {
    match kind {
        DeviceKind::Vst3 { identity } | DeviceKind::Clap { identity } => Some(identity),
        DeviceKind::Stock { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ **Saved as `.wavelynerack`, and an older `.oscillaterack` still opens** (the legal
    /// register's row *The old name inside file formats*, 2026-12-05): the old name, which a
    /// registered mark lists, was in a file name a producer reads.
    #[test]
    fn a_rack_is_saved_under_the_new_name_and_the_old_one_still_opens() {
        assert_eq!(EXTENSION, "wavelynerack");
        assert_eq!(OPENS, ["wavelynerack", "oscillaterack"]);
    }

    /// A resolver for a chain whose devices have no sample slots.
    fn no_samples(_id: crate::id::AudioSourceId) -> Option<String> {
        None
    }

    fn stock(type_id: &str, params: Vec<f64>) -> Device {
        Device {
            id: DeviceId::new(),
            kind: DeviceKind::Stock {
                type_id: type_id.to_owned(),
            },
            domain: Domain::Audio,
            enabled: true,
            state: Vec::new(),
            params,
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: 0,
        }
    }

    fn hosted(uid: &str, version: &str, state: Vec<u8>) -> Device {
        Device {
            id: DeviceId::new(),
            kind: DeviceKind::Vst3 {
                identity: PluginIdentity {
                    uid: uid.to_owned(),
                    name: "Pro Compressor".to_owned(),
                    vendor: "Example".to_owned(),
                    version: version.to_owned(),
                },
            },
            domain: Domain::Audio,
            enabled: true,
            state,
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: Some("Vocal Bus".to_owned()),
            latency_samples: 64,
        }
    }

    fn nothing_installed(_uid: &str) -> Option<String> {
        None
    }

    #[test]
    fn a_whole_chain_comes_back_in_order_with_its_settings() {
        // ⛔⛔ **THE FEATURE.** *"Save from the rack's menu, recall onto any
        // track."* Order is half of what a chain IS — a compressor before a
        // reverb is a different sound from a reverb before a compressor.
        let chain = DeviceChain {
            devices: vec![
                stock("channel_strip", vec![120.0, 0.7]),
                hosted("com.example.comp", "2.1.0", vec![9, 8, 7, 6]),
                stock("program_eq", vec![1.0, 2.0, 3.0]),
            ],
        };
        let bytes = save("Vocal chain", &chain, &no_samples);
        let loaded = load(&bytes, &nothing_installed).expect("loads");
        assert_eq!(loaded.name, "Vocal chain");
        assert_eq!(loaded.chain.devices.len(), 3);
        for (got, want) in loaded.chain.devices.iter().zip(&chain.devices) {
            assert_eq!(got.kind, want.kind);
            assert_eq!(got.params, want.params);
            assert_eq!(got.enabled, want.enabled);
            assert_eq!(got.state, want.state);
            assert_eq!(got.preset_name, want.preset_name);
        }
    }

    #[test]
    fn a_preset_loaded_twice_is_two_devices() {
        // ⛔ Ids identify a device *in one project*. Carrying them through a
        // preset would make two racks claim the same device, and every operation
        // that finds a device by id would then find the wrong one.
        let chain = DeviceChain {
            devices: vec![stock("channel_strip", vec![1.0])],
        };
        let bytes = save("One", &chain, &no_samples);
        let first = load(&bytes, &nothing_installed).expect("loads");
        let second = load(&bytes, &nothing_installed).expect("loads");
        assert_ne!(first.chain.devices[0].id, second.chain.devices[0].id);
    }

    #[test]
    fn a_preset_naming_a_plugin_this_machine_does_not_have_still_loads() {
        // ⛔⛔ *"Refusing the whole preset because one device is missing is how
        // a shared preset becomes useless."* The producer gets the other two in
        // the right order and a placeholder they can point at the file.
        let chain = DeviceChain {
            devices: vec![
                stock("channel_strip", vec![1.0]),
                hosted("com.nobody.has.this", "1.0.0", vec![1, 2, 3]),
                stock("program_eq", vec![2.0]),
            ],
        };
        let bytes = save("Shared", &chain, &no_samples);
        let loaded = load(&bytes, &nothing_installed).expect("loads anyway");
        assert_eq!(loaded.chain.devices.len(), 3);
        // ⛔ Its state and its POSITION both survived.
        assert_eq!(loaded.chain.devices[1].state, vec![1, 2, 3]);
        assert!(matches!(
            loaded.chain.devices[1].kind,
            DeviceKind::Vst3 { .. }
        ));
        // ⚠ And not having it is not a version warning.
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    }

    #[test]
    fn a_different_version_of_the_same_plugin_restores_and_says_so() {
        // ⛔ *"A vendor is free to change its state format between releases and
        // silently loading a mangled state is worse than a warning."*
        let chain = DeviceChain {
            devices: vec![hosted("com.example.comp", "2.1.0", vec![4, 5])],
        };
        let bytes = save("Bus", &chain, &no_samples);
        let loaded = load(&bytes, &|_| Some("3.0.0".to_owned())).expect("loads");
        assert_eq!(loaded.chain.devices[0].state, vec![4, 5], "restored");
        assert_eq!(loaded.warnings.len(), 1);
        let said = &loaded.warnings[0];
        assert!(said.contains("2.1.0") && said.contains("3.0.0"), "{said}");
    }

    #[test]
    fn the_same_version_says_nothing() {
        // ⚠ A warning on every load is a warning nobody reads.
        let chain = DeviceChain {
            devices: vec![hosted("com.example.comp", "2.1.0", vec![4, 5])],
        };
        let bytes = save("Bus", &chain, &no_samples);
        let loaded = load(&bytes, &|_| Some("2.1.0".to_owned())).expect("loads");
        assert!(loaded.warnings.is_empty());
    }

    #[test]
    fn a_version_nothing_has_read_says_nothing() {
        // ⚠ A bundled plugin listed before a scan has described it carries no
        // version (`scan::bundled_plugins`: unknown, never the pin's). That
        // is not a different version, and *"this machine has —"* with nothing
        // after it is a sentence that says nothing true (M2's review).
        let chain = DeviceChain {
            devices: vec![hosted("com.example.comp", "2.1.0", vec![4, 5])],
        };
        let bytes = save("Bus", &chain, &no_samples);
        let loaded = load(&bytes, &|_| Some(String::new())).expect("loads");
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    }

    #[test]
    fn a_preset_never_carries_a_latency_figure() {
        // ⛔⛔ **Latency is what a device REPORTS when it loads.** A preset that
        // could set it would let a file somebody else wrote misalign every track
        // in the receiving project, and the producer would hear it as their own
        // timing going wrong.
        let chain = DeviceChain {
            devices: vec![hosted("com.example.comp", "1.0", vec![1])],
        };
        let loaded = load(&save("X", &chain, &no_samples), &nothing_installed).expect("loads");
        assert_eq!(loaded.chain.devices[0].latency_samples, 0);
    }

    #[test]
    fn a_preset_from_a_newer_wavelyne_says_which_version_it_needs() {
        let mut writer = Writer::new();
        let manifest = serde_json::to_vec(&serde_json::json!({
            "version": PRESET_VERSION + 1,
            "name": "Later",
            "devices": [],
        }))
        .expect("json");
        writer.push(ChunkKind::Manifest, 0, manifest);
        let error = load(&writer.finish(), &nothing_installed).expect_err("refused");
        assert_eq!(
            error,
            PresetError::FromTheFuture {
                found: PRESET_VERSION + 1
            }
        );
    }

    #[test]
    fn a_preset_claiming_more_devices_than_a_chain_holds_is_refused() {
        // ⛔ **Checked before anything is reserved for it** — HANDOFF trap 3, and
        // TASK-040's rule for `.wavelyne` applied to the other file a producer is
        // handed by a stranger.
        let devices: Vec<serde_json::Value> = (0..=MAX_PRESET_DEVICES)
            .map(|_| {
                serde_json::json!({
                    // ⚠ Internally tagged: `DeviceKind` carries its own
                    // `kind` discriminant, which is what `.wavelyne` writes too.
                    "kind": { "kind": "stock", "typeId": "channel_strip" },
                    "domain": "audio",
                    "enabled": true,
                })
            })
            .collect();
        let mut writer = Writer::new();
        writer.push(
            ChunkKind::Manifest,
            0,
            serde_json::to_vec(&serde_json::json!({
                "version": PRESET_VERSION,
                "name": "Too many",
                "devices": devices,
            }))
            .expect("json"),
        );
        assert!(matches!(
            load(&writer.finish(), &nothing_installed),
            Err(PresetError::TooManyDevices { .. })
        ));
    }

    #[test]
    fn a_hostile_file_errors_and_never_panics() {
        // ⛔⛔ **A shared preset is a file somebody else wrote.** Every one of
        // these is a shape that could arrive, and the only acceptable answer to
        // all of them is an error message.
        let good = save(
            "Real",
            &DeviceChain {
                devices: vec![stock("channel_strip", vec![1.0])],
            },
            &no_samples,
        );
        let hostile: Vec<Vec<u8>> = vec![
            Vec::new(),
            b"not a wavelyne file at all".to_vec(),
            good[..4].to_vec(),
            good[..good.len() / 2].to_vec(),
            {
                // ⚠ Right magic, wrong container version.
                let mut bytes = good.clone();
                bytes[8] = 0xff;
                bytes
            },
            {
                // ⚠ The manifest's bytes turned to rubbish under a valid header.
                let mut bytes = good.clone();
                let start = bytes.len().saturating_sub(4);
                for byte in &mut bytes[start..] {
                    *byte = 0xff;
                }
                bytes
            },
        ];
        for bytes in hostile {
            let _ = load(&bytes, &nothing_installed);
        }
    }

    #[test]
    fn a_state_chunk_that_names_nothing_is_an_empty_state() {
        // ⚠ A half-written file gives back what it has rather than nothing.
        let mut writer = Writer::new();
        writer.push(
            ChunkKind::Manifest,
            0,
            serde_json::to_vec(&serde_json::json!({
                "version": PRESET_VERSION,
                "name": "Half",
                "devices": [{
                    "kind": { "kind": "vst3", "identity": {
                        "uid": "com.example.comp",
                        "name": "Pro Compressor",
                        "vendor": "Example",
                        "version": "1.0",
                    }},
                    "domain": "audio",
                    "enabled": true,
                    "stateChunk": 7,
                }],
            }))
            .expect("json"),
        );
        let loaded = load(&writer.finish(), &nothing_installed).expect("loads");
        assert!(loaded.chain.devices[0].state.is_empty());
    }
}
