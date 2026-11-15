//! ⛔⛔ **WAVELYNE ECHO REVERB'S FACE** — TASK-654: the seam to `wavelyne_app::echoreverbview`.
//! The network's wiring for the mode chosen, and Hold to freeze: a control the engine plays while
//! a hand is on it and the project never records. ⚠ Its live readings come through the generic
//! `device_readings`.

use wavelyne_app::echoreverbview::{self, EchoReverbView};

use crate::{parse_device, parse_track, reproject, track_in, with_session, Audio, Project};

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

/// ⛔⛔ **HOLD TO FREEZE: PLAYED, NEVER RECORDED** — `held` true, the engine plays Wavelyne Echo
/// Reverb `device` frozen; false, it plays the project's own Freeze again. ⛔ No operation: no
/// undo step, no journal entry, no dirty project, nothing sent to a room (`echoreverbview::Held`).
/// Answers whether anything changed. ⚠ Only an Wavelyne Echo Reverb on `track` is held; a let-go
/// is always heard, so a hold whose device has gone can still be let go of.
#[tauri::command(async)]
pub fn echo_reverb_hold(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    held: bool,
) -> Result<bool, String> {
    let (track_id, device_id) = (parse_track(&track)?, parse_device(&device)?);
    let freeze = echoreverbview::freeze_index()
        .ok_or_else(|| "Wavelyne Echo Reverb has no Freeze".to_owned())?;
    if held {
        with_session(&project, |session| {
            let found = track_in(session.project(), track_id)?;
            echoreverbview::echo_reverb_params(found, device_id).map(|_| ())
        })??;
    }
    // ⚠ The projection's lock alone, given back before the engine is brought up to it (the
    // session's, the mixer's and the projection's, in that order, inside `reproject`).
    let changed = {
        let mut projection = audio
            .projection
            .lock()
            .map_err(|_| "the mixer is in an unknown state after an earlier failure".to_owned())?;
        if held {
            projection.held_mut().hold(device_id, freeze, 1.0)
        } else {
            projection.held_mut().let_go(device_id, freeze)
        }
    };
    if changed {
        reproject(&audio, &project)?;
    }
    Ok(changed)
}
