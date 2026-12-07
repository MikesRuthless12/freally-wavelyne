//! ⛔⛔ **WAVELYNE PITCH DELAY'S, LO-FI'S AND STUTTER'S FACES' COMMANDS** — Phase M13, TASK-654
//! and its seams: each device's own data read as its face draws it, and the face's moves on it —
//! Stutter's bank (its steps, its lanes' mixers and its per-step locks), Lo-Fi's module order and
//! locks, Pitch Delay's morph corners and drawn shapes. The work is `wavelyne_app::m13cview`'s;
//! this is the seam.
//!
//! ⚠ Each move is one undo step, synced in a room like any edit, and comes back with the panel —
//! one round trip, as a knob's; `None` (no undo step) when it changed nothing.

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

/// ⛔ **A Lo-Fi's module order and locks, as its face draws them** — `None` for a device that is
/// not one.
#[tauri::command(async)]
pub fn lo_fi_modules(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<wavelyne_app::m13cview::LoFiModulesView>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    Ok(device_now(&project, track_id, device_id)?
        .as_ref()
        .and_then(wavelyne_app::m13cview::lo_fi_modules))
}

/// ⛔⛔ **A Lo-Fi module moved or locked — one undo step**, worked out from the block the device
/// holds when it lands, under ONE hold of the session ([`commit_over`]). `None` when nothing
/// changed; else the panel as the move left it.
#[tauri::command(async)]
pub fn lo_fi_edit(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    edit: wavelyne_app::m13cview::LoFiEdit,
) -> Result<Option<wavelyne_app::ParamChanged>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    commit_over(&audio, &project, track_id, device_id, |found| {
        wavelyne_app::m13cview::lo_fi_edit(found, device_id, edit)
    })
}

/// ⛔ **A Pitch Delay's morph corners and drawn shapes, as its face draws them** — `None` for a
/// device that is not one.
#[tauri::command(async)]
pub fn pitch_delay_morph(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<wavelyne_app::m13cview::PitchMorphView>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    Ok(device_now(&project, track_id, device_id)?
        .as_ref()
        .and_then(wavelyne_app::m13cview::pitch_delay_morph))
}

/// ⛔⛔ **A control set at a corner or given to a shape — one undo step**, worked out from the
/// block the device holds when it lands, under ONE hold of the session ([`commit_over`]). `None`
/// when nothing changed; else the panel as the move left it.
#[tauri::command(async)]
pub fn pitch_delay_edit(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    edit: wavelyne_app::m13cview::PitchDelayEdit,
) -> Result<Option<wavelyne_app::ParamChanged>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    commit_over(&audio, &project, track_id, device_id, |found| {
        wavelyne_app::m13cview::pitch_delay_edit(found, device_id, &edit)
    })
}
