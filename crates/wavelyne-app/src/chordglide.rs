//! ⛔⛔ **WAVELYNE CHORD TRIGGER'S AND WAVELYNE GLIDE'S FACES — THEIR HALF HERE** (Phase M8,
//! TASK-448, TASK-449; Freally Playmaker's plan, its FR-007, FR-012 and FR-040–FR-046, read in
//! that plan's own folder).
//!
//! Both devices keep what a control cannot hold in their own block (`Device::state`, read by
//! `StockDevice::load_state` off the audio thread). This is the faces' half, Wavelyne Siren's
//! way (`siren`):
//!
//! - **The chord library**: the eight user slots, each a named chord built by notes or empty
//!   ([`library_of`], [`set_library_over`]) — read through the device's own reader first
//!   (`chord_trigger::UserShapes::read`), so a library the device would refuse is refused here in
//!   words; one save is **one undo step**, and only over the library the face built it on.
//! - **The pads**: the chords the chord zone's keys play, each with the key that plays it, and the
//!   control zone's seven keys ([`view_of`], from `chord_trigger::pads`). ⛔ A pad is played as its
//!   key, through the on-screen keyboard's door (`note_play`, `midiin::Keys`) — never here.
//! - **The lane**: Wavelyne Glide's 1–4 bars of Slide, Hold and Skip with each step's time
//!   ([`lane_of`], [`set_lane_over`]), read back as the device reads it.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_dsp::devices::chord_trigger::{self, UserShapes, SHAPES};
use wavelyne_dsp::devices::glide::{GlideState, Step, MAX_LANE};
use wavelyne_project::id::DeviceId;
use wavelyne_project::op::OpKind;
use wavelyne_project::ops::Gesture;
use wavelyne_project::track::{Device, Track};

use crate::plugins::{device_in, is_stock, stock_device_in};

/// Wavelyne Chord Trigger's `type_id`.
pub const CHORD_TRIGGER: &str = "chord_trigger";
/// Wavelyne Glide's `type_id`.
pub const GLIDE: &str = "glide";
/// How many slots the user's library has (the Shape selector's *User 1* to *User 8*).
pub const USER_SLOTS: usize = 8;
/// The most notes a user's chord has (the device sounds its bass beside them).
pub const MAX_NOTES: usize = 6;
/// The longest a chord's name is, in characters.
pub const MAX_NAME: usize = 32;
/// How far a chord's note may sit from its root, either way, in semitones.
pub const REACH: i8 = 36;

/// ⛔ **What a block write built on a block plans.**
#[derive(Debug)]
pub enum BlockPlan {
    /// The new block, one undo step.
    Edit(Gesture),
    /// ⛔ The device's block is no longer the one the write was built on.
    Moved,
}

/// ⛔ **The compare-and-set, the drum machine's (F4-1)**: `write` only when the device holds
/// `now == built_on`, so a write built on the block from before an undo never puts the undone
/// change back.
fn over<T: PartialEq>(
    now: &T,
    built_on: &T,
    write: impl FnOnce() -> Result<Gesture, String>,
) -> Result<BlockPlan, String> {
    if now == built_on {
        write().map(BlockPlan::Edit)
    } else {
        Ok(BlockPlan::Moved)
    }
}

/// ⛔ The quiet answer of a write built on a block the device no longer holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct NoteFaceMoved {
    /// Always `true` — the marker the page tells this answer apart by.
    #[ts(type = "true")]
    moved: bool,
}

impl NoteFaceMoved {
    /// The one value there is.
    pub const NOW: Self = Self { moved: true };
}

/// ⛔ **What a library or lane write answers**: the panel as the write left it, or
/// [`NoteFaceMoved`].
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(untagged)]
pub enum NoteFaceAnswer {
    /// It landed.
    Written(Box<crate::ParamChanged>),
    /// It was built on a block the device no longer holds.
    Moved(NoteFaceMoved),
}

// ── The chord library ────────────────────────────────────────────────────────

/// ⛔ **One chord of the user's own**, as the face edits it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct UserChord {
    /// What the producer called it (empty: the slot's own name, *User N*).
    pub name: String,
    /// Its notes, in semitones from the root, low to high, each once.
    pub intervals: Vec<i8>,
}

