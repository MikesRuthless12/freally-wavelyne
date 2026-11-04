//! ⛔⛔ **A SUGGESTION ON EVERY CARD — THE SEAM** — Phase M6, TASK-420 (FR-128). The work is
//! `wavelyne_app::suggest`'s; this is the session copied, the plugins started for the copy's
//! render (an export's own instances, never the session's — TASK-368's rule), and *Apply*
//! committed as one `Operation`.
//!
//! ⚠ **The measuring commands are `async`**: a suggestion renders the part offline, and a render
//! on the main thread freezes the window.

use std::collections::BTreeSet;

use wavelyne_app::suggest::{self, Applied, SuggestError, Suggestion};
use wavelyne_project::id::DeviceId;

use crate::{
    commit_planned, hosted_existing, hosting, parse_device, parse_track, track_in, with_session,
    Audio, Plugins, Project,
};

/// ⛔⛔ **The copy a suggestion renders, and the plugins it renders with — only those.**
///
/// ⛔ G-R11 (425.2's review): `heard` checks the card and answers what the renders read
/// (`suggest::devices_heard`) BEFORE anything is asked or started — a gone or hosted card is
/// refused here, with nothing started. ▶ This started an offline sandbox for every hosted plugin
/// in the project (the whole project's plan) for each *Suggest*, for renders that solo one part.
/// ⚠ A plugin the renders do not read is neither asked for its live state nor started — as an
/// audio drag's plan (`drag_plan`, B-4), by device rather than by track, because the part's own
/// chain is heard only up to the card.
fn copied(
    project: &tauri::State<'_, Project>,
    plugins: &tauri::State<'_, Plugins>,
    heard: impl FnOnce(&wavelyne_project::Project) -> Result<BTreeSet<DeviceId>, SuggestError>,
) -> Result<(wavelyne_project::Project, hosting::OfflineVoices), String> {
    let copy = with_session(project, |session| session.project().clone())?;
    let wanted = heard(&copy).map_err(String::from)?;
    let mut plan = hosting::offline_plan(&copy, &plugins.scan.resolvable(), |device| {
        wanted
            .contains(&device)
            .then(|| {
                hosted_existing(plugins, device).and_then(|entry| hosting::capture_one(&entry))
            })
            .flatten()
    });
    plan.start.retain(|plugin| wanted.contains(&plugin.device));
    plan.absent.retain(|(device, _)| wanted.contains(device));
    let voices = hosting::OfflineVoices::start(plan, suggest::listen::RATE, hosting::spawn_offline);
    Ok((copy, voices))
}

/// ⛔ **A card's suggestion** — what arrives at the device, measured, read by its rule. Changes
/// nothing.
#[tauri::command(async)]
pub fn device_suggest(
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
    track: String,
    device: String,
) -> Result<Suggestion, String> {
    let track = parse_track(&track)?;
    let device = parse_device(&device)?;
    let (copy, mut voices) = copied(&project, &plugins, |copy| {
        suggest::devices_heard(copy, track, Some(device))
    })?;
    suggest::for_device(
        &copy,
        track,
        device,
        &mut voices,
        wavelyne_app::exporting::silent(),
    )
    .map_err(String::from)
}

/// ⛔⛔ **A card's suggestion, applied** — every control it moves, one `Operation`.
#[tauri::command]
pub fn device_apply_suggestion(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    changes: Vec<Applied>,
) -> Result<wavelyne_app::SeamState, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    commit_planned(&audio, &project, |session| {
        let found = track_in(session.project(), track_id)?;
        suggest::device_gesture(found, device_id, &changes).map_err(String::from)
    })
}

/// ⛔ **The strip's knobs, suggested** — Low, High and the compressor where they carry the
/// job. Changes nothing.
#[tauri::command(async)]
pub fn strip_suggest(
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
    track: String,
) -> Result<Suggestion, String> {
    let track = parse_track(&track)?;
    let (copy, mut voices) = copied(&project, &plugins, |copy| {
        suggest::devices_heard(copy, track, None)
    })?;
    suggest::for_strip(
        &copy,
        track,
        &mut voices,
        wavelyne_app::exporting::silent(),
    )
    .map_err(String::from)
}

/// ⛔⛔ **The strip's suggestion, applied** — one `Operation`.
#[tauri::command]
pub fn strip_apply_suggestion(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    changes: Vec<Applied>,
) -> Result<wavelyne_app::SeamState, String> {
    let track_id = parse_track(&track)?;
    commit_planned(&audio, &project, |session| {
        let found = track_in(session.project(), track_id)?;
        suggest::strip_gesture(found, &changes).map_err(String::from)
    })
}
