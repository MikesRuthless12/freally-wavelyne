//! ⛔⛔ **WAVELYNE SIREN'S AND WAVELYNE DISPERSION DELAY'S COMMANDS** — Phase M9 (TASK-461–463):
//! the siren's block read and written, its presets listed and applied, and the dispersion delay's
//! curve. The work is `wavelyne_app::siren`'s; this is the seam.
//!
//! ⚠ Each edit is one undo step, synced in a room like any edit, and comes back with the panel —
//! one round trip, as a knob's.

use crate::{
    commit_over, commit_with_panel, device_now, parse_device, parse_track, session_rate, track_in,
    Audio, Project,
};

/// ⛔ **A siren's block, as it plays it** — `None` for a device that is not a siren.
#[tauri::command(async)]
pub fn siren_state_get(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<wavelyne_dsp::devices::siren::state::SirenState>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    Ok(device_now(&project, track_id, device_id)?
        .as_ref()
        .and_then(wavelyne_app::siren::state_of))
}

/// ⛔⛔ **A siren's block, replaced whole — one undo step**, and only over the block it was built
/// on (`based_on`): when the siren holds another the answer is `SirenMoved`, quiet, and the face
/// reads the block again. ⚠ Asked and committed under ONE hold of the session ([`commit_over`]).
#[tauri::command(async)]
pub fn siren_state_set(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    based_on: wavelyne_dsp::devices::siren::state::SirenState,
    state: wavelyne_dsp::devices::siren::state::SirenState,
) -> Result<wavelyne_app::siren::SirenAnswer, String> {
    use wavelyne_app::siren::{SirenAnswer, SirenMoved, StatePlan};
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    let written = commit_over(&audio, &project, track_id, device_id, |found| {
        Ok(
            match wavelyne_app::siren::set_state_over(found, device_id, &based_on, &state)? {
                StatePlan::Edit(gesture) => Some(gesture),
                StatePlan::Moved => None,
            },
        )
    })?;
    Ok(match written {
        Some(changed) => SirenAnswer::Written(Box::new(changed)),
        None => SirenAnswer::Moved(SirenMoved::NOW),
    })
}

/// ⛔ **The siren's sixty-two presets**, in the face's order.
#[tauri::command]
pub fn siren_presets() -> Vec<wavelyne_app::siren::SirenPresetEntry> {
    wavelyne_app::siren::presets()
}

/// ⛔⛔ **A preset applied — its controls and its block, one undo step.**
#[tauri::command(async)]
pub fn siren_preset_apply(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    index: usize,
) -> Result<wavelyne_app::ParamChanged, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    commit_with_panel(&audio, &project, track_id, device_id, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_app::siren::apply_preset(found, device_id, index)
    })
}

/// ⛔ **A Dispersion Delay's curve, as its face draws it** — from the device's own controls, at
/// the session's rate. `None` for a device that is not one.
#[tauri::command(async)]
pub fn dispersion_curve(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<wavelyne_app::siren::DispersionCurve>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    let rate = f64::from(session_rate(&audio));
    Ok(device_now(&project, track_id, device_id)?
        .as_ref()
        .and_then(|found| wavelyne_app::siren::dispersion_curve_of(found, rate)))
}
