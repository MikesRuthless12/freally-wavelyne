//! ⛔⛔ **WAVELYNE SIREN'S AND WAVELYNE DISPERSION DELAY'S FACES — THEIR HALF HERE** (Phase M9,
//! TASK-461–463).
//!
//! The siren keeps its alarm pattern, its sequence and its matrix in its own block
//! (`wavelyne_dsp::devices::siren::state`, read by `StockDevice::load_state`). This is the face's
//! half, the drum machine's way (`drumpads`):
//!
//! - [`state_of`]: the block a siren holds, read as the siren reads it — one it cannot read is
//!   the defaults, never half of one;
//! - [`set_state_over`]: a whole new block, **one edit, one undo step**, only over the block the
//!   face built its change on, else a quiet "moved" ([`SirenAnswer`], F4-1's rule);
//! - [`presets`] and [`apply_preset`]: the sixty-two sounds, each applied as ONE gesture — its
//!   controls and its block together, so one undo takes the whole preset back;
//! - [`dispersion_curve_of`]: the Dispersion Delay's curve as its face draws it, from the same
//!   design its audio runs (`wavelyne_dsp::devices::dispersion_delay::dispersion_curve`).

use serde::Serialize;
use ts_rs::TS;

use wavelyne_dsp::devices::siren::presets::{SirenKind, PRESETS};
use wavelyne_dsp::devices::siren::state::SirenState;
use wavelyne_project::id::DeviceId;
use wavelyne_project::op::OpKind;
use wavelyne_project::ops::Gesture;
use wavelyne_project::track::{Device, Track};

use crate::plugins::{device_in, is_stock};

/// Wavelyne Siren's `type_id`.
pub const SIREN: &str = "siren";
/// Wavelyne Dispersion Delay's `type_id`.
pub const DISPERSION: &str = "dispersion_delay";

/// ⛔ **The block a siren holds**, or `None` for a device that is not a siren. ⚠ A block it
/// cannot read is the defaults, exactly as the siren plays it.
#[must_use]
pub fn state_of(device: &Device) -> Option<SirenState> {
    is_stock(device, SIREN).then(|| SirenState::parse(&device.state).unwrap_or_default())
}

/// The sentence for a device that is not a siren.
const NOT_A_SIREN: &str = "that device is not Wavelyne Siren";

/// The block the siren `device` on `track` holds, or the sentence that says it is not one.
fn siren_in(track: &Track, device: DeviceId) -> Result<SirenState, String> {
    state_of(device_in(track, device)?).ok_or_else(|| NOT_A_SIREN.to_owned())
}

/// ⛔⛔ **A NEW BLOCK, ONE UNDO STEP** — checked by the siren's own reader first, so a block it
/// would refuse is refused here in words rather than written for the rack to drop.
///
/// # Errors
/// A sentence the face can show.
pub fn set_state(track: &Track, device: DeviceId, state: &SirenState) -> Result<Gesture, String> {
    siren_in(track, device)?;
    state.check().map_err(|error| error.to_string())?;
    let edit = wavelyne_project::chain::set_device_state(track, device, state.encode())
        .ok_or_else(|| "that block is too large".to_owned())?;
    Ok((OpKind::EditDeviceParam, vec![edit]))
}

/// ⛔ **What a block write built on a block plans** ([`set_state_over`]).
#[derive(Debug)]
pub enum StatePlan {
    /// The new block, one undo step.
    Edit(Gesture),
    /// ⛔ The siren's block is no longer the one the write was built on.
    Moved,
}

/// ⛔⛔ **A NEW BLOCK — ONLY OVER THE BLOCK IT WAS BUILT ON**: a compare-and-set, the drum
/// machine's (F4-1). ▶ The face writes a step's change as the WHOLE block; built on the block from
/// before an undo (or a peer's edit) it would put the undone change back. So it names `built_on`,
/// and when the siren holds another block the answer is [`StatePlan::Moved`] — quiet: the face
/// reads the block again.
///
/// # Errors
/// As [`set_state`].
pub fn set_state_over(
    track: &Track,
    device: DeviceId,
    built_on: &SirenState,
    state: &SirenState,
) -> Result<StatePlan, String> {
    let now = siren_in(track, device)?;
    if now == *built_on {
        set_state(track, device, state).map(StatePlan::Edit)
    } else {
        Ok(StatePlan::Moved)
    }
}

/// ⛔ The quiet answer of a write built on a block the siren no longer holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SirenMoved {
    /// Always `true` — the marker the page tells this answer apart by.
    #[ts(type = "true")]
    moved: bool,
}

impl SirenMoved {
    /// The one value there is.
    pub const NOW: Self = Self { moved: true };
}

/// ⛔ **What `siren_state_set` answers**: the panel as the write left it, or [`SirenMoved`].
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(untagged)]
pub enum SirenAnswer {
    /// It landed.
    Written(Box<crate::ParamChanged>),
    /// It was built on a block the siren no longer holds.
    Moved(SirenMoved),
}

