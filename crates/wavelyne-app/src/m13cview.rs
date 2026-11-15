//! ⛔⛔ **WAVELYNE PITCH DELAY'S, LO-FI'S AND STUTTER'S FACES — THEIR HALF HERE** (Phase M13,
//! TASK-654).
//!
//! - [`stutter_grid`]: Wavelyne Stutter's bank as its face draws it — each pattern's lanes as the
//!   steps they cover and the steps their blocks start on, read as the device reads its block
//!   (`wavelyne_dsp::devices::stutter_face`);
//! - [`stutter_edit`]: one of the editor's moves on that block — a step toggled, a lane filled or
//!   cleared, a pattern cleared, copied, randomised or mutated — **one edit, one undo step**,
//!   worked out from the block the device holds when it lands (never a block the face built
//!   before an undo), and nothing at all when the move changes nothing;
//! - the faces' test fixture: the three devices' controls at their defaults, as the page receives
//!   them, and where each of their readings sits.
//!
//! ⚠ Pitch Delay's and Lo-Fi's faces need nothing here: their controls are the panel's and their
//! readings come over `device_readings` (`facereadings`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_dsp::devices::stutter_face::{self, Edit, Grid};
use wavelyne_project::id::DeviceId;
use wavelyne_project::op::OpKind;
use wavelyne_project::ops::Gesture;
use wavelyne_project::track::{Device, Track};

use crate::plugins::{device_in, is_stock};

/// Wavelyne Stutter's `type_id`.
pub const STUTTER: &str = "stutter";

/// The sentence for a device that is not Wavelyne Stutter.
const NOT_A_STUTTER: &str = "that device is not Wavelyne Stutter";

/// ⛔ **One pattern of the bank**: each lane's steps as bits (bit `n` is step `n`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct StutterPatternView {
    /// The steps each lane covers, nineteen lanes in their own numbering.
    pub on: Vec<u32>,
    /// The steps each lane's blocks start on.
    pub start: Vec<u32>,
}

/// ⛔⛔ **Wavelyne Stutter's bank, as its face draws it.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct StutterGridView {
    /// The twelve patterns.
    pub patterns: Vec<StutterPatternView>,
    /// The lanes' processing order, a permutation of their numbers.
    pub order: Vec<u8>,
}

/// ⛔ **One of the editor's moves, as the page sends it.** ⚠ A number past its range is no move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "do", rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum StutterEdit {
    /// A one-step block painted on an empty step, or the block under a covered one erased.
    Toggle {
        /// Which pattern, `0 .. 12`.
        pattern: u8,
        /// Which lane, `0 .. 19`.
        lane: u8,
        /// Which step, `0 .. 32`.
        step: u8,
    },
    /// One lane of a pattern emptied.
    Clear {
        /// Which pattern.
        pattern: u8,
        /// Which lane.
        lane: u8,
    },
    /// One lane filled with one-step blocks every `every` steps (1, 2, 4 or 8).
    Fill {
        /// Which pattern.
        pattern: u8,
        /// Which lane.
        lane: u8,
        /// How far apart.
        every: u8,
    },
    /// Every lane of a pattern emptied.
    ClearPattern {
        /// Which pattern.
        pattern: u8,
    },
    /// A pattern copied over another.
    Copy {
        /// The pattern copied.
        from: u8,
        /// The pattern it lands on.
        to: u8,
    },
    /// A pattern drawn again at random, `strength` lanes (1 to 3) at once.
    Randomise {
        /// Which pattern.
        pattern: u8,
        /// How many lanes, 1 to 3.
        strength: u8,
    },
    /// A pattern's blocks each nudged a step either way, or left.
    Mutate {
        /// Which pattern.
        pattern: u8,
    },
}

impl From<StutterEdit> for Edit {
    fn from(edit: StutterEdit) -> Self {
        let at = usize::from;
        match edit {
            StutterEdit::Toggle {
                pattern,
                lane,
                step,
            } => Self::Toggle {
                pattern: at(pattern),
                lane: at(lane),
                step: at(step),
            },
            StutterEdit::Clear { pattern, lane } => Self::Clear {
                pattern: at(pattern),
                lane: at(lane),
            },
            StutterEdit::Fill {
                pattern,
                lane,
                every,
            } => Self::Fill {
                pattern: at(pattern),
                lane: at(lane),
                every: at(every),
            },
            StutterEdit::ClearPattern { pattern } => Self::ClearPattern {
                pattern: at(pattern),
            },
            StutterEdit::Copy { from, to } => Self::Copy {
                from: at(from),
                to: at(to),
            },
            StutterEdit::Randomise { pattern, strength } => Self::Randomise {
                pattern: at(pattern),
                strength: at(strength),
            },
            StutterEdit::Mutate { pattern } => Self::Mutate {
                pattern: at(pattern),
            },
        }
    }
}

