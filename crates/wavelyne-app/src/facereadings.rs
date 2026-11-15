//! ⛔⛔ **A SHOWN DEVICE'S OWN READINGS, FOR ITS FACE** — TASK-635 (Phase M12's faces).
//!
//! The live faces' byte stream (`wavelyne_audio::faceview`) carries what every face needs — the
//! levels in and out, the gain taken off, the spectrum, the stereo field. What one device alone
//! knows is its own [`StockDevice::readings`](wavelyne_dsp::device::StockDevice::readings): up to
//! eight numbers whose meaning its face knows (Wavelyne Multiband's gain in each band, Wavelyne
//! Gate's detector level and whether it is open, Wavelyne De-Esser's detection level, Wavelyne
//! Transient Shaper's guard). The audio thread copies them after each block of a SHOWN device
//! (`rack.rs`), exactly as it does Wavelyne Sub's (`subview`); this reads them for any device.
//!
//! ⚠ `None` while the device's face is not shown (the bank holds nothing for it) and before it
//! has played a block: a face draws nothing then, never a resting picture.

use wavelyne_audio::faces::FaceBank;
use wavelyne_audio::rack::DeviceKey;
use wavelyne_project::id::DeviceId;

/// ⛔ **`device`'s readings in `bank`**, in its own order — `None` while it is not shown, or has
/// not played a block since it was.
#[must_use]
pub fn readings_in(bank: &FaceBank, device: DeviceId) -> Option<Vec<f32>> {
    let face = bank.face(DeviceKey::Device(device.to_bytes()))?;
    face.readings().map(|values| values.to_vec())
}

/// ⛔ **`device`'s readings now**, from the engine's own bank — see [`readings_in`].
#[must_use]
pub fn readings(device: DeviceId) -> Option<Vec<f32>> {
    readings_in(FaceBank::global(), device)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(n: u8) -> DeviceId {
        DeviceId::from_bytes([n; 16])
    }

    /// ⛔ A device nobody shows has no readings, and one shown that has not played a block has
    /// none yet: a face draws nothing until the engine has measured something.
    #[test]
    fn nothing_is_read_before_the_device_is_shown_and_has_played() {
        let bank = FaceBank::new();
        assert_eq!(readings_in(&bank, device(7)), None, "never shown");
        bank.show(&[DeviceKey::Device(device(7).to_bytes())]);
        assert!(bank.face(DeviceKey::Device(device(7).to_bytes())).is_some());
        assert_eq!(readings_in(&bank, device(7)), None, "shown, no block yet");
        assert_eq!(readings_in(&bank, device(8)), None, "another device");
    }
}
