//! ⛔⛔ **THE LOOK SAMPLES' PICTURES** — TASK-679C: the seam to `wavelyne_app::lookview`. A time
//! device's own answer to one hit — Wavelyne Reverb's tail and walls, Wavelyne Delay's echoes —
//! for its face's large display and its card's small one. ⚠ Their live readings come through the
//! generic `device_readings`.

use wavelyne_app::lookview::{self, TimeView};

use crate::{parse_device, parse_track, track_in, with_session, Project};

/// ⛔ **`device` on `track` drawn as a time device** — `None` for a device of another family. The
/// lock is held for a copy of its controls and the opening tempo; the device is built and sent
/// its hit after the lock is given back.
#[tauri::command(async)]
pub fn time_view(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<TimeView>, String> {
    let (track_id, device_id) = (parse_track(&track)?, parse_device(&device)?);
    let held = with_session(&project, |session| {
        let project = session.project();
        let tempo = wavelyne_project::timeline::tempo_at(0, project.tempo_map());
        let found = track_in(project, track_id)?;
        lookview::time_params(found, device_id).map(|params| (params, tempo))
    })??;
    let (params, tempo) = held;
    Ok(params.and_then(|(type_id, values)| lookview::time_view_of(&type_id, &values, tempo)))
}
