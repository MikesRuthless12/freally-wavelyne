//! Handing a new plan to the audio thread, and taking the old one back.
//!
//! ⛔ **Ownership is transferred, not shared.** The scheduler builds a
//! [`RenderPlan`], posts it, and never touches it again. The audio thread takes
//! it, renders from it, and when the next one arrives puts the old one back for
//! the scheduler to free. At no point do two threads hold the same plan, and at
//! no point does the audio thread allocate or deallocate.
//!
//! ## Why not `Arc<RenderPlan>`
//!
//! Because dropping the last `Arc` **deallocates**, and with a shared handle
//! there is no way to know which thread is holding the last one. The version of
//! this that "works" in a prototype is an `ArcSwap`: the audio thread loads a
//! guard each block, and the day the scheduler happens to drop its reference
//! first, the audio thread runs `free()` inside the callback. It is intermittent,
//! it depends on timing, and it presents as a click that nobody can reproduce.
//!
//! ⚠ `ArcSwap::load` also keeps its protection slots in thread-local storage,
//! which is allocated on first use *per thread* — so the very first block on the
//! audio thread can allocate even when everything else is right.
//!
//! ## The protocol
//!
//! Two slots, one plan each, and one rule that makes the whole thing safe:
//!
//! ```text
//!   scheduler                            audio thread
//!   ─────────                            ────────────
//!   publish(plan) ──▶ [ incoming ] ──▶ take()      (only if [outgoing] is free)
//!   collect()     ◀── [ outgoing ] ◀── the plan it was already holding
//! ```
//!
//! ⛔ **The audio thread only takes a new plan when it has somewhere to put the
//! old one.** If `outgoing` is still full — the scheduler has not collected yet
//! — it keeps rendering the plan it has and tries again next block, five
//! milliseconds later. That is what removes the last place a `free()` could have
//! been forced onto the callback: there is never an old plan it has to get rid
//! of and nowhere to put.
//!
//! ## The unsafe
//!
//! ⛔ **This module is the second place in the workspace where `unsafe` is
//! allowed, and the workspace `Cargo.toml` names it.** `unsafe_code` is a
//! workspace warning and CI runs `-D warnings`, so this is a deliberate,
//! reviewed exception rather than an omission. It is confined to four operations
//! on raw pointers, all in this file:
//!
//! - `Box::into_raw` on publish — the scheduler gives up ownership.
//! - `Box::from_raw` in `collect` and in `Drop` — the scheduler takes it back.
//! - `Box::from_raw` in `publish` when it displaces a plan the audio thread
//!   never took, which is still the scheduler's.
//!
//! The invariant every one of them rests on: **a raw pointer in a slot is owned
//! by exactly one side at a time, and `swap` is what transfers it.** An
//! `AtomicPtr::swap` cannot hand the same pointer to two callers, so a pointer
//! that came out of a slot is exclusively the caller's — which is precisely what
//! `Box::from_raw` requires.
//!
//! ⚠ **Single producer, single consumer, and it is not a suggestion.** Two
//! schedulers publishing into one slot would both see `null` and both leak; two
//! audio threads taking would be fine but there is only ever one. The types
//! enforce it: [`Scheduler`] and [`AudioSide`] are separate, neither is `Clone`,
//! and [`channel`] is the only way to make either.
//!
//! ## Why it is generic
//!
//! ⛔ **Because the render plan is not the only thing the audio thread has to
//! be handed.** The transport needs the project's tempo map and metre map, and
//! both are `Vec`-backed — so swapping one on the audio thread would allocate
//! and free there, which is the single rule this crate has. The alternative was
//! a second module with a second copy of the `unsafe`, and the workspace names
//! this file as the one place it is allowed. ⚠ Generic over the payload,
//! rather than over the protocol: the protocol is the part that was expensive
//! to get right, and there is still exactly one of it.

// ⛔ See the module comment. Confined to raw-pointer ownership transfer, which
// is the whole reason this module exists as its own file rather than as a
// function in `graph.rs`.
#![allow(unsafe_code)]

