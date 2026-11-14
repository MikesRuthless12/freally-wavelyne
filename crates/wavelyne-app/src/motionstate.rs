//! ⛔⛔ **THE MODULATION BLOCK OF WAVELYNE PHASER AND WAVELYNE FILTER — THEIR FACES' HALF**
//! (TASK-654).
//!
//! Both devices share one modulation engine (`wavelyne_dsp::devices::motion`), and what its
//! controls cannot hold — the rhythm's pattern, the sixteen step values, the drawn cycle — comes
//! through the device's `load_state` as UTF-8 JSON, every field optional:
//!
//! ```json
//! { "pattern": [true, false, true, true],
//!   "steps": [{ "value": 0.5 }, { "value": -1.0, "random": true }],
//!   "drawn": [{ "x": 0.0, "y": -1.0 }, { "x": 0.5, "y": 1.0, "law": "exponential" }] }
//! ```
//!
//! This is the face's half, the siren's way (`siren.rs`):
//!
//! - [`block_of`]: the block a device holds, as JSON — an empty or unreadable one is `{}`, the
//!   defaults the device plays, never half of one;
//! - [`set_block_over`]: a whole new block, **one edit, one undo step**, only over the block the
//!   face built its change on, else a quiet *moved* (F4-1's compare-and-set).
//!
//! ⛔ **Checked by the device's own reader**, never a second one written here: a block is built
//! into a fresh device of its kind and `load_state` asked, so whatever the engine would refuse
//! is refused here in words rather than written for the rack to drop.

use serde_json::Value;

use wavelyne_project::id::DeviceId;
use wavelyne_project::op::OpKind;
use wavelyne_project::ops::Gesture;
use wavelyne_project::track::{Device, DeviceKind, Track};

use crate::plugins::device_in;

/// ⛔ The devices whose modulation block a face edits — Wavelyne Phaser and Wavelyne Filter.
pub const MOTION_DEVICES: [&str; 2] = ["phaser", "filter"];

/// The rate and block a throwaway device is built at to check a block (its reader ignores both).
const CHECK_RATE: f64 = 48_000.0;
/// See [`CHECK_RATE`].
const CHECK_BLOCK: usize = 64;

/// The sentence for a device that keeps no modulation block.
const NOT_A_MOTION_DEVICE: &str = "that device has no modulation pattern";
/// The sentence for a block the device's reader refuses.
const REFUSED: &str = "that pattern is out of range";

/// The stock type of `device`, when it is one of [`MOTION_DEVICES`].
fn motion_type(device: &Device) -> Option<&'static str> {
    match &device.kind {
        DeviceKind::Stock { type_id } => MOTION_DEVICES
            .iter()
            .copied()
            .find(|each| *each == type_id.as_str()),
        _ => None,
    }
}

/// ⛔ **The block `device` holds, as JSON** — `None` for a device that keeps none. ⚠ An empty or
/// unreadable block is `{}`, exactly as the device plays it (its defaults).
#[must_use]
pub fn block_of(device: &Device) -> Option<Value> {
    let type_id = motion_type(device)?;
    let empty = || Value::Object(serde_json::Map::new());
    if device.state.is_empty() || !reads(type_id, &device.state) {
        return Some(empty());
    }
    Some(
        serde_json::from_slice::<Value>(&device.state)
            .ok()
            .filter(Value::is_object)
            .unwrap_or_else(empty),
    )
}

/// Whether a fresh `type_id` device takes `bytes` as its block.
fn reads(type_id: &str, bytes: &[u8]) -> bool {
    wavelyne_dsp::registry::build(type_id, CHECK_RATE, CHECK_BLOCK)
        .is_some_and(|mut device| device.load_state(bytes))
}

/// ⛔⛔ **A NEW BLOCK, ONE UNDO STEP** — refused in words when the device keeps none or its own
/// reader would refuse it.
///
/// # Errors
/// A sentence the face can show.
pub fn set_block(track: &Track, device: DeviceId, block: &Value) -> Result<Gesture, String> {
    let found = device_in(track, device)?;
    let type_id = motion_type(found).ok_or_else(|| NOT_A_MOTION_DEVICE.to_owned())?;
    let bytes = serde_json::to_vec(block).map_err(|error| error.to_string())?;
    if !block.is_object() || !reads(type_id, &bytes) {
        return Err(REFUSED.to_owned());
    }
    let edit = wavelyne_project::chain::set_device_state(track, device, bytes)
        .ok_or_else(|| "that pattern is too large".to_owned())?;
    Ok((OpKind::EditDeviceParam, vec![edit]))
}

