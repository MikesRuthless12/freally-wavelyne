//! ⛔⛔ **THE FLAGSHIP FACES' COMMANDS** — Phase M12, TASK-635: Wavelyne EQ's analyser, movement,
//! instance list, collisions, sketch, match, grab, resonances and a band placed by hand; Wavelyne
//! Compressor's curves and readings; Wavelyne Bus Compressor's and Wavelyne Limiter's readings;
//! Wavelyne Resonance's analyser, readings and sensitivity curve. The work is
//! `wavelyne_app::flagview`'s; this is the seam. ⚠ The live views read the face bank, never the
//! session, so a face polling at frame rate takes no lock the editor needs.

use crate::{commit_with_panel, parse_device, parse_track, track_in, with_session, Audio, Project};

/// ⛔ **Wavelyne EQ's face, now** — `None` while it is not shown. `other` is the instance its
/// collisions are drawn against (shown by the face too), or none.
#[tauri::command(async)]
pub fn eq_view(
    device: String,
    other: Option<String>,
) -> Result<Option<wavelyne_app::flagview::EqView>, String> {
    let device_id = parse_device(&device)?;
    let other_id = other.as_deref().map(parse_device).transpose()?;
    Ok(wavelyne_app::flagview::eq_view(device_id, other_id))
}

/// ⛔ **Every Wavelyne EQ in the project**, each drawn from its stored controls.
#[tauri::command(async)]
pub fn eq_instances(
    project: tauri::State<'_, Project>,
) -> Result<Vec<wavelyne_app::flagview::EqInstance>, String> {
    with_session(&project, |session| {
        wavelyne_app::flagview::eq_instances(session.project())
    })
}

/// ⛔ **A band placed by hand** on the curve, in the first free band: one undo step.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn eq_add_band(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    shape: usize,
    freq_hz: f64,
    gain_db: f64,
    q: f64,
) -> Result<wavelyne_app::ParamChanged, String> {
    let (track_id, device_id) = (parse_track(&track)?, parse_device(&device)?);
    commit_with_panel(&audio, &project, track_id, device_id, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_app::flagview::eq_add_band(found, device_id, shape, freq_hz, gain_db, q)
    })
}

/// ⛔ **Sketch**: the drawn curve, `[hz, dB]` rising, fitted with bands — one undo step.
#[tauri::command(async)]
pub fn eq_sketch(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    drawn: Vec<(f64, f64)>,
) -> Result<wavelyne_app::ParamChanged, String> {
    let (track_id, device_id) = (parse_track(&track)?, parse_device(&device)?);
    commit_with_panel(&audio, &project, track_id, device_id, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_app::flagview::eq_sketch(found, device_id, &drawn)
    })
}

/// ⛔ **Match** this EQ to `reference` (another instance, shown by the face) — one undo step.
#[tauri::command(async)]
pub fn eq_match(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    reference: String,
    detail: f64,
) -> Result<wavelyne_app::ParamChanged, String> {
    let (track_id, device_id) = (parse_track(&track)?, parse_device(&device)?);
    let reference_id = parse_device(&reference)?;
    commit_with_panel(&audio, &project, track_id, device_id, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_app::flagview::eq_match(found, device_id, reference_id, detail)
    })
}

/// ⛔ **Grab** the peak nearest `hz` in what the EQ hears — one undo step.
#[tauri::command(async)]
pub fn eq_grab(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    hz: f64,
) -> Result<wavelyne_app::ParamChanged, String> {
    let (track_id, device_id) = (parse_track(&track)?, parse_device(&device)?);
    commit_with_panel(&audio, &project, track_id, device_id, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_app::flagview::eq_grab(found, device_id, hz)
    })
}

/// ⛔ **Resonances** found in what the EQ hears and cut — one undo step.
#[tauri::command(async)]
pub fn eq_resonances(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    prominence_db: f64,
    amount: f64,
) -> Result<wavelyne_app::ParamChanged, String> {
    let (track_id, device_id) = (parse_track(&track)?, parse_device(&device)?);
    commit_with_panel(&audio, &project, track_id, device_id, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_app::flagview::eq_resonances(found, device_id, prominence_db, amount)
    })
}

/// ⛔ **Wavelyne Compressor's face** for its controls `values` (the panel's).
#[tauri::command(async)]
pub fn compressor_view(
    device: String,
    values: Vec<f64>,
) -> Result<wavelyne_app::flagview::CompressorView, String> {
    let device_id = parse_device(&device)?;
    Ok(wavelyne_app::flagview::compressor_view(device_id, &values))
}

/// ⛔ **Wavelyne Bus Compressor's readings**, or `None`.
#[tauri::command(async)]
pub fn bus_compressor_view(
    device: String,
) -> Result<Option<wavelyne_app::flagview::BusCompressorReadings>, String> {
    let device_id = parse_device(&device)?;
    Ok(wavelyne_app::flagview::bus_compressor_view(device_id))
}

/// ⛔ **Wavelyne Limiter's readings and its bands' reduction**, or `None`.
#[tauri::command(async)]
pub fn limiter_view(
    device: String,
) -> Result<Option<wavelyne_app::flagview::LimiterView>, String> {
    let device_id = parse_device(&device)?;
    Ok(wavelyne_app::flagview::limiter_view(device_id))
}

/// ⛔ **Wavelyne Resonance's face, now**, or `None`.
#[tauri::command(async)]
pub fn resonance_view(
    device: String,
) -> Result<Option<wavelyne_app::flagview::ResonanceView>, String> {
    let device_id = parse_device(&device)?;
    Ok(wavelyne_app::flagview::resonance_view(device_id))
}

/// ⛔ **The sensitivity curve this Resonance holds.**
#[tauri::command(async)]
pub fn resonance_curve(
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
) -> Result<wavelyne_app::flagview::Sensitivity, String> {
    let (track_id, device_id) = (parse_track(&track)?, parse_device(&device)?);
    with_session(&project, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_app::flagview::resonance_curve(found, device_id)
    })?
}

/// ⛔ **The curve `nodes` draw**, unwritten — a node being dragged.
#[tauri::command(async)]
pub fn resonance_preview(
    nodes: Vec<wavelyne_app::flagview::SensitivityNode>,
) -> Result<wavelyne_app::flagview::Sensitivity, String> {
    wavelyne_app::flagview::resonance_preview(&nodes)
}

/// ⛔⛔ **The sensitivity curve written** — one undo step. The face sends it at the END of a
/// gesture.
#[tauri::command(async)]
pub fn resonance_set_curve(
    audio: tauri::State<'_, Audio>,
    project: tauri::State<'_, Project>,
    track: String,
    device: String,
    nodes: Vec<wavelyne_app::flagview::SensitivityNode>,
) -> Result<wavelyne_app::ParamChanged, String> {
    let (track_id, device_id) = (parse_track(&track)?, parse_device(&device)?);
    commit_with_panel(&audio, &project, track_id, device_id, |session| {
        let found = track_in(session.project(), track_id)?;
        wavelyne_app::flagview::resonance_set_curve(found, device_id, &nodes)
    })
}
