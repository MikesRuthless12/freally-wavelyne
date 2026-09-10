//! ⛔ **Where a stock device actually runs** — the half of Phase 7 that makes
//! the other half audible.
//!
//! ▶ **This module exists because of what this project keeps finding.** Four
//! times in three phases a whole mechanism has been correct with nothing
//! assembling it: `pdc.rs` did the arithmetic and no `Delay` node was ever
//! built; the mixer edited a project nothing committed; four features had no
//! control. `wavelyne-dsp` could have been the fifth — seventy-five devices, a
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
//! what the scratch is sized for. Every device in `wavelyne-dsp` runs in `f64`,
//! because a resonant filter's integrator state does not survive single
//! precision. So a block is widened on the way in and narrowed on the way out,
//! into a buffer allocated at build. ⛔ Doing it any other way means either an
//! allocation per block or a filter that drifts.

use core::fmt;

use wavelyne_dsp::device::{Block, Context, StockDevice};

/// ⛔⛔ **A DEVICE THIS CRATE CANNOT BUILD AND MUST NOT KNOW THE SHAPE OF.**
///
/// ▶ **This trait is the whole reason a hosted plugin can be heard.** For all
/// of Phase 6 and 7 a VST 3 or a CLAP was loaded, activated, latency-
/// compensated and **never asked to process a block** — because the rack held
/// `Box<dyn StockDevice>` and `GraphBuilder::device` could only ever call
/// `registry::build`, so nothing that was not one of Wavelyne's own seventy-five
/// could reach the signal path at all.
///
/// ⛔⛔ **AND THE DEPENDENCY POINTS THIS WAY ON PURPOSE.** `wavelyne-audio` must
/// **not** depend on `wavelyne-host`: `the_app_cannot_load_a_plugin` reasons about
/// what this side of the product can reach, and widening it would make that
/// argument stop being true. So the engine declares the *shape* of a foreign
/// device and something that depends on both — `src-tauri` — supplies one.
/// ▶ **The engine still cannot open a shared library, and now it can run what
/// something else opened.**
///
/// ⚠ **`Send`, and deliberately not `Sync`.** A foreign device moves into the
/// plan and is owned by the audio thread while it renders, exactly as a stock
/// device is; two threads processing one plugin is two blocks racing for one
/// pipe.
pub trait ForeignDevice: Send {
    /// ⛔ **One block, planar, `CHANNELS · frames`** — the same shape
    /// [`DeviceRack::process`] hands a stock device.
    ///
    /// ⚠ **`events_out` is what makes a note-emitting plugin useful.** An
    /// arpeggiator, a chord device or Freally MIDI Master writes here; the
    /// caller routes or records it. ⛔ It is **cleared by the caller**, not
    /// here — a device that cleared it would silently drop whatever an earlier
    /// device in the same chain had emitted.
    ///
    /// ⛔⛔ **AND AN IMPLEMENTATION MUST NOT PUSH PAST `events_out.capacity()`.**
    /// ▶ **This is a real-time rule, not a style note.** The caller reserved
    /// that capacity off the audio thread; a `push` past it calls the allocator
    /// **inside the callback**, which is the one thing this crate may never do.
    ///
    /// ⚠ **Found by `/simplify`'s efficiency pass**, and it was live: the only
    /// implementation extended `events_out` from an `EventList` bounded at
    /// `wavelyne_host`'s 512, into a `Vec` the graph had reserved to 64. A hosted
    /// arpeggiator emitting a dense bar would have reallocated mid-block.
    ///
    /// ⛔ **What to do instead of growing it**: stop at the capacity and count
    /// what would not fit, exactly as `NoteStream::emit` and `EventList::push`
    /// already do. A dropped note is reportable; a `malloc` at 2.6 ms is not.
    fn process_foreign(
        &mut self,
        samples: &mut [f64],
        notes: &[wavelyne_dsp::device::TimedNote],
        events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        context: Context,
    );

    /// ⛔ **Its declared delay, re-read every block.**
    ///
    /// ⚠ A hosted plugin may change its latency at any time — a linear-phase
    /// mode is the ordinary case — so this is asked rather than remembered.
    fn latency_samples(&self) -> u32;

