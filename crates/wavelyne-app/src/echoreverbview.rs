//! ⛔⛔ **WAVELYNE ECHO REVERB'S FACE: WHAT IT READS, AND THE ONE GESTURE IT MAKES** — TASK-654
//! (the device, TASK-651).
//!
//! - **The network's wiring** ([`view_of`]): the mode chosen, at the Warp and Density stored,
//!   read from the device's own table (`wavelyne_dsp::devices::echo_reverb_face::network`) —
//!   which lines are fed and heard, how they hand their state on, how far the mix turns, each
//!   line's length.
//! - **A control held by a hand** ([`Held`]): Hold to freeze. ⛔ **Played, never recorded** —
//!   no operation, so no undo step, no journal entry, no dirty project, nothing a room hears:
//!   the engine plays the held value over the project's own for as long as the hand is on it,
//!   and the project's own again the moment it lets go. The latched Freeze is the edit.
//!
//! ⚠ Its live readings come through the generic `device_readings`, by the places
//! `wavelyne_dsp::devices::echo_reverb_face::reading` names — the face's fixture carries those
//! places to the page (`write_the_faces_fixture`).

use serde::Serialize;
use ts_rs::TS;

use wavelyne_audio::mixer::{ChainSlot, ChannelId, Mixer, StockSlot};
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

/// ⛔⛔ **The network the stored controls `params` wire** — the mode, Warp and Density read as
/// the device reads them.
#[must_use]
pub fn view_of(params: &[f64]) -> EchoReverbView {
    let mode = control(params, "mode");
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let mode = if mode.is_finite() && mode > 0.0 {
        mode.round() as usize
    } else {
        0
    };
    let warp = control(params, "warp") / 100.0;
    let density = control(params, "density") / 100.0;
    network(mode, warp, density).into()
}

/// ⛔ Where the device's Freeze sits in its list.
#[must_use]
pub fn freeze_index() -> Option<usize> {
    registry::find(TYPE_ID).and_then(|spec| spec.index_of("freeze"))
}

/// ⛔⛔ **CONTROLS HELD BY A HAND — PLAYED, NEVER RECORDED** — TASK-654 (Wavelyne Echo Reverb's
/// Hold to freeze; any face's momentary control can use it).
///
/// ▶ Every other way a control moves is an operation (`Target::DeviceParam`): an undo step, a
/// line in the journal, a dirty project, a message to a room. A performance gesture is none of
/// those — a producer holding the tail for a bar does not want a Freeze to undo, or to save.
///
/// ⛔ So a held value never reaches the project. The projection writes it over the device's own
/// control in the engine's mixer at every [`crate::mixer::Projection::apply`] — after the
/// project's, so an edit made while the hand is down does not let go of it — and the plan the
/// engine plays carries it (the running device is handed the change, as a knob's is). Let go, the
/// next projection writes the project's own value back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held {
    /// Each held control: the device, the control's place, the value played.
    values: Vec<(DeviceId, usize, f64)>,
}

impl Held {
    /// Holds `device`'s control `index` at `value`. Answers whether anything changed.
    pub fn hold(&mut self, device: DeviceId, index: usize, value: f64) -> bool {
        match self
            .values
            .iter_mut()
            .find(|(held, at, _)| *held == device && *at == index)
        {
            Some((_, _, now)) if now.to_bits() == value.to_bits() => false,
            Some((_, _, now)) => {
                *now = value;
                true
            }
            None => {
                self.values.push((device, index, value));
                true
            }
        }
    }

    /// Lets go of `device`'s control `index`. Answers whether it was held.
    pub fn let_go(&mut self, device: DeviceId, index: usize) -> bool {
        let before = self.values.len();
        self.values
            .retain(|(held, at, _)| !(*held == device && *at == index));
        self.values.len() != before
    }

    /// The value `device`'s control `index` is held at, if it is.
    #[must_use]
    pub fn value(&self, device: DeviceId, index: usize) -> Option<f64> {
        self.values
            .iter()
            .find(|(held, at, _)| *held == device && *at == index)
            .map(|(_, _, value)| *value)
    }

    /// Whether nothing is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// ⛔ **Every held value, written over its device's control in `mixer`** — every channel's
    /// chain, note chain and instrument, the master's too. ⚠ A device held but no longer in the
    /// mixer (removed, switched off) is passed over; its hold changes nothing.
    pub fn over(&self, mixer: &mut Mixer) {
        if self.values.is_empty() {
            return;
        }
        let channels: Vec<ChannelId> = mixer.channels().iter().map(|each| each.id).collect();
        for id in channels {
            let Some(channel) = mixer.get_mut(id) else {
                continue;
            };
            let slots = channel
                .chain
                .iter_mut()
                .chain(channel.notes_chain.iter_mut())
                .chain(channel.instrument.iter_mut());
            for slot in slots {
                let ChainSlot::Stock(stock) = slot else {
                    continue;
                };
                for (device, index, value) in &self.values {
                    if stock.key == Some(device.to_bytes()) {
                        write(stock, *index, *value);
                    }
                }
            }
        }
    }
}

