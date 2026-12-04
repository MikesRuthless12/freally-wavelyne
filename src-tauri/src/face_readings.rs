//! ⛔⛔ **A SHOWN DEVICE'S OWN READINGS** — TASK-635 (Phase M12's faces): the seam to
//! `wavelyne_app::facereadings`. Any device's face asks for them while it is on screen —
//! Wavelyne Multiband's gain in each band, Wavelyne Gate's detector and whether it is open,
//! Wavelyne De-Esser's detection level, Wavelyne Transient Shaper's guard.

use crate::{parse_device, parse_track, reproject, track_in, with_session, Audio, Project};

/// ⛔ **`device`'s own readings now**, in its own order — `None` while its face is not shown or
/// before it has played a block.
#[tauri::command(async)]
pub fn device_readings(device: String) -> Result<Option<Vec<f32>>, String> {
    let device_id = parse_device(&device)?;
    Ok(wavelyne_app::facereadings::readings(device_id))
}

/// ⛔⛔ **A SWITCH HELD BY A HAND: PLAYED, NEVER RECORDED** (Hold to freeze) — `held` true, the
/// engine plays `device`'s switch `control` on; false, it plays the project's own again. ⛔ No
/// operation: no undo step, no journal entry, no dirty project, nothing sent to a room
/// (`wavelyne_app::held`). Answers whether anything changed.
///
/// ⚠ Only a switch of one of Wavelyne's own devices on `track` is held, and only ON: the page
/// cannot write a value through this door. ⚠ A let-go is always heard: one whose device has gone
/// from the track lets go of everything that device held.
#[tauri::command(async)]
pub fn device_hold(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    control: String,
    held: bool,
) -> Result<bool, String> {
    let (track_id, device_id) = (parse_track(&track)?, parse_device(&device)?);
    let index = with_session(&project, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_app::held::switch_index(found, device_id, &control)
    })
    .and_then(|found| found);
    // ⚠ The projection's lock alone, given back before the engine is brought up to it (the
    // session's, the mixer's and the projection's, in that order, inside `reproject`).
    let changed = {
        let mut projection = audio
            .projection
            .lock()
            .map_err(|_| "the mixer is in an unknown state after an earlier failure".to_owned())?;
        match (held, index) {
            (true, Ok(index)) => projection.held_mut().hold(device_id, index, 1.0),
            (true, Err(refusal)) => return Err(refusal),
            (false, Ok(index)) => projection.held_mut().let_go(device_id, index),
            (false, Err(_)) => projection.held_mut().let_go_device(device_id),
        }
    };
    if changed {
        reproject(&audio, &project)?;
    }
    Ok(changed)
}
