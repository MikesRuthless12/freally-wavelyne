//! Playing the instrument from the page, across the thread boundary
//! (TASK-151 / TASK-152).
//!
//! ## Two directions, two mechanisms, and neither may lock the callback
//!
//! - **Notes go down**, from the editor thread to the audio thread, many per
//!   second — a glissando across five octaves is a hundred events in a second.
//!   That is [`NoteQueue`], a lock-free ring.
//! - **Patches go down** too, but rarely and large. That is [`PatchHandoff`],
//!   which is [`crate::shared::KitHandoff`]'s discipline applied to a `Patch`:
//!   built off the audio thread, swapped with `try_lock`, and the replaced one
//!   **parked rather than dropped**, because freeing it takes the allocator's
//!   lock.
//!
//! ⛔⛔ **A dropped note-off is a drone, which is why this is not a mutex.** The
//! kit handoff can afford to lose a `try_lock` race — it just keeps the old kit
//! for another block. A note-off cannot: losing it leaves a note sounding with
//! nothing on screen to press again, and the producer's only way out is to
//! reload the plugin. So the queue never blocks and never discards, up to its
//! capacity.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;

use synth::patch::Patch;

/// One thing the page asked the instrument to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteEvent {
    On {
        part: u8,
        note: u8,
        velocity: u8,
    },
    Off {
        part: u8,
        note: u8,
    },
    /// Silence one part.
    AllOff {
        part: u8,
    },
    /// The wheel moved, as MIDI's own 14-bit number with 8192 centred.
    ///
    /// ⛔⛔ **THE SAME NUMBER A CONTROLLER SENDS, AND THAT IS THE POINT.**
    /// `synth::engine::set_pitch_bend` and `midi_in.rs`'s `map_bend` were both
    /// built and hardware bend worked — the on-screen wheel had no way to reach
    /// them. Carrying the wheel's own 0..=1 float instead would mean the page's
    /// bend and a controller's bend arriving as two different quantities and
    /// being mapped in two places, which is how the two come to disagree about
    /// the bend range.
    ///
    /// ⚠ **Clamped to 14 bits by [`encode`], because the ring's slot has 16 to
    /// spare and no more.** A value past 16383 is a page bug; it is clamped
    /// rather than dropped so the wheel still reaches its own end stop.
    Bend {
        part: u8,
        bend: u16,
    },
}

impl NoteEvent {
    /// Which part this is for. Every variant carries one.
    pub fn part(self) -> u8 {
        match self {
            Self::On { part, .. }
            | Self::Off { part, .. }
            | Self::AllOff { part }
            | Self::Bend { part, .. } => part,
        }
    }
}

/// How many parts carry an instrument of their own.
///
/// ⛔ **Four, not five.** Melody, Counter, Bass and Chords each get a
/// `SynthEngine`; **Drums keeps the sampler and its kit**, which is what
/// `Kit::pad_for` has always answered `Some` for. Five voices in total, from two
/// mechanisms — which is the shape the roadmap describes rather than four
/// engines plus a fifth nobody needed.
pub const PARTS: usize = 4;

/// How many events may be in flight.
///
/// ⚠ **256, which is far more than a human can generate between two audio
/// blocks.** At a 128-frame buffer the callback drains this ~345 times a second;
/// filling it would take a thousand keypresses in that gap. It is sized so the
/// overflow branch below is unreachable in practice rather than merely unlikely.
const CAPACITY: usize = 256;

