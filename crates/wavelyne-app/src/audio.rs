//! ⛔⛔ **WHICH DEVICE, AND HOW MUCH OF IT TO TAKE — TASK-097B.**
//!
//! ▶ **The producer-facing half of the WASAPI ladder.** `device::enumerate`,
//! `device::resolve`, `device::negotiate`, `Granted` and `ModeReason` were all
//! built, gated and correct — and **nothing outside `device.rs` called any of
//! them.** The engine opened `default_output_device()` and there was no Settings
//! ▸ Audio at all: `{ id: 'audio', labelKey: 'settings.audio' }` was a tab with
//! no panel.
//!
//! ⚠ **The ninth instance of this project's signature defect**, caught before it
//! shipped rather than after — the roadmap's own entry for TASK-097B says so and
//! refused to tick the box.
//!
//! # Why the choice is a NAME
//!
//! ⛔ **Not an index.** Indices move when something is plugged in, so a session
//! that opened the wrong interface after a reboot would be a bug nobody could
//! reproduce. ⚠ And a name that is not there falls back to the default rather
//! than refusing: a producer who unplugged their interface wants their session
//! to open and make a sound.

use serde::{Deserialize, Serialize};

use crate::store;

/// Where the choice is kept.
pub const SETTINGS_FILE: &str = "audio.json";

/// ⛔ **What the producer chose in Settings ▸ Audio.**
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct AudioSettings {
    /// ⛔ **The output device by NAME**, or `None` for whatever the system would
    /// pick. See the module header for why it is a name.
    pub device: Option<String>,
    /// ⛔ **How much of the device to take**: `lowLatencyShared`, `exclusive` or
    /// `shared`.
    ///
    /// ⚠ **A token, not an enum**, so a value written by a later version reads
    /// as the default rather than failing to parse the whole document — the same
    /// decision `exporting::ExportSettings::format` makes.
    ///
    /// ⛔ **The default is the polite one.** A fresh install must not silence
    /// every other application on the machine, and a producer who wants that
    /// has to ask for it.
    pub mode: String,
}

/// The token for the default share mode.
pub const DEFAULT_MODE: &str = "lowLatencyShared";

impl AudioSettings {
    /// ⛔ **The settings as the engine needs them**, with anything unreadable
    /// replaced by a default rather than refused.
    #[must_use]
    pub fn sanitised(&self) -> Self {
        Self {
            // ⚠ An empty string is not a device. It arrives from a `<select>`
            // whose "System default" option carries no value.
            device: self
                .device
                .as_ref()
                .filter(|name| !name.trim().is_empty())
                .cloned(),
            mode: match self.mode.as_str() {
                "exclusive" | "shared" | DEFAULT_MODE => self.mode.clone(),
                // ⚠ A token from a later version, or an empty document.
                _ => DEFAULT_MODE.to_owned(),
            },
        }
    }

    /// The share mode this asks for.
    #[must_use]
    pub fn share_mode(&self) -> wavelyne_audio::device::ShareMode {
        match self.sanitised().mode.as_str() {
            "exclusive" => wavelyne_audio::device::ShareMode::Exclusive,
            "shared" => wavelyne_audio::device::ShareMode::Shared,
            _ => wavelyne_audio::device::ShareMode::LowLatencyShared,
        }
    }
}

/// ⛔ **What is on disk**, or the defaults.
///
/// ⚠ A corrupt document is *discarded*, not repaired: it is a setting with a
/// safe default, and refusing to start over one would be a product that will not
/// open.
#[must_use]
pub fn read() -> AudioSettings {
    store::read_document(SETTINGS_FILE)
        .and_then(|text| serde_json::from_str::<AudioSettings>(&text).ok())
        .unwrap_or_default()
        .sanitised()
}

/// ⛔ **Write the choice back.** Answers whatever went wrong.
///
/// # Errors
/// Whatever the store reports.
pub fn write(settings: &AudioSettings) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(&settings.sanitised())
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    store::write_document(SETTINGS_FILE, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ **The default is the POLITE rung.**
    ///
    /// ⚠ A fresh install that took the device exclusively would silence every
    /// other application on the machine — a browser, a video call, a reference
    /// track — without anybody having asked for it.
    #[test]
    fn a_fresh_install_does_not_take_the_whole_device() {
        let fresh = AudioSettings::default().sanitised();
        assert_eq!(fresh.mode, DEFAULT_MODE);
        assert_eq!(
            fresh.share_mode(),
            wavelyne_audio::device::ShareMode::LowLatencyShared
        );
        assert_eq!(fresh.device, None, "a fresh install names no device");
    }

    /// ⚠ A token from a later version reads as the default rather than failing
    /// to parse the whole document.
    #[test]
    fn a_mode_this_build_does_not_know_reads_as_the_default() {
        let later = AudioSettings {
            device: None,
            mode: "quantumDirect".to_owned(),
        };
        assert_eq!(later.sanitised().mode, DEFAULT_MODE);
    }

    #[test]
    fn each_mode_this_build_knows_survives_a_round_trip() {
        for mode in ["lowLatencyShared", "exclusive", "shared"] {
            let kept = AudioSettings {
                device: None,
                mode: mode.to_owned(),
            }
            .sanitised();
            assert_eq!(kept.mode, mode);
        }
    }

    /// ⚠ The picker's "System default" option carries no value, so an empty
    /// string arrives and must not become a device nobody has.
    #[test]
    fn an_empty_device_name_is_no_device() {
        let blank = AudioSettings {
            device: Some("   ".to_owned()),
            mode: DEFAULT_MODE.to_owned(),
        };
        assert_eq!(blank.sanitised().device, None);
    }

    #[test]
    fn a_chosen_device_survives_a_round_trip() {
        let chosen = AudioSettings {
            device: Some("Focusrite USB".to_owned()),
            mode: "exclusive".to_owned(),
        };
        let text = serde_json::to_string(&chosen).expect("it serialises");
        let back: AudioSettings = serde_json::from_str(&text).expect("and comes back");
        assert_eq!(back.sanitised(), chosen);
    }
}