/// ⛔ **What a block write built on a block plans** ([`set_block_over`]).
#[derive(Debug)]
pub enum BlockPlan {
    /// The new block, one undo step.
    Edit(Gesture),
    /// ⛔ The device's block is no longer the one the write was built on.
    Moved,
}

/// ⛔⛔ **A NEW BLOCK — ONLY OVER THE BLOCK IT WAS BUILT ON**: the face writes a step's change as
/// the WHOLE block, so one built on the block from before an undo (or a peer's edit) would put the
/// undone change back. When the device holds another block the answer is [`BlockPlan::Moved`],
/// quiet: the face reads the block again.
///
/// # Errors
/// As [`set_block`].
pub fn set_block_over(
    track: &Track,
    device: DeviceId,
    built_on: &Value,
    block: &Value,
) -> Result<BlockPlan, String> {
    let now = block_of(device_in(track, device)?).ok_or_else(|| NOT_A_MOTION_DEVICE.to_owned())?;
    if now == *built_on {
        set_block(track, device, block).map(BlockPlan::Edit)
    } else {
        Ok(BlockPlan::Moved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::track::{DeviceChain, TrackKind};
    use serde_json::json;

    fn on_a_track(type_id: &str) -> (Track, DeviceId) {
        let mut track = Track::new(TrackKind::Audio, "Motion");
        let device =
            crate::plugins::device_from(crate::plugins::stock_descriptor(type_id).expect(type_id));
        let id = device.id;
        track.chain = DeviceChain {
            devices: vec![device],
        };
        (track, id)
    }

    #[test]
    fn a_phaser_and_a_filter_read_back_their_block_and_a_damaged_one_is_the_defaults() {
        for type_id in MOTION_DEVICES {
            let (mut track, _) = on_a_track(type_id);
            assert_eq!(block_of(&track.chain.devices[0]), Some(json!({})));
            let held = json!({ "pattern": [true, false, true], "steps": [{ "value": 0.5 }] });
            track.chain.devices[0].state = serde_json::to_vec(&held).expect("json");
            assert_eq!(block_of(&track.chain.devices[0]), Some(held));
            track.chain.devices[0].state = b"{damaged".to_vec();
            assert_eq!(block_of(&track.chain.devices[0]), Some(json!({})));
        }
        let (chorus, _) = on_a_track("chorus");
        assert_eq!(block_of(&chorus.chain.devices[0]), None);
    }

    #[test]
    fn a_block_edit_is_one_undo_step_and_one_the_device_refuses_is_refused_in_words() {
        let (track, id) = on_a_track("filter");
        let block = json!({ "steps": [{ "value": -1.0 }, { "value": 1.0, "random": true }] });
        let (_, edits) = set_block(&track, id, &block).expect("an edit");
        assert_eq!(edits.len(), 1);
        assert!(matches!(
            edits[0].target,
            wavelyne_project::op::Target::DeviceState { device, .. } if device == id
        ));
        // ⛔ The device's own reader decides: a step past ±1, drawn points out of order, a list
        // too long, or something that is not an object.
        for refused in [
            json!({ "steps": [{ "value": 1.5 }] }),
            json!({ "drawn": [{ "x": 0.5, "y": 0.0 }, { "x": 0.25, "y": 0.0 }] }),
            json!({ "pattern": vec![true; 129] }),
            json!([1, 2, 3]),
        ] {
            assert!(set_block(&track, id, &refused).is_err(), "{refused}");
        }
        let (chorus, chorus_id) = on_a_track("chorus");
        assert!(set_block(&chorus, chorus_id, &block).is_err());
    }

    /// ⛔ A write built on the block from before an undo is refused as moved; built on the block
    /// it holds, it lands.
    #[test]
    fn a_write_built_on_another_block_is_moved() {
        let (mut track, id) = on_a_track("phaser");
        let next = json!({ "pattern": [true, true, false, true] });
        assert!(matches!(
            set_block_over(&track, id, &json!({}), &next),
            Ok(BlockPlan::Edit(_))
        ));
        track.chain.devices[0].state = serde_json::to_vec(&next).expect("json");
        assert!(matches!(
            set_block_over(&track, id, &json!({}), &json!({ "pattern": [false] })),
            Ok(BlockPlan::Moved)
        ));
    }
}
