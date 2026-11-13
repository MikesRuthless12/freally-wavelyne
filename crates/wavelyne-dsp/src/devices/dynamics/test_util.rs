//! Test helpers shared by more than one file's tests in `dynamics`.

use crate::device::StockDevice;
use crate::level;
use crate::testing::{render, sine, GATE_RATE};

/// ⛔ **The planted decaying tone** (TASK-627's Verify, both gates): from −10 dBFS down 40 dB
/// over four seconds, with a ±3 dB wobble at 4 Hz — the ragged edge of a real decay, which is
/// what a gate chatters on.
pub(crate) fn decaying_tone() -> Vec<f64> {
    let frames = 192_000;
    (0..frames)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let t = n as f64 / GATE_RATE;
            let db = 3.0f64.mul_add((core::f64::consts::TAU * 4.0 * t).sin(), -10.0 - 10.0 * t);
            level::from_db(db) * (core::f64::consts::TAU * 220.0 * t).sin()
        })
        .collect()
}

/// The steady gain `device` applies to a 1 kHz tone at `level_db`, in
/// decibels, once it has settled.
pub(super) fn steady_gain_db(device: &mut dyn StockDevice, level_db: f64) -> f64 {
    let amplitude = level::from_db(level_db);
    let input = sine(1_000.0, amplitude, 48_000, GATE_RATE);
    let output = render(device, &input, 480);
    let settled_in = crate::testing::magnitude_at(&input[24_000..], 1_000.0, GATE_RATE);
    let settled_out = crate::testing::magnitude_at(&output[24_000..], 1_000.0, GATE_RATE);
    level::to_db(settled_out / settled_in)
}
