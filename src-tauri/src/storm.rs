//! ⛔⛔ **WAVELYNE STORM'S COMMANDS** — Phase M9 (TASK-467–469): its map read and drawn, its
//! sixty-two presets, and its three layers rendered as files. The work is `wavelyne_app::storm`'s;
//! this is the seam.
//!
//! ⚠ **The render is `async`** (see `finalcheck.rs`'s note): a sync command runs on the thread that
//! draws the window, and three renders of a song are seconds.

use crate::{
    commit_planned, commit_with_panel, device_now, hosting, mixer_snapshot, offline_plan_now,
    parse_device, parse_track, pick_folder, store, track_in, with_session, Audio, Plugins, Project,
};

/// ⛔ **The map a storm holds**, and its bolts' branches, for the face to draw.
#[tauri::command(async)]
pub fn storm_view(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<wavelyne_app::storm::StormView, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    // ⚠ Cloned out (`device_now`), so the bolts' branches are drawn outside the lock.
    device_now(&project, track_id, device_id)?
        .as_ref()
        .and_then(wavelyne_app::storm::view_of)
        .ok_or_else(|| "that device is not an Wavelyne Storm on this track".to_owned())
}

/// ⛔⛔ **A storm's map, drawn** — one undo step, synced in a room like any edit. ⚠ Refused whole
/// when the device would refuse it. The face sends this at the END of a gesture.
#[tauri::command(async)]
pub fn storm_set_map(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    map: wavelyne_dsp::devices::storm::map::StormMap,
) -> Result<wavelyne_app::SeamState, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    commit_planned(&audio, &project, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_app::storm::set_map(found, device_id, map)
    })
}

/// ⛔ **The storm's library**: rain, thunder, full storms.
#[tauri::command(async)]
pub fn storm_presets() -> Vec<wavelyne_app::storm::StormPresetEntry> {
    wavelyne_app::storm::presets()
}

/// ⛔⛔ **A preset onto a storm** — its controls and its map, one undo step. ⚠ The panel comes
/// back with it, as a knob's does.
#[tauri::command(async)]
pub fn storm_apply_preset(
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
        wavelyne_app::storm::apply_preset(found, device_id, index)
    })
}

/// ⛔⛔ **THE RENDER OPTION: A STORM'S THREE LAYERS AS FILES** — its rain, its thunder and its
/// wind, each a WAV of the track soloed, into the folder Settings ▸ Export names (or one picked,
/// as the companion export asks). Answers the files written, or `None` when the picker was
/// cancelled.
#[tauri::command(async)]
pub fn storm_render_layers(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    plugins: tauri::State<'_, Plugins>,
    track: String,
    device: String,
) -> Result<Option<Vec<String>>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    let settings = wavelyne_app::prefs::export_settings_in(
        store::read_document(store::PREFERENCES_FILE).as_deref(),
    );
    let stored = std::path::PathBuf::from(&settings.folder);
    let folder = if !settings.folder.trim().is_empty() && stored.is_dir() {
        stored
    } else {
        let Some(picked) = pick_folder(&app) else {
            return Ok(None);
        };
        picked
    };
    let (mixer, projection) = mixer_snapshot(&audio)?;
    let copy = with_session(&project, |session| session.project().clone())?;
    let rate = settings.render_rate();
    let mut voices = hosting::OfflineVoices::start(
        offline_plan_now(&plugins, &copy),
        rate,
        hosting::spawn_offline,
    );
    let delivery = wavelyne_app::dragout::Delivery::of(&settings);
    let stems = wavelyne_app::storm::layer_stems(
        &copy,
        &mixer,
        &projection,
        track_id,
        device_id,
        rate,
        delivery.tail_frames,
        &mut voices,
    )?;
    let written = wavelyne_app::storm::write_layers(&stems, &folder, &settings)?;
    Ok(Some(
        written
            .iter()
            .map(|path| path.display().to_string())
            .collect(),
    ))
}
