//! ⛔⛔ **WAVELYNE STUTTER'S FACE'S COMMANDS** — Phase M13, TASK-654: its bank read as the face
//! draws it, and the editor's moves on it. The work is `wavelyne_app::m13cview`'s; this is the
//! seam. ⚠ Pitch Delay's and Lo-Fi's faces read `device_readings` and the panel, nothing more.
//!
//! ⚠ Each move is one undo step, synced in a room like any edit, and comes back with the panel —
//! one round trip, as a knob's.

use crate::{commit_over, device_now, parse_device, parse_track, Audio, Project};

/// ⛔ **A Stutter's bank, as its face draws it** — `None` for a device that is not one.
#[tauri::command(async)]
pub fn stutter_grid(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<wavelyne_app::m13cview::StutterGridView>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    Ok(device_now(&project, track_id, device_id)?
        .as_ref()
        .and_then(wavelyne_app::m13cview::stutter_grid))
}

/// ⛔⛔ **One of the editor's moves on a Stutter's bank — one undo step**, worked out from the
/// block the device holds when it lands, under ONE hold of the session ([`commit_over`]). `None`
/// when the move changed nothing (no undo step); else the panel as the move left it.
#[tauri::command(async)]
pub fn stutter_edit(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    edit: wavelyne_app::m13cview::StutterEdit,
) -> Result<Option<wavelyne_app::ParamChanged>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    commit_over(&audio, &project, track_id, device_id, |found| {
        wavelyne_app::m13cview::stutter_edit(found, device_id, edit)
    })
}