    /// ⚠ What to call it in a `Debug` of the rack. ⛔ Never an internal id: a
    /// rack printed in a crash report is read by a person.
    fn name(&self) -> &str;

    /// Empty whatever state it holds. For a transport stop.
    fn reset_foreign(&mut self) {}
}

/// ⛔ **One thing the rack can run.**
///
/// ⚠ **An enum rather than one trait both kinds implement.** A stock device is
/// `wavelyne-dsp`'s trait and this crate does not own it; a foreign device is this
/// crate's. Forcing them into one would mean either a blanket impl in the wrong
/// crate or a wrapper allocation per stock device, and there are seventy-five of
/// those to one of these.
enum Slot {
    /// One of Wavelyne's own.
    Stock(Box<dyn StockDevice>),
    /// Something `src-tauri` handed over — see [`ForeignDevice`].
    Foreign {
        /// The device itself.
        device: Box<dyn ForeignDevice>,
        /// ⛔⛔ **ITS NOTES, IN A BUFFER SIZED BEFORE THE AUDIO THREAD SEES
        /// IT.**
        ///
        /// ▶ **This field is a real-time rule, not a convenience.** A foreign
        /// device emits into a `Vec`, and a `Vec` that has to grow calls the
        /// allocator — on the audio thread, under a lock, in a callback with a
        /// 2.6 ms budget. ⚠ The first draft of this file wrote
        /// `let mut events = Vec::new()` per block and would have allocated the
        /// moment a hosted arpeggiator emitted its first note.
        ///
        /// ⛔ Reserved to [`wavelyne_dsp::device::MAX_BLOCK_NOTES`] at
        /// [`DeviceRack::push_foreign`] time, which is off the audio thread,
        /// and **cleared** rather than reallocated per block.
        events: Vec<wavelyne_dsp::device::TimedNote>,
    },
}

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
    devices: Vec<Slot>,
}

