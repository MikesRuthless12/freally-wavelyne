//! ⛔⛔ **WAVELYNE GRAIN LAYERS' COMMANDS** — Phase M9, TASK-466: its layers' files from the
//! explorer and the system's dialog within the 1 GiB budget, a moved file found again, a layer
//! embedded in the project's chunks, and its twelve factory presets. The work is
//! `wavelyne_app::grain_layers`' and `wavelyne_app::samples`'; this is the seam.
//!
//! ⛔ **The page never names a path it was not given**: the explorer's file is read only if it
//! lies in a folder the producer chose (`Roots::knows`, which canonicalises first), exactly as
//! `device_sample_load` checks its own — and the dialog's are chosen in the system's own window.
//!
//! ⚠ **Every command that reads files is `async`**: a sync command runs on the window's thread.

use std::path::PathBuf;

use wavelyne_app::grain_layers::{self, GrainLayersView};

use crate::{
    commit_planned, commit_with_panel, now_ms, parse_device, parse_track, pick_files, seam_state,
    with_session, Audio, Project,
};

/// The view as it stands now.
fn view_now(
    project: &Project,
    track: wavelyne_project::TrackId,
    device: wavelyne_project::id::DeviceId,
) -> Result<GrainLayersView, String> {
    with_session(project, |session| {
        grain_layers::view(session.project(), track, device, |id| {
            wavelyne_app::samples::shared().holds(id)
        })
    })?
}

/// ⛔⛔ **A file read for a layer onto it**, within the budget — ⛔ C7 (488.2): asked and put on
/// under ONE hold of the session (`grain_layers::put_on`: the budget, the one road's gesture,
/// the commit, the audio kept once it has landed). ▶ The budget was asked under one hold and the
/// file put on (`assign_files`) under another, so two picks racing onto two slots were each
/// asked against the layers as they stood before either landed, and both went on, a file past
/// the 1 GiB.
fn put_on(
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    track: wavelyne_project::TrackId,
    device: wavelyne_project::id::DeviceId,
    slot: u32,
    prepared: wavelyne_app::samples::Prepared,
) -> Result<(), String> {
    with_session(project, |session| {
        grain_layers::put_on(session, track, device, slot as usize, prepared, now_ms())
    })??;
    seam_state(audio, project)?;
    Ok(())
}

/// ⛔ **What the face draws of its layers.**
#[tauri::command(async)]
pub fn grain_layers_view(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<GrainLayersView, String> {
    view_now(&project, parse_track(&track)?, parse_device(&device)?)
}

/// ⛔⛔ **A FILE FOR A LAYER, FROM THE SYSTEM'S OWN DIALOG** — it takes no path. ⚠ Cancelling
/// answers the layers as they were.
#[tauri::command(async)]
pub fn grain_layers_pick(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    slot: u32,
) -> Result<GrainLayersView, String> {
    let (track, device) = (parse_track(&track)?, parse_device(&device)?);
    if let Some(file) = pick_files(&app, "Audio", &["wav", "wave"])
        .into_iter()
        .next()
    {
        let prepared = wavelyne_app::samples::prepare(&file)?;
        put_on(&audio, &project, track, device, slot, prepared)?;
    }
    view_now(&project, track, device)
}

/// ⛔⛔ **THE EXPLORER'S PREVIEWED FILE ONTO A LAYER.** ⛔ The page handed us this path, so it is
/// not trusted: read only if it lies in a folder Wavelyne was given (`Roots::knows`). Listed in
/// `tests/no_command_opens_a_path_from_the_page.rs`'s `GATED`, beside `device_sample_load`.
#[tauri::command(async)]
pub fn grain_layers_take(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    slot: u32,
    path: String,
) -> Result<GrainLayersView, String> {
    let (track, device) = (parse_track(&track)?, parse_device(&device)?);
    let Some(file) = audio
        .preview_roots
        .lock()
        .ok()
        .and_then(|roots| roots.knows(&path))
    else {
        return Err("that file is not in a folder Wavelyne was given".to_owned());
    };
    let prepared = wavelyne_app::samples::prepare(&file)?;
    put_on(&audio, &project, track, device, slot, prepared)?;
    view_now(&project, track, device)
}

/// ⛔ **A layer marked to travel inside the project, or not** — one undo step.
#[tauri::command(async)]
pub fn grain_layers_embed(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    slot: u32,
    embed: bool,
) -> Result<GrainLayersView, String> {
    let (track, device) = (parse_track(&track)?, parse_device(&device)?);
    commit_planned(&audio, &project, |session| {
        grain_layers::embed_gesture(session.project(), track, device, slot as usize, embed)
    })?;
    view_now(&project, track, device)
}

/// ⛔ **A factory preset put on** — its controls and its layers, one undo step; answers the
/// panel as it now stands, as a knob's turn does.
#[tauri::command(async)]
pub fn grain_layers_preset(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    preset: String,
) -> Result<wavelyne_app::ParamChanged, String> {
    let (track, device) = (parse_track(&track)?, parse_device(&device)?);
    commit_with_panel(&audio, &project, track, device, |session| {
        grain_layers::preset_gesture(session.project(), track, device, &preset)
    })
}

/// ⛔⛔ **A MOVED LAYER'S FILE, FOUND AGAIN** in the producer's own folders — by its name and its
/// bytes' hash — and pointed at, off the session's lock. ⚠ Answers whether it was found.
#[tauri::command(async)]
pub fn grain_layers_find(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    slot: u32,
) -> Result<(bool, GrainLayersView), String> {
    let (track, device) = (parse_track(&track)?, parse_device(&device)?);
    let roots: Vec<PathBuf> = audio
        .preview_roots
        .lock()
        .map(|roots| roots.searchable())
        .unwrap_or_default();
    // ⚠ The project read under the lock, the disk walked without it.
    let snapshot = with_session(&project, |session| session.project().clone())?;
    let found = grain_layers::find_again(&snapshot, track, device, slot as usize, &roots)?;
    let was_found = found.is_some();
    if let Some((source, path)) = found {
        let mut search = wavelyne_app::relink::Search::new();
        search.insert(source, wavelyne_app::relink::Found::Same(path));
        with_session(&project, |session| session.apply_relink(search))?;
        // ⛔ Gemini's review, B-16: the engine says what the project now says, as every other
        // grain-layer command that changes the session does; a layer found again was silent.
        seam_state(&audio, &project)?;
    }
    Ok((was_found, view_now(&project, track, device)?))
}
