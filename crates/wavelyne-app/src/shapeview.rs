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
pub struct DeviceShapeView {
    /// The picture the device declares.
    pub visual: Visual,
    /// ⛔ **Whether the picture it declares has anything to draw** — the list that picture is
    /// drawn from holds a measurement. ⚠ `false` for a device whose declared picture is live or
    /// none, and for one whose engine cannot answer its own alone (Wavelyne Ducker's levels
    /// need a key; an amp's curve is not its engine's): the page then asks for its hit
    /// (`crate::lookview`). One rule, said here, so the page never works it out a second way.
    pub drawn: bool,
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
pub fn shape_view_of(device: &Device, sample_rate: u32) -> Option<DeviceShapeView> {
    let panel = device_panel(device, sample_rate)?;
    let levels = panel.levels.unwrap_or_default();
    let drawn = match panel.face.visual {
        Visual::EqCurve => !panel.curve.is_empty(),
        Visual::TransferCurve => !panel.transfer.is_empty(),
        Visual::GainReduction => !levels.is_empty(),
        _ => false,
    };
    Some(DeviceShapeView {
        visual: panel.face.visual,
        drawn,
        curve: panel.curve,
        transfer: panel.transfer,
        levels,
        envelopes: panel.envelopes.unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::stock_device;
    use wavelyne_dsp::device::Domain;
    use wavelyne_project::track::TrackKind;

    fn view(type_id: &str) -> DeviceShapeView {
        let device = stock_device(type_id).unwrap_or_else(|| panic!("{type_id} is on the roster"));
        shape_view_of(&device, 48_000).unwrap_or_else(|| panic!("{type_id} has a panel"))
    }

    #[test]
    fn each_declared_picture_answers_its_own_measurement_and_no_other() {
        // ▶ A card asks this for any stock device; what comes back is what the device declares.
        let eq = view("eq");
        assert_eq!(eq.visual, Visual::EqCurve);
        assert!(eq.drawn, "an EQ's curve is there to draw");
        assert!(eq.curve.len() > 16, "an EQ answers its curve");
        assert!(eq.curve.windows(2).all(|pair| pair[0].hz < pair[1].hz));
        assert!(eq.transfer.is_empty() && eq.levels.is_empty() && eq.envelopes.is_empty());

        let drive = view("drive");
        assert_eq!(drive.visual, Visual::TransferCurve);
        assert!(drive.transfer.len() > 16, "a drive answers its transfer");
        assert!(drive.curve.is_empty() && drive.levels.is_empty());

        let compressor = view("compressor");
        assert_eq!(compressor.visual, Visual::GainReduction);
        assert!(
            compressor.levels.len() > 4,
            "a compressor answers its levels"
        );
        assert!(compressor
            .levels
            .windows(2)
            .all(|pair| pair[0].input_db < pair[1].input_db));

        let synth = view("modelled_synth");
        assert_eq!(synth.visual, Visual::Envelope);
        assert!(!synth.envelopes.is_empty(), "a synth answers its envelopes");
        // ⚠ An instrument's card draws its note (`crate::noteview`), never this.
        assert!(!synth.drawn);

        // ⛔ A ducker declares its levels and a steady tone moves nothing in it (it needs a
        // key): nothing to draw here, so its card is given its hit.
        let ducker = view("ducker");
        assert_eq!(ducker.visual, Visual::GainReduction);
        assert!(ducker.levels.is_empty() && !ducker.drawn);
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
        assert_ne!(
            moved.curve, shape.curve,
            "the curve did not follow the controls"
        );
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
            // ⛔ `drawn` says whether the declared picture's own list holds a measurement, and
            // nothing else does.
            let held = match spec.face.visual {
                Visual::EqCurve => !shape.curve.is_empty(),
                Visual::TransferCurve => !shape.transfer.is_empty(),
                Visual::GainReduction => !shape.levels.is_empty(),
                _ => false,
            };
            assert_eq!(shape.drawn, held, "{}", spec.type_id);
            // ⛔ An audio effect whose declared picture has nothing to draw still draws: its
            // own answer to a hit. A card that declared a picture and drew nothing is the
            // empty body the owner sent back.
            if spec.domain == Domain::Audio
                && !shape.drawn
                && wavelyne_dsp::registry::build(spec.type_id, 48_000.0, 512).is_some()
            {
                assert!(
                    crate::lookview::time_view_of(spec.type_id, &device.params, 120.0).is_some(),
                    "{} draws neither its declared picture nor its hit",
                    spec.type_id
                );
            }
            for point in &shape.curve {
                assert!(
                    point.hz.is_finite() && point.db.is_finite(),
                    "{}",
                    spec.type_id
                );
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
