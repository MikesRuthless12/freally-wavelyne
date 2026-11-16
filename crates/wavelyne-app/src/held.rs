//! ⛔⛔ **CONTROLS HELD BY A HAND — PLAYED, NEVER RECORDED** — TASK-654 (Hold to freeze), made
//! every face's in the gates of M12–M14 (2026-11-16).
//!
//! ▶ Every other way a control moves is an operation (`Target::DeviceParam`): an undo step, a
//! line in the journal, a dirty project, a message to a room. A performance gesture is none of
//! those — a producer holding the tail for a bar does not want a Freeze to undo, or to save.
//!
//! ⛔ So a held value never reaches the project ([`Held`]). The projection writes it over the
//! device's own control in the engine's mixer at every [`crate::mixer::Projection::apply`] —
//! after the project's, so an edit made while the hand is down does not let go of it — and the
//! plan the engine plays carries it (the running device is handed the change, as a knob's is).
//! Let go, the next projection writes the project's own value back.
//!
//! ▶ It began as Wavelyne Echo Reverb's alone (`echo_reverb_hold`, in its face's module), while
//! Wavelyne Reverb's own hold wrote its Freeze on and off through the panel's door: two undo
//! steps a hold. One door now, for any stock device's switch ([`switch_index`]).

use wavelyne_audio::mixer::{ChainSlot, ChannelId, Mixer, StockSlot};
use wavelyne_dsp::registry;
use wavelyne_project::id::DeviceId;
use wavelyne_project::track::{DeviceKind, Track};

/// ⛔⛔ **Where the switch `control` sits on the stock device `device` of `track`** — the one
/// kind of control a hand may hold: one of Wavelyne's own devices, a control it has by that id,
/// and that control on and off (two choices, the first `Off`). ⚠ A hold plays it ON; nothing
/// else can be asked of this door, so the page cannot write a number into a control through it.
///
/// # Errors
///
/// The sentence that says the device is not on the track, is not one of Wavelyne's own, has no
/// such control, or that the control is not a switch.
pub fn switch_index(track: &Track, device: DeviceId, control: &str) -> Result<usize, String> {
    let found = crate::plugins::device_in(track, device)?;
    let DeviceKind::Stock { type_id } = &found.kind else {
        return Err("only one of Wavelyne's own devices has a switch to hold".to_owned());
    };
    let spec = registry::find(registry::canonical_type_id(type_id))
        .ok_or_else(|| "that device is not in this build".to_owned())?;
    let at = spec
        .index_of(control)
        .ok_or_else(|| "that device has no such control".to_owned())?;
    let choices = spec.params[at].choices;
    if choices.len() == 2 && choices[0] == "Off" {
        Ok(at)
    } else {
        Err("only a switch can be held".to_owned())
    }
}

