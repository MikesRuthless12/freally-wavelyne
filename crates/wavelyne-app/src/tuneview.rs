//! ⛔⛔ **WAVELYNE TUNE'S FACE, LIVE** — TASK-1340.8 (Freally Takelight's tuner, remade in
//! Wavelyne).
//!
//! What the face draws that the panel's controls cannot say: the pitch the voice is singing, the
//! note Tune pulls it to, and the pitch that comes out (`StockDevice::readings`, copied by the
//! audio thread after each block of a shown face). ⛔ **Nothing is named from audio but a pitch**:
//! the note is the nearest of the key the producer chose (no key is heard, 2026-12-05).

use serde::Serialize;
use ts_rs::TS;

use wavelyne_audio::faces::FaceBank;
use wavelyne_audio::rack::DeviceKey;
use wavelyne_project::id::DeviceId;

/// ⛔ **What Tune's face draws now.** Pitches are MIDI numbers (69 is A4), with cents in the
/// fraction; `None` where there is none (nothing sung, nothing pulled to).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct TuneView {
    /// Whether a pitch is heard.
    pub voiced: bool,
    /// The pitch sung.
    pub sung: Option<f32>,
    /// The pitch out.
    pub out: Option<f32>,
    /// The note it is pulled to.
    pub target: Option<i32>,
}

/// The device's readings, as the face reads them.
fn of(values: [f32; wavelyne_dsp::device::READINGS]) -> TuneView {
    use wavelyne_dsp::devices::tune_reading as at;
    let pitch = |value: f32| value.is_finite().then_some(value);
    #[allow(clippy::cast_possible_truncation)]
    let target = pitch(values[at::TARGET]).map(|note| note.round() as i32);
    let voiced = values[at::VOICED] >= 0.5;
    TuneView {
        voiced,
        sung: if voiced {
            pitch(values[at::SUNG])
        } else {
            None
        },
        out: if voiced { pitch(values[at::OUT]) } else { None },
        target,
    }
}

/// ⛔ Tune's face, now — `None` while the face is not shown.
#[must_use]
pub fn view(device: DeviceId) -> Option<TuneView> {
    let face = FaceBank::global().face(DeviceKey::Device(device.to_bytes()))?;
    Some(face.readings().map(of).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_dsp::devices::tune_reading as at;

    #[test]
    fn a_heard_voice_is_its_pitches_and_its_note() {
        let mut values = [0.0_f32; wavelyne_dsp::device::READINGS];
        values[at::VOICED] = 1.0;
        values[at::SUNG] = 68.6;
        values[at::OUT] = 69.0;
        values[at::TARGET] = 69.0;
        assert_eq!(
            of(values),
            TuneView {
                voiced: true,
                sung: Some(68.6),
                out: Some(69.0),
                target: Some(69),
            }
        );
    }

    #[test]
    fn nothing_sung_is_nothing_drawn_never_a_number_made_up() {
        let mut values = [0.0_f32; wavelyne_dsp::device::READINGS];
        values[at::SUNG] = f32::NAN;
        values[at::OUT] = f32::NAN;
        values[at::TARGET] = f32::NAN;
        assert_eq!(of(values), TuneView::default());
        // ⚠ Unvoiced with stale pitches left in the slots: still nothing sung.
        values[at::SUNG] = 60.0;
        values[at::OUT] = 60.0;
        assert_eq!(of(values).sung, None);
    }
}
