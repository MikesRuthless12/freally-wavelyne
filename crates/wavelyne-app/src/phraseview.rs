//! ⛔⛔ **A NOTE DEVICE'S PICTURE, AS ITS CARD READS IT** — TASK-679L (the owner, 2026-11-16:
//! *"ensure that you do the rest of the fleet's app faces and UI cards, all of them, not just a
//! few of them"*, *"i mean for this app"*).
//!
//! ▶ The picture is what the device does to a played phrase, as it is set NOW
//! (`wavelyne_dsp::devices::phrase_picture`): the device is built from its stored controls,
//! played the one phrase every note device is played, and the notes it sends on are written
//! down. Never a shape drawn from the knobs.
//!
//! ⛔ **Two halves, because of the lock.** [`phrase_params`] copies the device's type and
//! controls under the session's lock; [`phrase_view_of`] builds and runs it after the lock is
//! given back.

use serde::Serialize;
use ts_rs::TS;

use wavelyne_dsp::devices::{phrase_picture, PhraseNote, PhrasePicture};
use wavelyne_project::id::DeviceId;
use wavelyne_project::track::{DeviceKind, Domain, Track};

use crate::plugins::device_in;

/// One note of a phrase, as the page draws it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PhraseNoteView {
    /// Where it starts, beats from the phrase's start.
    pub at_beats: f32,
    /// How long it sounds, beats.
    pub length_beats: f32,
    /// Its pitch, a MIDI note number.
    pub note: u8,
    /// How hard it is struck, 0 to 1.
    pub velocity: f32,
}

/// ⛔⛔ **What a note device does to the phrase it is played**, for a card's small display and a
/// face's large one.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct PhraseView {
    /// How long the picture is, beats.
    pub span_beats: f32,
    /// The phrase that went in.
    pub played: Vec<PhraseNoteView>,
    /// The notes the device sent on, in the order they started.
    pub answered: Vec<PhraseNoteView>,
    /// How many expression messages it sent (pressure, timbre, bend): counted, not drawn.
    pub expression: u32,
}

impl PhraseNoteView {
    #[allow(clippy::cast_possible_truncation)]
    fn of(note: &PhraseNote) -> Self {
        Self {
            at_beats: note.at_beats as f32,
            length_beats: note.length_beats as f32,
            note: note.note,
            velocity: note.velocity,
        }
    }
}

impl PhraseView {
    #[allow(clippy::cast_possible_truncation)]
    fn of(picture: &PhrasePicture) -> Self {
        Self {
            span_beats: picture.span_beats as f32,
            played: picture.played.iter().map(PhraseNoteView::of).collect(),
            answered: picture.answered.iter().map(PhraseNoteView::of).collect(),
            expression: u32::try_from(picture.expression).unwrap_or(u32::MAX),
        }
    }
}

/// ⛔ **`device`'s type and stored controls, if it is a stock note device** — what the lock is
/// held for: a copy, nothing built. `Ok(None)` for an instrument, an audio effect or a hosted
/// plugin.
///
/// # Errors
///
/// The sentence that says the device is not on the track.
pub fn phrase_params(
    track: &Track,
    device: DeviceId,
) -> Result<Option<(String, Vec<f64>)>, String> {
    let held = device_in(track, device)?;
    Ok(match &held.kind {
        DeviceKind::Stock { type_id } if held.domain == Domain::Note => {
            Some((type_id.clone(), held.params.clone()))
        }
        _ => None,
    })
}

/// ⛔⛔ **The note device `type_id` with `params` its stored controls, played its phrase at
/// `tempo_bpm`.** ⚠ Off the session's lock: it builds a device and runs seconds of blocks.
/// `None` for a device that is no note device, or that this build declares and does not make.
#[must_use]
pub fn phrase_view_of(type_id: &str, params: &[f64], tempo_bpm: f64) -> Option<PhraseView> {
    let spec = wavelyne_dsp::registry::find(type_id)?;
    if spec.domain != wavelyne_dsp::device::Domain::Note {
        return None;
    }
    phrase_picture(type_id, params, tempo_bpm).map(|picture| PhraseView::of(&picture))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::stock_device;
    use wavelyne_project::track::TrackKind;

    #[test]
    fn a_note_device_on_a_track_is_drawn_and_nothing_else_is() {
        let mut track = Track::new(TrackKind::Midi, "Keys");
        let arp = stock_device("arpeggiator").expect("on the roster");
        let synth = stock_device("modelled_synth").expect("on the roster");
        let delay = stock_device("delay").expect("on the roster");
        let (arp_id, synth_id, delay_id) = (arp.id, synth.id, delay.id);
        track.chain.devices.extend([arp, synth, delay]);
        let (type_id, values) = phrase_params(&track, arp_id)
            .expect("on the track")
            .expect("a note device");
        assert_eq!(type_id, "arpeggiator");
        let view = phrase_view_of(&type_id, &values, 120.0).expect("drawn");
        assert_eq!(view.played.len(), wavelyne_dsp::devices::PHRASE.len());
        assert!(view.answered.len() > view.played.len() / 2, "{view:?}");
        assert!((view.span_beats - 6.0).abs() < 1e-6);
        // ⛔ An instrument and an audio effect are not drawn as a note device.
        assert_eq!(phrase_params(&track, synth_id).expect("on the track"), None);
        assert_eq!(phrase_params(&track, delay_id).expect("on the track"), None);
        assert!(phrase_view_of("delay", &[], 120.0).is_none());
        assert!(phrase_view_of("modelled_synth", &[], 120.0).is_none());
        assert!(phrase_params(&track, DeviceId::new()).is_err());
    }

    #[test]
    fn its_notes_are_sent_as_the_page_reads_them() {
        let view = phrase_view_of("scale", &[], 120.0).expect("drawn");
        let text = serde_json::to_value(&view).expect("serialised");
        assert!(text["spanBeats"].is_number());
        assert!(text["played"][0]["atBeats"].is_number());
        assert!(text["played"][0]["lengthBeats"].is_number());
        assert!(text["answered"].is_array());
        assert!(text["expression"].is_number());
    }
}
