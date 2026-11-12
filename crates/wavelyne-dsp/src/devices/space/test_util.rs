//! Test helpers shared by more than one file's tests in `space`.

use crate::device::StockDevice;
use crate::registry;
use crate::testing::GATE_RATE;

/// One of the two, prepared at the gate rate.
pub(super) fn device(type_id: &str) -> Box<dyn StockDevice> {
    registry::build(type_id, GATE_RATE, 512).expect("built")
}

/// ⛔ **How much silence a burst waits before it starts.**
///
/// ▶ **Every dry/wet control in this crate is smoothed**, so a device set to
/// 100 % wet takes a few blocks to get there — and for those blocks its
/// output is mostly the DRY input. A measurement that started at sample zero
/// read that ramp: `Wavelyne Room`'s "first reflection" arrived at sample 3 in a
/// 40-metre room and a 3-metre one alike, because what it found was the
/// input leaking through the smoother.
pub(super) const SETTLE: usize = 4_096;