/// ⛔ **One of the siren's presets, as the face lists it.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SirenPresetEntry {
    /// Where it is in the list — what [`apply_preset`] is handed.
    pub index: u32,
    /// What it is called.
    pub name: String,
    /// Which kind it is.
    pub kind: SirenKind,
}

/// ⛔ **The sixty-two**, in the face's order.
#[must_use]
pub fn presets() -> Vec<SirenPresetEntry> {
    PRESETS
        .iter()
        .enumerate()
        .map(|(index, preset)| SirenPresetEntry {
            index: u32::try_from(index).unwrap_or(u32::MAX),
            name: preset.name.to_owned(),
            kind: preset.kind,
        })
        .collect()
}

/// ⛔⛔ **A PRESET APPLIED — ITS CONTROLS AND ITS BLOCK, ONE GESTURE.** ▶ Two commands (the controls,
/// then the block) would be two undo steps for one choice, and the first would leave a siren
/// playing the new controls over the old pattern. ⚠ So it is ONE operation of two edits: the
/// controls, then the block through its own target (`Target::DeviceState`). ⛔ Not the block set on
/// a copy of the track and the copy written whole: a track's replace does not take a stock
/// device's block back on undo — the block has its own door — so one undo brought the controls
/// back over the preset's pattern (`a_preset_lands_its_controls_and_its_block_and_one_undo_takes_both`).
///
/// # Errors
/// A sentence the face can show.
pub fn apply_preset(track: &Track, device: DeviceId, index: usize) -> Result<Gesture, String> {
    siren_in(track, device)?;
    let preset = PRESETS
        .get(index)
        .ok_or_else(|| "there is no such preset".to_owned())?;
    let spec = wavelyne_dsp::registry::find(SIREN).ok_or_else(|| NOT_A_SIREN.to_owned())?;
    let (kind, mut edits) =
        wavelyne_project::chain::set_params(track, device, preset.values(spec))
            .ok_or_else(|| "that device is not on this track".to_owned())?;
    let block = wavelyne_project::chain::set_device_state(track, device, preset.state().encode())
        .ok_or_else(|| "that block is too large".to_owned())?;
    edits.push(block);
    Ok((kind, edits))
}

/// ⛔ **The Dispersion Delay's curve, as its face draws it.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct DispersionCurve {
    /// The frequencies it is drawn at, in hertz, rising.
    pub hz: Vec<f64>,
    /// The left side's delay at each, in milliseconds.
    pub left_ms: Vec<f64>,
    /// The right side's.
    pub right_ms: Vec<f64>,
    /// The most either side delays anything, in milliseconds.
    pub peak_ms: f64,
}

/// How many points the face draws the curve at.
const CURVE_POINTS: usize = 96;

