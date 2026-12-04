//! ⛔⛔ **WAVELYNE WAVETABLE'S FACE, ITS APP SIDE** — Phase M14, TASK-674 (with TASK-663's
//! editor and the seams the synth's builders left the face: `crates/wavelyne-wavetable/SEAMS.md`).
//!
//! The face draws every control itself (`src/components/devices/ownControls.ts`); what a control
//! cannot say comes from here, each picture a measurement of the synth's own:
//!
//! - [`live`]: the synth now — the voices, the newest voice's positions, envelopes, LFOs and
//!   cutoffs — read off the audio thread's copy of a shown face (`wavelyne_audio::faces`),
//!   packed by the device ([`wavelyne_dsp::devices::wavetable::reading`]).
//! - [`view`]: the table each oscillator plays (the factory's, or its own file's, built by the
//!   device's own builder), and the lines the engine's own envelopes, LFOs and filters draw.
//! - [`patch`]: the patch's own data (the state blob, `wavelyne_wavetable::state`) as the face
//!   shows it — the matrix, the effects racks, the arpeggiator's patterns, the clips, the
//!   tuning, the layers, the samples' zones — and every edit to it, one undo step each.
//! - [`sample`]: an oscillator's sample as its waveform (its edits applied), the slices the
//!   device's own onset finder finds in it, and the spectrum a Spectral oscillator's drawn mask
//!   lies over.
//! - [`editor`]: the wavetable editor's sessions (`tables::editor::TableEditor`), one per
//!   oscillator a face has open, and the table it makes written into the project and played.
//!
//! ⛔ Every edit to the patch is planned here, against the device as the project holds it, and
//! committed by the app as one gesture; the face never writes a blob of its own.

pub mod editor;
pub mod live;
pub mod patch;
pub mod refusals;
pub mod sample;
pub mod view;

use wavelyne_project::id::{DeviceId, TrackId};
use wavelyne_project::project::Project;
use wavelyne_project::track::{Device, Track};

/// ⛔ Wavelyne Wavetable's `type_id`.
pub const TYPE_ID: &str = "wavetable";

/// What the face says of a device that should be an Wavelyne Wavetable.
const NOT_A_WAVETABLE: &str = "that device is not an Wavelyne Wavetable";

/// ⛔ **The Wavelyne Wavetable `device` on `track`**, and its track — or a sentence.
///
/// # Errors
/// No such track, no such device, or a device that is not an Wavelyne Wavetable.
pub fn found(
    project: &Project,
    track: TrackId,
    device: DeviceId,
) -> Result<(&Track, &Device), String> {
    let held = project
        .track(track)
        .ok_or_else(|| "that track has gone".to_owned())?;
    let device = crate::plugins::stock_device_in(held, device, TYPE_ID, NOT_A_WAVETABLE)?;
    Ok((held, device))
}

/// ⛔ A device's controls, every one: what the project holds, its defaults past the end of an
/// older list.
#[must_use]
pub fn controls_of(device: &Device) -> Vec<f64> {
    wavelyne_dsp::registry::find(TYPE_ID).map_or_else(
        || device.params.clone(),
        |spec| spec.completed(&device.params),
    )
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    /// Where the face's own copy of the synth's controls lives (`wavetable/controls.fixture.json`).
    fn fixture() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../src/components/devices/wavetable/controls.fixture.json")
    }

    /// ⛔⛔ **The face's copy of the synth's controls is the roster's** — every control, as the panel
    /// hands it (`panel_param` at its default), in panel order. The face's tests draw from it and
    /// check that every control is drawn somewhere; this keeps it current. ⚠ Regenerate with
    /// `WAVETABLE_FIXTURE_WRITE=1` after the synth's controls change, and commit it.
    #[test]
    fn the_faces_controls_fixture_is_the_rosters() {
        let spec =
            wavelyne_dsp::registry::find(super::TYPE_ID).expect("the synth is on the roster");
        let params: Vec<_> = spec
            .params
            .iter()
            .map(|param| crate::panel::panel_param(param, param.default))
            .collect();
        let made = format!(
            "{}\n",
            serde_json::to_string_pretty(&params).expect("controls serialise")
        );
        if std::env::var_os("WAVETABLE_FIXTURE_WRITE").is_some() {
            std::fs::write(fixture(), &made).expect("the fixture written");
        }
        let held = std::fs::read_to_string(fixture()).unwrap_or_default();
        assert!(
            held.replace("\r\n", "\n") == made,
            "the face's controls fixture is stale: run this test with WAVETABLE_FIXTURE_WRITE=1"
        );
    }
}