/// ⛔ **The controls a hand is holding**: each device, the control's place, the value played.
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

    /// ⛔ **Lets go of every control of `device`** — a let-go whose device has gone from its track
    /// (removed while the hand was down) cannot say which control it held, and must still be
    /// heard: a hold nobody can let go of would play for the rest of the session. Answers whether
    /// anything was held.
    pub fn let_go_device(&mut self, device: DeviceId) -> bool {
        let before = self.values.len();
        self.values.retain(|(held, _, _)| *held != device);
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
    use wavelyne_project::id::AuthorId;
    use wavelyne_project::track::TrackKind;
    use wavelyne_project::Project;

    /// A track holding one stock device of `type_id`.
    fn track_with(type_id: &str) -> (Track, DeviceId) {
        let mut track = Track::new(TrackKind::Audio, "Vocal");
        let device = stock_device(type_id).expect("on the roster");
        let id = device.id;
        track.chain.devices.push(device);
        (track, id)
    }

    /// ⛔⛔ **Any of Wavelyne's own devices' switches can be held, and nothing else**: both
    /// reverbs' Freeze by the place each keeps it; a knob, a list, a control the device has not,
    /// a device that is not on the track — each refused in words.
    #[test]
    fn a_switch_of_any_stock_device_can_be_held_and_nothing_else() {
        for type_id in ["echo_reverb", "reverb"] {
            let (track, id) = track_with(type_id);
            let spec = registry::find(type_id).expect("on the roster");
            assert_eq!(
                switch_index(&track, id, "freeze"),
                Ok(spec.index_of("freeze").expect("a Freeze")),
                "{type_id}"
            );
            assert_eq!(
                switch_index(&track, id, "mix")
                    .as_ref()
                    .map_err(String::as_str),
                Err("only a switch can be held"),
                "{type_id}: a knob"
            );
            assert_eq!(
                switch_index(&track, id, "mode")
                    .as_ref()
                    .map_err(String::as_str),
                Err("only a switch can be held"),
                "{type_id}: a list"
            );
            assert_eq!(
                switch_index(&track, id, "no_such_control")
                    .as_ref()
                    .map_err(String::as_str),
                Err("that device has no such control"),
                "{type_id}"
            );
            assert!(switch_index(&track, DeviceId::new(), "freeze").is_err());
        }
    }

    /// ⛔⛔ A held control is played and never recorded: the engine's mixer carries it over the
    /// project's own through every projection, the project never sees it, and letting go puts the
    /// project's own back — for Wavelyne Echo Reverb's Freeze and for Wavelyne Reverb's.
    #[test]
    fn a_held_freeze_is_played_and_never_recorded() {
        for type_id in ["echo_reverb", "reverb"] {
            let mut project = Project::new(AuthorId::nil(), "Held", 0);
            let track = Track::new(TrackKind::Audio, "Vocal");
            let track_id = track.id;
            project
                .commit(wavelyne_project::ops::add_track(track), 1)
                .expect("valid")
                .expect("changed");
            let device = stock_device(type_id).expect("on the roster");
            let device_id = device.id;
            let found = project.track(track_id).expect("there");
            let gesture = wavelyne_project::chain::add_device(found, device, 0).expect("added");
            project.commit(gesture, 2).expect("valid").expect("changed");
            let operations = project.log().len();

            let freeze = switch_index(project.track(track_id).expect("there"), device_id, "freeze")
                .expect("a Freeze");
            let mut mixer = Mixer::new();
            let mut projection = Projection::new();
            let played = |mixer: &Mixer, projection: &Projection| -> f64 {
                let channel = projection.channel_of(track_id).expect("a channel");
                let strip = mixer.get(channel).expect("a strip");
                let Some(ChainSlot::Stock(stock)) = strip.chain.first() else {
                    panic!("the device on the strip");
                };
                stock.params.get(freeze).copied().unwrap_or(0.0)
            };

            projection.apply(&project, &mut mixer);
            assert!(
                played(&mixer, &projection).abs() < 1e-12,
                "{type_id}: not frozen"
            );

            assert!(projection.held_mut().hold(device_id, freeze, 1.0));
            assert!(
                !projection.held_mut().hold(device_id, freeze, 1.0),
                "held already"
            );
            projection.apply(&project, &mut mixer);
            assert!(
                (played(&mixer, &projection) - 1.0).abs() < 1e-12,
                "{type_id}: held, it plays frozen"
            );
            // ⛔ Through another projection (an edit, a seam read) it stays held.
            projection.apply(&project, &mut mixer);
            assert!((played(&mixer, &projection) - 1.0).abs() < 1e-12);
            // ⛔ The project never heard of it.
            assert_eq!(project.log().len(), operations, "{type_id}: no operation");
            let stored = project.track(track_id).expect("there").chain.devices[0]
                .params
                .get(freeze)
                .copied()
                .unwrap_or(0.0);
            assert!(
                stored.abs() < 1e-12,
                "{type_id}: the project's Freeze is still off"
            );

            assert!(projection.held_mut().let_go(device_id, freeze));
            assert!(
                !projection.held_mut().let_go(device_id, freeze),
                "let go already"
            );
            projection.apply(&project, &mut mixer);
            assert!(
                played(&mixer, &projection).abs() < 1e-12,
                "{type_id}: let go, it decays again"
            );
        }
    }

    /// ⛔ A device's every hold is let go of at once: what a let-go does when the device has gone.
    #[test]
    fn a_devices_holds_are_let_go_of_together() {
        let (one, other) = (DeviceId::new(), DeviceId::new());
        let mut held = Held::default();
        assert!(held.hold(one, 3, 1.0));
        assert!(held.hold(one, 7, 1.0));
        assert!(held.hold(other, 3, 1.0));
        assert!(held.let_go_device(one));
        assert!(!held.let_go_device(one), "nothing left of it");
        assert_eq!(held.value(one, 3), None);
        assert_eq!(held.value(one, 7), None);
        assert_eq!(
            held.value(other, 3),
            Some(1.0),
            "another device's hold stays"
        );
        assert!(!held.is_empty());
    }

    /// A hold on a short list fills the controls before it with their defaults, never zeros.
    #[test]
    fn a_hold_on_a_short_list_fills_the_defaults() {
        let type_id = "echo_reverb";
        let spec = registry::find(type_id).expect("on the roster");
        let mut stock = StockSlot {
            type_id: type_id.to_owned(),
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
}