/// The page's view of the bank.
fn view_of(grid: &Grid) -> StutterGridView {
    StutterGridView {
        patterns: grid
            .on
            .iter()
            .zip(&grid.start)
            .map(|(on, start)| StutterPatternView {
                on: on.to_vec(),
                start: start.to_vec(),
            })
            .collect(),
        order: grid.order.to_vec(),
    }
}

/// ⛔ **The bank `device` holds**, or `None` for a device that is not Wavelyne Stutter. ⚠ A block
/// it cannot read is the defaults, exactly as the device plays it.
#[must_use]
pub fn stutter_grid(device: &Device) -> Option<StutterGridView> {
    is_stock(device, STUTTER).then(|| view_of(&stutter_face::grid(&device.state)))
}

/// ⛔⛔ **ONE OF THE EDITOR'S MOVES, ONE UNDO STEP** — worked out from the block the device holds
/// now, so a move made after an undo (or a peer's edit) lands on what is there. `None` when the
/// move changes nothing (an empty lane cleared, a pattern copied onto itself): no undo step.
///
/// # Errors
/// A sentence the face can show: the device has gone, is not Wavelyne Stutter, or the block
/// would be too large.
pub fn stutter_edit(
    track: &Track,
    device: DeviceId,
    edit: StutterEdit,
) -> Result<Option<Gesture>, String> {
    let found = device_in(track, device)?;
    if !is_stock(found, STUTTER) {
        return Err(NOT_A_STUTTER.to_owned());
    }
    let next = stutter_face::edit(&found.state, edit.into());
    if stutter_face::same(&next, &found.state) {
        return Ok(None);
    }
    let change = wavelyne_project::chain::set_device_state(track, device, next)
        .ok_or_else(|| "that block is too large".to_owned())?;
    Ok(Some((OpKind::EditDeviceParam, vec![change])))
}

#[cfg(test)]
mod tests {
    use super::*;

    use wavelyne_dsp::devices::stutter_face::reading;
    use wavelyne_project::track::{DeviceChain, TrackKind};

    use crate::plugins::stock_device;

    /// A track holding one `type_id`, and its id.
    fn on_a_track(type_id: &str) -> (Track, DeviceId) {
        let mut track = Track::new(TrackKind::Audio, "Glitch");
        let device = stock_device(type_id).expect("on the roster");
        let id = device.id;
        track.chain = DeviceChain {
            devices: vec![device],
        };
        (track, id)
    }

    /// The track with `gesture` applied to its stutter's block.
    fn landed(track: &mut Track, device: DeviceId, gesture: &Gesture) {
        use wavelyne_project::op::Value;
        for edit in &gesture.1 {
            if let Value::State(state) = &edit.after {
                if let Some(found) = track.chain.devices.iter_mut().find(|d| d.id == device) {
                    found.state.clone_from(state);
                }
            }
        }
    }

    /// ⛔ A fresh Stutter's bank is empty and its lanes in their own order; a device that is not
    /// one has no bank.
    #[test]
    fn a_fresh_bank_is_empty_and_another_device_has_none() {
        let (track, _) = on_a_track(STUTTER);
        let grid = stutter_grid(&track.chain.devices[0]).expect("a stutter");
        assert_eq!(grid.patterns.len(), 12);
        assert!(grid
            .patterns
            .iter()
            .all(|p| p.on.len() == 19 && p.on.iter().all(|m| *m == 0)));
        assert_eq!(grid.order, (0..19).collect::<Vec<u8>>());
        let (other, _) = on_a_track("lo_fi");
        assert!(stutter_grid(&other.chain.devices[0]).is_none());
    }

    /// ⛔⛔ A toggle is one undo step that paints the step the face named, and a move that changes
    /// nothing is no step at all.
    #[test]
    fn a_toggle_is_one_step_and_a_move_that_changes_nothing_is_none() {
        let (mut track, id) = on_a_track(STUTTER);
        let toggle = StutterEdit::Toggle {
            pattern: 0,
            lane: 3,
            step: 5,
        };
        let gesture = stutter_edit(&track, id, toggle)
            .expect("allowed")
            .expect("a change");
        assert_eq!(gesture.0, OpKind::EditDeviceParam);
        assert_eq!(gesture.1.len(), 1);
        landed(&mut track, id, &gesture);
        let grid = stutter_grid(&track.chain.devices[0]).expect("a stutter");
        assert_eq!(grid.patterns[0].on[3], 1 << 5);
        assert_eq!(grid.patterns[0].start[3], 1 << 5);
        assert!(stutter_edit(
            &track,
            id,
            StutterEdit::Clear {
                pattern: 0,
                lane: 4
            }
        )
        .expect("allowed")
        .is_none());
        // ⚠ Nor on a fresh device, whose block is empty: no undo step for nothing.
        let (fresh, fresh_id) = on_a_track(STUTTER);
        assert!(
            stutter_edit(&fresh, fresh_id, StutterEdit::ClearPattern { pattern: 3 })
                .expect("allowed")
                .is_none()
        );
    }