/// ⛔ **The user's library**: eight slots, each a chord or empty.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ChordLibrary {
    /// *User 1* to *User 8*, in order; `None` an empty slot (which plays a major triad).
    pub slots: Vec<Option<UserChord>>,
}

impl Default for ChordLibrary {
    fn default() -> Self {
        Self {
            slots: vec![None; USER_SLOTS],
        }
    }
}

impl ChordLibrary {
    /// ⛔ **A device's block, read** — only what the device's own reader accepts, its names kept.
    #[must_use]
    pub fn parse(state: &[u8]) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_slice(state).ok()?;
        UserShapes::from_value(&value)?;
        let mut library = Self::default();
        for (slot, shape) in value.get("shapes")?.as_array()?.iter().enumerate() {
            if shape.is_null() {
                continue;
            }
            let intervals = shape
                .get("intervals")?
                .as_array()?
                .iter()
                .map(|interval| interval.as_i64().and_then(|n| i8::try_from(n).ok()))
                .collect::<Option<Vec<i8>>>()?;
            let name = shape
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .chars()
                .filter(|c| !c.is_control())
                .take(MAX_NAME)
                .collect::<String>();
            *library.slots.get_mut(slot)? = Some(UserChord {
                name: name.trim().to_owned(),
                intervals,
            });
        }
        Some(library)
    }

    /// ⛔ **Whether the device would play this library as the face shows it**, in words.
    ///
    /// # Errors
    /// The first thing wrong with it.
    pub fn check(&self) -> Result<(), String> {
        if self.slots.len() != USER_SLOTS {
            return Err("the library holds eight slots".to_owned());
        }
        for chord in self.slots.iter().flatten() {
            if chord.intervals.is_empty() {
                return Err("a chord needs at least one note".to_owned());
            }
            if chord.intervals.len() > MAX_NOTES {
                return Err("a chord holds six notes at most".to_owned());
            }
            if chord
                .intervals
                .iter()
                .any(|at| !(-REACH..=REACH).contains(at))
            {
                return Err("a note is more than three octaves from the root".to_owned());
            }
            if chord.intervals.windows(2).any(|pair| pair[0] >= pair[1]) {
                return Err("a chord's notes go low to high, each once".to_owned());
            }
            if chord.name.chars().count() > MAX_NAME {
                return Err("a chord's name is 32 characters at most".to_owned());
            }
            if chord.name.chars().any(char::is_control) {
                return Err("a chord's name holds no control characters".to_owned());
            }
        }
        Ok(())
    }

    /// ⛔ **The block**, as the device reads it — the empty slots after the last chord left out.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let last = self
            .slots
            .iter()
            .rposition(Option::is_some)
            .map_or(0, |at| at + 1);
        let shapes: Vec<serde_json::Value> = self.slots[..last]
            .iter()
            .map(|slot| {
                slot.as_ref().map_or(
                    serde_json::Value::Null,
                    |chord| serde_json::json!({ "name": chord.name, "intervals": chord.intervals }),
                )
            })
            .collect();
        serde_json::to_vec(&serde_json::json!({ "version": 1, "shapes": shapes }))
            .unwrap_or_default()
    }

    /// The library with every name trimmed, as it is saved.
    fn trimmed(&self) -> Self {
        Self {
            slots: self
                .slots
                .iter()
                .map(|slot| {
                    slot.as_ref().map(|chord| UserChord {
                        name: chord.name.trim().to_owned(),
                        intervals: chord.intervals.clone(),
                    })
                })
                .collect(),
        }
    }
}

/// ⛔ **The library a Chord Trigger holds**, or `None` for a device that is not one. ⚠ A block
/// it cannot read is the empty library, exactly as the device plays it.
#[must_use]
pub fn library_of(device: &Device) -> Option<ChordLibrary> {
    is_stock(device, CHORD_TRIGGER).then(|| ChordLibrary::parse(&device.state).unwrap_or_default())
}

/// The sentence for a device that is not a Chord Trigger.
const NOT_A_CHORD_TRIGGER: &str = "that device is not Wavelyne Chord Trigger";