use std::sync::atomic::{AtomicPtr, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::graph::RenderPlan;

/// ⛔⛔ **WHAT A PAYLOAD DOES AT THE TWO MOMENTS IT CHANGES HANDS** — ST1.
///
/// ▶ **Why the protocol grew a hook.** A render plan used to be a thing the
/// audio thread simply swapped for the next one, and so every stock device in
/// it — every reverb tail, every held voice — died at every swap. The running
/// devices must be MOVED into the plan that replaces them, and there are exactly
/// two places that can be done safely:
///
/// - [`Self::before_publish`] — the scheduler thread, inside [`Scheduler::publish`],
///   before the new payload is visible. It may allocate and free. It is handed a
///   payload that was published and never taken, if there is one, which is the
///   only way a device built for a plan nobody heard survives to the next.
/// - [`Self::take_over`] — **the audio thread**, inside
///   [`AudioSide::take_pending`], with the payload being replaced. ⛔ It must not
///   allocate, free or lock: pointer moves only.
///
/// ⚠ Both default to nothing, which is right for the transport's timing maps.
pub trait Handover: Send + Sized {
    /// ⛔ What the scheduler remembers about the last payload it published,
    /// kept under its own lock, off the audio thread.
    type Memory: Default + Send;

    /// The scheduler thread, before `self` is posted. `displaced` was posted
    /// earlier and never taken.
    fn before_publish(&mut self, _displaced: Option<&mut Self>, _memory: &mut Self::Memory) {}

    /// ⛔ **The audio thread**, as `self` replaces `old`. Allocates nothing.
    fn take_over(&mut self, _old: &mut Self) {}
}

/// ⚠ The transport's maps are swapped whole by the engine; nothing is carried.
impl Handover for crate::transport::Timing {
    type Memory = ();
}

/// The two slots, shared between the two halves.
#[derive(Debug)]
struct Slots<T> {
    /// Scheduler → audio thread. `null` when there is nothing new.
    incoming: AtomicPtr<T>,
    /// Audio thread → scheduler. `null` when there is nothing to free.
    outgoing: AtomicPtr<T>,
    /// How many plans the audio thread has actually started rendering.
    ///
    /// ⚠ **A counter rather than a flag**, so a caller can tell "the swap has
    /// not happened yet" from "it happened and then another one did". A settings
    /// panel that waits for a rebuild needs the difference.
    generation: AtomicU64,
    /// How many times a swap was deferred because `outgoing` was still full.
    ///
    /// ⛔ Reported, never smoothed (Build Philosophy §5). A rising number here
    /// means the scheduler is not collecting, and the symptom without it is
    /// "my fader changes take a second to apply, sometimes".
    deferred: AtomicU64,
}

/// The scheduler's half. ⛔ Never touched from the audio thread.
///
/// ⚠ `memory` is a `Mutex` and that is allowed here and only here: nothing on
/// the audio thread can reach a `Scheduler`.
#[derive(Debug)]
pub struct Scheduler<T: Handover> {
    slots: Arc<Slots<T>>,
    memory: Mutex<T::Memory>,
}

/// The audio thread's half. ⛔ Never touched from anywhere else.
///
/// ⚠ Not `Clone`, and it holds the current plan by value. Two of these would be
/// two threads believing they owned one plan.
#[derive(Debug)]
pub struct AudioSide<T> {
    slots: Arc<Slots<T>>,
    current: Option<Box<T>>,
}

/// Creates the pair. There is no other way to make either half.
/// ⛔ `T: Send`, and the bound is not decoration.
///
/// `Slots<T>`'s only fields are `AtomicPtr<T>` and `AtomicU64`, and
/// `AtomicPtr<T>` is `Send + Sync` for **every** `T` — so `Scheduler<T>` and
/// `AudioSide<T>` are auto-`Send` even when `T` is not, and a `channel::<Rc<_>>()`
/// would carry a non-atomically-refcounted value across threads. That could not
/// arise while the payload was fixed to `RenderPlan`; making the protocol
/// generic opened it. ⚠ Found by the Phase Gate security review, which was
/// right that no input can reach it today and right that it costs nothing to
/// close permanently.
#[must_use]
pub fn channel<T: Handover>() -> (Scheduler<T>, AudioSide<T>) {
    let slots = Arc::new(Slots {
        incoming: AtomicPtr::new(std::ptr::null_mut()),
        outgoing: AtomicPtr::new(std::ptr::null_mut()),
        generation: AtomicU64::new(0),
        deferred: AtomicU64::new(0),
    });
    (
        Scheduler {
            slots: Arc::clone(&slots),
            memory: Mutex::new(T::Memory::default()),
        },
        AudioSide {
            slots,
            current: None,
        },
    )
}

impl<T: Handover> Scheduler<T> {
    /// Posts a plan for the audio thread to pick up at its next block.
    ///
    /// ⚠ **It replaces anything the audio thread has not taken yet**, and frees
    /// that immediately. Two publishes between two blocks is ordinary — a user
    /// dragging a fader that rebuilds the graph — and queueing them would mean
    /// the audio thread walking through a backlog of plans nobody wants any more.
    /// The newest plan is the only correct one.
    ///
    /// ⛔⛔ **The untaken plan is taken back FIRST, and handed to the new one
    /// before it is freed** — ST1. It may own devices built for it that the new
    /// plan expects to inherit; freeing it before [`Handover::before_publish`]
    /// ran would reset them. ⚠ Between the two swaps `incoming` is null, which
    /// the audio thread reads as "nothing new" — never as a half-made plan.
    pub fn publish(&self, mut plan: Box<T>) {
        // ⛔⛔ **Publishers take turns, for the whole publish** (Gemini's
        // review, S-3). `Scheduler` is `Sync`, and the lock used to cover only
        // `before_publish`: two threads each took `incoming` before the other
        // had stored, and the second freed the first's plan as `previous`,
        // never handed on and with no edge to the thread that wrote it.
        //
        // ⚠ A poisoned lock is a scheduler that panicked mid-publish; the
        // memory is still the best description there is.
        let mut memory = self
            .memory
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // ⛔ Safe for the reason `collect` is: `swap` handed this pointer to
        // exactly one caller, and a plan still in `incoming` was never seen by
        // the audio thread, which only ever *takes* from it.
        let displaced = self
            .slots
            .incoming
            .swap(std::ptr::null_mut(), Ordering::AcqRel);
        let mut displaced = (!displaced.is_null()).then(|| unsafe { Box::from_raw(displaced) });
        plan.before_publish(displaced.as_deref_mut(), &mut memory);
        let raw = Box::into_raw(plan);
        // `Release`: everything written into the plan must be visible to the
        // thread that acquires this pointer; `Acquire`, for whatever this
        // swap hands back.
        let previous = self.slots.incoming.swap(raw, Ordering::AcqRel);
        drop(memory);
        if !previous.is_null() {
            // ⚠ Unreachable now publishers take turns and the audio thread only
            // takes, but never leaked if it were reached.
            drop(unsafe { Box::from_raw(previous) });
        }
        // ⛔ Freed HERE, on this thread, with whatever nobody inherited.
        drop(displaced);
    }

    /// Frees any plan the audio thread has finished with.
    ///
    /// ⛔ **Call this regularly**, not only before publishing. The audio thread
    /// refuses to swap while `outgoing` is full, so a scheduler that never
    /// collects makes every later publish take effect one block late — or, if it
    /// publishes twice, not at all until somebody collects. [`Scheduler::deferred`]
    /// is the number that shows it happening.
    ///
    /// Returns how many plans were freed.
    pub fn collect(&self) -> usize {
        let retired = self
            .slots
            .outgoing
            .swap(std::ptr::null_mut(), Ordering::Acquire);
        if retired.is_null() {
            return 0;
        }
        // ⛔ Safe for the same reason: `swap` gave this pointer to one caller,
        // and the audio thread put it there precisely to give it up.
        drop(unsafe { Box::from_raw(retired) });
        1
    }

    /// How many plans the audio thread has started rendering.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.slots.generation.load(Ordering::Acquire)
    }

    /// How many swaps were deferred for want of a free retirement slot.
    ///
    /// ⚠ A non-zero value is not a fault on its own — one deferral means a
    /// publish landed between two blocks and the next block took it. A number
    /// that keeps climbing means nothing is calling [`Scheduler::collect`].
    #[must_use]
    pub fn deferred(&self) -> u64 {
        self.slots.deferred.load(Ordering::Acquire)
    }

    /// Is there a plan posted that the audio thread has not taken yet?
    #[must_use]
    pub fn has_pending(&self) -> bool {
        !self.slots.incoming.load(Ordering::Acquire).is_null()
    }
}

