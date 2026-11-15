//! ⛔⛔ **WAVELYNE SHAPER'S FACE — ITS COMMANDS** (TASK-654): the shaper's block read and
//! written, a curve traced from the device's own table, the editor's tools, a curve read off a
//! recording, and a curve written out as automation. The work is `wavelyne_app::shaperview`'s;
//! this is the seam. ⚠ Its live readings come through the generic `device_readings`.
//!
//! ⚠ Each edit is one undo step, synced in a room like any edit, and comes back with the panel —
//! one round trip, as a knob's.

use crate::{
    commit_over, commit_planned, device_now, parse_device, parse_track, Audio, Project,
};
use wavelyne_app::shaperview::{
    ShaperAnswer, ShaperAutomationSpan, ShaperBlock, ShaperEdit, ShaperPoint, ShaperView,
};

/// ⛔ **The shaper's block and what each lane plays** — `None` for a device that is not one.
#[tauri::command(async)]
pub fn shaper_state_get(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<ShaperView>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    Ok(device_now(&project, track_id, device_id)?
        .as_ref()
        .and_then(wavelyne_app::shaperview::view_of))
}

/// ⛔⛔ **The shaper's block, replaced whole — one undo step**, and only over the block it was
/// built on (`based_on`): when the shaper holds another the answer is moved, quiet, and the face
/// reads the block again. ⚠ Asked and committed under ONE hold of the session ([`commit_over`]).
#[tauri::command(async)]
pub fn shaper_state_set(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    based_on: ShaperBlock,
    block: ShaperBlock,
) -> Result<ShaperAnswer, String> {
    use wavelyne_app::shaperview::{set_block_over, BlockPlan, ShaperMoved};
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    let written = commit_over(&audio, &project, track_id, device_id, |found| {
        Ok(match set_block_over(found, device_id, &based_on, &block)? {
            BlockPlan::Edit(gesture) => Some(gesture),
            BlockPlan::Moved => None,
        })
    })?;
    Ok(match written {
        Some(changed) => ShaperAnswer::Written(Box::new(changed)),
        None => ShaperAnswer::Moved(ShaperMoved::NOW),
    })
}

/// ⛔ **A curve as the audio thread reads it** — `cells` levels across the cycle, from the
/// device's own table. Nothing is written.
#[tauri::command]
pub fn shaper_curve_trace(points: Vec<ShaperPoint>, cells: usize) -> Result<Vec<f32>, String> {
    wavelyne_app::shaperview::trace(&points, cells)
}

/// ⛔ **One of the editor's tools on a curve** — its new points. Nothing is written: the face
/// writes the result as one undo step (`shaper_state_set`).
#[tauri::command]
pub fn shaper_curve_edit(
    points: Vec<ShaperPoint>,
    edit: ShaperEdit,
) -> Result<Vec<ShaperPoint>, String> {
    wavelyne_app::shaperview::edit(&points, &edit)
}

/// ⛔⛔ **A curve read off the explorer's previewed recording.** ⛔ The page handed us this path,
/// so it is not trusted: read only if it lies in a folder Wavelyne was given (`Roots::knows`).
/// Listed in `tests/no_command_opens_a_path_from_the_page.rs`'s `GATED`. Nothing is written.
#[tauri::command(async)]
pub fn shaper_curve_from_audio(
    audio: tauri::State<'_, Audio>,
    path: String,
    slices: usize,
) -> Result<Vec<ShaperPoint>, String> {
    let Some(file) = audio
        .preview_roots
        .lock()
        .ok()
        .and_then(|roots| roots.knows(&path))
    else {
        return Err("that file is not in a folder Wavelyne was given".to_owned());
    };
    wavelyne_app::shaperview::from_recording(&file, slices)
}

/// ⛔⛔ **A curve written out as an automation lane on `track` — one undo step.**
#[tauri::command(async)]
pub fn shaper_curve_automation(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    target: wavelyne_project::automation::AutomationTarget,
    points: Vec<ShaperPoint>,
    span: ShaperAutomationSpan,
) -> Result<wavelyne_app::SeamState, String> {
    let track_id = parse_track(&track)?;
    commit_planned(&audio, &project, |session| {
        wavelyne_app::shaperview::automation(session.project(), track_id, target, &points, span)
    })
}
