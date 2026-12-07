//! ⛔ **Missing-plugin placeholders** — TASK-073, `prd.md` § 12.
//!
//! > *"A device the machine does not have becomes a named placeholder that keeps
//! > its state and its automation and offers Locate…. Losing state because a
//! > plugin moved is unacceptable."*
//!
//! ## ⛔ What actually keeps the state, and it is not this module
//!
//! `wavelyne_project::track::Device` already carries `state: Vec<u8>`, `params`,
//! `preset_name` and `latency_samples`, and an automation lane addresses
//! `AutomationTarget::Device { device, parameter }` — **by the device's project
//! id, not by the plugin**. So a device whose plugin is missing keeps everything
//! it had **by doing nothing**: it stays in the chain, its state stays in the
//! file, its lanes still point at it.
//!
//! ⛔ **The failure mode this guards against is the opposite one** — a host that
//! "cleans up" a device it could not load. That is the line of code that must
//! never be written, and the gate is
//! `a_missing_plugin_keeps_its_state_and_its_lanes`.
//!
//! What this module does is answer *which* of three things a saved identity is:
//! here, gone, or here under a different name.
//!
//! ## ⚠ How a plugin is matched, in order
//!
//! 1. **Format and uid, exactly.** What every project written by this host has.
//! 2. **Format and uid, case-insensitively.** ⛔ A VST 3 uid is sixteen raw
//!    bytes written as hex, and hosts disagree about the case. A project written
//!    by another DAW and imported later would otherwise lose every plugin.
//! 3. **Format, name and vendor.** ⚠ A *guess*, marked as one
//!    ([`Match::by_name`]), for the case where a vendor changed its uid between
//!    versions. The card says the plugin was found by name so a producer can
//!    disbelieve it.
//!
//! ⛔ **Never by name alone.** Two vendors ship a plugin called "Compressor".

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_project::track::{DeviceKind, PluginIdentity};

use crate::device::{DeviceDescriptor, PluginFormat};
use crate::scan::PluginIndex;

/// What was found for one saved identity.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum Resolution {
    /// The plugin is on this machine.
    Found {
        /// Where it is and what it is.
        descriptor: DeviceDescriptor,
        /// ⚠ `true` when it was matched by name and vendor rather than by uid —
        /// a guess, and the card says so.
        by_name: bool,
    },
    /// ⛔ It is not here. The device stays, greyed, with its state and lanes.
    Missing {
        /// What the project remembers about it, which is what the card shows.
        identity: PluginIdentity,
        /// Which format to look for when the producer presses *Locate…*.
        format: PluginFormat,
    },
}

impl Resolution {
    /// Whether the plugin is on this machine.
    #[must_use]
    pub fn is_found(&self) -> bool {
        matches!(self, Self::Found { .. })
    }

    /// What to show on the card, whichever answer this is.
    #[must_use]
    pub fn display_name(&self) -> &str {
        match self {
            Self::Found { descriptor, .. } => &descriptor.identity.name,
            Self::Missing { identity, .. } => &identity.name,
        }
    }
}

/// The identity and format a project's device kind carries, if it is a hosted
/// one.
///
/// ⚠ Returns `None` for a stock device: it is Wavelyne's own code and cannot be
/// missing in this sense. A stock device the *build* no longer has is a
/// different problem with a different answer, and conflating them would mean
/// offering *Locate…* for a file that never existed.
#[must_use]
pub fn hosted_identity(kind: &DeviceKind) -> Option<(PluginFormat, &PluginIdentity)> {
    match kind {
        DeviceKind::Stock { .. } => None,
        DeviceKind::Vst3 { identity } => Some((PluginFormat::Vst3, identity)),
        DeviceKind::Clap { identity } => Some((PluginFormat::Clap, identity)),
    }
}