impl<T: Handover> Drop for Scheduler<T> {
    /// ⚠ Frees whatever is still in either slot.
    ///
    /// ⛔ Without this, shutting down with a plan in flight leaks it — which a
    /// leak checker finds and which, more importantly, means the `Drop` on the
    /// plan's scratch never runs. It is the scheduler that does it and not
    /// `AudioSide`, because by the time either is dropping the audio thread has
    /// been stopped.
    fn drop(&mut self) {
        for slot in [&self.slots.incoming, &self.slots.outgoing] {
            let raw = slot.swap(std::ptr::null_mut(), Ordering::Acquire);
            if !raw.is_null() {
                drop(unsafe { Box::from_raw(raw) });
            }
        }
    }
}

impl<T: Handover> AudioSide<T> {
    /// Picks up a new plan if one is waiting. ⛔ **Allocates nothing.**
    ///
    /// Call this once at the top of every block, before rendering. Returns
    /// `true` if a swap happened.
    ///
    /// ⚠ It is deliberately not part of `render`: a caller that wants to render
    /// two blocks from one plan — the offline bounce in Phase 5 — must be able
    /// to say so.
    pub fn take_pending(&mut self) -> bool {
        // ⛔ **The retirement slot is checked FIRST.** Taking a plan we have
        // nowhere to put the old one would leave the audio thread holding a
        // `Box` it must drop, and dropping it here is the `free()` inside the
        // callback that this whole module is arranged to prevent.
        if self.current.is_some() && !self.slots.outgoing.load(Ordering::Relaxed).is_null() {
            // ⚠ Only counted when there is genuinely something waiting. A
            // deferral nobody was asking for is not a deferral.
            if !self.slots.incoming.load(Ordering::Relaxed).is_null() {
                self.slots.deferred.fetch_add(1, Ordering::Relaxed);
            }
            return false;
        }

        let raw = self
            .slots
            .incoming
            .swap(std::ptr::null_mut(), Ordering::Acquire);
        if raw.is_null() {
            return false;
        }

        // ⛔ Safe: `swap` handed this to exactly one caller, and the scheduler
        // never reads `incoming` back except to displace an untaken plan — which
        // it can no longer do, because the slot is null now.
        let mut plan = unsafe { Box::from_raw(raw) };

        // ⛔⛔ **THE RUNNING DEVICES MOVE INTO THE NEW PLAN HERE** — ST1. Pointer
        // moves between two plans this thread owns; see `Handover::take_over`.
        // Without it every stock device in the session was reset at every swap.
        if let Some(old) = self.current.as_deref_mut() {
            plan.take_over(old);
        }

        if let Some(old) = self.current.replace(plan) {
            // ⛔ **`into_raw`, not `drop`.** This is the line that keeps the
            // deallocator off the audio thread: the old plan is handed back as a
            // pointer and the scheduler frees it. The check at the top of this
            // function is what guarantees the slot is empty to receive it.
            let previous = self
                .slots
                .outgoing
                .swap(Box::into_raw(old), Ordering::Release);
            debug_assert!(
                previous.is_null(),
                "the retirement slot was occupied after the guard said it was free"
            );
        }

        self.slots.generation.fetch_add(1, Ordering::Release);
        true
    }

