//! Test helpers shared by more than one file's tests in `dynamics`.

use crate::device::StockDevice;
use crate::level;
use crate::testing::{render, sine, GATE_RATE};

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
