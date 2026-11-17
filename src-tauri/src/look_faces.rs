//! ⛔⛔ **THE LOOK SAMPLES' PICTURES** — TASK-679C: the seam to `wavelyne_app::lookview`. A time
//! device's own answer to one hit — Wavelyne Reverb's tail and walls, Wavelyne Delay's echoes —
//! for its face's large display and its card's small one. ⚠ Their live readings come through the
//! generic `device_readings`.
//!
//! ⛔ And an instrument's: the note it plays, as it sounds now (`wavelyne_app::noteview`) — the
//! owner's note on the samples, *instruments need a picture too*.

use wavelyne_app::lookview::{self, TimeView};
use wavelyne_app::noteview::{self, NoteView};
use wavelyne_app::phraseview::{self, PhraseView};
use wavelyne_app::shapeview::{self, DeviceShapeView};

use crate::{parse_device, parse_track, session_rate, track_in, with_session, Audio, Project};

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

/// ⛔ **`device` on `track` drawn as an instrument**: the note it plays, measured — `None` for a
/// device that is no stock instrument, a view with no bins for one that sounds nothing yet. The
/// lock is held for a copy of the device and its cached files (no disk); it is built and played
/// after the lock is given back.
#[tauri::command(async)]
pub fn note_view(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<NoteView>, String> {
    let (track_id, device_id) = (parse_track(&track)?, parse_device(&device)?);
    let ask = with_session(&project, |session| {
        let project = session.project();
        let found = track_in(project, track_id)?;
        noteview::note_ask(project, found, device_id)
    })??;
    Ok(ask.map(|ask| noteview::note_view_of(&ask)))
}

/// ⛔ **`device` on `track` drawn as a note device**: what it does to a played phrase
/// (`wavelyne_app::phraseview`, TASK-679L) — `None` for a device that is no stock note device.
/// The lock is held for a copy of its controls and the opening tempo; the device is built and
/// played its phrase after the lock is given back.
#[tauri::command(async)]
pub fn phrase_view(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<PhraseView>, String> {
    let (track_id, device_id) = (parse_track(&track)?, parse_device(&device)?);
    let held = with_session(&project, |session| {
        let project = session.project();
        let tempo = wavelyne_project::timeline::tempo_at(0, project.tempo_map());
        let found = track_in(project, track_id)?;
        phraseview::phrase_params(found, device_id).map(|params| (params, tempo))
    })??;
    let (params, tempo) = held;
    Ok(params.and_then(|(type_id, values)| phraseview::phrase_view_of(&type_id, &values, tempo)))
}

/// ⛔ **`device` on `track`'s own picture, measured**: the curve it applies, what it does to a
/// signal, its levels or its envelopes, whichever it declares (`wavelyne_app::shapeview`: the
/// panel's own measurements, asked alone so a rack card can draw them). `None` for a hosted
/// plugin. The lock is held for a copy of the device; it is built and measured after.
#[tauri::command(async)]
pub fn shape_view(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<DeviceShapeView>, String> {
    let (track_id, device_id) = (parse_track(&track)?, parse_device(&device)?);
    let rate = session_rate(&audio);
    let held = with_session(&project, |session| {
        let found = track_in(session.project(), track_id)?;
        shapeview::shape_ask(found, device_id)
    })??;
    Ok(held.and_then(|device| shapeview::shape_view_of(&device, rate)))
}
