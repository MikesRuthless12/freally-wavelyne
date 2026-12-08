//! ⛔⛔ **WAVELYNE ECHO REVERB'S FACE: WHAT IT READS, AND THE ONE GESTURE IT MAKES** — TASK-654
//! (the device, TASK-651).
//!
//! - **The network's wiring** ([`view_of`]): the mode chosen, at the Warp and Density stored,
//!   read from the device's own table (`wavelyne_dsp::devices::echo_reverb_face::network`) —
//!   which lines are fed and heard, how they hand their state on, how far the mix turns, each
//!   line's length.
//! - ⚠ **Hold to freeze is not here**: a control held by a hand is every face's
//!   (`crate::held`), played and never recorded.
//!
//! ⚠ Its live readings come through the generic `device_readings`, by the places
//! `wavelyne_dsp::devices::echo_reverb_face::reading` names — the face's fixture carries those
//! places to the page (`write_the_faces_fixture`).

use serde::Serialize;
use ts_rs::TS;

use wavelyne_dsp::devices::echo_reverb_face::{network, Network};
use wavelyne_dsp::registry;
use wavelyne_project::id::DeviceId;
use wavelyne_project::track::Track;

use crate::plugins::stock_device_in;

/// The device this face draws.
pub const TYPE_ID: &str = "echo_reverb";

/// ⛔ **Wavelyne Echo Reverb's network, as its face draws it** — the wiring of the mode chosen,
/// at the Warp and Density stored, asked of the device's own table.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(rename_all = "camelCase")]
pub struct EchoReverbView {
    /// The mode wired, by its place in the Mode control's list.
    pub mode: u32,
    /// ⛔ Each line's length as a share of the Delay, line 0 (the longest) first.
    pub lengths: Vec<f32>,
    /// The side each line is fed from — 0 the left, 1 the right — or `None` for a line not fed.
    pub fed: Vec<Option<u8>>,
    /// The side each line is heard on, the same way.
    pub heard: Vec<Option<u8>>,
    /// ⛔ Where each line's state goes before the mix: itself (the lines apart), its pair's other
    /// line (the sides swapping each pass) or the next line of its ring of four.
    pub order: Vec<u8>,
    /// How many butterfly stages mix the lines: 1 mixes pairs, 2 fours, 3 eights, 4 all sixteen.
    pub stages: u32,
    /// ⛔ How far the mix turns, as a share of a whole (45°) turn: 0 the lines apart, 1 fully
    /// mixed. Density moves it within the mode's own range.
    pub turn: f32,
    /// ⚠ The fourth stage's own slow turn — the network fed in one half and heard from the other,
    /// so the sound swells as it crosses — or `None` where it turns with the others.
    pub build: Option<f32>,
    /// Where the low and high cuts sit: `output`, `loop`, `loopSteep` or `interleaved`.
    pub cuts: String,
    /// How much the input is diffused before the network, `0 ..= 0.75`.
    pub diffusion: f32,
    /// ⛔ Whether Density lengthens the decay as well, whatever Feedback is.
    pub grows: bool,
}

#[allow(clippy::cast_possible_truncation)]
impl From<Network> for EchoReverbView {
    fn from(network: Network) -> Self {
        Self {
            mode: u32::try_from(network.mode).unwrap_or(0),
            lengths: network.lengths.iter().map(|share| *share as f32).collect(),
            fed: network.fed.to_vec(),
            heard: network.heard.to_vec(),
            order: network
                .order
                .iter()
                .map(|to| u8::try_from(*to).unwrap_or(0))
                .collect(),
            stages: network.stages,
            turn: network.turn as f32,
            build: network.build.map(|turn| turn as f32),
            cuts: network.cuts.to_owned(),
            diffusion: network.diffusion as f32,
            grows: network.grows,
        }
    }
}

/// ⛔ **The stored controls of Wavelyne Echo Reverb `device` on `track`** — a copy, so the
/// session's lock is held for nothing more.
///
/// # Errors
///
/// The sentence that says the device is not on the track, or is not an Wavelyne Echo Reverb.
pub fn echo_reverb_params(track: &Track, device: DeviceId) -> Result<Vec<f64>, String> {
    stock_device_in(
        track,
        device,
        TYPE_ID,
        "that device is not an Wavelyne Echo Reverb",
    )
    .map(|found| found.params.clone())
}

/// A control by its id: what `params` stores, or the control's default where a short list (an
/// older project) stops before it.
fn control(params: &[f64], id: &str) -> f64 {
    registry::find(TYPE_ID)
        .and_then(|spec| {
            let at = spec.index_of(id)?;
            Some(params.get(at).copied().unwrap_or(spec.params[at].default))
        })
        .unwrap_or(0.0)
}

