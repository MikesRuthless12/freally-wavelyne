//! ⛔⛔ **WAVELYNE ECHO REVERB'S FACE** — TASK-654: the seam to `wavelyne_app::echoreverbview`.
//! The network's wiring for the mode chosen. ⚠ Its live readings come through the generic
//! `device_readings`, and Hold to freeze through the generic `device_hold` (`face_readings.rs`).

use wavelyne_app::echoreverbview::{self, EchoReverbView};

use crate::{parse_device, parse_track, track_in, with_session, Project};

/// ⛔ **Wavelyne Echo Reverb's network** — the mode chosen, at the Warp and Density stored, wired
/// by the device's own table. ⚠ The lock is held for a copy of its controls.
#[tauri::command(async)]
pub fn echo_reverb_view(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<EchoReverbView, String> {
    let (track_id, device_id) = (parse_track(&track)?, parse_device(&device)?);
    let params = with_session(&project, |session| {
        let found = track_in(session.project(), track_id)?;
        echoreverbview::echo_reverb_params(found, device_id)
    })??;
    Ok(echoreverbview::view_of(&params))
}