    /// The plan currently being rendered, if one has arrived.
    #[must_use]
    pub fn current(&mut self) -> Option<&mut T> {
        self.current.as_deref_mut()
    }
}

impl Scheduler<RenderPlan> {
    /// ⛔⛔ **What the next plan may carry** — ST1. A snapshot of the last
    /// published plan's devices, for `Mixer::to_graph_carrying`.
    ///
    /// ⚠ **Build and publish under ONE hold of whatever lock guards this
    /// scheduler** (the seam's `Audio::scheduler`), so no other plan is published
    /// between the snapshot and the plan built from it. It is not a correctness
    /// requirement — `publish` resolves every carried device against what is
    /// really there and a device it cannot find is rebuilt on the next plan —
    /// but it is the difference between carrying and a one-plan gap.
    #[must_use]
    pub fn carry(&self) -> crate::rack::Carry {
        self.memory
            .lock()
            .map(|memory| memory.clone())
            .unwrap_or_default()
    }

    /// ⛔ **Does the playing plan need one more build?** See
    /// [`crate::rack::Carry::latency_moved`]. Off the audio thread; the seam
    /// polls it.
    #[must_use]
    pub fn latency_moved(&self) -> bool {
        self.memory
            .lock()
            .is_ok_and(|memory| memory.latency_moved())
    }
}