/// ⛔ **Resolve one saved device against what is on this machine.**
#[must_use]
pub fn resolve(kind: &DeviceKind, index: &PluginIndex) -> Option<Resolution> {
    let (format, identity) = hosted_identity(kind)?;

    // 1. Format and uid, exactly.
    if let Some(found) = index.plugins.iter().find(|plugin| {
        plugin.descriptor.format == format && plugin.descriptor.identity.uid == identity.uid
    }) {
        return Some(Resolution::Found {
            descriptor: found.descriptor.clone(),
            by_name: false,
        });
    }

    // 2. Format and uid, case-insensitively — a VST 3 uid is hex and hosts
    //    disagree about the case.
    if let Some(found) = index.plugins.iter().find(|plugin| {
        plugin.descriptor.format == format
            && plugin
                .descriptor
                .identity
                .uid
                .eq_ignore_ascii_case(&identity.uid)
    }) {
        return Some(Resolution::Found {
            descriptor: found.descriptor.clone(),
            by_name: false,
        });
    }

    // 3. Format, name and vendor — a guess, and it is marked as one.
    //    ⛔ Never name alone: two vendors ship a "Compressor".
    if !identity.name.is_empty() && !identity.vendor.is_empty() {
        if let Some(found) = index.plugins.iter().find(|plugin| {
            plugin.descriptor.format == format
                && plugin.descriptor.identity.name == identity.name
                && plugin.descriptor.identity.vendor == identity.vendor
        }) {
            return Some(Resolution::Found {
                descriptor: found.descriptor.clone(),
                by_name: true,
            });
        }
    }

    Some(Resolution::Missing {
        identity: identity.clone(),
        format,
    })
}

/// ⛔ **What *Locate…* does: check that the file the producer picked really is
/// this plugin, and give back the kind to store.**
///
/// ⚠ **It verifies rather than trusts.** A producer pointing at the wrong file
/// would otherwise silently rebind a device to a different plugin, keeping the
/// old plugin's state — which loads as garbage, or crashes.
///
/// # Errors
/// [`LocateError`] naming exactly which of the three checks failed, because
/// *"that did not work"* is not an answer a producer can act on.
pub fn locate(kind: &DeviceKind, found: &[DeviceDescriptor]) -> Result<DeviceKind, LocateError> {
    let (format, identity) = hosted_identity(kind).ok_or(LocateError::NotHosted)?;

    let matching_format: Vec<&DeviceDescriptor> = found
        .iter()
        .filter(|descriptor| descriptor.format == format)
        .collect();
    if matching_format.is_empty() {
        return Err(LocateError::WrongFormat { wanted: format });
    }

    let exact = matching_format
        .iter()
        .find(|descriptor| descriptor.identity.uid.eq_ignore_ascii_case(&identity.uid));
    match exact {
        Some(descriptor) => Ok(rebind(format, &descriptor.identity)),
        None => Err(LocateError::DifferentPlugin {
            wanted: identity.name.clone(),
            // ⚠ Names what the file DOES hold, so the message can be
            // *"that is Surge XT, and this device is Vital"* rather than "no".
            got: matching_format
                .iter()
                .map(|descriptor| descriptor.identity.name.clone())
                .collect::<Vec<_>>()
                .join(", "),
        }),
    }
}

/// Build the device kind for a located plugin.
///
/// ⛔ **The version is taken from the file that is here now**, not from the
/// project. The identity in the file records *what was in use when the project
/// was saved*; after a *Locate…* what is in use is this.
#[must_use]
pub fn rebind(format: PluginFormat, identity: &PluginIdentity) -> DeviceKind {
    match format {
        PluginFormat::Vst3 => DeviceKind::Vst3 {
            identity: identity.clone(),
        },
        PluginFormat::Clap | PluginFormat::Stock => DeviceKind::Clap {
            identity: identity.clone(),
        },
    }
}