/// ⛔⛔ **A NEW LIBRARY, ONE UNDO STEP** — checked first, so a library the device would refuse
/// is refused here in words.
///
/// # Errors
/// A sentence the face can show.
pub fn set_library(
    track: &Track,
    device: DeviceId,
    library: &ChordLibrary,
) -> Result<Gesture, String> {
    stock_device_in(track, device, CHORD_TRIGGER, NOT_A_CHORD_TRIGGER)?;
    let library = library.trimmed();
    library.check()?;
    let block = library.encode();
    // ⚠ Read back by the device's own reader before it is written: what the face shows is what
    // the device will play, or nothing is saved.
    if ChordLibrary::parse(&block).as_ref() != Some(&library) {
        return Err("that library did not read back as written".to_owned());
    }
    let edit = wavelyne_project::chain::set_device_state(track, device, block)
        .ok_or_else(|| "that library is too large".to_owned())?;
    Ok((OpKind::EditDeviceParam, vec![edit]))
}

/// ⛔⛔ **A NEW LIBRARY — ONLY OVER THE LIBRARY IT WAS BUILT ON** ([`over`]).
///
/// # Errors
/// As [`set_library`].
pub fn set_library_over(
    track: &Track,
    device: DeviceId,
    built_on: &ChordLibrary,
    library: &ChordLibrary,
) -> Result<BlockPlan, String> {
    let now =
        library_of(device_in(track, device)?).ok_or_else(|| NOT_A_CHORD_TRIGGER.to_owned())?;
    over(&now, built_on, || set_library(track, device, library))
}

// ── The pads ─────────────────────────────────────────────────────────────────

/// ⛔ **One chord pad** — what the face draws, says and plays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ChordPad {
    /// The chord's root, a pitch class (`0` is C).
    pub root: u8,
    /// The chord-zone key a press plays, or `None` when the zone holds no key for it.
    pub key: Option<u8>,
    /// The device's name for the chord's quality (*Minor*, *Dominant 7*), when one of its shapes
    /// is that chord.
    pub quality: Option<String>,
    /// ⚠ The user slot (0–7) whose chord it is, when the Shape is one of the user's.
    pub user: Option<u8>,
    /// Its notes, in semitones from the root.
    pub intervals: Vec<i8>,
}

/// ⛔ **What a control-zone key does** — its first seven keys, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum ChordControl {
    /// The inversion: voice-led.
    VoiceLed,
    /// Root position.
    RootPosition,
    /// The first inversion.
    First,
    /// The second.
    Second,
    /// The third.
    Third,
    /// The latch turned over.
    Latch,
    /// Everything let go.
    LetGo,
}

/// The control zone's keys, in order from Control Split.
pub const CONTROLS: [ChordControl; 7] = [
    ChordControl::VoiceLed,
    ChordControl::RootPosition,
    ChordControl::First,
    ChordControl::Second,
    ChordControl::Third,
    ChordControl::Latch,
    ChordControl::LetGo,
];

/// ⛔ **One control pad**: what it does, and the key that does it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ControlPad {
    /// What the key does.
    pub action: ChordControl,
    /// The key, or `None` past the keyboard's top.
    pub key: Option<u8>,
}

/// ⛔ **The Chord Trigger's face**: its library, its chord pads and its control pads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ChordTriggerView {
    /// The user's library.
    pub library: ChordLibrary,
    /// The chord pads, in the zone's order (the key's degrees, or twelve from the Root).
    pub pads: Vec<ChordPad>,
    /// The control zone's seven.
    pub controls: Vec<ControlPad>,
}