// ⛔ **Rendering is the render plan's, not the protocol's.** The handover is
// generic because the transport's tempo map travels the same way; nothing else
// that crosses this channel has a `process`.
impl AudioSide<RenderPlan> {
    /// Renders one block from the current plan, or silence if there is none.
    ///
    /// ⛔ **Allocates nothing, on either path.** "No plan yet" is a real state —
    /// the device opens before the project is loaded — and it renders silence
    /// rather than waiting for something.
    pub fn render(
        &mut self,
        input: &[f32],
        input_channels: u16,
        output: &mut [f32],
        output_channels: u16,
        frames: usize,
        meters: &crate::meter::Meters,
        taps: &crate::taps::Taps,
    ) -> usize {
        match self.current.as_deref_mut() {
            Some(plan) => plan.process(
                input,
                input_channels,
                output,
                output_channels,
                frames,
                meters,
                taps,
            ),
            // ⚠ **No re-clear.** `engine::render_block` has already silenced the
            // whole buffer, so zeroing it again is a second pass over it for
            // nothing — every block, for as long as no graph has arrived.
            None => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{GraphBuilder, NodeKind, PanLaw};

    fn plan(gain: f32) -> Box<RenderPlan> {
        let mut builder = GraphBuilder::new();
        let capture = builder.add(NodeKind::Capture { channel: 0 }, &[]);
        let fader = builder.add(
            NodeKind::Gain {
                gain,
                pan: 0.0,
                pan_law: PanLaw::Balance,
                automation: None,
                balance: None,
            },
            &[capture],
        );
        builder.add(NodeKind::Emit { channel: 0 }, &[fader]);
        Box::new(builder.build(64).expect("builds"))
    }

    fn rendered_gain(audio: &mut AudioSide<RenderPlan>) -> f32 {
        let input = [1.0_f32; 4];
        let mut output = [0.0_f32; 4];
        audio.render(
            &input,
            1,
            &mut output,
            1,
            4,
            &crate::meter::Meters::new(0),
            &crate::taps::Taps::none(),
        );
        output[0]
    }

    #[test]
    fn with_no_plan_it_renders_nothing_rather_than_waiting() {
        // ⚠ **`render` no longer clears the buffer, and that is the change.**
        // `engine::render_block` silences the whole block before it walks the
        // spans, so a second pass here was zeroing an already-zeroed buffer
        // every block for as long as no graph had arrived. What matters is that
        // "no plan" is a real state that renders **nothing** and does not wait.
        let (_scheduler, mut audio) = channel();
        let mut output = [0.7_f32; 8];
        assert_eq!(
            audio.render(
                &[],
                0,
                &mut output,
                1,
                8,
                &crate::meter::Meters::new(0),
                &crate::taps::Taps::none(),
            ),
            0
        );
    }

    /// ⛔ Gemini's review (2026-12-01), S-3: `Scheduler` is `Sync`, and two
    /// threads publishing at once each took `incoming` before the other had
    /// stored. The second then freed the first's plan as `previous`: never
    /// handed to its `before_publish` (whatever devices it owned were reset),
    /// and freed through a `Release`-only swap with no edge to the thread that
    /// wrote it. Publishers take turns now, so every plan nobody rendered is
    /// handed on.
    ///
    /// ⚠ The second publish starts once the first is inside its own (it says
    /// so from `before_publish`), never after a fixed sleep: GitHub's Windows
    /// runner started the first thread more than 20 ms late (2026-12-07, run
    /// 47930528378), the second published first, and the test read `[2]`.
    #[test]
    fn two_threads_publishing_at_once_hand_the_first_plan_on() {
        use std::sync::Mutex as StdMutex;

        struct Slow {
            id: u32,
            handed: Arc<StdMutex<Vec<u32>>>,
            inside: Option<std::sync::mpsc::Sender<()>>,
        }
        impl Handover for Slow {
            type Memory = ();
            fn before_publish(&mut self, displaced: Option<&mut Self>, _memory: &mut ()) {
                if let Some(old) = displaced {
                    self.handed.lock().expect("lock").push(old.id);
                }
                if let Some(inside) = self.inside.take() {
                    inside.send(()).expect("the test is waiting");
                }
                std::thread::sleep(std::time::Duration::from_millis(60));
            }
        }

        let handed = Arc::new(StdMutex::new(Vec::new()));
        let (scheduler, _audio) = channel::<Slow>();
        let (inside, first_is_inside) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let first = Box::new(Slow {
                id: 1,
                handed: Arc::clone(&handed),
                inside: Some(inside),
            });
            scope.spawn(|| scheduler.publish(first));
            first_is_inside.recv().expect("the first publish began");
            scheduler.publish(Box::new(Slow {
                id: 2,
                handed: Arc::clone(&handed),
                inside: None,
            }));
        });
        assert_eq!(
            *handed.lock().expect("lock"),
            vec![1],
            "the first plan was freed without being handed to the second"
        );
    }

