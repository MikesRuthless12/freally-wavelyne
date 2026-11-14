//! ⛔⛔ **THE FACES' COMMANDS FOR PHASE M13'S SIX** (TASK-654): any shown device's own readings,
//! and Wavelyne Phaser's and Wavelyne Filter's modulation block read and written. The work is
//! `wavelyne_app::readings`' and `wavelyne_app::motionstate`'s; this is the seam.
//!
//! ⚠ A block edit is one undo step, synced in a room like any edit, and comes back with the panel —
//! one round trip, as a knob's.

use crate::{commit_over, device_now, parse_device, parse_track, Audio, Project};

/// ⛔ **A shown device's readings from its last block** — `None` while its face is not shown, before
/// it has played a block, or for a device that hands none. ⚠ The eight as the device wrote them;
/// each face decodes its own.
#[tauri::command(async)]
pub fn device_readings(device: String) -> Result<Option<Vec<f32>>, String> {
    let device_id = parse_device(&device)?;
    Ok(wavelyne_app::readings::view(device_id).map(|values| values.to_vec()))
}

/// ⛔ **A Phaser's or a Filter's modulation block, as it plays it** — `None` for a device that keeps
/// none (`{}` is the defaults).
#[tauri::command(async)]
pub fn motion_block_get(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<serde_json::Value>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    Ok(device_now(&project, track_id, device_id)?
        .as_ref()
        .and_then(wavelyne_app::motionstate::block_of))
}

/// ⛔ **What `motion_block_set` answers**: the panel as the write left it, or `{ moved: true }`.
#[derive(serde::Serialize)]
#[serde(untagged)]
pub enum MotionAnswer {
    /// It landed.
    Written(Box<wavelyne_app::ParamChanged>),
    /// It was built on a block the device no longer holds.
    Moved {
        /// Always `true` — the marker the page tells this answer apart by.
        moved: bool,
    },
}

/// ⛔⛔ **A Phaser's or a Filter's modulation block, replaced whole — one undo step**, and only over
/// the block it was built on (`based_on`): when the device holds another the answer is moved,
/// quiet, and the face reads the block again. ⚠ Asked and committed under ONE hold of the session
/// ([`commit_over`]).
#[tauri::command(async)]
pub fn motion_block_set(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    based_on: serde_json::Value,
    block: serde_json::Value,
) -> Result<MotionAnswer, String> {
    use wavelyne_app::motionstate::{set_block_over, BlockPlan};
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    let written = commit_over(&audio, &project, track_id, device_id, |found| {
        Ok(match set_block_over(found, device_id, &based_on, &block)? {
            BlockPlan::Edit(gesture) => Some(gesture),
            BlockPlan::Moved => None,
        })
    })?;
    Ok(match written {
        Some(changed) => MotionAnswer::Written(Box::new(changed)),
        None => MotionAnswer::Moved { moved: true },
    })
}