impl fmt::Debug for DeviceRack {
    /// ⚠ A `dyn StockDevice` is not `Debug` and should not be: a device's
    /// state is megabytes of delay line. What a reader wants is which devices
    /// are in the rack, in order.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_list()
            .entries(self.devices.iter().map(|slot| match slot {
                Slot::Stock(device) => device.spec().type_id,
                Slot::Foreign { device, .. } => device.name(),
            }))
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
            .map(|slot| match slot {
                Slot::Stock(device) => device.spec().type_id,
                // ⚠ A foreign device has no registry id, and inventing one
                // would put a string in a list every reader takes for a
                // `type_id`.
                Slot::Foreign { .. } => "",
            })
            .collect()
    }

    /// ⛔ **Add a device and answer its slot.** Off the audio thread.
    pub fn push(&mut self, device: Box<dyn StockDevice>) -> u32 {
        self.push_slot(Slot::Stock(device))
    }

    /// ⛔ **Add a device this crate did not build** — see [`ForeignDevice`].
    /// Off the audio thread.
    pub fn push_foreign(&mut self, device: Box<dyn ForeignDevice>) -> u32 {
        // ⛔ **The reservation happens HERE**, where allocating is allowed.
        // See `Slot::Foreign::events`.
        self.push_slot(Slot::Foreign {
            device,
            events: Vec::with_capacity(wavelyne_dsp::device::MAX_BLOCK_NOTES),
        })
    }

    fn push_slot(&mut self, slot: Slot) -> u32 {
        let at = u32::try_from(self.devices.len()).unwrap_or(u32::MAX);
        self.devices.push(slot);
        at
    }

    /// ⚠ Whether the device in `slot` is a hosted one. ⛔ For a gate that has
    /// to assert the wiring reached the plan, which is the claim no existing
    /// plugin test makes.
    #[must_use]
    pub fn is_foreign(&self, slot: usize) -> bool {
        matches!(self.devices.get(slot), Some(Slot::Foreign { .. }))
    }

    /// The declared latency of the device in `slot`, or zero.
    #[must_use]
    pub fn latency_samples(&self, slot: usize) -> u32 {
        self.devices.get(slot).map_or(0, |slot| match slot {
            Slot::Stock(device) => device.latency_samples(),
            Slot::Foreign { device, .. } => device.latency_samples(),
        })
    }

    /// ⛔ **Run one block through the device in `slot`.** The audio thread.
    ///
    /// ⚠ A slot the rack does not have leaves the block alone rather than
    /// panicking, exactly as every other slot-holding node in this crate does:
    /// a plan can be published a moment before the rack that goes with it.
    /// ⚠ `samples` is planar: `CHANNELS · frames`, the left channel then the
    /// right. See `wavelyne_dsp::device::Block`.
    pub fn process(&mut self, slot: usize, samples: &mut [f64], context: Context) {
        match self.devices.get_mut(slot) {
            Some(Slot::Stock(device)) => {
                let mut block = Block::split(samples, context);
                device.process(&mut block);
            }
            // ⚠ A foreign device with no notes still gets an events list: it
            // may emit without being sent anything, which is exactly what an
            // arpeggiator following a chord device does. ⛔ Its OWN buffer,
            // because a fresh `Vec` here would allocate on the audio thread —
            // see `Slot::Foreign::events`.
            Some(Slot::Foreign { device, events }) => {
                events.clear();
                device.process_foreign(samples, &[], events, context);
            }
            None => {}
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
        notes: &[wavelyne_dsp::device::TimedNote],
        context: Context,
    ) {
        // ⛔ **Not `process_notes_out` with a scratch `Vec`.** That is what this
        // line used to be, and it allocated on the audio thread the moment a
        // hosted device emitted anything — see `Slot::Foreign::events`.
        match self.devices.get_mut(slot) {
            Some(Slot::Stock(device)) => {
                let mut block = Block::split_with_notes(samples, notes, context);
                device.process(&mut block);
            }
            Some(Slot::Foreign { device, events }) => {
                events.clear();
                device.process_foreign(samples, notes, events, context);
            }
            None => {}
        }
    }

    /// ⛔⛔ **THE SAME, KEEPING WHAT THE DEVICE EMITTED.**
    ///
    /// ▶ **This is what a note-emitting plugin needs and nothing had.** A
    /// hosted arpeggiator, a chord device or Freally MIDI Master writes notes
    /// during `process`; until there was somewhere to put them they were
    /// drained from the plugin, carried across the pipe and dropped.
    ///
    /// ⚠ **`events_out` is cleared here, once**, so a caller reusing one buffer
    /// down a chain gets each device's own output rather than an accumulation
    /// nobody asked for.
    pub fn process_notes_out(
        &mut self,
        slot: usize,
        samples: &mut [f64],
        notes: &[wavelyne_dsp::device::TimedNote],
        events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
        context: Context,
    ) {
        events_out.clear();
        match self.devices.get_mut(slot) {
            Some(Slot::Stock(device)) => {
                let mut block = Block::split_with_notes(samples, notes, context);
                device.process(&mut block);
            }
            Some(Slot::Foreign { device, .. }) => {
                device.process_foreign(samples, notes, events_out, context);
            }
            None => {}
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
        stream: &mut wavelyne_dsp::device::NoteStream<'_>,
    ) {
        match self.devices.get_mut(slot) {
            Some(Slot::Stock(device)) => device.process_notes(stream),
            // ⛔⛔ **A HOSTED ARPEGGIATOR, CHORD DEVICE OR HUMANISER RUNS
            // HERE.** ⚠ **No audio at all** — an empty slice: a `Domain::Note`
            // device is between the arrangement and the instrument, so there is
            // no sound yet for it to be an effect on. § 2.4a's `Note*
            // Instrument? Audio*` is the same statement from the other side.
            Some(Slot::Foreign { device, events }) => {
                events.clear();
                device.process_foreign(&mut [], stream.input(), events, stream.context);
                for note in events.iter() {
                    // ⚠ `emit` answering false is an overflow the stream
                    // records; stopping is what every stock note device does
                    // with the same answer.
                    if !stream.emit(*note) {
                        break;
                    }
                }
            }
            // ⚠ A slot the rack does not have passes its notes through rather
            // than swallowing them: a producer whose plugin failed to load
            // still hears the part.
            None => stream.pass_through(),
        }
    }

    /// Empty every device's state. For a transport stop.
    pub fn reset(&mut self) {
        for slot in &mut self.devices {
            match slot {
                Slot::Stock(device) => device.reset(),
                Slot::Foreign { device, .. } => device.reset_foreign(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A FOREIGN DEVICE THAT COUNTS WHAT IT WAS ASKED TO DO.
    ///
    /// Stands in for a hosted plugin. Everything these gates assert is about
    /// the WIRING - that the rack reaches a device it did not build - and none
    /// of it needs a real VST 3.
    struct Stub {
        blocks: std::sync::Arc<std::sync::atomic::AtomicU32>,
        latency: u32,
        /// Notes it emits on every block, so `events_out` can be asserted.
        emits: Vec<wavelyne_dsp::device::TimedNote>,
        /// Multiplies the audio, so "it processed" is a claim about samples.
        gain: f64,
    }

    impl ForeignDevice for Stub {
        fn process_foreign(
            &mut self,
            samples: &mut [f64],
            _notes: &[wavelyne_dsp::device::TimedNote],
            events_out: &mut Vec<wavelyne_dsp::device::TimedNote>,
            _context: Context,
        ) {
            self.blocks
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            for sample in samples.iter_mut() {
                *sample *= self.gain;
            }
            events_out.extend_from_slice(&self.emits);
        }

        fn latency_samples(&self) -> u32 {
            self.latency
        }

        fn name(&self) -> &str {
            "Stub"
        }
    }

    fn a_note(key: u8) -> wavelyne_dsp::device::TimedNote {
        wavelyne_dsp::device::TimedNote {
            frame: 0,
            message: wavelyne_dsp::device::NoteMessage::On {
                note: key,
                velocity: 1.0,
            },
        }
    }

    /// A DEVICE THIS CRATE DID NOT BUILD ACTUALLY PROCESSES.
    ///
    /// THE GATE THE WHOLE DEFECT NEEDED. For all of Phase 6 and 7 a hosted
    /// plugin was loaded, activated and latency-compensated, and the rack could
    /// only ever hold one of Wavelyne's own seventy-five - so the signal went
    /// straight past it. Audio in, changed audio out, through something
    /// `registry::build` cannot make.
    #[test]
    fn a_foreign_device_in_the_rack_actually_processes() {
        let blocks = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let mut rack = DeviceRack::new();
        let slot = rack.push_foreign(Box::new(Stub {
            blocks: std::sync::Arc::clone(&blocks),
            latency: 0,
            emits: Vec::new(),
            gain: 0.5,
        })) as usize;

        let mut samples = [1.0_f64; 8];
        rack.process(slot, &mut samples, Context::default());

        assert_eq!(blocks.load(std::sync::atomic::Ordering::Relaxed), 1);
        assert!(
            samples.iter().all(|s| (*s - 0.5).abs() < 1e-12),
            "the block reached the rack and came back unchanged: {samples:?}"
        );
    }

    /// WHAT A FOREIGN DEVICE EMITS COMES BACK OUT.
    ///
    /// This is what an arpeggiator, a chord device or Freally MIDI Master is
    /// FOR, and until `process_notes_out` existed there was nowhere to put it -
    /// so the notes were drained from the plugin, carried across the pipe, and
    /// dropped on the floor.
    #[test]
    fn the_notes_a_foreign_device_emits_reach_the_caller() {
        let mut rack = DeviceRack::new();
        let slot = rack.push_foreign(Box::new(Stub {
            blocks: std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0)),
            latency: 0,
            emits: vec![a_note(60), a_note(64)],
            gain: 1.0,
        })) as usize;

        let mut samples = [0.0_f64; 8];
        let mut events = Vec::new();
        rack.process_notes_out(slot, &mut samples, &[], &mut events, Context::default());

        assert_eq!(events.len(), 2, "the device's notes were dropped");
    }

    /// THE EVENT LIST IS CLEARED PER DEVICE, NOT ACCUMULATED.
    ///
    /// A caller reusing one buffer down a chain must get each device's own
    /// output. Accumulating would make the second device in a rack appear to
    /// emit the first one's notes as well as its own.
    #[test]
    fn a_reused_event_list_carries_only_this_devices_notes() {
        let mut rack = DeviceRack::new();
        let first = rack.push_foreign(Box::new(Stub {
            blocks: std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0)),
            latency: 0,
            emits: vec![a_note(60)],
            gain: 1.0,
        })) as usize;
        let second = rack.push_foreign(Box::new(Stub {
            blocks: std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0)),
            latency: 0,
            emits: vec![a_note(67)],
            gain: 1.0,
        })) as usize;

        let mut samples = [0.0_f64; 8];
        let mut events = Vec::new();
        rack.process_notes_out(first, &mut samples, &[], &mut events, Context::default());
        rack.process_notes_out(second, &mut samples, &[], &mut events, Context::default());

        assert_eq!(events.len(), 1, "the list accumulated across two devices");
    }

    /// A STOCK DEVICE EMITS NOTHING, AND THE LIST SAYS SO.
    ///
    /// The regression this could have caused: `process_notes` now delegates to
    /// `process_notes_out`, so a stock device must still leave the caller's
    /// list empty rather than whatever was in it.
    #[test]
    fn a_stock_device_leaves_the_event_list_empty() {
        let mut rack = DeviceRack::new();
        let device = wavelyne_dsp::registry::build("hilt", 48_000.0, 128).expect("built");
        let slot = rack.push(device) as usize;

        let mut samples = [0.0_f64; 8];
        let mut events = vec![a_note(60)];
        rack.process_notes_out(slot, &mut samples, &[], &mut events, Context::default());

        assert!(
            events.is_empty(),
            "a stock device left somebody else's notes"
        );
    }

    #[test]
    fn a_foreign_devices_latency_is_asked_for_rather_than_remembered() {
        // A hosted plugin may change its latency at any time - a linear-phase
        // mode is the ordinary case.
        let mut rack = DeviceRack::new();
        let slot = rack.push_foreign(Box::new(Stub {
            blocks: std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0)),
            latency: 512,
            emits: Vec::new(),
            gain: 1.0,
        })) as usize;

        assert_eq!(rack.latency_samples(slot), 512);
        assert!(rack.is_foreign(slot));
    }

    #[test]
    fn the_two_kinds_share_one_slot_numbering() {
        // `NodeKind::Device { slot }` does not know which kind it points at,
        // so a mixed rack must number them in one sequence.
        let mut rack = DeviceRack::new();
        let stock =
            rack.push(wavelyne_dsp::registry::build("hilt", 48_000.0, 128).expect("built"));
        let foreign = rack.push_foreign(Box::new(Stub {
            blocks: std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0)),
            latency: 0,
            emits: Vec::new(),
            gain: 1.0,
        }));

        assert_eq!((stock, foreign), (0, 1));
        assert!(!rack.is_foreign(0));
        assert!(rack.is_foreign(1));
        assert_eq!(rack.len(), 2);
    }

    /// A HOSTED NOTE DEVICE IN A NOTE CHAIN ACTUALLY RUNS.
    ///
    /// The `Domain::Note` half of the same defect. Sixteen of Wavelyne's own
    /// devices once had no seam to run in; a hosted arpeggiator had one and was
    /// still passed straight through, so the notes reaching the instrument were
    /// the ones the arrangement sent rather than the ones the plugin made.
    #[test]
    fn a_foreign_note_device_in_a_chain_rewrites_the_notes() {
        let mut rack = DeviceRack::new();
        let slot = rack.push_foreign(Box::new(Stub {
            blocks: std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0)),
            latency: 0,
            emits: vec![a_note(72), a_note(76), a_note(79)],
            gain: 1.0,
        })) as usize;

        let arrived = [a_note(60)];
        let mut written = [a_note(0); wavelyne_dsp::device::MAX_BLOCK_NOTES];
        let mut stream =
            wavelyne_dsp::device::NoteStream::new(&arrived, &mut written, 128, Context::default());
        rack.process_note_chain(slot, &mut stream);

        let out: Vec<u8> = stream
            .written()
            .iter()
            .filter_map(|note| match note.message {
                wavelyne_dsp::device::NoteMessage::On { note, .. } => Some(note),
                _ => None,
            })
            .collect();
        assert_eq!(
            out,
            vec![72, 76, 79],
            "the chain passed the arrangement's notes through instead of the plugin's"
        );
    }

    /// ⛔ NOTHING ON THE AUDIO THREAD ALLOCATES.
    ///
    /// THE RULE THIS FILE EXISTS UNDER. The first draft of the foreign path
    /// wrote `let mut events = Vec::new()` per block, which allocates the
    /// instant a hosted device emits its first note - inside a callback with a
    /// 2.6 ms budget. Capacity is the observable proxy: a `Vec` that never grows
    /// never called the allocator.
    #[test]
    fn a_foreign_devices_note_buffer_never_grows_while_rendering() {
        let full: Vec<_> = (0..wavelyne_dsp::device::MAX_BLOCK_NOTES)
            .map(|index| a_note((index % 128) as u8))
            .collect();
        let mut rack = DeviceRack::new();
        let slot = rack.push_foreign(Box::new(Stub {
            blocks: std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0)),
            latency: 0,
            emits: full,
            gain: 1.0,
        })) as usize;

        let capacity = |rack: &DeviceRack| match &rack.devices[slot] {
            Slot::Foreign { events, .. } => events.capacity(),
            Slot::Stock(_) => unreachable!("pushed as foreign"),
        };
        let reserved = capacity(&rack);
        assert!(
            reserved >= wavelyne_dsp::device::MAX_BLOCK_NOTES,
            "the buffer was not sized for a full block: {reserved}"
        );

        // Every path that can reach a foreign device from the audio thread.
        let mut samples = [0.0_f64; 8];
        rack.process(slot, &mut samples, Context::default());
        rack.process_notes(slot, &mut samples, &[a_note(60)], Context::default());
        // ⛔⛔ **INCLUDING `process_notes_out`, WHICH THIS GATE USED TO SKIP.**
        // ▶ It is the one path `RenderPlan::process` actually takes for a hosted
        // instrument, and the only one that hands the CALLER's buffer to the
        // device rather than the slot's own — so the real-time guarantee there
        // rests on the implementation honouring `events_out.capacity()`. ⚠ The
        // gate exercised the three buffered paths and not the one that matters.
        // Found by `/code-review`.
        let mut caller = Vec::with_capacity(wavelyne_dsp::device::MAX_BLOCK_NOTES);
        let reserved_by_caller = caller.capacity();
        rack.process_notes_out(
            slot,
            &mut samples,
            &[a_note(60)],
            &mut caller,
            Context::default(),
        );
        assert_eq!(
            caller.capacity(),
            reserved_by_caller,
            "`process_notes_out` grew the caller's buffer, which means the audio thread called              the allocator"
        );
        let arrived = [a_note(60)];
        let mut written = [a_note(0); wavelyne_dsp::device::MAX_BLOCK_NOTES];
        let mut stream =
            wavelyne_dsp::device::NoteStream::new(&arrived, &mut written, 128, Context::default());
        rack.process_note_chain(slot, &mut stream);

        assert_eq!(
            capacity(&rack),
            reserved,
            "the note buffer grew, which means the audio thread called the allocator"
        );
    }

    #[test]
    fn a_slot_the_rack_does_not_have_emits_nothing_and_does_not_panic() {
        let mut rack = DeviceRack::new();
        let mut samples = [0.25_f64; 8];
        let mut events = vec![a_note(60)];
        rack.process_notes_out(9, &mut samples, &[], &mut events, Context::default());
        assert_eq!(samples, [0.25_f64; 8]);
        assert!(events.is_empty());
    }

    #[test]
    fn a_rack_reports_what_is_in_it_in_order() {
        let mut rack = DeviceRack::new();
        assert!(rack.is_empty());
        for type_id in ["hilt", "vise", "relay"] {
            let device = wavelyne_dsp::registry::build(type_id, 48_000.0, 128).expect("built");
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
        let mut device = wavelyne_dsp::registry::build("hilt", 48_000.0, 128).expect("built");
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
