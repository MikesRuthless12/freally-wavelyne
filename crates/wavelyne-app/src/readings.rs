//! ⛔⛔ **A SHOWN DEVICE'S OWN READINGS, FOR ANY FACE** (TASK-654).
//!
//! `StockDevice::readings` hands up to [`READINGS`] numbers whose meaning the device's face knows
//! (Wavelyne Tape's levels, how hard its circuits and its tape are hit, the reels; Wavelyne
//! Clipper's drive and change meters; Wavelyne Phaser's and Wavelyne Filter's sweep). The audio
//! thread copies them after each block of a device whose face is on screen
//! (`wavelyne_audio::faces`). This reads them as they stand — the same eight for every device,
//! so one command serves every face; ⚠ each face decodes its own device's.
//!
//! ⚠ **Only while the face is shown** (the bank keeps a device's sound and readings only then),
//! and only once it has played a block: before either, `None`, and a face draws nothing.

use wavelyne_audio::faces::FaceBank;
use wavelyne_audio::rack::DeviceKey;
use wavelyne_dsp::device::READINGS;
use wavelyne_project::id::DeviceId;

/// ⛔ **`device`'s readings from its last block** — `None` while its face is not shown or before
/// it has played one, and for a device that hands none.
#[must_use]
pub fn view(device: DeviceId) -> Option<[f32; READINGS]> {
    FaceBank::global()
        .face(DeviceKey::Device(device.to_bytes()))?
        .readings()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ A device nobody shows has no readings — never zeros a face would draw as a level.
    #[test]
    fn a_device_nobody_shows_reads_nothing() {
        assert_eq!(view(DeviceId::new()), None);
    }
}
