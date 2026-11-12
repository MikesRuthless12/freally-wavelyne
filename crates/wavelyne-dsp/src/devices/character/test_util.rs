//! Test helpers shared by more than one file's tests in `character`.

use crate::device::StockDevice;
use crate::registry;
use crate::testing::GATE_RATE;

/// One of the four, prepared at the gate rate.
pub(super) fn device(type_id: &str) -> Box<dyn StockDevice> {
    registry::build(type_id, GATE_RATE, 512).expect("built")
}