/// ⛔⛔ **WHAT A CHORD TRIGGER'S FACE SHOWS**, from its own controls and library — `None` for a
/// device that is not one.
#[must_use]
pub fn view_of(device: &Device) -> Option<ChordTriggerView> {
    let library = library_of(device)?;
    let spec = wavelyne_dsp::registry::find(CHORD_TRIGGER)?;
    // ⚠ A short control list is completed with the defaults, as the device itself is.
    let values = spec.completed(&device.params);
    let at = |id: &str| {
        spec.index_of(id)
            .and_then(|index| values.get(index))
            .map_or(0, |value| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let whole = value.round().max(0.0) as usize;
                whole
            })
    };
    let shapes = UserShapes::read(&device.state).unwrap_or_default();
    // ⚠ The user slot the Shape plays, if it is one of the user's.
    let user = at("shape")
        .checked_sub(SHAPES.len())
        .filter(|slot| *slot < USER_SLOTS);
    let classes = |intervals: &[i8]| -> std::collections::BTreeSet<i8> {
        intervals.iter().map(|at| at.rem_euclid(12)).collect()
    };
    let pads = chord_trigger::pads(&values, &shapes)
        .into_iter()
        .map(|pad| {
            let theirs = user.filter(|slot| {
                library.slots[*slot]
                    .as_ref()
                    .is_some_and(|chord| chord.intervals == pad.intervals)
            });
            let quality = SHAPES
                .iter()
                .find(|(_, shape)| classes(shape) == classes(&pad.intervals))
                .map(|(name, _)| (*name).to_owned());
            ChordPad {
                root: pad.root,
                key: pad.key,
                quality,
                user: theirs.and_then(|slot| u8::try_from(slot).ok()),
                intervals: pad.intervals,
            }
        })
        .collect();
    let split = at("control_split");
    let controls = CONTROLS
        .iter()
        .enumerate()
        .map(|(index, action)| ControlPad {
            action: *action,
            key: u8::try_from(split + index).ok().filter(|key| *key <= 127),
        })
        .collect();
    Some(ChordTriggerView {
        library,
        pads,
        controls,
    })
}

// ── The lane ─────────────────────────────────────────────────────────────────

/// ⛔ **A lane step**, as the face names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum LaneStep {
    /// Slide into a note that starts here.
    Slide,
    /// Hold legato into it, no slide.
    Hold,
    /// Strike it plainly.
    Skip,
}

impl From<Step> for LaneStep {
    fn from(step: Step) -> Self {
        match step {
            Step::Slide => Self::Slide,
            Step::Hold => Self::Hold,
            Step::Skip => Self::Skip,
        }
    }
}

impl From<LaneStep> for Step {
    fn from(step: LaneStep) -> Self {
        match step {
            LaneStep::Slide => Self::Slide,
            LaneStep::Hold => Self::Hold,
            LaneStep::Skip => Self::Skip,
        }
    }
}

/// The lowest and highest time scale a step has, in per cent.
pub const SCALE_RANGE: (f64, f64) = (25.0, 400.0);

/// ⛔ **Wavelyne Glide's lane**, all of it: every step there can be (four bars of sixteenths),
/// each one's time scale, and the Bézier curve's handles (kept as they were).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct GlideLane {
    /// Each step, in order — 64 of them.
    pub steps: Vec<LaneStep>,
    /// Each step's time scale, 25–400 %.
    pub scale: Vec<f64>,
    /// The Bézier handles, `x1, y1, x2, y2`.
    pub bezier: Vec<f64>,
}

/// ⛔ **The lane a Glide holds**, or `None` for a device that is not one. ⚠ A block it cannot
/// read is the default lane, exactly as the device plays it.
#[must_use]
pub fn lane_of(device: &Device) -> Option<GlideLane> {
    is_stock(device, GLIDE)
        .then(|| GlideLane::of(&GlideState::read(&device.state).unwrap_or_default()))
}

impl GlideLane {
    /// The lane the device holds, as the face names it.
    fn of(state: &GlideState) -> Self {
        Self {
            steps: state.lane.iter().map(|(step, _)| (*step).into()).collect(),
            scale: state.lane.iter().map(|(_, scale)| *scale).collect(),
            bezier: state.bezier.to_vec(),
        }
    }

    /// ⛔ **The device's lane**, or why the device would not hold this one.
    fn to_state(&self) -> Result<GlideState, String> {
        if self.steps.len() != MAX_LANE || self.scale.len() != MAX_LANE {
            return Err("the lane holds 64 steps".to_owned());
        }
        let (low, high) = SCALE_RANGE;
        if self.scale.iter().any(|scale| !(low..=high).contains(scale)) {
            return Err("a step's time is 25 to 400 %".to_owned());
        }
        let bezier: [f64; 4] = self
            .bezier
            .as_slice()
            .try_into()
            .map_err(|_| "the curve has four handles".to_owned())?;
        if bezier.iter().any(|handle| !(0.0..=1.0).contains(handle)) {
            return Err("a curve's handle is 0 to 1".to_owned());
        }
        let mut state = GlideState::default();
        for (at, (step, scale)) in self.steps.iter().zip(&self.scale).enumerate() {
            state.lane[at] = ((*step).into(), *scale);
        }
        state.bezier = bezier;
        Ok(state)
    }
}

