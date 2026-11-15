//! ⛔⛔ **THE FACES OF WAVELYNE REVERB, PLATE, ROOM AND VOICE CHANGER** — TASK-654 (Phase M13's
//! faces): the seam to `wavelyne_app::m13bview`. Each space's two curves (how long each
//! frequency rings, what its tone stages do), Wavelyne Voice Changer's scale, and Wavelyne
//! Reverb's settings matched from a producer's own impulse-response file, picked in the system's
//! own dialog. ⚠ Their live readings come through the generic `device_readings`.

use wavelyne_app::m13bview::{self, SpaceView};

use crate::{commit_with_panel, parse_device, parse_track, pick_file, track_in, with_session};
use crate::{Audio, Project};

/// `type_id` device `device` on `track`, drawn as a space — `None` for any other device. ⛔ The
/// lock is held for a copy of its controls; the device is built and asked after it is given back.
fn space_of(
    project: &Project,
    track: &str,
    device: &str,
    type_id: &str,
) -> Result<Option<SpaceView>, String> {
    let (track_id, device_id) = (parse_track(track)?, parse_device(device)?);
    let params = with_session(project, |session| {
        let found = track_in(session.project(), track_id)?;
        m13bview::space_params(found, device_id, type_id)
    })??;
    Ok(params.and_then(|params| m13bview::space_view_of(type_id, &params)))
}

/// ⛔ **Wavelyne Reverb's curves**: its decay across frequency and its post EQ.
#[tauri::command(async)]
pub fn reverb_view(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<SpaceView>, String> {
    space_of(&project, &track, &device, "reverb")
}

/// ⛔ **Wavelyne Plate's curves**: its decay across frequency and its tone stages.
#[tauri::command(async)]
pub fn plate_view(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<SpaceView>, String> {
    space_of(&project, &track, &device, "plate")
}

/// ⛔ **Wavelyne Room's curves**: its decay across frequency, its EQ and a chamber's speaker and
/// microphone.
#[tauri::command(async)]
pub fn room_view(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<SpaceView>, String> {
    space_of(&project, &track, &device, "room")
}

/// ⛔ **The twelve pitch classes Wavelyne Voice Changer's Snap to Scale keeps**, C first.
#[tauri::command]
pub fn voice_changer_scale(root: usize, scale: usize) -> Vec<bool> {
    m13bview::voice_scale(root, scale)
}

/// ⛔⛔ **WAVELYNE REVERB MATCHED FROM AN IMPULSE-RESPONSE FILE, PICKED IN THE SYSTEM'S OWN
/// DIALOG** — it takes no path from the page. The file is read and measured off the session's
/// lock; the settings land as one undo step, and the panel comes back with them, as a knob's
/// does. `None` when the producer cancelled. ⚠ A refusal is a word the face translates
/// (`m13bview::Refused::word`).
#[tauri::command(async)]
pub fn reverb_match_impulse(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<wavelyne_app::ParamChanged>, String> {
    let (track_id, device_id) = (parse_track(&track)?, parse_device(&device)?);
    let Some(file) = pick_file(&app, "Audio", &wavelyne_app::intake::AUDIO_EXTENSIONS) else {
        return Ok(None);
    };
    // ⛔ Read and measured before the lock is taken: the lock is held for the write alone.
    let settings = m13bview::read_impulse(&file)
        .and_then(|(response, rate)| m13bview::matched_settings(&response, rate))
        .map_err(|refused| refused.word().to_owned())?;
    commit_with_panel(&audio, &project, track_id, device_id, |session| {
        let found = track_in(session.project(), track_id)?;
        m13bview::apply_match(found, device_id, &settings)
            .map_err(|refused| refused.word().to_owned())
    })
    .map(Some)
}
