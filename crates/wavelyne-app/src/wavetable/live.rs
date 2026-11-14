//! ⛔⛔ **Wavelyne Wavetable, now** — what its face draws moving (TASK-674).
//!
//! The device packs the engine's glance into its eight readings after each block of a face on
//! screen ([`wavelyne_dsp::devices::wavetable::reading`]); the audio thread copies them into the
//! face bank (`wavelyne_audio::faces`); this reads them back. ⛔ Nothing here is worked out from
//! the controls: a position, a level or a value the synth did not report is `None`, and the face
//! draws nothing for it.

use serde::Serialize;
use ts_rs::TS;

use wavelyne_audio::faces::FaceBank;
use wavelyne_audio::rack::DeviceKey;
use wavelyne_dsp::devices::wavetable::reading;
use wavelyne_project::id::DeviceId;

/// ⛔ **What the synth is doing now**, as its face draws it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct WavetableLive {
    /// How many voices sound.
    pub voices: u32,
    /// The newest voice's note — `None` while none sounds.
    pub note: Option<u8>,
    /// Oscillators 1–3's positions in their tables, `0 ..= 1`, modulation included — `None` for
    /// one that is off (or with no voice sounding).
    pub positions: Vec<Option<f64>>,
    /// Envelopes 1–4's levels, `0 ..= 1` — `None` for one that does not run.
    pub envelopes: Vec<Option<f64>>,
    /// LFOs 1–10's values, `-1 ..= 1` — `None` for one nothing reads (it is not worked out).
    pub lfos: Vec<Option<f64>>,
    /// Filters 1 and 2's cutoffs, Hz, as the newest voice filters — `None` while one is off.
    pub cutoffs: Vec<Option<f64>>,
}

impl WavetableLive {
    /// The face's view of the engine's glance.
    #[must_use]
    pub fn of(glance: &wavelyne_dsp::devices::wavetable::engine::Glance) -> Self {
        Self {
            voices: u32::try_from(glance.voices).unwrap_or(u32::MAX),
            note: glance.note,
            positions: glance.positions.to_vec(),
            envelopes: glance.envelopes.to_vec(),
            lfos: glance.lfos.to_vec(),
            cutoffs: glance.cutoffs.to_vec(),
        }
    }
}

/// ⛔⛔ **The synth on `device`, now** — `None` while its face is not being shown (the bank keeps a
/// device's readings only for a face on screen) or before it has played a block.
#[must_use]
pub fn live(device: DeviceId) -> Option<WavetableLive> {
    let face = FaceBank::global().face(DeviceKey::Device(device.to_bytes()))?;
    let readings = face.readings()?;
    Some(WavetableLive::of(&reading::unpack(&readings)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_dsp::devices::wavetable::engine::Glance;

    /// ⛔ The face's view says what the glance says, and nothing of what it does not.
    #[test]
    fn the_view_is_the_glance() {
        let glance = Glance {
            voices: 2,
            note: Some(64),
            positions: [Some(0.5), None, None],
            envelopes: [Some(1.0), None, None, Some(0.25)],
            lfos: [
                None,
                Some(-0.5),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            ],
            cutoffs: [Some(400.0), None],
        };
        let view = WavetableLive::of(&glance);
        assert_eq!(view.voices, 2);
        assert_eq!(view.note, Some(64));
        assert_eq!(view.positions, vec![Some(0.5), None, None]);
        assert_eq!(view.envelopes[3], Some(0.25));
        assert_eq!(view.lfos[1], Some(-0.5));
        assert_eq!(view.lfos.len(), 10);
        assert_eq!(view.cutoffs, vec![Some(400.0), None]);
    }

    /// ⛔ A device whose face is not shown has nothing live to say.
    #[test]
    fn a_face_not_shown_reads_nothing() {
        let id = DeviceId::new();
        assert_eq!(live(id), None);
    }
}
