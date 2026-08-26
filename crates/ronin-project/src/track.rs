//! Tracks, and the device chain on each of them.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::id::{DeviceId, TrackId};

/// What a track carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum TrackKind {
    /// Samples in, samples out.
    Audio,
    /// Notes in, an instrument turns them into samples.
    Midi,
    /// A bus other tracks feed. ⚠ A real bus with its own chain — FR-016.
    Group,
    /// The one every other track eventually reaches.
    Master,
}

/// What a device consumes and produces — ⛔ `prd.md` § 2.4a.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum Domain {
    /// Notes in, notes out — an arpeggiator, a chord device.
    Note,
    /// Notes in, audio out.
    Instrument,
    /// Audio in, audio out.
    Audio,
}

/// What kind of thing a device is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
// ⛔ `rename_all_fields` as well as `rename_all` — see `clip::ClipContent`.
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum DeviceKind {
    /// One of Ronin's own.
    Stock {
        /// Which one.
        type_id: String,
    },
    /// A hosted VST3.
    Vst3 {
        /// Enough to find it again, and to name it when it is missing.
        identity: PluginIdentity,
    },
    /// A hosted CLAP.
    Clap {
        /// Enough to find it again, and to name it when it is missing.
        identity: PluginIdentity,
    },
}

/// Enough about a plugin to find it again, or to name it when it is gone.
///
/// ⛔ Stored so a missing plugin becomes a **named placeholder that keeps its
/// state** rather than a hole — `prd.md` § 2.6 and § 12.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PluginIdentity {
    /// The format's own identifier.
    pub uid: String,
    /// What it calls itself.
    pub name: String,
    /// Who made it.
    pub vendor: String,
    /// Which version was in use when the project was saved.
    pub version: String,
}

/// One device in a chain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Device {
    /// Its identity.
    pub id: DeviceId,
    /// What it is.
    pub kind: DeviceKind,
    /// What it consumes and produces. See [`DeviceChain::is_valid`].
    pub domain: Domain,
    /// Whether it is switched on.
    pub enabled: bool,
    /// The plugin's own opaque state.
    ///
    /// ⛔ **Untrusted on the way back in.** It is a length-prefixed blob written
    /// by somebody else's code, and § 2.7 says every one of those is
    /// bounds-checked before it reaches an allocator.
    #[ts(type = "number[]")]
    pub state: Vec<u8>,
    /// Which preset it is showing, when it knows.
    pub preset_name: Option<String>,
    /// How much delay it introduces, for graph-wide compensation.
    pub latency_samples: u32,
}

/// ⛔ **One ordered list, well-typed by [`Domain`]** — `prd.md` § 2.4a.
///
/// The chain is valid only if it reads `Note* Instrument? Audio*`, which makes
/// "you cannot put an arpeggiator after a reverb" a property of the type rather
/// than a rule somebody remembers to check.
///
/// ⚠ **Three separate lists was the obvious alternative and it is worse.**
/// With three lists, "where does this device go" is answered by whichever list
/// the drop landed in, reordering across a boundary is a special case, and the
/// render order becomes a concatenation four pieces of code have to agree about.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, Default)]
// ⚠ Transparent over its `Vec`, and `ts-rs` needs telling — see `log::Lamport`.
#[serde(transparent)]
// ⚠ `as`, not `type`. `type` writes the TypeScript text verbatim and generates
// no import, so the binding referred to a `Device` the file had never heard of
// and `tsc` rejected it. `as` tells ts-rs the shape, which keeps the dependency
// tracking that writes the import line.
#[ts(export, export_to = "../../../src/bindings/", as = "Vec<Device>")]
pub struct DeviceChain {
    /// The devices, in render order.
    pub devices: Vec<Device>,
}

impl DeviceChain {
    /// Whether the chain reads `Note* Instrument? Audio*`.
    ///
    /// ⛔ The one rule in § 2.4a, checked in exactly one place. `apply` refuses
    /// any operation that would leave a chain failing this, so an invalid chain
    /// cannot reach the scheduler — or the file.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let mut seen_instrument = false;
        let mut seen_audio = false;
        for device in &self.devices {
            match device.domain {
                Domain::Note => {
                    if seen_instrument || seen_audio {
                        return false;
                    }
                }
                Domain::Instrument => {
                    if seen_instrument || seen_audio {
                        return false;
                    }
                    seen_instrument = true;
                }
                Domain::Audio => seen_audio = true,
            }
        }
        true
    }

    /// The sum of every enabled device's latency.
    #[must_use]
    pub fn latency_samples(&self) -> u64 {
        self.devices
            .iter()
            .filter(|device| device.enabled)
            .map(|device| u64::from(device.latency_samples))
            .sum()
    }
}

/// Where a track takes its input from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct InputRouting {
    /// Which device input, when one is chosen.
    pub device_input: Option<u16>,
    /// Which MIDI channel to accept, or all of them.
    pub midi_channel: Option<u8>,
}

/// Where a track sends its output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct OutputRouting {
    /// The bus it feeds. `None` means the master.
    pub to_track: Option<TrackId>,
}