/// ⛔⛔ **The network the stored controls `params` wire** — the mode and Density read as the
/// device reads them (Warp retired 2026-12-07: the lines sit at the mode's fixed spread).
#[must_use]
pub fn view_of(params: &[f64]) -> EchoReverbView {
    let mode = control(params, "mode");
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let mode = if mode.is_finite() && mode > 0.0 {
        mode.round() as usize
    } else {
        0
    };
    let density = control(params, "density") / 100.0;
    network(mode, density).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::stock_device;
    use wavelyne_dsp::devices::echo_reverb_face::reading;
    use wavelyne_project::track::TrackKind;

    fn track_with(type_id: &str) -> (Track, DeviceId) {
        let mut track = Track::new(TrackKind::Audio, "Vocal");
        let device = stock_device(type_id).expect("on the roster");
        let id = device.id;
        track.chain.devices.push(device);
        (track, id)
    }

    /// ⛔ The view is the device's own table, read from the stored controls; another device is
    /// refused in words.
    #[test]
    fn the_view_is_the_stored_mode_wired() {
        let (track, id) = track_with(TYPE_ID);
        let params = echo_reverb_params(&track, id).expect("an echo reverb");
        let view = view_of(&params);
        assert_eq!(view.mode, 0, "Quick Cloud, the default");
        assert_eq!(view.lengths.len(), 16);
        assert_eq!(view.fed.len(), 16);
        assert!(
            view.fed.iter().all(Option::is_some),
            "Quick Cloud feeds every line"
        );
        assert_eq!(
            view.order,
            (0..16).collect::<Vec<u8>>(),
            "its lines run apart"
        );
        assert!((view.lengths[0] - 1.0).abs() < 1e-6, "line 0 is the Delay");

        let spec = registry::find(TYPE_ID).expect("on the roster");
        let mut fourfold = params.clone();
        fourfold[spec.index_of("mode").expect("mode")] = 17.0;
        fourfold[spec.index_of("density").expect("density")] = 0.0;
        let ring = view_of(&fourfold);
        assert_eq!(ring.mode, 17);
        assert_eq!(&ring.order[..4], &[1, 2, 3, 0], "a ring of four");
        assert!(ring.turn.abs() < 1e-6);
        assert_eq!(ring.cuts, "loop");
        // ⚠ A short list (an older project) reads the defaults.
        assert_eq!(view_of(&[]), view_of(&params));

        let (other, other_id) = track_with("reverb");
        assert!(echo_reverb_params(&other, other_id).is_err());
        assert!(echo_reverb_params(&track, DeviceId::new()).is_err());
    }

    /// The face's test fixture: the device's panel controls at their defaults, as the page receives
    /// them, and where each reading sits (`src/components/devices/echoreverb/controls.fixture.json`).
    fn fixture_path() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../src/components/devices/echoreverb/controls.fixture.json")
    }

    /// The fixture as it should be now.
    fn fixture_now() -> serde_json::Value {
        let device = stock_device(TYPE_ID).expect("on the roster");
        let panel = crate::panel::device_panel(&device, 48_000).expect("a panel");
        serde_json::json!({
            "echo_reverb": {
                "params": serde_json::to_value(&panel.params).expect("serialised"),
                "readings": {
                    "delayMs": reading::DELAY_MS,
                    "predelayMs": reading::PREDELAY_MS,
                    "decayS": reading::DECAY_S,
                    "freeze": reading::FREEZE,
                    "energy": reading::ENERGY,
                    "groups": reading::GROUPS,
                },
                "view": serde_json::to_value(view_of(&device.params)).expect("serialised"),
            }
        })
    }

    /// ⚠ Writes the fixture. Run by hand when the device's controls or readings change:
    /// `cargo test -p wavelyne-app --lib echoreverbview::tests::write_the_faces_fixture -- --ignored`.
    #[test]
    #[ignore = "writes the face's fixture"]
    fn write_the_faces_fixture() {
        let text = serde_json::to_string_pretty(&fixture_now()).expect("serialised");
        std::fs::write(fixture_path(), format!("{text}\n")).expect("written");
    }

    /// ⛔ The face's fixture is the roster's: the device's controls, in order, its readings'
    /// places and its default network — so the face's tests that every control is reachable test
    /// the controls the device has, and every reading is read from its own place.
    #[test]
    fn the_faces_fixture_is_the_rosters() {
        let text = std::fs::read_to_string(fixture_path()).expect("the fixture");
        let held: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        assert_eq!(
            rounded(&held),
            rounded(&fixture_now()),
            "the device's controls or readings moved: write the fixture again"
        );
    }

    /// ⚠ `value` with every real rounded to six places: JSON's text of a float reads back a unit
    /// in the last place away, which is no change to a control.
    fn rounded(value: &serde_json::Value) -> serde_json::Value {
        use serde_json::Value;
        match value {
            Value::Number(number) if number.is_f64() => {
                let real = number.as_f64().unwrap_or(f64::NAN);
                serde_json::json!((real * 1e6).round() / 1e6)
            }
            Value::Array(items) => Value::Array(items.iter().map(rounded).collect()),
            Value::Object(fields) => Value::Object(
                fields
                    .iter()
                    .map(|(key, each)| (key.clone(), rounded(each)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}