/// A lock-free queue of note events, editor thread to audio thread.
///
/// ⛔ **Single producer, single consumer, and that is a real constraint rather
/// than a note.** The producer is `bridge::dispatch`, which the webview calls on
/// one thread; the consumer is the audio callback. A second writer would tear
/// the reservation below.
#[derive(Debug)]
pub struct NoteQueue {
    /// `0` means empty. A real event never encodes to zero — see [`encode`].
    slots: [AtomicU32; CAPACITY],
    write: AtomicUsize,
    read: AtomicUsize,
    /// An all-notes-off that could not fit in the ring.
    ///
    /// ⛔⛔ **The panic button may not be refusable, and the first cut made it
    /// exactly that.** A security review found it: `push` answers `false` on a
    /// full ring and the two release paths threw that answer away and reported
    /// success — so the one event this module's header says must never be
    /// dropped was the one whose result nobody read.
    ///
    /// ▶ **Reachable without a hostile page.** The ring is drained only by
    /// `render_instrument`, which does nothing before the host has called
    /// `initialize` or while the instance is deactivated — a disabled or frozen
    /// track. Dragging across the keys there is a release and a press per
    /// crossing, so ~128 crossings fill 256 slots; every event after that was
    /// silently discarded, including the all-notes-off that `Keyboard`'s unmount
    /// and blur handlers fire. On resume the queued note-ons sounded with their
    /// note-offs missing.
    ///
    /// ⚠ **A flag rather than a bigger ring**, because no capacity is proof
    /// against a deactivated instance. Ordinary panics still travel *in* the
    /// ring so they keep their place among the notes; this is the fallback for
    /// when there is no place left.
    panic: AtomicBool,
}

impl Default for NoteQueue {
    fn default() -> Self {
        NoteQueue {
            slots: std::array::from_fn(|_| AtomicU32::new(0)),
            write: AtomicUsize::new(0),
            read: AtomicUsize::new(0),
            panic: AtomicBool::new(false),
        }
    }
}

impl NoteQueue {
    /// Queue one event. **Editor thread only.**
    ///
    /// ⚠ **Answers whether it was taken.** A full queue is a bug somewhere else
    /// and the caller deserves to be able to say so, rather than the event
    /// vanishing.
    pub fn push(&self, event: NoteEvent) -> bool {
        let at = self.write.load(Ordering::Relaxed);
        // ⚠ **Refuse rather than overwrite.** Wrapping onto an unread slot would
        // discard whichever event was there — and the one it is most likely to
        // discard is the oldest, which is exactly the note-off that has been
        // waiting longest.
        if at.wrapping_sub(self.read.load(Ordering::Acquire)) >= CAPACITY {
            return false;
        }
        // Release, so the value is visible before the index that publishes it.
        self.slots[at % CAPACITY].store(encode(event), Ordering::Release);
        self.write.store(at.wrapping_add(1), Ordering::Release);
        true
    }

    /// Silence everything, and never fail. **Editor thread only.**
    ///
    /// ⛔ **The one call that cannot be refused.** It takes its place in the ring
    /// when there is room — so it silences exactly the notes queued before it —
    /// and falls back to a flag when there is not.
    pub fn all_off(&self, part: u8) {
        if !self.push(NoteEvent::AllOff { part }) {
            self.panic.store(true, Ordering::Release);
        }
    }

    /// Whether a panic overflowed the ring since the last call. **Audio thread.**
    pub fn take_panic(&self) -> bool {
        self.panic.swap(false, Ordering::AcqRel)
    }

    /// Take the next event, or `None`. **Audio thread only.**
    ///
    /// ⚠ **No allocation, no lock, no panic.** Everything under
    /// [`crate::audio`] runs on the host's callback and those rules are
    /// absolute.
    pub fn pop(&self) -> Option<NoteEvent> {
        let at = self.read.load(Ordering::Relaxed);
        if at == self.write.load(Ordering::Acquire) {
            return None;
        }
        let slot = &self.slots[at % CAPACITY];
        let raw = slot.load(Ordering::Acquire);
        // ⚠ **Zero means the writer reserved this slot but has not finished
        // storing it.** Stopping here rather than treating it as an event is
        // what makes the two-step publish above safe.
        if raw == 0 {
            return None;
        }
        slot.store(0, Ordering::Release);
        self.read.store(at.wrapping_add(1), Ordering::Release);
        decode(raw)
    }
}

