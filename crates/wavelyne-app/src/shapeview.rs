//! ⛔⛔ **A STOCK DEVICE'S OWN PICTURE, ASKED ALONE** — TASK-679C and TASK-990 to 992: the owner,
//! 2026-11-16, on the approved samples: *"now can you have the rest of my stock plugins look
//! that good? and can you create the face and UI cards of all of them"*, then *"make all my
//! plugins look that good for the ui card and the main ui"*.
//!
//! ▶ The look's rule is that the picture is the device, from the engine's own answer. Every
//! stock device already declares its picture (`wavelyne_dsp::face::Visual`, TASK-101) and its
//! panel already measures it (`panel::device_panel`): the curve it applies over frequency
//! (`StockDevice::curve_db_at`), what it does to a signal (`analysis::transfer`), its level curve
//! (`analysis::level`), its envelopes as a voice runs them (`contour::trace`). A rack CARD had no
//! way to ask for those without a whole panel, so a card of any device but the two samples drew
//! knobs under nothing.
//!
//! ⛔ **The same measurements, never a second set.** [`shape_view_of`] IS the panel's own
//! (`device_panel`) with everything but the picture left out, so a card and its face cannot
//! disagree, and the panel's kept level curves (`LEVEL_CURVES`) serve both.
//!
//! ⚠ May build a device: never called holding the session's lock ([`shape_ask`] copies the
//! device out under it).

use serde::Serialize;
use ts_rs::TS;

use wavelyne_dsp::face::Visual;
use wavelyne_project::id::DeviceId;
use wavelyne_project::track::{Device, DeviceKind, Track};

use crate::panel::{device_panel, CurvePoint, EnvelopeTrace, LevelPoint, TransferPoint};
use crate::plugins::device_in;

/// ⛔⛔ **What a stock device's picture is drawn from**: the picture it declares, and the
/// measurements of it. ⚠ Each list is empty unless the device declares the picture that draws
/// it: an EQ answers a curve, a saturator a transfer, a compressor its levels, a synth its
/// envelopes; a device whose picture is live (a spectrum, a scope, a stereo field) or its own
/// answer to a hit (`lookview`) or a note (`noteview`) answers none of the four.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct ShapeView {
    /// The picture the device declares.
    pub visual: Visual,
    /// What it does at each frequency, in decibels — where it declares a curve.
    pub curve: Vec<CurvePoint>,
    /// What goes in against what comes out — where it declares a transfer.
    pub transfer: Vec<TransferPoint>,
    /// Its settled level out against level in — where it declares a gain reduction.
    pub levels: Vec<LevelPoint>,
    /// Its envelopes as a voice runs them — where it declares an envelope.
    pub envelopes: Vec<EnvelopeTrace>,
}

/// ⛔ **`device` on `track`, copied out to be measured** — `None` for a hosted plugin (its
/// picture is the vendor's window).
///
/// # Errors
/// The device is not on the track.
pub fn shape_ask(track: &Track, device: DeviceId) -> Result<Option<Device>, String> {
    let held = device_in(track, device)?;
    Ok(matches!(held.kind, DeviceKind::Stock { .. }).then(|| held.clone()))
}

