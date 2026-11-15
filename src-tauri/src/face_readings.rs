//! ⛔⛔ **A SHOWN DEVICE'S OWN READINGS** — TASK-635 (Phase M12's faces): the seam to
//! `wavelyne_app::facereadings`. Any device's face asks for them while it is on screen —
//! Wavelyne Multiband's gain in each band, Wavelyne Gate's detector and whether it is open,
//! Wavelyne De-Esser's detection level, Wavelyne Transient Shaper's guard.

use crate::parse_device;

/// ⛔ **`device`'s own readings now**, in its own order — `None` while its face is not shown or
/// before it has played a block.
#[tauri::command(async)]
pub fn device_readings(device: String) -> Result<Option<Vec<f32>>, String> {
    let device_id = parse_device(&device)?;
    Ok(wavelyne_app::facereadings::readings(device_id))
}