    /// ⛔ The page's move, as it sends it, reads as the move it means.
    #[test]
    fn the_pages_move_reads_as_it_is_sent() {
        let sent: StutterEdit =
            serde_json::from_str(r#"{"do":"clearPattern","pattern":2}"#).expect("a move");
        assert_eq!(sent, StutterEdit::ClearPattern { pattern: 2 });
        let sent: StutterEdit =
            serde_json::from_str(r#"{"do":"fill","pattern":1,"lane":18,"every":4}"#)
                .expect("a move");
        assert_eq!(
            Edit::from(sent),
            Edit::Fill {
                pattern: 1,
                lane: 18,
                every: 4
            }
        );
        assert!(serde_json::from_str::<StutterEdit>(r#"{"do":"toggle","pattern":300}"#).is_err());
    }

    /// ⛔ A device that is not Wavelyne Stutter is refused in words.
    #[test]
    fn another_device_is_refused_in_words() {
        let (track, id) = on_a_track("lo_fi");
        assert_eq!(
            stutter_edit(&track, id, StutterEdit::Mutate { pattern: 0 }),
            Err(NOT_A_STUTTER.to_owned())
        );
    }

    /// The face's test fixture (`src/components/devices/m13c/controls.fixture.json`).
    fn fixture_path() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../src/components/devices/m13c/controls.fixture.json")
    }

    /// The fixture as it should be now: each device's controls at their defaults as the page
    /// receives them, and where each of its readings sits.
    fn fixture_now() -> serde_json::Value {
        let params = |type_id: &str| {
            let device = stock_device(type_id).expect("on the roster");
            let panel = crate::panel::device_panel(&device, 48_000).expect("a panel");
            serde_json::to_value(&panel.params).expect("serialised")
        };
        use wavelyne_dsp::devices::{lo_fi_reading as lo_fi, pitch_delay_reading as pitch};
        serde_json::json!({
            "pitch_delay": {
                "params": params("pitch_delay"),
                "readings": {
                    "delayMs": pitch::DELAY_MS,
                    "pitchSt": pitch::PITCH_ST,
                    "feedback": pitch::FEEDBACK,
                    "morphX": pitch::MORPH_X,
                    "morphY": pitch::MORPH_Y,
                    "gate": pitch::GATE,
                    "spliceMs": pitch::SPLICE_MS,
                    "voices": pitch::VOICES,
                },
            },
            "lo_fi": {
                "params": params("lo_fi"),
                "readings": {
                    "surface": lo_fi::SURFACE,
                    "drift": lo_fi::DRIFT,
                    "grit": lo_fi::GRIT,
                    "crush": lo_fi::CRUSH,
                    "ambience": lo_fi::AMBIENCE,
                    "loss": lo_fi::LOSS,
                    "platter": lo_fi::PLATTER,
                    "head": lo_fi::HEAD,
                },
            },
            "stutter": {
                "params": params(STUTTER),
                "readings": {
                    "step": reading::STEP,
                    "lanesPlaying": reading::LANES_PLAYING,
                    "pattern": reading::PATTERN,
                    "placed": reading::PLACED,
                },
                "lanes": stutter_face::LANE_COUNT,
                "steps": stutter_face::STEP_COUNT,
                "patterns": stutter_face::PATTERN_COUNT,
            },
        })
    }

    /// ⚠ Writes the fixture. Run by hand when a device's controls or readings change:
    /// `cargo test -p wavelyne-app --lib m13cview::tests::write_the_faces_fixture -- --ignored`.
    #[test]
    #[ignore = "writes the faces' fixture"]
    fn write_the_faces_fixture() {
        let text = serde_json::to_string_pretty(&fixture_now()).expect("serialised");
        std::fs::write(fixture_path(), format!("{text}\n")).expect("written");
    }

    /// ⛔ The faces' fixture is the roster's: each device's controls, in order, and its readings'
    /// places — so the faces' tests that every control is reachable test the controls the devices
    /// have, and every reading is read from its own place.
    #[test]
    fn the_faces_fixture_is_the_rosters() {
        let text = std::fs::read_to_string(fixture_path()).expect("the fixture");
        let held: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        assert_eq!(
            rounded(&held),
            rounded(&fixture_now()),
            "a device's controls or readings moved: write the fixture again"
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
