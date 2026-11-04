//! ⛔⛔ ***HEAR IT AS*** — Phase M6, TASK-418 (PRD FR-126): the Final check
//! window's speaker keys and its A/B, as the page names them, onto the audio
//! engine's monitor (`wavelyne_audio::engine::HearAs`).
//!
//! ⛔ **Monitoring only.** This writes two atomic words the live stream reads;
//! the lens that plays them (`wavelyne_studio::lens::Lens`) is built in the live
//! stream's render body and nowhere else, so nothing here — and nothing that
//! renders — can put it in a file (`wavelyne-audio`'s
//! `tests/the_lens_is_never_printed.rs`).

use wavelyne_audio::engine::Controls;
use wavelyne_studio::lens::Profile;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What the monitor is heard as — Finalcheck's Speaker Lens profiles beside
/// Handscore's phone and car. ⚠ An approximation of a kind of speaker, never a
/// measurement of any product; the page says so beside the keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub enum Speaker {
    /// The monitor as it is.
    #[default]
    Flat,
    /// A phone's small speaker.
    Phone,
    /// A car's cabin.
    Car,
    /// A laptop's speakers.
    Laptop,
    /// A small Bluetooth speaker. ⚠ `smallSpeaker` to the page, as the lens
    /// names it.
    #[serde(rename = "smallSpeaker")]
    Small,
    /// A pair of earbuds.
    Earbuds,
}

impl Speaker {
    /// Every speaker, in the order the keys are drawn.
    pub const ALL: [Self; 6] = [
        Self::Flat,
        Self::Phone,
        Self::Car,
        Self::Laptop,
        Self::Small,
        Self::Earbuds,
    ];

    /// The lens's profile.
    #[must_use]
    pub fn profile(self) -> Profile {
        match self {
            Self::Flat => Profile::Flat,
            Self::Phone => Profile::Phone,
            Self::Car => Profile::Car,
            Self::Laptop => Profile::Laptop,
            Self::Small => Profile::SmallSpeaker,
            Self::Earbuds => Profile::Earbuds,
        }
    }

    /// The speaker a profile is.
    #[must_use]
    pub fn of(profile: Profile) -> Self {
        Self::ALL
            .into_iter()
            .find(|speaker| speaker.profile() == profile)
            .unwrap_or(Self::Flat)
    }
}

/// ⛔ **What the monitor is heard as, both halves.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct HearAsView {
    /// The speaker chosen.
    pub speaker: Speaker,
    /// ⚠ A — the flat monitor — is heard, whatever speaker is chosen.
    pub flat: bool,
}

/// ⛔ **Hear the monitor as `view` says**, from the next block (crossfaded).
pub fn hear_as(controls: &Controls, view: HearAsView) {
    controls.hear_as.set_profile(view.speaker.profile());
    controls.hear_as.set_flat(view.flat);
}

/// What the monitor is heard as now.
#[must_use]
pub fn heard(controls: &Controls) -> HearAsView {
    HearAsView {
        speaker: Speaker::of(controls.hear_as.profile()),
        flat: controls.hear_as.flat(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_speaker_reaches_the_monitor_and_reads_back() {
        let controls = Controls::default();
        assert_eq!(heard(&controls), HearAsView::default(), "flat, from launch");
        for speaker in Speaker::ALL {
            for flat in [false, true] {
                hear_as(&controls, HearAsView { speaker, flat });
                assert_eq!(heard(&controls), HearAsView { speaker, flat });
                let expected = if flat {
                    Profile::Flat
                } else {
                    speaker.profile()
                };
                assert_eq!(controls.hear_as.heard(), expected, "{speaker:?}, A {flat}");
            }
        }
    }
}
