//! ⛔ **Where a stock device actually runs** — the half of Phase 7 that makes
//! the other half audible.
//!
//! ▶ **This module exists because of what this project keeps finding.** Four
//! times in three phases a whole mechanism has been correct with nothing
//! assembling it: `pdc.rs` did the arithmetic and no `Delay` node was ever
//! built; the mixer edited a project nothing committed; four features had no
//! control. `ronin-dsp` could have been the fifth — seventy-five devices, a
//! registry, a gate suite, and not one sample of audio going through any of
//! them in the shipped application.
//!
//! ⛔ **So the rack is built by the same call that builds the render plan**, it
//! lives in the plan, and `Mixer::to_graph` is the only thing that fills it.
//! `tests/one_door_to_a_stock_device.rs` asserts that.
//!
//! ## ⚠ `f32` outside, `f64` inside, and one conversion per block
//!
//! The graph's buffers are `f32` — that is what a device driver hands over and
//! what the scratch is sized for. Every device in `ronin-dsp` runs in `f64`,
//! because a resonant filter's integrator state does not survive single
//! precision. So a block is widened on the way in and narrowed on the way out,
//! into a buffer allocated at build. ⛔ Doing it any other way means either an
//! allocation per block or a filter that drifts.

use core::fmt;

use ronin_dsp::device::{Block, Context, StockDevice};

/// ⛔ **The stock devices this plan runs**, indexed by
/// [`crate::graph::NodeKind::Device`]'s slot.
///
/// ⚠ **Owned by the plan, not shared.** A device holds filter state, delay
/// lines and envelopes, and two threads cannot both have `&mut` to that. The
/// plan is *handed over* rather than shared — see [`crate::schedule`] — so the
/// audio thread genuinely owns it while it renders.
///
/// ⛔ **A rebuild therefore resets a device's state**, exactly as it already
/// resets the PDC delay lines beside it. That is the existing design's
/// behaviour and not a new decision; carrying live devices across a rebuild is
/// the same problem as carrying live delay lines and wants solving once, for
/// both, rather than twice.
#[derive(Default)]
pub struct DeviceRack {
    /// One per `Device` node, in slot order.
    devices: Vec<Box<dyn StockDevice>>,
}

impl fmt::Debug for DeviceRack {
    /// ⚠ A `dyn StockDevice` is not `Debug` and should not be: a device's
    /// state is megabytes of delay line. What a reader wants is which devices
    /// are in the rack, in order.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_list()
            .entries(self.devices.iter().map(|device| device.spec().type_id))
            .finish()
    }
}

impl DeviceRack {
    /// An empty rack.
    #[must_use]
    pub fn new() -> Self {
        Self {
            devices: Vec::new(),
        }
    }

    /// How many devices it holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.devices.len()
    }

    /// Whether it holds none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.devices.is_empty()
    }

    /// The `type_id` in each slot, in order. ⚠ For a gate, not for the audio
    /// thread.
    #[must_use]
    pub fn type_ids(&self) -> Vec<&'static str> {
        self.devices
            .iter()
            .map(|device| device.spec().type_id)
            .collect()
    }

    /// ⛔ **Add a device and answer its slot.** Off the audio thread.
    pub fn push(&mut self, device: Box<dyn StockDevice>) -> u32 {
        let slot = u32::try_from(self.devices.len()).unwrap_or(u32::MAX);
        self.devices.push(device);
        slot
    }

    /// The declared latency of the device in `slot`, or zero.
    #[must_use]
    pub fn latency_samples(&self, slot: usize) -> u32 {
        self.devices
            .get(slot)
            .map_or(0, |device| device.latency_samples())
    }

    /// ⛔ **Run one block through the device in `slot`.** The audio thread.
    ///
    /// ⚠ A slot the rack does not have leaves the block alone rather than
    /// panicking, exactly as every other slot-holding node in this crate does:
    /// a plan can be published a moment before the rack that goes with it.
    /// ⚠ `samples` is planar: `CHANNELS · frames`, the left channel then the
    /// right. See `ronin_dsp::device::Block`.
    pub fn process(&mut self, slot: usize, samples: &mut [f64], context: Context) {
        if let Some(device) = self.devices.get_mut(slot) {
            let mut block = Block::split(samples, context);
            device.process(&mut block);
        }
    }

    /// ⛔ **Run one block through the device in `slot`, with notes.** The audio
    /// thread.
    ///
    /// ⚠ Separate from [`Self::process`] rather than an `Option` on it, so the
    /// dozens of audio effects that will never see a note do not carry an empty
    /// slice through every block.
    pub fn process_notes(
        &mut self,
        slot: usize,
        samples: &mut [f64],
        notes: &[ronin_dsp::device::TimedNote],
        context: Context,
    ) {
        if let Some(device) = self.devices.get_mut(slot) {
            let mut block = Block::split_with_notes(samples, notes, context);
            device.process(&mut block);
        }
    }

    /// ⛔ **Run one block of NOTES through the device in `slot`.** The audio
    /// thread.
    ///
    /// ⚠ A slot the rack does not have leaves the stream alone — which means
    /// nothing is emitted, not that the input passes through. ⛔ That is
    /// deliberate: a chain whose second device is missing should be the chain
    /// without it, and the caller passes the input along by not calling this.
    pub fn process_note_chain(
        &mut self,
        slot: usize,
        stream: &mut ronin_dsp::device::NoteStream<'_>,
    ) {
        if let Some(device) = self.devices.get_mut(slot) {
            device.process_notes(stream);
        } else {
            stream.pass_through();
        }
    }

    /// Empty every device's state. For a transport stop.
    pub fn reset(&mut self) {
        for device in &mut self.devices {
            device.reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rack_reports_what_is_in_it_in_order() {
        let mut rack = DeviceRack::new();
        assert!(rack.is_empty());
        for type_id in ["hilt", "vise", "relay"] {
            let device = ronin_dsp::registry::build(type_id, 48_000.0, 128).expect("built");
            rack.push(device);
        }
        assert_eq!(rack.len(), 3);
        assert_eq!(rack.type_ids(), ["hilt", "vise", "relay"]);
        assert_eq!(format!("{rack:?}"), r#"["hilt", "vise", "relay"]"#);
    }

    #[test]
    fn a_slot_the_rack_does_not_have_leaves_the_block_alone() {
        // ⚠ The same rule `Player` and `Instrument` already follow: a project
        // can shrink between a publish and the block that renders it.
        let mut rack = DeviceRack::new();
        let mut samples = [0.25_f64; 8];
        rack.process(9, &mut samples, Context::default());
        assert_eq!(samples, [0.25_f64; 8]);
    }

    #[test]
    fn a_device_in_the_rack_actually_processes() {
        // ⛔ The point of the whole module: audio in, changed audio out.
        let mut rack = DeviceRack::new();
        let mut device = ronin_dsp::registry::build("hilt", 48_000.0, 128).expect("built");
        // A big low shelf cut, so silence is not the only possible answer.
        device.set_param(1, -18.0);
        device.set_param(2, 600.0);
        let slot = rack.push(device) as usize;

        let mut samples: Vec<f64> = (0..512)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 100.0 * n as f64 / 48_000.0;
                0.5 * phase.sin()
            })
            .collect();
        let before = samples.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
        for chunk in samples.chunks_mut(64) {
            rack.process(slot, chunk, Context::default());
        }
        let after = samples.iter().fold(0.0_f64, |acc, s| acc.max(s.abs()));
        assert!(after < before * 0.5, "before {before}, after {after}");
    }
}