/// One send from a track to a bus.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Send {
    /// Where it goes.
    pub to_track: TrackId,
    /// How much, in decibels.
    pub gain_db: f32,
    /// Whether it is taken before the fader.
    pub pre_fader: bool,
}

/// A track.
///
/// ⚠ **No `clips` field**, and that is deliberate — clips live in one flat map
/// on [`crate::Project`]. See [`crate::Project::clips`] for the reason.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Track {
    /// Its identity.
    pub id: TrackId,
    /// What it carries.
    pub kind: TrackKind,
    /// What the producer calls it.
    pub name: String,
    /// Its colour, as `0x00RRGGBB`.
    pub color: u32,
    /// How tall it draws, in pixels.
    pub height: u32,
    /// The group it is folded into, if any.
    pub parent_id: Option<TrackId>,
    /// Its devices, in render order.
    pub chain: DeviceChain,
    /// Where it takes input from.
    pub input: InputRouting,
    /// Where it sends output.
    pub output: OutputRouting,
    /// Its sends.
    pub sends: Vec<Send>,
    /// Fader position, in decibels.
    pub gain_db: f32,
    /// Pan, −1.0 hard left to 1.0 hard right.
    pub pan: f32,
    /// Whether it is muted.
    pub muted: bool,
    /// Whether it is soloed.
    pub soloed: bool,
    /// Whether it is armed for recording.
    pub armed: bool,
    /// Whether its input is monitored.
    ///
    /// ⛔ **False by default, and it stays that way.** A microphone in front of
    /// the monitors feeds back the moment an input is selected — the Phase 2
    /// gate names this exactly.
    pub monitor: bool,
    /// Whether it has been rendered to audio to save CPU.
    pub frozen: bool,
}

impl Track {
    /// A new track of the given kind, with Ronin's defaults.
    #[must_use]
    pub fn new(kind: TrackKind, name: impl Into<String>) -> Self {
        Self {
            id: TrackId::new(),
            kind,
            name: name.into(),
            color: DEFAULT_TRACK_COLOR,
            height: DEFAULT_TRACK_HEIGHT,
            parent_id: None,
            chain: DeviceChain::default(),
            input: InputRouting::default(),
            output: OutputRouting::default(),
            sends: Vec::new(),
            gain_db: 0.0,
            pan: 0.0,
            muted: false,
            soloed: false,
            armed: false,
            // ⛔ See the field. Never true by default.
            monitor: false,
            frozen: false,
        }
    }
}

/// The colour a track opens at.
pub const DEFAULT_TRACK_COLOR: u32 = 0x0055_8899;
/// How tall a track opens, in pixels.
pub const DEFAULT_TRACK_HEIGHT: u32 = 96;

#[cfg(test)]
mod tests {
    use super::*;

    fn device(domain: Domain) -> Device {
        Device {
            id: DeviceId::new(),
            kind: DeviceKind::Stock {
                type_id: "eq".to_owned(),
            },
            domain,
            enabled: true,
            state: Vec::new(),
            preset_name: None,
            latency_samples: 0,
        }
    }

    fn chain(domains: &[Domain]) -> DeviceChain {
        DeviceChain {
            devices: domains.iter().copied().map(device).collect(),
        }
    }

    #[test]
    fn an_empty_chain_is_valid() {
        // ⚠ An audio track simply has no instrument and no note devices, so it
        // needs no separate model — § 2.4a.
        assert!(chain(&[]).is_valid());
    }

    #[test]
    fn note_then_instrument_then_audio_is_the_valid_shape() {
        assert!(chain(&[
            Domain::Note,
            Domain::Note,
            Domain::Instrument,
            Domain::Audio,
            Domain::Audio
        ])
        .is_valid());
    }

    #[test]
    fn an_arpeggiator_after_a_reverb_is_not_representable() {
        // ⛔ The sentence § 2.4a uses, as a test.
        assert!(!chain(&[Domain::Audio, Domain::Note]).is_valid());
    }

    #[test]
    fn a_note_device_after_the_instrument_is_refused() {
        assert!(!chain(&[Domain::Instrument, Domain::Note]).is_valid());
    }

    #[test]
    fn two_instruments_in_one_chain_are_refused() {
        // ⚠ `Note* Instrument? Audio*` — at most one.
        assert!(!chain(&[Domain::Instrument, Domain::Instrument]).is_valid());
    }

    #[test]
    fn a_chain_of_audio_alone_is_valid() {
        assert!(chain(&[Domain::Audio, Domain::Audio]).is_valid());
    }

    #[test]
    fn latency_counts_only_the_devices_that_are_switched_on() {
        // ⛔ A readout that can lie will. A bypassed plugin contributes no
        // latency, and compensating for it would push the whole track late.
        let mut c = chain(&[Domain::Audio, Domain::Audio]);
        c.devices[0].latency_samples = 512;
        c.devices[1].latency_samples = 128;
        assert_eq!(c.latency_samples(), 640);
        c.devices[0].enabled = false;
        assert_eq!(c.latency_samples(), 128);
    }

    #[test]
    fn a_new_track_never_monitors_its_input() {
        // ⛔ Feedback the moment an input is selected. This default is the only
        // thing preventing it.
        assert!(!Track::new(TrackKind::Audio, "Vocal").monitor);
    }
}
