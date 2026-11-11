//! ⛔⛔ **WAVELYNE CHORD TRIGGER'S AND WAVELYNE GLIDE'S COMMANDS** — Phase M8 (TASK-448,
//! TASK-449): the chord trigger's pads and library, the glide's lane, and the MIDI switches its
//! scan reads. The work is `wavelyne_app::chordglide`'s and `wavelyne_app::scanswitch`'s; this
//! is the seam.
//!
//! ⚠ Each edit is one undo step, synced in a room like any edit, and comes back with the panel —
//! one round trip, as a knob's. ⛔ **A pad is never played here**: the face plays its key through
//! `note_play`, the on-screen keyboard's own door.

use crate::{commit_over, device_now, parse_device, parse_track, Audio, Project};

use wavelyne_app::chordglide::{
    BlockPlan, ChordLibrary, ChordTriggerView, GlideLane, NoteFaceAnswer, NoteFaceMoved,
};

/// ⛔ **A plan built on a block, committed under ONE hold of the session** ([`commit_over`]),
/// and the panel back — or the quiet "moved".
fn commit_block(
    audio: &tauri::State<'_, Audio>,
    project: &tauri::State<'_, Project>,
    track: &str,
    device: &str,
    plan: impl FnOnce(
        &wavelyne_project::track::Track,
        wavelyne_project::id::DeviceId,
    ) -> Result<BlockPlan, String>,
) -> Result<NoteFaceAnswer, String> {
    let track_id = parse_track(track)?;
    let device_id = parse_device(device)?;
    let written = commit_over(audio, project, track_id, device_id, |found| {
        Ok(match plan(found, device_id)? {
            BlockPlan::Edit(gesture) => Some(gesture),
            BlockPlan::Moved => None,
        })
    })?;
    Ok(match written {
        Some(changed) => NoteFaceAnswer::Written(Box::new(changed)),
        None => NoteFaceAnswer::Moved(NoteFaceMoved::NOW),
    })
}

/// ⛔ **A Chord Trigger's face**: its library, its chord pads (each with its key) and its control
/// pads — `None` for a device that is not one.
#[tauri::command(async)]
pub fn chord_trigger_view(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<ChordTriggerView>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    Ok(device_now(&project, track_id, device_id)?
        .as_ref()
        .and_then(wavelyne_app::chordglide::view_of))
}

/// ⛔⛔ **A Chord Trigger's library, saved whole — one undo step**, and only over the library it
/// was built on (`based_on`).
#[tauri::command(async)]
pub fn chord_trigger_library_set(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    based_on: ChordLibrary,
    library: ChordLibrary,
) -> Result<NoteFaceAnswer, String> {
    commit_block(&audio, &project, &track, &device, |found, id| {
        wavelyne_app::chordglide::set_library_over(found, id, &based_on, &library)
    })
}

/// ⛔ **A Glide's lane, as it plays it** — `None` for a device that is not one.
#[tauri::command(async)]
pub fn glide_lane_get(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<Option<GlideLane>, String> {
    let track_id = parse_track(&track)?;
    let device_id = parse_device(&device)?;
    Ok(device_now(&project, track_id, device_id)?
        .as_ref()
        .and_then(wavelyne_app::chordglide::lane_of))
}

/// ⛔⛔ **A Glide's lane, replaced whole — one undo step**, and only over the lane it was built on.
#[tauri::command(async)]
pub fn glide_lane_set(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    based_on: GlideLane,
    lane: GlideLane,
) -> Result<NoteFaceAnswer, String> {
    commit_block(&audio, &project, &track, &device, |found, id| {
        wavelyne_app::chordglide::set_lane_over(found, id, &based_on, &lane)
    })
}

/// ⛔ **The scan's MIDI switches, as the port left them**, and the last pressed (for Learn).
/// ⚠ Atomics read, nothing locked: `async` only so a poll never waits on the UI thread.
#[tauri::command(async)]
pub fn scan_switches(
    switches: Vec<wavelyne_app::scanswitch::MidiSwitch>,
) -> wavelyne_app::scanswitch::SwitchReading {
    // ⚠ The face asks for its two at most; a longer list is cut, never read whole.
    let asked = &switches[..switches.len().min(4)];
    wavelyne_app::scanswitch::SWITCHES.read(asked)
}