/// The sentence for a device that is not a Glide.
const NOT_A_GLIDE: &str = "that device is not Wavelyne Glide";

/// ⛔⛔ **A NEW LANE, ONE UNDO STEP** — read back by the device's own reader before it is written.
///
/// # Errors
/// A sentence the face can show.
pub fn set_lane(track: &Track, device: DeviceId, lane: &GlideLane) -> Result<Gesture, String> {
    stock_device_in(track, device, GLIDE, NOT_A_GLIDE)?;
    let state = lane.to_state()?;
    let block = state.encode();
    if GlideState::read(&block) != Some(state) {
        return Err("that lane did not read back as written".to_owned());
    }
    let edit = wavelyne_project::chain::set_device_state(track, device, block)
        .ok_or_else(|| "that lane is too large".to_owned())?;
    Ok((OpKind::EditDeviceParam, vec![edit]))
}

/// ⛔⛔ **A NEW LANE — ONLY OVER THE LANE IT WAS BUILT ON.**
///
/// # Errors
/// As [`set_lane`].
pub fn set_lane_over(
    track: &Track,
    device: DeviceId,
    built_on: &GlideLane,
    lane: &GlideLane,
) -> Result<BlockPlan, String> {
    let now = lane_of(device_in(track, device)?).ok_or_else(|| NOT_A_GLIDE.to_owned())?;
    over(&now, built_on, || set_lane(track, device, lane))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::track::{DeviceChain, TrackKind};

    fn on_a_track(type_id: &str) -> (Track, DeviceId) {
        let mut track = Track::new(TrackKind::Midi, "Chords");
        let device =
            crate::plugins::device_from(crate::plugins::stock_descriptor(type_id).expect(type_id));
        let id = device.id;
        track.chain = DeviceChain {
            devices: vec![device],
        };
        (track, id)
    }

    fn quartal() -> ChordLibrary {
        let mut library = ChordLibrary::default();
        library.slots[2] = Some(UserChord {
            name: "Quartal".to_owned(),
            intervals: vec![0, 5, 10],
        });
        library
    }

    /// A session holding `track`, and a reader of its first device as the project holds it.
    fn session_with(track: Track) -> crate::session::Session {
        let mut session = crate::session::Session::new(
            wavelyne_project::id::AuthorId::new(),
            &wavelyne_project::template::Template::factory(),
            0,
            None,
        );
        session
            .commit(wavelyne_project::ops::add_track(track), 1)
            .expect("the track");
        session
    }

    fn held(session: &crate::session::Session, track: wavelyne_project::TrackId) -> Device {
        session
            .project()
            .track(track)
            .and_then(|found| found.chain.devices.first())
            .cloned()
            .expect("the device")
    }

    /// ⛔ The library is what the device reads: names kept, an empty slot kept in its place, a
    /// damaged block the empty library — and nothing for another device.
    #[test]
    fn a_library_reads_back_as_the_device_reads_it() {
        let (mut track, _) = on_a_track(CHORD_TRIGGER);
        assert_eq!(
            library_of(&track.chain.devices[0]),
            Some(ChordLibrary::default())
        );
        track.chain.devices[0].state = quartal().encode();
        assert!(UserShapes::read(&track.chain.devices[0].state).is_some());
        assert_eq!(library_of(&track.chain.devices[0]), Some(quartal()));
        track.chain.devices[0].state =
            br#"{"version":1,"shapes":[{"name":"x","intervals":[]}]}"#.to_vec();
        assert_eq!(
            library_of(&track.chain.devices[0]),
            Some(ChordLibrary::default()),
            "a block the device refuses is read as the device plays it: empty"
        );
        let (glide, _) = on_a_track(GLIDE);
        assert_eq!(library_of(&glide.chain.devices[0]), None);
    }

    /// ⛔⛔ **A save is one undo step**; a chord the device would not play is refused in words.
    #[test]
    fn a_library_save_is_one_undo_step_and_a_bad_one_is_refused_in_words() {
        let (track, id) = on_a_track(CHORD_TRIGGER);
        let track_id = track.id;
        let mut session = session_with(track);
        let before = held(&session, track_id);
        let on = session
            .project()
            .track(track_id)
            .cloned()
            .expect("the track");
        let (_, edits) = set_library(&on, id, &quartal()).expect("a save");
        assert_eq!(edits.len(), 1);
        assert!(matches!(
            edits[0].target,
            wavelyne_project::op::Target::DeviceState { device, .. } if device == id
        ));
        session
            .commit((OpKind::EditDeviceParam, edits), 2)
            .expect("it lands");
        assert_eq!(library_of(&held(&session, track_id)), Some(quartal()));
        session.undo(3).expect("one undo");
        assert_eq!(held(&session, track_id).state, before.state);

        let mut seven = quartal();
        seven.slots[0] = Some(UserChord {
            name: "Too many".to_owned(),
            intervals: vec![0, 2, 4, 5, 7, 9, 11],
        });
        assert!(set_library(&on, id, &seven).is_err(), "seven notes saved");
        let mut backwards = quartal();
        backwards.slots[1] = Some(UserChord {
            name: "Backwards".to_owned(),
            intervals: vec![7, 4, 0],
        });
        assert!(
            set_library(&on, id, &backwards).is_err(),
            "notes out of order saved"
        );
        let mut long = quartal();
        long.slots[1] = Some(UserChord {
            name: "x".repeat(MAX_NAME + 1),
            intervals: vec![0, 4, 7],
        });
        assert!(
            set_library(&on, id, &long).is_err(),
            "a name past 32 characters saved"
        );
        let mut nothing = quartal();
        nothing.slots[1] = Some(UserChord {
            name: "Empty".to_owned(),
            intervals: Vec::new(),
        });
        assert!(
            set_library(&on, id, &nothing).is_err(),
            "a chord of no notes saved"
        );
        let (glide, glide_id) = on_a_track(GLIDE);
        assert!(set_library(&glide, glide_id, &quartal()).is_err());
    }

    /// ⛔ A save built on the library from before an undo is moved; built on the one it holds, it
    /// lands.
    #[test]
    fn a_library_save_built_on_another_library_is_moved() {
        let (mut track, id) = on_a_track(CHORD_TRIGGER);
        track.chain.devices[0].state = quartal().encode();
        assert!(matches!(
            set_library_over(
                &track,
                id,
                &ChordLibrary::default(),
                &ChordLibrary::default()
            ),
            Ok(BlockPlan::Moved)
        ));
        assert!(matches!(
            set_library_over(&track, id, &quartal(), &ChordLibrary::default()),
            Ok(BlockPlan::Edit(_))
        ));
    }

    /// ⛔⛔ **The pads name the chords their keys play**: C major's seven, their keys, the
    /// control zone's seven; a user's chord named as theirs.
    #[test]
    fn the_pads_name_the_chords_their_keys_play() {
        let (mut track, _) = on_a_track(CHORD_TRIGGER);
        let view = view_of(&track.chain.devices[0]).expect("a view");
        assert_eq!(
            view.pads.iter().map(|pad| pad.root).collect::<Vec<_>>(),
            vec![0, 2, 4, 5, 7, 9, 11]
        );
        assert_eq!(
            view.pads
                .iter()
                .map(|pad| pad.quality.as_deref())
                .collect::<Vec<_>>(),
            [
                "Major",
                "Minor",
                "Minor",
                "Major",
                "Major",
                "Minor",
                "Diminished"
            ]
            .map(Some)
            .to_vec()
        );
        assert_eq!(view.pads[0].key, Some(48));
        assert_eq!(
            view.controls
                .iter()
                .map(|pad| (pad.action, pad.key))
                .collect::<Vec<_>>(),
            CONTROLS
                .iter()
                .zip(96_u8..)
                .map(|(action, key)| (*action, Some(key)))
                .collect::<Vec<_>>()
        );
        let spec = wavelyne_dsp::registry::find(CHORD_TRIGGER).expect("on the roster");
        let device = &mut track.chain.devices[0];
        device.params = spec.defaults();
        device.params[spec.index_of("map").expect("map")] = 0.0;
        device.params[spec.index_of("shape").expect("shape")] = 29.0;
        device.params[spec.index_of("control_split").expect("split")] = 125.0;
        device.state = quartal().encode();
        let view = view_of(&track.chain.devices[0]).expect("a view");
        assert_eq!(view.pads.len(), 12);
        assert!(view
            .pads
            .iter()
            .all(|pad| pad.user == Some(2) && pad.intervals == vec![0, 5, 10]));
        assert_eq!(
            view.controls.iter().map(|pad| pad.key).collect::<Vec<_>>(),
            vec![Some(125), Some(126), Some(127), None, None, None, None],
            "a control key past the keyboard's top has nowhere to play"
        );
        let (glide, _) = on_a_track(GLIDE);
        assert!(view_of(&glide.chain.devices[0]).is_none());
    }

    fn drawn() -> GlideLane {
        let mut lane = lane_of(&on_a_track(GLIDE).0.chain.devices[0]).expect("a lane");
        lane.steps[1] = LaneStep::Hold;
        lane.steps[2] = LaneStep::Skip;
        lane.scale[2] = 50.0;
        lane
    }

    /// ⛔⛔ **The lane reads back as the device reads it, and one edit is one undo step.**
    #[test]
    fn a_lane_reads_back_and_one_edit_is_one_undo_step() {
        let (track, id) = on_a_track(GLIDE);
        let lane = lane_of(&track.chain.devices[0]).expect("a lane");
        assert_eq!(lane.steps.len(), MAX_LANE);
        assert_eq!(lane.scale.len(), MAX_LANE);
        assert!(lane.steps.iter().all(|step| *step == LaneStep::Slide));
        let track_id = track.id;
        let mut session = session_with(track);
        let before = held(&session, track_id);
        let on = session
            .project()
            .track(track_id)
            .cloned()
            .expect("the track");
        let (kind, edits) = set_lane(&on, id, &drawn()).expect("an edit");
        assert_eq!(edits.len(), 1);
        session.commit((kind, edits), 2).expect("it lands");
        let after = held(&session, track_id);
        assert_eq!(lane_of(&after), Some(drawn()));
        let read = GlideState::read(&after.state).expect("the device reads it");
        assert_eq!(read.lane[1].0, Step::Hold);
        assert_eq!(read.lane[2], (Step::Skip, 50.0));
        session.undo(3).expect("one undo");
        assert_eq!(held(&session, track_id).state, before.state);
    }

    /// ⛔ A lane built on another is moved; a lane the device would refuse is refused in words.
    #[test]
    fn a_lane_built_on_another_is_moved_and_a_bad_one_is_refused() {
        let (mut track, id) = on_a_track(GLIDE);
        track.chain.devices[0].state = GlideState::read(&{
            let mut state = GlideState::default();
            state.lane[1].0 = Step::Hold;
            state.lane[2] = (Step::Skip, 50.0);
            state.encode()
        })
        .expect("reads")
        .encode();
        let fresh = lane_of(&on_a_track(GLIDE).0.chain.devices[0]).expect("a lane");
        assert!(matches!(
            set_lane_over(&track, id, &fresh, &fresh),
            Ok(BlockPlan::Moved)
        ));
        assert!(matches!(
            set_lane_over(&track, id, &drawn(), &fresh),
            Ok(BlockPlan::Edit(_))
        ));
        let mut slow = drawn();
        slow.scale[0] = 500.0;
        assert!(set_lane(&track, id, &slow).is_err(), "a 500 % step saved");
        let mut short = drawn();
        short.steps.pop();
        assert!(
            set_lane(&track, id, &short).is_err(),
            "a lane of 63 steps saved"
        );
        let (chords, chords_id) = on_a_track(CHORD_TRIGGER);
        assert!(set_lane(&chords, chords_id, &drawn()).is_err());
    }
}