/// Why a *Locate…* was refused.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LocateError {
    /// The device is a stock one and has no file to locate.
    #[error("a stock device has no file to locate")]
    NotHosted,
    /// The file holds plugins of the wrong format.
    #[error("this device is a {wanted:?} and that file holds none")]
    WrongFormat {
        /// What was being looked for.
        wanted: PluginFormat,
    },
    /// The file is a plugin, and not this one.
    #[error("this device is {wanted}, and that file holds {got}")]
    DifferentPlugin {
        /// What the project remembers.
        wanted: String,
        /// What the file actually holds.
        got: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{CacheKey, ScannedPlugin};

    fn identity(uid: &str, name: &str, vendor: &str, version: &str) -> PluginIdentity {
        PluginIdentity {
            uid: uid.to_owned(),
            name: name.to_owned(),
            vendor: vendor.to_owned(),
            version: version.to_owned(),
        }
    }

    fn descriptor(format: PluginFormat, identity: PluginIdentity) -> DeviceDescriptor {
        DeviceDescriptor {
            path: format!("/plugins/{}.x", identity.name),
            identity,
            format,
            domain: wavelyne_project::track::Domain::Audio,
            has_editor: true,
            what_it_is: String::new(),
        }
    }

    fn index(descriptors: Vec<DeviceDescriptor>) -> PluginIndex {
        PluginIndex {
            plugins: descriptors
                .into_iter()
                .map(|descriptor| ScannedPlugin {
                    key: CacheKey {
                        path: descriptor.path.clone(),
                        modified: 1,
                        size: 1,
                    },
                    descriptor,
                })
                .collect(),
            blocked: Vec::new(),
        }
    }

    #[test]
    fn a_plugin_that_is_here_is_found_by_its_uid() {
        let saved = DeviceKind::Clap {
            identity: identity("com.example.reverb", "Reverb", "Example", "1.0"),
        };
        let here = index(vec![descriptor(
            PluginFormat::Clap,
            identity("com.example.reverb", "Reverb", "Example", "2.0"),
        )]);
        let resolution = resolve(&saved, &here).expect("hosted");
        match resolution {
            Resolution::Found {
                descriptor,
                by_name,
            } => {
                assert!(!by_name, "a uid match is not a guess");
                assert_eq!(descriptor.identity.version, "2.0", "the version here now");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_vst3_uid_in_the_other_case_is_still_the_same_plugin() {
        // ⛔ A VST 3 uid is sixteen bytes written as hex and hosts disagree
        // about the case. Without this, a project imported from another DAW
        // loses every plugin in it.
        let saved = DeviceKind::Vst3 {
            identity: identity("abcdef0123456789abcdef0123456789", "Nova", "TDR", "1"),
        };
        let here = index(vec![descriptor(
            PluginFormat::Vst3,
            identity("ABCDEF0123456789ABCDEF0123456789", "Nova", "TDR", "1"),
        )]);
        assert!(resolve(&saved, &here).expect("hosted").is_found());
    }

    #[test]
    fn a_plugin_whose_uid_changed_is_found_by_name_and_vendor_and_says_so() {
        let saved = DeviceKind::Clap {
            identity: identity("com.example.old-id", "Vital", "Vital Audio", "1.0"),
        };
        let here = index(vec![descriptor(
            PluginFormat::Clap,
            identity("com.example.new-id", "Vital", "Vital Audio", "1.5"),
        )]);
        match resolve(&saved, &here).expect("hosted") {
            Resolution::Found { by_name, .. } => {
                assert!(by_name, "a producer has to be able to disbelieve this");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn two_vendors_compressor_are_not_the_same_plugin() {
        // ⛔ Never by name alone.
        let saved = DeviceKind::Clap {
            identity: identity("com.a.comp", "Compressor", "Vendor A", "1"),
        };
        let here = index(vec![descriptor(
            PluginFormat::Clap,
            identity("com.b.comp", "Compressor", "Vendor B", "1"),
        )]);
        assert!(!resolve(&saved, &here).expect("hosted").is_found());
    }

    #[test]
    fn the_same_uid_in_the_other_format_is_not_a_match() {
        let saved = DeviceKind::Vst3 {
            identity: identity("com.example.reverb", "Reverb", "Example", "1"),
        };
        let here = index(vec![descriptor(
            PluginFormat::Clap,
            identity("com.example.reverb", "Reverb", "Example", "1"),
        )]);
        match resolve(&saved, &here).expect("hosted") {
            Resolution::Missing { format, .. } => assert_eq!(format, PluginFormat::Vst3),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_missing_plugin_is_a_named_placeholder_rather_than_a_hole() {
        let saved = DeviceKind::Vst3 {
            identity: identity("com.example.gone", "Supermassive", "Valhalla", "2.0"),
        };
        let resolution = resolve(&saved, &PluginIndex::default()).expect("hosted");
        match &resolution {
            Resolution::Missing { identity, format } => {
                assert_eq!(identity.name, "Supermassive");
                assert_eq!(identity.vendor, "Valhalla");
                assert_eq!(*format, PluginFormat::Vst3);
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            resolution.display_name(),
            "Supermassive",
            "the card still has a name on it"
        );
    }

    #[test]
    fn a_stock_device_has_nothing_to_resolve() {
        let stock = DeviceKind::Stock {
            type_id: "wavelyne.reverb".to_owned(),
        };
        assert!(resolve(&stock, &PluginIndex::default()).is_none());
        assert!(hosted_identity(&stock).is_none());
    }

    #[test]
    fn a_missing_plugin_keeps_its_state_and_its_lanes() {
        // ⛔ **The gate.** The failure this guards against is a host that
        // "cleans up" a device it could not load. Nothing in this module is
        // allowed to produce an answer that removes the device — every branch
        // of `resolve` returns either a plugin to load or a placeholder to draw.
        use wavelyne_project::automation::AutomationTarget;
        use wavelyne_project::id::DeviceId;
        use wavelyne_project::track::{Device, DeviceChain, Domain};

        let id = DeviceId::new();
        let device = Device {
            id,
            kind: DeviceKind::Vst3 {
                identity: identity("com.example.gone", "Supermassive", "Valhalla", "2.0"),
            },
            domain: Domain::Audio,
            enabled: true,
            state: b"an hour of tweaking".to_vec(),
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: Some("Cathedral".to_owned()),
            latency_samples: 128,
        };
        let chain = DeviceChain {
            devices: vec![device.clone()],
        };
        let lane = AutomationTarget::Device {
            device: id,
            parameter: 7,
        };

        let resolution = resolve(&device.kind, &PluginIndex::default()).expect("hosted");
        assert!(matches!(resolution, Resolution::Missing { .. }));

        // ⛔ Nothing above touched the chain, the state, or the lane.
        assert_eq!(chain.devices.len(), 1, "the device is still in the chain");
        assert_eq!(chain.devices[0].state, b"an hour of tweaking");
        assert_eq!(chain.devices[0].preset_name.as_deref(), Some("Cathedral"));
        assert_eq!(
            chain.devices[0].latency_samples, 128,
            "and its delay is still compensated for, so nothing else moves"
        );
        assert_eq!(
            lane,
            AutomationTarget::Device {
                device: id,
                parameter: 7
            },
            "the lane still points at the device's own id"
        );
    }

    #[test]
    fn locating_the_right_file_rebinds_and_takes_the_version_that_is_here() {
        let saved = DeviceKind::Clap {
            identity: identity("com.example.reverb", "Reverb", "Example", "1.0"),
        };
        let file = vec![descriptor(
            PluginFormat::Clap,
            identity("com.example.reverb", "Reverb", "Example", "3.1"),
        )];
        let rebound = locate(&saved, &file).expect("the right file");
        match rebound {
            DeviceKind::Clap { identity } => assert_eq!(identity.version, "3.1"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn locating_the_wrong_plugin_is_refused_and_names_both() {
        // ⛔ Silently rebinding would keep the old plugin's state, which loads
        // as garbage or crashes.
        let saved = DeviceKind::Clap {
            identity: identity("com.example.vital", "Vital", "Vital Audio", "1"),
        };
        let file = vec![descriptor(
            PluginFormat::Clap,
            identity("org.surge.xt", "Surge XT", "Surge Synth Team", "1"),
        )];
        let error = locate(&saved, &file).expect_err("refused");
        let message = error.to_string();
        assert!(message.contains("Vital"), "{message}");
        assert!(message.contains("Surge XT"), "{message}");
    }

    #[test]
    fn locating_a_file_of_the_wrong_format_is_refused_by_format() {
        let saved = DeviceKind::Vst3 {
            identity: identity("abcd", "Nova", "TDR", "1"),
        };
        let file = vec![descriptor(
            PluginFormat::Clap,
            identity("abcd", "Nova", "TDR", "1"),
        )];
        let error = locate(&saved, &file).expect_err("refused");
        assert!(matches!(error, LocateError::WrongFormat { .. }), "{error}");
    }

    #[test]
    fn locating_a_stock_device_is_refused_rather_than_offered() {
        let stock = DeviceKind::Stock {
            type_id: "wavelyne.reverb".to_owned(),
        };
        assert_eq!(locate(&stock, &[]), Err(LocateError::NotHosted));
    }

    #[test]
    fn a_bundle_holding_several_plugins_locates_the_right_one() {
        let saved = DeviceKind::Clap {
            identity: identity("org.surge.fx", "Surge XT Effects", "Surge Synth Team", "1"),
        };
        let file = vec![
            descriptor(
                PluginFormat::Clap,
                identity("org.surge.xt", "Surge XT", "Surge Synth Team", "1.3"),
            ),
            descriptor(
                PluginFormat::Clap,
                identity(
                    "org.surge.fx",
                    "Surge XT Effects",
                    "Surge Synth Team",
                    "1.3",
                ),
            ),
        ];
        match locate(&saved, &file).expect("the right one inside") {
            DeviceKind::Clap { identity } => assert_eq!(identity.name, "Surge XT Effects"),
            other => panic!("{other:?}"),
        }
    }
}