/// `value` into `stock`'s control `index` — a short list (`Empty means the defaults`) filled with
/// the defaults up to it first, never with zeros.
fn write(stock: &mut StockSlot, index: usize, value: f64) {
    if stock.params.len() <= index {
        let spec = registry::find(&stock.type_id);
        let from = stock.params.len();
        stock.params.extend((from..=index).map(|at| {
            spec.and_then(|spec| spec.params.get(at))
                .map_or(0.0, |param| param.default)
        }));
    }
    stock.params[index] = value;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mixer::Projection;
    use crate::plugins::stock_device;
    use wavelyne_dsp::devices::echo_reverb_face::reading;
    use wavelyne_project::id::AuthorId;
    use wavelyne_project::track::TrackKind;
    use wavelyne_project::Project;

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

    /// ⛔⛔ A held control is played and never recorded: the engine's mixer carries it over the
    /// project's own through every projection, the project never sees it, and letting go puts the
    /// project's own back.
    #[test]
    fn a_held_freeze_is_played_and_never_recorded() {
        let mut project = Project::new(AuthorId::nil(), "Held", 0);
        let track = Track::new(TrackKind::Audio, "Vocal");
        let track_id = track.id;
        project
            .commit(wavelyne_project::ops::add_track(track), 1)
            .expect("valid")
            .expect("changed");
        let device = stock_device(TYPE_ID).expect("on the roster");
        let device_id = device.id;
        let found = project.track(track_id).expect("there");
        let gesture = wavelyne_project::chain::add_device(found, device, 0).expect("added");
        project.commit(gesture, 2).expect("valid").expect("changed");
        let operations = project.log().len();

        let freeze = freeze_index().expect("a Freeze");
        let mut mixer = Mixer::new();
        let mut projection = Projection::new();
        let played = |mixer: &Mixer, projection: &Projection| -> f64 {
            let channel = projection.channel_of(track_id).expect("a channel");
            let strip = mixer.get(channel).expect("a strip");
            let Some(ChainSlot::Stock(stock)) = strip.chain.first() else {
                panic!("the echo reverb on the strip");
            };
            stock.params.get(freeze).copied().unwrap_or(0.0)
        };

        projection.apply(&project, &mut mixer);
        assert!(played(&mixer, &projection).abs() < 1e-12, "not frozen");

        assert!(projection.held_mut().hold(device_id, freeze, 1.0));
        assert!(
            !projection.held_mut().hold(device_id, freeze, 1.0),
            "held already"
        );
        projection.apply(&project, &mut mixer);
        assert!(
            (played(&mixer, &projection) - 1.0).abs() < 1e-12,
            "held, it plays frozen"
        );
        // ⛔ Through another projection (an edit, a seam read) it stays held.
        projection.apply(&project, &mut mixer);
        assert!((played(&mixer, &projection) - 1.0).abs() < 1e-12);
        // ⛔ The project never heard of it.
        assert_eq!(project.log().len(), operations, "no operation");
        let stored = project.track(track_id).expect("there").chain.devices[0]
            .params
            .get(freeze)
            .copied()
            .unwrap_or(0.0);
        assert!(stored.abs() < 1e-12, "the project's Freeze is still off");

        assert!(projection.held_mut().let_go(device_id, freeze));
        assert!(
            !projection.held_mut().let_go(device_id, freeze),
            "let go already"
        );
        projection.apply(&project, &mut mixer);
        assert!(
            played(&mixer, &projection).abs() < 1e-12,
            "let go, it decays again"
        );
    }

    /// A hold on a short list fills the controls before it with their defaults, never zeros.
    #[test]
    fn a_hold_on_a_short_list_fills_the_defaults() {
        let spec = registry::find(TYPE_ID).expect("on the roster");
        let mut stock = StockSlot {
            type_id: TYPE_ID.to_owned(),
            params: Vec::new(),
            state: Vec::new(),
            samples: Vec::new(),
            key: None,
        };
        write(&mut stock, 18, 1.0);
        assert_eq!(stock.params.len(), 19);
        assert!(
            (stock.params[1] - spec.params[1].default).abs() < 1e-12,
            "the Mix's default"
        );
        assert!((stock.params[18] - 1.0).abs() < 1e-12);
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