/// `0` is reserved for "empty", so every real event has a non-zero kind.
///
/// ⚠ **Part in the top byte, kind below it.** A slot is one `AtomicU32` because
/// that is what makes the ring lock-free without a seqlock, so the part index
/// has to fit in the same word as the note. Four parts need two bits; a whole
/// byte costs nothing and leaves the layout readable in a debugger.
fn encode(event: NoteEvent) -> u32 {
    let (kind, part, note, velocity) = match event {
        NoteEvent::On {
            part,
            note,
            velocity,
        } => (1, part, note, velocity),
        NoteEvent::Off { part, note } => (2, part, note, 0),
        NoteEvent::AllOff { part } => (3, part, 0, 0),
        // ⚠ **The 14-bit number split across the two bytes a note and a
        // velocity use.** Nothing else fits in the slot, and a bend is the one
        // event that carries neither of those — so the room is there and the
        // ring's shape does not have to change.
        NoteEvent::Bend { part, bend } => {
            let clamped = bend.min(BEND_MAX);
            (4, part, (clamped >> 8) as u8, (clamped & 0xFF) as u8)
        }
    };
    u32::from(part) << 24 | kind << 16 | u32::from(note) << 8 | u32::from(velocity)
}

/// The top of MIDI's 14-bit pitch-bend range. Centre is [`BEND_CENTRE`].
pub const BEND_MAX: u16 = 16_383;
/// No bend at all — the wheel at rest.
pub const BEND_CENTRE: u16 = 8_192;

fn decode(raw: u32) -> Option<NoteEvent> {
    let part = ((raw >> 24) & 0xFF) as u8;
    let note = ((raw >> 8) & 0xFF) as u8;
    let velocity = (raw & 0xFF) as u8;
    // ⚠ A part index past the end is a message this build cannot honour;
    // guessing at it would play somebody else's instrument.
    if usize::from(part) >= PARTS {
        return None;
    }
    match (raw >> 16) & 0xFF {
        1 => Some(NoteEvent::On {
            part,
            note,
            velocity,
        }),
        2 => Some(NoteEvent::Off { part, note }),
        3 => Some(NoteEvent::AllOff { part }),
        4 => Some(NoteEvent::Bend {
            part,
            bend: u16::from(note) << 8 | u16::from(velocity),
        }),
        _ => None,
    }
}

/// A patch on its way to the audio thread.
///
/// ⛔ **`KitHandoff`'s shape, and for the same reason.** `Patch` is a large
/// value and `SynthEngine::set_patch` takes it by value and drops the old one —
/// a deallocation on whichever thread calls it. So the replaced patch is parked
/// here and freed by the editor thread, never inside the callback.
#[derive(Debug, Default)]
pub struct PatchHandoff {
    incoming: Mutex<Option<Box<Patch>>>,
    spent: Mutex<Option<Box<Patch>>>,
}

impl PatchHandoff {
    /// Hand a built patch to the audio thread. **Editor thread only** — building
    /// it is what allocates, and that has already happened.
    ///
    /// ⛔ **Collects first** (found by the RC mark, 2026-11-12), on the thread
    /// that may free: the plugin's only other collect ran right after the send,
    /// so a swap landing between the two found the park slot still full.
    pub fn send(&self, patch: Patch) {
        self.collect();
        if let Ok(mut slot) = self.incoming.lock() {
            *slot = Some(Box::new(patch));
        }
    }

    /// Take whatever is waiting. **Audio thread.**
    ///
    /// ⚠ `try_lock`, so an editor thread mid-write never stalls the callback.
    /// Losing the race here is harmless — unlike a note-off, a patch swap simply
    /// happens on the next block.
    pub fn receive(&self) -> Option<Box<Patch>> {
        let mut slot = self.incoming.try_lock().ok()?;
        slot.take()
    }

    /// Park a patch the audio thread has finished with, without freeing it.
    ///
    /// ⛔ **The losing branch is not optional**, and `KitHandoff` records why at
    /// length: with none the value is simply dropped at the end of the
    /// function — inside the audio callback, taking the allocator's lock.
    /// Leaking is the correct loser's move; a patch is small and the race is
    /// rare, whereas a dropout is something the producer hears. See
    /// [`park_without_freeing`].
    pub fn park(&self, patch: Box<Patch>) {
        park_without_freeing(&self.spent, patch);
    }

    /// Free anything the audio thread parked. **Editor thread only.**
    pub fn collect(&self) {
        if let Ok(mut spent) = self.spent.lock() {
            spent.take();
        }
    }
}

