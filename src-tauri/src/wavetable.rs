//! ⛔⛔ **WAVELYNE WAVETABLE'S COMMANDS** — Phase M14, TASK-674 (its face) and TASK-663 (its
//! wavetable editor). The work is `wavelyne_app::wavetable`'s; this is the seam.
//!
//! ⛔ **The page never names a path**: a scale, a picture, a sound to import come through the
//! system's own dialog, read here. ⚠ Every command that reads files, renders or builds tables is
//! `async`: a sync command runs on the window's thread.

use wavelyne_app::wavetable::editor::{self, TableEditorView};
use wavelyne_app::wavetable::live::WavetableLive;
use wavelyne_app::wavetable::patch::{self, PatchEdit, PatchView, WavetableCatalogue};
use wavelyne_app::wavetable::refusals;
use wavelyne_app::wavetable::sample::{self, SampleView, SpectrumView};
use wavelyne_app::wavetable::view::{self, CurvesView, TableView};
use wavelyne_dsp::devices::wavetable::tables::editor::{Command, ImportBy};

use crate::{
    commit_planned, now_ms, panel_now, parse_device, parse_track, pick_file, pick_files,
    seam_state, with_session, Audio, Project,
};

/// The largest scale or keyboard-map file read, bytes.
const MOST_TUNING_BYTES: u64 = 256 * 1024;
/// The largest picture read, bytes (the decoder's own bound).
const MOST_PICTURE_BYTES: u64 =
    wavelyne_dsp::devices::wavetable::spectral::image::MAX_FILE_BYTES as u64;

/// A file read whole, if it is no larger than `most` bytes.
fn read_bounded(path: &std::path::Path, most: u64) -> Result<Vec<u8>, String> {
    // ⛔ Said in the producer's language (TASK-676.2), never the system's English.
    let size = std::fs::metadata(path)
        .map_err(|_| refusals::file_unreadable())?
        .len();
    if size > most {
        return Err(refusals::file_too_large());
    }
    std::fs::read(path).map_err(|_| refusals::file_unreadable())
}

/// The patch as it stands now.
fn patch_now(
    project: &Project,
    track: wavelyne_project::TrackId,
    device: wavelyne_project::id::DeviceId,
) -> Result<PatchView, String> {
    with_session(project, |session| {
        patch::view(session.project(), track, device)
    })?
}

/// ⛔ **The synth now** — its voices and the newest one's positions, envelopes, LFOs and
/// cutoffs, read off the audio thread's copy; `None` while its face is not shown.
#[tauri::command(async)]
pub fn wavetable_live(device: String) -> Result<Option<WavetableLive>, String> {
    Ok(wavelyne_app::wavetable::live::live(parse_device(&device)?))
}

/// ⛔ **An oscillator's table as its face draws it** — up to `frames` frames of `points` points.
#[tauri::command(async)]
pub fn wavetable_table(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    oscillator: u32,
    frames: u32,
    points: u32,
) -> Result<TableView, String> {
    let (track, device) = (parse_track(&track)?, parse_device(&device)?);
    // ⚠ The project read under the lock; a file's table built without it.
    let snapshot = with_session(&project, |session| session.project().clone())?;
    view::table(
        &snapshot,
        track,
        device,
        oscillator as usize,
        frames as usize,
        points as usize,
    )
}

