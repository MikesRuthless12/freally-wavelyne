//! ⛔⛔ **AN OLD PROJECT'S LANES ON A WIDENED CONTROL, READ ACROSS ONCE** — the owner's answer of
//! 2026-11-14 (TASK-620's second table): *"Widen, migrate the lanes: an old project's values and
//! automation lanes rewritten on load so it sounds as it did, proved by a test"*.
//!
//! ▶ A stock device's control VALUES are saved in their own units and load exactly. A lane on one
//! is a fraction of the control's travel ([`crate::automation`]), so when the control's range
//! grows the same fraction asks for another value. [`Project::migrate_lanes`] rewrites every such
//! lane so it asks for what it always did — with the map handed in, because the ranges are
//! `wavelyne_dsp::widened`'s and this crate depends on nothing internal.
//!
//! ## ⛔ Everywhere a project keeps a lane
//!
//! - **Every track's lanes** — their points, and their Kata stamps.
//! - **The operation log.** ⚠ Undo is per author and the author is stable across launches, so
//!   `Ctrl+Z` straight after an open reverses an operation from the session that saved the file —
//!   writing back its `before`, a whole lane or a whole track with its lanes, in the OLD travel.
//!   Every logged lane is read across too, so undo, redo, a rewind and a room's joiner all see one
//!   set of ranges. ⚠ Only the values: never which operations there are, their ids, their stamps
//!   or their order — the journal's recovery and a room's last-writer-wins read those.
//!
//! ⚠ Nothing else holds a fraction of a stock control: patterns carry no automation, a template
//! and a chain preset carry devices and no lanes, and a device's `params` and a recipe line are in
//! the control's own units.
//!
//! ## ⛔ A Kata is never touched
//!
//! A Kata is a shape one or many lanes are stamped with, by reference (§ F-12) — rewriting its
//! points for one lane would bend it for every other. So a stamp on a migrated lane is carried
//! across by its OWN numbers: the map is affine (`wavelyne_dsp::widened`'s
//! `every_row_is_an_affine_map_of_travel`), `t ↦ bottom + slope·t`, and a stamp renders
//! `offset + shape·amount + wander`, so `offset ↦ bottom + slope·offset`, `amount ↦ slope·amount`
//! and `variance ↦ slope·variance` render the old value exactly. ⚠ And where an old stamp ran into
//! the top or the bottom of the old travel and held there, its
//! [`reach`](field@crate::kata::Stamp::reach) holds it at the same place in the new one.

use std::collections::BTreeMap;

use super::Project;
use crate::automation::{AutomationLane, AutomationTarget};
use crate::id::DeviceId;
use crate::op::Value;
use crate::track::{DeviceChain, DeviceKind};

/// ⛔ **What one [`Project::migrate_lanes`] read across.**
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LanesRead {
    /// The project's own lanes that moved.
    pub lanes: usize,
    /// The lanes inside its operation log that moved.
    pub logged: usize,
}

impl Project {
    /// ⛔⛔ **Brings every lane on a stock control whose travel changed since
    /// [`Self::lane_ranges`] to the table version `to`, and records `to`** — so it happens once.
    ///
    /// `remap(type_id, parameter, from, travel)` answers a lane's `travel` on control `parameter`
    /// of stock device `type_id`, written at table version `from`, as the same value's fraction of
    /// the travel at `to` — or `None` for a control nothing moved, whose lanes are left exactly as
    /// they are (`wavelyne_dsp::widened::remap`). ⚠ It must be an affine map of travel: a stamp
    /// is carried across by its ends alone (see the module header).
    ///
    /// ⚠ A project already at `to` or past it — written by this build, or by a newer one — is not
    /// touched. A lane on a hosted plugin, or on a device no longer anywhere in the project or its
    /// log, is not either: there is no stock control to read it against.
    pub fn migrate_lanes(
        &mut self,
        to: u32,
        remap: impl Fn(&str, u32, u32, f64) -> Option<f64>,
    ) -> LanesRead {
        let from = self.lane_ranges;
        if from >= to {
            return LanesRead::default();
        }
        // ⛔ Which stock device each id is — the chains the project has, and every chain its log
        // ever held, so a logged lane on a device since removed is read against its own controls.
        let mut kinds = BTreeMap::new();
        note_chain(&mut kinds, &self.master_chain);
        for track in self.tracks.values() {
            note_chain(&mut kinds, &track.chain);
        }
        for operation in self.log.operations() {
            for edit in &operation.edits {
                for value in [&edit.before, &edit.after] {
                    match value {
                        Value::Track(track) => note_chain(&mut kinds, &track.chain),
                        Value::Chain(chain) => note_chain(&mut kinds, chain),
                        _ => {}
                    }
                }
            }
        }

        let read = |lane: &mut AutomationLane| usize::from(read_across(lane, &kinds, from, &remap));
        let mut moved = LanesRead::default();
        for track in self.tracks.values_mut() {
            moved.lanes += track.automation.iter_mut().map(read).sum::<usize>();
        }
        for operation in self.log.operations_mut() {
            for edit in &mut operation.edits {
                for value in [&mut edit.before, &mut edit.after] {
                    moved.logged += match value {
                        Value::Track(track) => track.automation.iter_mut().map(read).sum::<usize>(),
                        Value::Automation(lane) => read(lane.as_mut()),
                        _ => 0,
                    };
                }
            }
        }
        self.lane_ranges = to;
        moved
    }
}

/// Every stock device of `chain`, by id.
fn note_chain(kinds: &mut BTreeMap<DeviceId, String>, chain: &DeviceChain) {
    for device in &chain.devices {
        if let DeviceKind::Stock { type_id } = &device.kind {
            kinds.entry(device.id).or_insert_with(|| type_id.clone());
        }
    }
}

/// ⛔ **One lane read across**, its points by the map itself and its stamps by the map's two
/// ends. Answers whether it moved.
fn read_across(
    lane: &mut AutomationLane,
    kinds: &BTreeMap<DeviceId, String>,
    from: u32,
    remap: &impl Fn(&str, u32, u32, f64) -> Option<f64>,
) -> bool {
    let AutomationTarget::Device { device, parameter } = lane.target else {
        return false;
    };
    let Some(type_id) = kinds.get(&device) else {
        return false;
    };
    let across = |travel: f64| remap(type_id, parameter, from, travel);
    // ⚠ Asked at its ends first: `None` is a control nothing moved, and the lane stays as it is.
    let (Some(bottom), Some(top)) = (across(0.0), across(1.0)) else {
        return false;
    };
    #[allow(clippy::cast_possible_truncation)]
    let narrow = |value: f64| value.clamp(0.0, 1.0) as f32;
    for point in &mut lane.points {
        if let Some(value) = across(f64::from(point.value)) {
            point.value = narrow(value);
        }
    }
    let slope = top - bottom;
    for stamp in &mut lane.stamps {
        let (low, high) = stamp.reach();
        stamp.amount = narrow(f64::from(stamp.amount) * slope);
        stamp.offset = narrow(slope.mul_add(f64::from(stamp.offset), bottom));
        stamp.variance = narrow(f64::from(stamp.variance) * slope);
        stamp.reach = Some((
            narrow(slope.mul_add(f64::from(low), bottom)),
            narrow(slope.mul_add(f64::from(high), bottom)),
        ));
    }
    true
}
