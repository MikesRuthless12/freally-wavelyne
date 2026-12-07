//! ⛔⛔ **THE LOW-END PAIR'S COMMANDS** — Phase M11 (TASK-607, TASK-610–612): Wavelyne Sub and
//! Wavelyne Width linked and unlinked, *Insert the pair*, the two devices' factory libraries and
//! the pair's, and Sub's live face. The work is `wavelyne_app::pair`'s, `::factory`'s and
//! `::subview`'s; this is the seam. ⚠ The shared crossover is carried to the other device by
//! `wavelyne_app::pair::follow`, which the app's `commit` runs over every local gesture — a knob
//! on either face (`device_set_param`), a pasted recipe, a preset.

use crate::{
    commit_planned, commit_with_panel, parse_device, parse_track, track_in, with_session, Audio,
    Project,
};

/// ⛔ **The pair as this device's face sees it** — its partner, the shared crossover, the other's
/// band, and (for a Width) every Sub it could be linked to.
#[tauri::command(async)]
pub fn pair_view(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<wavelyne_app::pair::PairView>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    with_session(&project, |session| {
        wavelyne_app::pair::view(session.project(), track_id, device_id)
    })
}

/// ⛔⛔ **Link a Width to a Sub** — one undo step, whichever tracks they are on.
#[tauri::command(async)]
pub fn pair_link(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    sub_track: String,
    sub_device: String,
) -> Result<wavelyne_app::SeamState, String> {
    let (track_id, device_id) = (parse_track(&track)?, parse_device(&device)?);
    let (sub_track_id, sub_id) = (parse_track(&sub_track)?, parse_device(&sub_device)?);
    commit_planned(&audio, &project, |session| {
        wavelyne_app::pair::link(session.project(), track_id, device_id, sub_track_id, sub_id)
    })
}

/// ⛔ **Unlink a Width** — one undo step.
#[tauri::command(async)]
pub fn pair_unlink(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<wavelyne_app::SeamState, String> {
    let (track_id, device_id) = (parse_track(&track)?, parse_device(&device)?);
    commit_planned(&audio, &project, |session| {
        wavelyne_app::pair::unlink(session.project(), track_id, device_id)
    })
}

/// ⛔⛔ **Insert the pair** — a Sub, then a Width linked to it, at `at` on the track: one undo step.
#[tauri::command(async)]
pub fn pair_insert(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    at: u32,
) -> Result<wavelyne_app::SeamState, String> {
    let track_id = parse_track(&track)?;
    commit_planned(&audio, &project, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_app::pair::insert_pair(found, at as usize)
    })
}

/// ⛔ **A factory library's presets** — `sub`, `width` or `pair`.
#[tauri::command(async)]
pub fn factory_presets(library: String) -> Vec<wavelyne_app::factory::FactoryEntry> {
    wavelyne_app::factory::presets(&library)
}

/// ⛔⛔ **A factory preset onto a device with a library — a Sub or a Width** — one undo step; a
/// linked Width keeps its link, and a Sub's crossover carries to its Widths. ⚠ The panel comes
/// back with it, as a knob's does.
#[tauri::command(async)]
pub fn factory_apply(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    index: usize,
) -> Result<wavelyne_app::ParamChanged, String> {
    let (track_id, device_id) = (parse_track(&track)?, parse_device(&device)?);
    commit_with_panel(&audio, &project, track_id, device_id, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_app::factory::apply_preset(found, device_id, index)
    })
}

/// ⛔⛔ **A pair preset** — the Sub and the Width both set and linked: one undo step.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn pair_apply_preset(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    sub_track: String,
    sub_device: String,
    width_track: String,
    width_device: String,
    index: usize,
) -> Result<wavelyne_app::SeamState, String> {
    let (sub_track_id, sub_id) = (parse_track(&sub_track)?, parse_device(&sub_device)?);
    let (width_track_id, width_id) = (parse_track(&width_track)?, parse_device(&width_device)?);
    commit_planned(&audio, &project, |session| {
        wavelyne_app::pair::apply_pair_preset(
            session.project(),
            sub_track_id,
            sub_id,
            width_track_id,
            width_id,
            index,
        )
    })
}

/// ⛔ **Wavelyne Tune's face, now** (TASK-1340.8): the pitch sung, the pitch out and the note it is
/// pulled to — `None` while the face is not shown. ⚠ Beside Sub's: the same face bank's readings.
#[tauri::command(async)]
pub fn tune_view(device: String) -> Result<Option<wavelyne_app::tuneview::TuneView>, String> {
    let device_id = parse_device(&device)?;
    Ok(wavelyne_app::tuneview::view(device_id))
}

/// ⛔ **Wavelyne Sub's face, now**: its readings and the low-end analyser at `resolution`
/// (0 Low, 1 Medium, 2 High) — `None` while the face is not shown.
#[tauri::command(async)]
pub fn sub_view(
    device: String,
    resolution: usize,
) -> Result<Option<wavelyne_app::subview::SubView>, String> {
    let device_id = parse_device(&device)?;
    Ok(wavelyne_app::subview::view(device_id, resolution))
}