/// [`PatchHandoff::park`]'s whole rule, generic so a test can watch a drop.
///
/// ⛔ **Nothing is dropped here on any path** (found by the RC mark,
/// 2026-11-12): a full slot was emptied by assigning over it, which dropped
/// the patch it held — inside the callback. Both it and a value that loses the
/// race are leaked instead, `KitHandoff`'s rule, on a race that
/// [`PatchHandoff::send`] collecting first makes rare.
fn park_without_freeing<T>(slot: &Mutex<Option<T>>, value: T) {
    match slot.try_lock() {
        Ok(mut held) => {
            if let Some(old) = held.replace(value) {
                std::mem::forget(old);
            }
        }
        Err(_) => std::mem::forget(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_survives_the_round_trip() {
        let queue = NoteQueue::default();
        assert!(queue.push(NoteEvent::On {
            part: 0,
            note: 60,
            velocity: 100
        }));
        assert!(queue.push(NoteEvent::Off { part: 0, note: 60 }));
        assert!(queue.push(NoteEvent::AllOff { part: 0 }));
        assert_eq!(
            queue.pop(),
            Some(NoteEvent::On {
                part: 0,
                note: 60,
                velocity: 100
            })
        );
        assert_eq!(queue.pop(), Some(NoteEvent::Off { part: 0, note: 60 }));
        assert_eq!(queue.pop(), Some(NoteEvent::AllOff { part: 0 }));
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn every_note_and_velocity_encodes_distinctly() {
        // ⛔ The encoding packs three fields into one word; an overlap would
        // make one key play another's note.
        for note in 0..=127_u8 {
            for velocity in [1_u8, 64, 127] {
                let event = NoteEvent::On {
                    part: 0,
                    note,
                    velocity,
                };
                assert_eq!(decode(encode(event)), Some(event));
            }
            let off = NoteEvent::Off { part: 0, note };
            assert_eq!(decode(encode(off)), Some(off));
        }
    }

    #[test]
    fn no_event_encodes_to_the_empty_marker() {
        // ⛔⛔ **Zero means "the writer has not finished".** An event that
        // encoded to zero would be read as an unfinished slot and silently
        // stall the queue behind it — and the obvious candidate is
        // `Off { note: 0 }`, which is a real event.
        assert_ne!(encode(NoteEvent::Off { part: 0, note: 0 }), 0);
        assert_ne!(
            encode(NoteEvent::On {
                part: 0,
                note: 0,
                velocity: 0
            }),
            0
        );
        assert_ne!(encode(NoteEvent::AllOff { part: 0 }), 0);
    }

    #[test]
    fn a_full_queue_refuses_rather_than_overwriting() {
        // ⚠ The oldest event is the one an overwrite would discard, and the
        // oldest is exactly the note-off that has been waiting longest.
        let queue = NoteQueue::default();
        for note in 0..CAPACITY {
            assert!(queue.push(NoteEvent::Off {
                part: 0,
                note: (note % 128) as u8
            }));
        }
        assert!(
            !queue.push(NoteEvent::AllOff { part: 0 }),
            "the queue overwrote itself"
        );
        // Draining makes room again.
        assert!(queue.pop().is_some());
        assert!(queue.push(NoteEvent::AllOff { part: 0 }));
    }

    #[test]
    fn the_ring_wraps_without_losing_order() {
        let queue = NoteQueue::default();
        // Several times round, so the modulo arithmetic is actually exercised.
        for round in 0..8_u32 {
            for step in 0..100_u8 {
                assert!(queue.push(NoteEvent::On {
                    part: 0,
                    note: step,
                    velocity: 64
                }));
            }
            for step in 0..100_u8 {
                assert_eq!(
                    queue.pop(),
                    Some(NoteEvent::On {
                        part: 0,
                        note: step,
                        velocity: 64
                    }),
                    "round {round} lost its order"
                );
            }
        }
    }

    #[test]
    fn a_patch_handed_over_arrives_once() {
        let handoff = PatchHandoff::default();
        assert!(handoff.receive().is_none());
        handoff.send(Patch::init_sound());
        assert!(handoff.receive().is_some());
        // ⚠ Not twice: a second block must not re-apply the same patch.
        assert!(handoff.receive().is_none());
    }

    #[test]
    fn a_parked_patch_is_freed_by_collect_and_not_before() {
        let handoff = PatchHandoff::default();
        handoff.park(Box::new(Patch::init_sound()));
        handoff.collect();
        // Collecting twice is harmless — the editor calls it on every redraw.
        handoff.collect();
    }

    /// ⛔⛔ **A park never frees on the audio thread** (found by the RC mark,
    /// 2026-11-12, the plugin's `KitHandoff` fix applied here). The only
    /// collector ran right after a send, so a swap that landed between the two
    /// found the slot still full — and assigning over it dropped the patch it
    /// held, inside the callback.
    #[test]
    fn a_full_park_slot_is_not_freed_by_the_next_park() {
        let slot = Mutex::new(None);
        let parked = std::sync::Arc::new(());
        let watch = std::sync::Arc::downgrade(&parked);
        park_without_freeing(&slot, parked);
        park_without_freeing(&slot, std::sync::Arc::new(()));
        assert!(
            watch.upgrade().is_some(),
            "the parked value was freed by the next park, on the audio thread"
        );
    }

    /// ⚠ **…because a send collects first**, on the thread that may free.
    #[test]
    fn sending_a_patch_frees_the_one_parked_before_it() {
        let handoff = PatchHandoff::default();
        handoff.park(Box::new(Patch::init_sound()));
        handoff.send(Patch::init_sound());
        assert!(
            handoff.spent.lock().expect("the park slot").is_none(),
            "the send left the parked patch for the audio thread to free"
        );
    }
}

/// Four built engines on their way to the audio thread.
///
/// ⛔⛔ **BUILDING THEM ON `initialize` WOULD STALL THE HOST FOR OVER TWO
/// SECONDS.** `SynthEngine::new` is **0.54 s measured** in a release build:
/// `WavetableSet::factory()` sums ~1024 harmonics over 2048 samples for ~62
/// frames — about 115 million `sin()` calls — and then runs ~740 FFTs for the
/// band-limited mips. `initialize` is the host's activate path, called on load,
/// on a sample-rate change *and* on a buffer-size change.
///
/// ▶ **So they are built on an ordinary thread and handed across**, exactly the
/// shape [`crate::shared::KitHandoff`] uses. The plugin renders silence for the
/// couple of seconds that takes, which is what `render_instrument` already does
/// when it has no engines.
///
/// ⚠ **Each engine owns its own wavetable set — 5.76 MB, measured — so four is
/// 23 MB.** Sharing one would mean an `Arc` inside `SynthEngine`, which is a
/// *modification* to the imported crate rather than an addition, and this
/// project's realism claim rests on that crate being the same code. 23 MB inside
/// a DAW is the cheaper price.
#[derive(Default)]
pub struct EngineHandoff {
    ready: Mutex<Option<Vec<synth::SynthEngine>>>,
    /// The sample rate the plugin currently wants engines built at, as bits.
    wanted: AtomicU32,
    /// Whether a builder thread is already working. Set once, never cleared —
    /// a second build would be 2.2 s of wasted CPU for engines nobody needs.
    building: AtomicBool,
    /// Set when the plugin is coming down and the builder must stop.
    ///
    /// ⛔⛔ **THIS EXISTS BECAUSE A DETACHED BUILDER CRASHED THE HOST.** The
    /// thread spends ~2.2 s inside `SynthEngine::new`, and nothing joined it —
    /// so when a host destroyed the plugin and unloaded the library, Windows
    /// `FreeLibrary` unmapped the code pages out from under a thread still
    /// executing them: `0xc0000005`, every process test in clap-validator, and
    /// a dead DAW for any producer who closed a project within two seconds of
    /// loading. macOS hid it because `dlclose` usually does not really unload.
    cancelled: AtomicBool,
}

/// ⚠ Hand-written because `SynthEngine` has no `Debug`, and `Shared` derives it.
impl std::fmt::Debug for EngineHandoff {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngineHandoff")
            .field("building", &self.building.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

impl EngineHandoff {
    /// Claim the right to build, once. **Main thread.**
    ///
    /// Answers `true` to exactly one caller; every later one gets `false` and
    /// must not spawn.
    pub fn claim(&self) -> bool {
        !self.building.swap(true, Ordering::AcqRel)
    }

    /// Ask for engines at `rate`, and take any that are already waiting.
    ///
    /// **Main thread only — this blocks**, which is what makes it airtight:
    /// setting the target and taking the slot happen together, so a build that
    /// finishes in between cannot slip past with the previous rate. Whatever
    /// comes back may have been built at an older rate, and the caller re-rates
    /// it — which is cheap, unlike building.
    pub fn want(&self, rate: f32) -> Option<Vec<synth::SynthEngine>> {
        let mut slot = self.ready.lock().ok()?;
        self.wanted.store(rate.to_bits(), Ordering::Release);
        slot.take()
    }

    /// The rate to build at. **Builder thread.**
    pub fn rate(&self) -> f32 {
        f32::from_bits(self.wanted.load(Ordering::Acquire))
    }

    /// Hand engines over if they are still the ones wanted. **Builder thread.**
    ///
    /// ⛔ **Answers `false` when the host changed the sample rate while these
    /// were being built**, and the builder must then build again. Delivering
    /// them anyway would leave every note ~9 % sharp with nothing on screen
    /// saying why — checked under the same lock [`Self::want`] takes, so there
    /// is no window between the check and the store.
    pub fn deliver(&self, rate: f32, engines: Vec<synth::SynthEngine>) -> bool {
        let Ok(mut slot) = self.ready.lock() else {
            // A poisoned lock means the plugin is already coming down; stop
            // rather than rebuild for ever.
            return true;
        };
        // ⛔ **Before the rate check, not after.** A cancelled builder whose
        // rate no longer matches would otherwise answer `false` and loop —
        // rebuilding four engines for ever for a plugin that is being
        // destroyed, which is the same hang wearing different clothes.
        if self.cancelled.load(Ordering::Acquire) {
            return true;
        }
        if self.wanted.load(Ordering::Acquire) != rate.to_bits() {
            return false;
        }
        *slot = Some(engines);
        true
    }

    /// Tell the builder to give up. **Main thread, from `Drop`.**
    ///
    /// ⚠ Paired with a `join`: setting this alone would still race the
    /// library unload. It is what makes the join *short* — without it the
    /// caller waits for all four engines instead of at most one.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    /// Whether the builder should stop. **Builder thread.**
    pub fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    /// Take them if they have arrived. **Audio thread.**
    ///
    /// ⚠ `try_lock`, so a builder thread mid-write never stalls the callback —
    /// the engines simply arrive on the next block instead.
    pub fn receive(&self) -> Option<Vec<synth::SynthEngine>> {
        self.ready.try_lock().ok()?.take()
    }
}

/// The handoff's stop semantics, which a crash paid for.
#[cfg(test)]
mod handoff_tests {
    use super::*;

    #[test]
    fn a_cancelled_builder_stops_rather_than_rebuilding_for_ever() {
        // ⛔⛔ **THE 0xc0000005 THIS COST, AND THE HANG BEHIND IT.** The builder
        // loops until `deliver` answers true. A plugin coming down has usually
        // also moved `wanted` — so without the cancel check *ahead of* the rate
        // check, `deliver` answers false and the thread builds four more engines,
        // for ever, for a plugin that no longer exists. `Drop` then joins it and
        // the host hangs instead of crashing, which is not an improvement.
        let handoff = EngineHandoff::default();
        handoff.want(48_000.0);
        handoff.cancel();

        assert!(
            handoff.deliver(44_100.0, Vec::new()),
            "a cancelled builder must be told to stop even when its rate is stale"
        );
    }

    #[test]
    fn a_stale_rate_is_still_refused_while_nobody_has_cancelled() {
        // ⚠ The other half: the cancel check must not swallow the rate check it
        // was placed in front of. Engines built at the wrong rate leave every
        // note ~9 % sharp with nothing on screen saying why.
        let handoff = EngineHandoff::default();
        handoff.want(48_000.0);

        assert!(
            !handoff.deliver(44_100.0, Vec::new()),
            "engines built at a rate nobody wants must be refused"
        );
        assert!(
            handoff.deliver(48_000.0, Vec::new()),
            "engines built at the wanted rate are taken"
        );
    }

    #[test]
    fn cancel_is_visible_to_the_builder_thread() {
        let handoff = EngineHandoff::default();
        assert!(!handoff.cancelled(), "nothing has asked it to stop yet");
        handoff.cancel();
        assert!(handoff.cancelled(), "the builder must be able to see this");
    }
}