/// ⛔⛔ **`device`'s picture, measured** — the panel's own measurements at `sample_rate`. `None`
/// for a device this build has no panel for (a hosted plugin, a stock device with no controls).
#[must_use]
pub fn shape_view_of(device: &Device, sample_rate: u32) -> Option<ShapeView> {
    let panel = device_panel(device, sample_rate)?;
    Some(ShapeView {
        visual: panel.face.visual,
        curve: panel.curve,
        transfer: panel.transfer,
        levels: panel.levels.unwrap_or_default(),
        envelopes: panel.envelopes.unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::stock_device;
    use wavelyne_dsp::device::Domain;
    use wavelyne_project::track::TrackKind;

    fn view(type_id: &str) -> ShapeView {
        let device = stock_device(type_id).unwrap_or_else(|| panic!("{type_id} is on the roster"));
        shape_view_of(&device, 48_000).unwrap_or_else(|| panic!("{type_id} has a panel"))
    }

    #[test]
    fn each_declared_picture_answers_its_own_measurement_and_no_other() {
        // ▶ A card asks this for any stock device; what comes back is what the device declares.
        let eq = view("eq");
        assert_eq!(eq.visual, Visual::EqCurve);
        assert!(eq.curve.len() > 16, "an EQ answers its curve");
        assert!(eq.curve.windows(2).all(|pair| pair[0].hz < pair[1].hz));
        assert!(eq.transfer.is_empty() && eq.levels.is_empty() && eq.envelopes.is_empty());

        let drive = view("drive");
        assert_eq!(drive.visual, Visual::TransferCurve);
        assert!(drive.transfer.len() > 16, "a drive answers its transfer");
        assert!(drive.curve.is_empty() && drive.levels.is_empty());

        let compressor = view("compressor");
        assert_eq!(compressor.visual, Visual::GainReduction);
        assert!(compressor.levels.len() > 4, "a compressor answers its levels");
        assert!(compressor
            .levels
            .windows(2)
            .all(|pair| pair[0].input_db < pair[1].input_db));

        let synth = view("modelled_synth");
        assert_eq!(synth.visual, Visual::Envelope);
        assert!(!synth.envelopes.is_empty(), "a synth answers its envelopes");
    }

    #[test]
    fn it_is_the_panels_own_measurement_and_follows_the_stored_controls() {
        // ⛔ Never a second set: the card's picture is the panel's, to the last point.
        let mut device = stock_device("eq").expect("on the roster");
        let panel = device_panel(&device, 48_000).expect("a panel");
        let shape = shape_view_of(&device, 48_000).expect("a panel");
        assert_eq!(shape.curve, panel.curve);
        // ⚠ And it is measured from the controls the PROJECT holds: move every control to an
        // end, and an EQ's curve is another curve.
        let spec = wavelyne_dsp::registry::find("eq").expect("on the roster");
        device.params = spec.params.iter().map(|param| param.max).collect();
        let moved = shape_view_of(&device, 48_000).expect("a panel");
        assert_ne!(moved.curve, shape.curve, "the curve did not follow the controls");
    }

    #[test]
    fn every_stock_device_on_the_roster_answers_and_a_hosted_plugin_is_not_asked() {
        let mut answered = 0;
        for spec in wavelyne_dsp::registry::ALL {
            let Some(device) = stock_device(spec.type_id) else {
                continue;
            };
            if spec.params.is_empty() {
                continue;
            }
            let shape = shape_view_of(&device, 48_000)
                .unwrap_or_else(|| panic!("{} has controls and no picture view", spec.type_id));
            assert_eq!(shape.visual, spec.face.visual, "{}", spec.type_id);
            // ⛔ A declared curve, transfer or level picture is never empty: a card that
            // declared one and drew nothing is the empty body the owner sent back.
            match spec.face.visual {
                Visual::TransferCurve => {
                    assert!(!shape.transfer.is_empty(), "{}: no transfer", spec.type_id);
                }
                Visual::GainReduction if spec.domain == Domain::Audio => {
                    assert!(!shape.levels.is_empty(), "{}: no levels", spec.type_id);
                }
                _ => {}
            }
            for point in &shape.curve {
                assert!(point.hz.is_finite() && point.db.is_finite(), "{}", spec.type_id);
            }
            answered += 1;
        }
        assert!(answered > 60, "{answered} devices answered");

        // ⚠ On a track: a stock device is copied out, a device that is not there is refused.
        let mut track = Track::new(TrackKind::Audio, "Voice");
        let eq = stock_device("eq").expect("on the roster");
        let id = eq.id;
        track.chain.devices.push(eq);
        assert!(shape_ask(&track, id).expect("on the track").is_some());
        assert!(shape_ask(&track, DeviceId::new()).is_err());
    }
}