    #[test]
    fn a_published_plan_is_picked_up_at_the_next_block() {
        let (scheduler, mut audio) = channel();
        scheduler.publish(plan(0.5));
        assert!(scheduler.has_pending());

        assert!(audio.take_pending());
        assert!(!scheduler.has_pending());
        assert!((rendered_gain(&mut audio) - 0.5).abs() < 1e-6);
        assert_eq!(scheduler.generation(), 1);
    }

    #[test]
    fn taking_when_there_is_nothing_new_changes_nothing() {
        let (scheduler, mut audio) = channel();
        scheduler.publish(plan(0.5));
        assert!(audio.take_pending());
        assert!(!audio.take_pending());
        assert_eq!(scheduler.generation(), 1);
    }

    #[test]
    fn the_old_plan_goes_back_to_the_scheduler_to_be_freed() {
        let (scheduler, mut audio) = channel();
        scheduler.publish(plan(0.5));
        audio.take_pending();

        scheduler.publish(plan(0.25));
        assert!(audio.take_pending());
        assert!((rendered_gain(&mut audio) - 0.25).abs() < 1e-6);

        // ⛔ The old plan is waiting for the scheduler, not dropped by the audio
        // thread. This assertion is the difference between the design and the
        // one that calls `free()` in the callback.
        assert_eq!(scheduler.collect(), 1);
        assert_eq!(scheduler.collect(), 0);
    }