/// ⛔ **The curve a Dispersion Delay's controls design**, at `rate` — `None` for a device that is
/// not one. ⚠ A short control list is completed with the defaults, as the device itself is.
#[must_use]
pub fn dispersion_curve_of(device: &Device, rate: f64) -> Option<DispersionCurve> {
    if !is_stock(device, DISPERSION) {
        return None;
    }
    let values = wavelyne_dsp::registry::find(DISPERSION)?.completed(&device.params);
    #[allow(clippy::cast_precision_loss)]
    let hz: Vec<f64> = (0..CURVE_POINTS)
        .map(|at| 20.0 * 1_000.0_f64.powf(at as f64 / (CURVE_POINTS - 1) as f64))
        .filter(|hz| *hz < 0.49 * rate)
        .collect();
    let [left_ms, right_ms] =
        wavelyne_dsp::devices::dispersion_delay::dispersion_curve(&values, rate, &hz);
    let peak_ms = left_ms
        .iter()
        .chain(&right_ms)
        .fold(0.0_f64, |top, ms| top.max(*ms));
    Some(DispersionCurve {
        hz,
        left_ms,
        right_ms,
        peak_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_dsp::devices::siren::state::SirenStep;
    use wavelyne_project::track::{DeviceChain, TrackKind};

    fn on_a_track(type_id: &str) -> (Track, DeviceId) {
        let mut track = Track::new(TrackKind::Midi, "Siren");
        let device =
            crate::plugins::device_from(crate::plugins::stock_descriptor(type_id).expect(type_id));
        let id = device.id;
        track.chain = DeviceChain {
            devices: vec![device],
        };
        (track, id)
    }

    fn a_pattern() -> SirenState {
        let mut state = SirenState::default();
        state.pattern[2] = SirenStep {
            gate: false,
            pitch: 7,
            accent: false,
            tie: false,
        };
        state
    }

    #[test]
    fn a_siren_reads_back_its_block_and_a_damaged_one_is_the_defaults() {
        let (mut track, _) = on_a_track(SIREN);
        assert_eq!(
            state_of(&track.chain.devices[0]),
            Some(SirenState::default())
        );
        track.chain.devices[0].state = a_pattern().encode();
        assert_eq!(state_of(&track.chain.devices[0]), Some(a_pattern()));
        track.chain.devices[0].state = b"{damaged".to_vec();
        assert_eq!(
            state_of(&track.chain.devices[0]),
            Some(SirenState::default())
        );
        let (other, _) = on_a_track(DISPERSION);
        assert_eq!(state_of(&other.chain.devices[0]), None);
    }

    #[test]
    fn a_block_edit_is_one_undo_step_and_a_bad_block_is_refused_in_words() {
        let (track, id) = on_a_track(SIREN);
        let (_, edits) = set_state(&track, id, &a_pattern()).expect("an edit");
        assert_eq!(edits.len(), 1);
        assert!(matches!(
            edits[0].target,
            wavelyne_project::op::Target::DeviceState { device, .. } if device == id
        ));
        let mut short = a_pattern();
        short.matrix.pop();
        assert!(set_state(&track, id, &short).is_err());
        let (other, other_id) = on_a_track(DISPERSION);
        assert!(set_state(&other, other_id, &a_pattern()).is_err());
    }

    /// ⛔ A write built on the block from before an undo is refused as moved; built on the block
    /// it holds, it lands.
    #[test]
    fn a_write_built_on_another_block_is_moved() {
        let (mut track, id) = on_a_track(SIREN);
        track.chain.devices[0].state = a_pattern().encode();
        assert!(matches!(
            set_state_over(&track, id, &SirenState::default(), &SirenState::default()),
            Ok(StatePlan::Moved)
        ));
        assert!(matches!(
            set_state_over(&track, id, &a_pattern(), &SirenState::default()),
            Ok(StatePlan::Edit(_))
        ));
    }

    /// ⛔⛔ **A preset is one undo step that lands its controls AND its block** — applied to a
    /// session, then undone once, and the siren is as it was.
    #[test]
    fn a_preset_lands_its_controls_and_its_block_and_one_undo_takes_both() {
        let mut session = crate::session::Session::new(
            wavelyne_project::id::AuthorId::new(),
            &wavelyne_project::template::Template::factory(),
            0,
            None,
        );
        let (track, id) = on_a_track(SIREN);
        let track_id = track.id;
        session
            .commit(wavelyne_project::ops::add_track(track), 1)
            .expect("the track");
        let held = |session: &crate::session::Session| {
            session
                .project()
                .track(track_id)
                .and_then(|found| found.chain.devices.iter().find(|each| each.id == id))
                .cloned()
                .expect("the siren")
        };
        let before = held(&session);
        let index = PRESETS
            .iter()
            .position(|preset| preset.name == "Alarm Stab")
            .expect("a patterned preset");
        let on = session
            .project()
            .track(track_id)
            .cloned()
            .expect("the track");
        let gesture = apply_preset(&on, id, index).expect("it applies");
        session.commit(gesture, 2).expect("it lands");
        let after = held(&session);
        let spec = wavelyne_dsp::registry::find(SIREN).expect("on the roster");
        assert_eq!(after.params, PRESETS[index].values(spec));
        assert_eq!(state_of(&after), Some(PRESETS[index].state()));
        session.undo(3).expect("one undo");
        let undone = held(&session);
        assert_eq!(undone.params, before.params);
        assert_eq!(undone.state, before.state);
        assert!(apply_preset(&on, id, PRESETS.len()).is_err());
    }

    #[test]
    fn the_face_lists_every_preset_in_order() {
        let listed = presets();
        assert_eq!(listed.len(), PRESETS.len());
        assert!(listed.len() >= 60);
        for (at, entry) in listed.iter().enumerate() {
            assert_eq!(entry.index as usize, at);
            assert_eq!(entry.name, PRESETS[at].name);
        }
    }

    /// ⛔ The face's curve is the device's own, from its controls: late at the low end going down,
    /// the right side apart when it is offset, and none for another device.
    #[test]
    fn the_dispersion_curve_is_drawn_from_the_devices_own_controls() {
        let (mut track, _) = on_a_track(DISPERSION);
        let curve = dispersion_curve_of(&track.chain.devices[0], 48_000.0).expect("a curve");
        assert_eq!(curve.hz.len(), curve.left_ms.len());
        assert!(curve.peak_ms > 1.0);
        let low = curve.left_ms[curve.hz.iter().position(|hz| *hz > 100.0).expect("100 Hz")];
        let high = curve.left_ms[curve
            .hz
            .iter()
            .position(|hz| *hz > 5_500.0)
            .expect("5.5 kHz")];
        assert!(low > 4.0 * high, "down: {low} against {high}");
        assert_ne!(
            curve.left_ms, curve.right_ms,
            "the default offset left the sides together"
        );
        let spec = wavelyne_dsp::registry::find(DISPERSION).expect("on the roster");
        track.chain.devices[0].params = spec.defaults();
        let offset = spec.index_of("stereo_offset").expect("offset");
        track.chain.devices[0].params[offset] = 0.0;
        let together = dispersion_curve_of(&track.chain.devices[0], 48_000.0).expect("a curve");
        assert_eq!(together.left_ms, together.right_ms);
        let (siren, _) = on_a_track(SIREN);
        assert!(dispersion_curve_of(&siren.chain.devices[0], 48_000.0).is_none());
    }
}