/// ⛔ **The synth's shapes** — envelopes, LFO cycles, filter curves — by its own code.
#[tauri::command(async)]
pub fn wavetable_curves(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<CurvesView, String> {
    let (track, device) = (parse_track(&track)?, parse_device(&device)?);
    with_session(&project, |session| {
        view::curves(session.project(), track, device)
    })?
}

/// ⛔ **The patch's own data, as the face shows it.**
#[tauri::command(async)]
pub fn wavetable_patch(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<PatchView, String> {
    patch_now(&project, parse_track(&track)?, parse_device(&device)?)
}

/// ⛔ **What the face chooses from** — sources, rack units, library instruments, formulas.
#[tauri::command(async)]
pub fn wavetable_catalogue() -> WavetableCatalogue {
    patch::catalogue().clone()
}

/// ⛔⛔ **One edit of the patch, one undo step** — a library multisample prepared first, on this
/// command's worker, so the device thread never renders one.
#[tauri::command(async)]
pub fn wavetable_edit(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    edit: PatchEdit,
) -> Result<PatchView, String> {
    let (track, device) = (parse_track(&track)?, parse_device(&device)?);
    patch::prepare(device, &edit)?;
    commit_planned(&audio, &project, |session| {
        patch::gesture(session.project(), track, device, &edit)
    })?;
    patch_now(&project, track, device)
}

/// ⛔ **A tuning from the system's dialog** — a Scala scale, and a keyboard map if one is picked
/// with it. ⚠ Cancelling answers the patch as it was.
#[tauri::command(async)]
pub fn wavetable_tuning_pick(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<PatchView, String> {
    let (track, device) = (parse_track(&track)?, parse_device(&device)?);
    let chosen = pick_files(&app, "Scala", &["scl", "kbm"]);
    let has = |extension: &str| {
        chosen.iter().find(|path| {
            path.extension()
                .is_some_and(|found| found.eq_ignore_ascii_case(extension))
        })
    };
    if let Some(scale) = has("scl") {
        let text = |path: &std::path::Path| -> Result<String, String> {
            String::from_utf8(read_bounded(path, MOST_TUNING_BYTES)?)
                .map_err(|_| refusals::not_text())
        };
        let scale = text(scale)?;
        let map = has("kbm").map(|path| text(path)).transpose()?;
        commit_planned(&audio, &project, |session| {
            patch::tuning_gesture(session.project(), track, device, &scale, map.as_deref())
        })?;
    } else if !chosen.is_empty() {
        return Err(refusals::needs_scale());
    }
    patch_now(&project, track, device)
}

/// ⛔ **A picture as the patch's spectral image**, from the system's dialog.
#[tauri::command(async)]
pub fn wavetable_image_pick(
    app: tauri::AppHandle,
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<PatchView, String> {
    let (track, device) = (parse_track(&track)?, parse_device(&device)?);
    if let Some(file) = pick_file(&app, "PNG", &["png"]) {
        // ⚠ Read and decoded off the session's lock; only the edit is planned under it.
        let image = patch::read_image(&read_bounded(&file, MOST_PICTURE_BYTES)?)?;
        commit_planned(&audio, &project, |session| {
            patch::image_gesture(session.project(), track, device, image)
        })?;
    }
    patch_now(&project, track, device)
}

/// ⛔ **The wavetable editor opened** on an oscillator's table (or the session already open).
#[tauri::command(async)]
pub fn wavetable_editor_open(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    oscillator: u32,
    frame: u32,
) -> Result<TableEditorView, String> {
    let (track, device) = (parse_track(&track)?, parse_device(&device)?);
    let snapshot = with_session(&project, |session| session.project().clone())?;
    editor::open(
        &snapshot,
        track,
        device,
        oscillator as usize,
        frame as usize,
    )
}

/// ⛔ **A command to the editor** — its view after, or the refusal's key.
#[tauri::command(async)]
pub fn wavetable_editor_apply(
    device: String,
    oscillator: u32,
    command: Command,
    frame: u32,
) -> Result<TableEditorView, String> {
    editor::apply(
        parse_device(&device)?,
        oscillator as usize,
        command,
        frame as usize,
    )
}

/// ⛔ The editor's view on another frame.
#[tauri::command(async)]
pub fn wavetable_editor_show(
    device: String,
    oscillator: u32,
    frame: u32,
) -> Result<TableEditorView, String> {
    editor::show(parse_device(&device)?, oscillator as usize, frame as usize)
}

/// ⛔ **Audio into the editor**, from the system's dialog, cut by `method`. ⚠ `None`: cancelled.
#[tauri::command(async)]
pub fn wavetable_editor_audio(
    app: tauri::AppHandle,
    device: String,
    oscillator: u32,
    method: ImportBy,
) -> Result<Option<TableEditorView>, String> {
    let device = parse_device(&device)?;
    let Some(file) = pick_file(&app, "Audio", &["wav", "wave"]) else {
        return Ok(None);
    };
    let sample = wavelyne_app::samples::sample_from_path(&file)?;
    editor::import_audio(device, oscillator as usize, &sample, method).map(Some)
}

/// ⛔ **A picture into the editor**, from the system's dialog: its rows the frames, as waveforms
/// or (`spectrum`) as harmonics. ⚠ `None`: cancelled.
#[tauri::command(async)]
pub fn wavetable_editor_image(
    app: tauri::AppHandle,
    device: String,
    oscillator: u32,
    spectrum: bool,
) -> Result<Option<TableEditorView>, String> {
    let device = parse_device(&device)?;
    let Some(file) = pick_file(&app, "PNG", &["png"]) else {
        return Ok(None);
    };
    let png = read_bounded(&file, MOST_PICTURE_BYTES)?;
    editor::import_image(device, oscillator as usize, &png, spectrum).map(Some)
}

/// ⛔⛔ **The edited table kept** — written, put on the oscillator's table slot and chosen, its
/// recipe in the patch: one undo step. Answers the panel, as a knob's turn does.
#[tauri::command(async)]
pub fn wavetable_editor_save(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    oscillator: u32,
    name: String,
) -> Result<wavelyne_app::ParamChanged, String> {
    let (track, device) = (parse_track(&track)?, parse_device(&device)?);
    let (path, recipe) = editor::export(device, oscillator as usize, &name)?;
    let prepared = wavelyne_app::samples::prepare(&path)?;
    let (id, sample) = prepared.kept();
    // ⚠ Its audio kept under the same hold as the commit, once the gesture has landed (S4-3), as
    // every slot's file is: no plan between the two finds the slot cold.
    with_session(&project, |session| {
        let gesture = editor::save_gesture(
            session.project(),
            track,
            device,
            oscillator as usize,
            prepared,
            recipe,
        )?;
        session
            .commit(gesture, now_ms())
            .map_err(|error| error.to_string())?;
        wavelyne_app::samples::remember(id, sample);
        Ok::<(), String>(())
    })??;
    let seam = seam_state(&audio, &project)?;
    let panel = panel_now(&audio, &project, track, device)?;
    Ok(wavelyne_app::ParamChanged { seam, panel })
}

/// ⛔ **An oscillator's sample as its waveform** — what its Sample and Granular kinds play, its
/// edits applied, `columns` wide (TASK-674).
#[tauri::command(async)]
pub fn wavetable_sample(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    oscillator: u32,
    columns: u32,
) -> Result<SampleView, String> {
    let (track, device) = (parse_track(&track)?, parse_device(&device)?);
    let snapshot = with_session(&project, |session| session.project().clone())?;
    sample::sample_view(
        &snapshot,
        track,
        device,
        oscillator as usize,
        columns as usize,
    )
}

/// ⛔ **Slices found in an oscillator's sample** by the device's own onset finder — the face
/// lays them on with one edit (`setSlices`).
#[tauri::command(async)]
pub fn wavetable_detect_slices(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    oscillator: u32,
    threshold: f64,
    gap: f64,
) -> Result<Vec<f32>, String> {
    let (track, device) = (parse_track(&track)?, parse_device(&device)?);
    let snapshot = with_session(&project, |session| session.project().clone())?;
    sample::detect_slices(
        &snapshot,
        track,
        device,
        oscillator as usize,
        threshold,
        gap,
    )
}

/// ⛔ **What a Spectral oscillator resynthesises, measured under its drawn mask.**
#[tauri::command(async)]
pub fn wavetable_spectrum(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    oscillator: u32,
) -> Result<SpectrumView, String> {
    let (track, device) = (parse_track(&track)?, parse_device(&device)?);
    let snapshot = with_session(&project, |session| session.project().clone())?;
    sample::spectrum(&snapshot, track, device, oscillator as usize)
}

/// ⛔⛔ **A project's library multisamples, made as it opens** (TASK-674): what its synths ask of
/// the library read under the session's lock (cheap), rendered OUTSIDE it, before the plan the
/// open causes is built — so that plan finds every one made, and no lock is held (the mixer's,
/// which the audio device's thread takes too) while an instrument renders.
pub(crate) fn prepare_opened(project: &Project) {
    if let Ok(found) = with_session(project, |session| patch::instruments_of(session.project())) {
        patch::prepare_instruments(found);
    }
}

/// ⛔ The editor let go, its undo with it.
#[tauri::command(async)]
pub fn wavetable_editor_close(device: String, oscillator: u32) -> Result<(), String> {
    editor::close(parse_device(&device)?, oscillator as usize);
    Ok(())
}
