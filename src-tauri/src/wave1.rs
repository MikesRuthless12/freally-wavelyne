//! ⛔⛔ **DEVICE WAVE 1'S COMMANDS** — Phase M8: the explorer's Kick and Bass Match (TASK-444)
//! and Wavelyne Groove's library, its custom feel and its print (TASK-447). The work is
//! `wavelyne_app::kickbass`'s and `wavelyne_app::groove`'s; this is the seam.
//!
//! ⛔ **The page never names a path it was not given.** Every file a command reads is checked
//! through the explorer's `Roots::knows` first — a folder the producer picked in a native
//! dialog — exactly as `preview_file` checks its one.
//!
//! ⚠ **Every command that reads files or decodes is `async`** (see `finalcheck.rs`'s note): a
//! sync command runs on the thread that draws the window.

use std::path::PathBuf;
use std::sync::Arc;

use crate::{
    commit_planned, commit_with_panel, land_preview, parse_clip, parse_device, parse_track,
    session_rate, track_in, with_session, Audio, Project, AUDITIONS,
};

/// A path from the page, if Wavelyne already has a record of it.
fn known(audio: &Audio, path: &str) -> Option<PathBuf> {
    audio
        .preview_roots
        .lock()
        .ok()
        .and_then(|roots| roots.knows(path))
}

/// ⛔⛔ **A kick against the basses beside it** — ranked on a pool, never the window's thread.
/// ⚠ A bass the explorer does not know is left out; the kick must be known.
#[tauri::command(async)]
pub fn kick_bass_match(
    audio: tauri::State<'_, Audio>,
    kick: String,
    basses: Vec<String>,
) -> Result<wavelyne_app::kickbass::KickBassMatch, String> {
    let kick = known(&audio, &kick)
        .ok_or_else(|| "that kick is not in a folder Wavelyne knows".to_owned())?;
    let basses: Vec<PathBuf> = basses
        .iter()
        .take(wavelyne_app::kickbass::MAX_BASSES)
        .filter_map(|path| known(&audio, path))
        .filter(|path| *path != kick)
        .collect();
    Ok(wavelyne_app::kickbass::rank_files(
        &kick,
        &basses,
        wavelyne_app::kickbass::half_the_machine(),
    ))
}

/// ⛔ **A pair, auditioned** through the explorer's own player — a bar of the kick, retuned by
/// `cents`, over the bass's note.
#[tauri::command(async)]
pub fn kick_bass_audition(
    audio: tauri::State<'_, Audio>,
    kick: String,
    bass: String,
    cents: f64,
) -> wavelyne_app::auditions::Sounded {
    let ticket = AUDITIONS.claim();
    let (Some(kick), Some(bass)) = (known(&audio, &kick), known(&audio, &bass)) else {
        return wavelyne_app::auditions::Sounded::Heard(false);
    };
    let rate = session_rate(&audio);
    match wavelyne_app::kickbass::audition(&kick, &bass, cents, 120.0, rate) {
        Ok(samples) => land_preview(&audio, ticket, Arc::from(samples), f64::from(rate)).into(),
        Err(_) => wavelyne_app::auditions::Sounded::Heard(false),
    }
}

/// ⛔ **Wavelyne Groove's library** — the forty, then the producer's own.
#[tauri::command(async)]
pub fn groove_library() -> Vec<wavelyne_app::groove::GrooveFeelEntry> {
    wavelyne_app::groove::library()
}

/// ⛔ **One feel's file**, by id — what the face's step grid reads.
#[tauri::command(async)]
pub fn groove_feel(id: String) -> Result<String, String> {
    wavelyne_app::groove::read(&id)
}

/// ⛔⛔ **A feel from the library, put on a device — ONE undo step**, synced in a room like any
/// edit: its text into the device's Custom and the feel control (`param`: Feel A on Groove, the
/// kit's Feel on Groove Kit) turned to `value` (Custom) in the same operation
/// (`wavelyne_app::groove::load_feel`). ⚠ Refused whole when the feel does not read.
#[tauri::command(async)]
pub fn groove_set_custom(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    text: String,
    param: usize,
    value: f64,
) -> Result<wavelyne_app::ParamChanged, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    commit_with_panel(&audio, &project, track_id, device_id, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_app::groove::load_feel(found, device_id, &text, param, value)
    })
}

/// ⛔ **What a track's Groove plays now, saved to the library as the producer's own feel.**
#[tauri::command(async)]
pub fn groove_save_current(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    name: String,
) -> Result<wavelyne_app::groove::GrooveFeelEntry, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    with_session(&project, |session| {
        wavelyne_app::groove::save_current(session.project(), track_id, device_id, &name)
    })?
}

/// ⛔⛔ **A drum clip printed in its track's feel** — a new MIDI clip right after it.
#[tauri::command(async)]
pub fn groove_print(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    clip: String,
    device: String,
) -> Result<wavelyne_app::SeamState, String> {
    let clip_id = parse_clip(&clip)?;
    let device_id = parse_device(&device)?;
    commit_planned(&audio, &project, |session| {
        wavelyne_app::groove::print_clip(session.project(), clip_id, device_id)
    })
}