    #[test]
    fn a_swap_is_deferred_rather_than_forced_when_nothing_has_collected() {
        // ⛔ THE case the whole protocol is built around. Watched failing: with
        // the retirement check at the top of `take_pending` removed, the second
        // swap succeeds — and the audio thread is left holding a `Box` it has to
        // drop, which is `free()` inside the callback.
        let (scheduler, mut audio) = channel();
        scheduler.publish(plan(1.0));
        audio.take_pending();

        scheduler.publish(plan(0.5));
        assert!(audio.take_pending(), "the first retirement slot was free");

        scheduler.publish(plan(0.25));
        // Nothing has collected, so the slot is still full.
        assert!(
            !audio.take_pending(),
            "it swapped with nowhere to retire to"
        );
        assert_eq!(scheduler.deferred(), 1);
        // ⚠ Still rendering the plan it has — the correct behaviour. A deferred
        // swap is a fader change arriving one block late, not a dropout.
        assert!((rendered_gain(&mut audio) - 0.5).abs() < 1e-6);

        // Collect, and the next block takes it.
        assert_eq!(scheduler.collect(), 1);
        assert!(audio.take_pending());
        assert!((rendered_gain(&mut audio) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn deferral_is_not_counted_when_there_was_nothing_to_take() {
        let (scheduler, mut audio) = channel();
        scheduler.publish(plan(1.0));
        audio.take_pending();
        scheduler.publish(plan(0.5));
        audio.take_pending(); // fills the retirement slot

        // The slot is full, but nothing is waiting. That is not a deferral.
        assert!(!audio.take_pending());
        assert_eq!(scheduler.deferred(), 0);
    }

    #[test]
    fn publishing_twice_before_a_block_keeps_only_the_newest() {
        // ⚠ A user dragging a fader that rebuilds the graph. Queueing every
        // intermediate plan would have the audio thread walking a backlog
        // nobody wants; the newest is the only correct one.
        let (scheduler, mut audio) = channel();
        scheduler.publish(plan(0.5));
        scheduler.publish(plan(0.25));
        assert!(audio.take_pending());
        assert!((rendered_gain(&mut audio) - 0.25).abs() < 1e-6);
        // Nothing was retired: the displaced plan was never taken, so the
        // scheduler freed it on the spot.
        assert_eq!(scheduler.collect(), 0);
        assert_eq!(scheduler.generation(), 1);
    }

    #[test]
    fn the_first_plan_retires_nothing() {
        let (scheduler, mut audio) = channel();
        scheduler.publish(plan(1.0));
        audio.take_pending();
        assert_eq!(scheduler.collect(), 0, "there was no previous plan");
    }

    #[test]
    fn dropping_the_scheduler_frees_a_plan_still_in_flight() {
        // ⛔ Shutting down between a publish and a block. Without the `Drop`
        // impl this leaks the plan and its scratch, and the leak is invisible
        // because the process is exiting anyway — until the day the engine is
        // restarted rather than the process.
        let (scheduler, mut audio) = channel();
        scheduler.publish(plan(1.0));
        audio.take_pending();
        scheduler.publish(plan(0.5));
        audio.take_pending();
        // One plan in `outgoing`, one still owned by `audio`.
        drop(scheduler);
        drop(audio);
        // Reaching here without a double free or a leak under Miri is the test.
    }

    #[test]
    fn generation_counts_swaps_so_a_caller_can_wait_for_one() {
        let (scheduler, mut audio) = channel();
        assert_eq!(scheduler.generation(), 0);
        scheduler.publish(plan(1.0));
        audio.take_pending();
        assert_eq!(scheduler.generation(), 1);
        scheduler.collect();
        scheduler.publish(plan(0.5));
        audio.take_pending();
        // ⚠ A counter, not a flag: "it swapped, and then it swapped again" is a
        // different answer from "it swapped" and a settings panel needs it.
        assert_eq!(scheduler.generation(), 2);
    }
}
