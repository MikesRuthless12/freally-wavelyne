//! ⛔ **THE gate.** The audio thread allocates nothing, and this is what proves
//! it rather than a rule in a document that everybody agrees with and nobody can
//! check.
//!
//! Build Philosophy §3 says the callback allocates nothing, locks nothing and
//! blocks nothing. Two of those three are visible in review — a `Mutex` and a
//! `println!` are words you can search for. Allocation is not: `Vec::push` on a
//! vector with spare capacity is free and on a full one is a `malloc`,
//! `format!` allocates, `collect()` allocates, `Box::new` allocates, and every
//! one of them looks exactly like ordinary Rust. The only way to know is to
//! count.
//!
//! ⛔ **It is written in Phase 2, before the graph gets complicated**, and the
//! guide says why: retrofitting it means auditing twelve phases of code instead
//! of one, and by then the first offender has been there long enough that
//! removing it is a redesign.
//!
//! ## How the counting works
//!
//! A global allocator wrapping the system one, with a counter that is **armed**
//! rather than always on. Test harnesses allocate constantly — the harness
//! itself, the panic machinery, `Vec`s in the test body — so a counter that ran
//! all the time would count all of that and never be zero. `armed()` opens a
//! window around exactly the call being measured.
//!
//! ⛔ **The arm flag AND the counters are all thread-local**, and getting that
//! half-right is how this file broke itself.
//!
//! The first version had a thread-local flag and two **global** `AtomicUsize`
//! counters, with a comment saying that pairing was "what makes this work under
//! `cargo test`'s thread pool". It is not, and the comment was simply wrong. The
//! flag decides *whether* to count; the counter is *where the count goes*. With
//! a shared destination, two tests in armed windows at the same moment write
//! into the same numbers — and `armed()` zeroes them on entry, so one test's
//! reset lands in the middle of another's window.
//!
//! It surfaced as `a_hundred_blocks_allocate_nothing` reporting *"allocated 0
//! and freed 1"* on a run where nothing had changed in the code under test. ⚠
//! That is the worst possible failure for a gate: intermittent, unrelated to the
//! thing being measured, and it teaches everyone to press re-run. Per-thread
//! counters remove the shared state entirely rather than synchronising it.
//!
//! ⚠ All three are `const`-initialised, so touching them inside the allocator
//! hook cannot itself allocate — a lazily-initialised thread-local would recurse
//! into the allocator on first use, on the thread that is measuring it.
//!
//! ## Watched failing
//!
//! ⛔ Every assertion here was watched going red before it was allowed to go
//! green. The log is in `allocation_is_actually_detected`, which is a permanent
//! version of that check: it allocates on purpose inside an armed window and
//! fails if the counter does not notice. Without it, a broken allocator hook —
//! a `#[global_allocator]` that stops being registered, a `cfg` that excludes
//! it — turns every other test in this file into a green test of nothing.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::time::Instant;

use wavelyne_audio::engine::{render_block, Block, Controls, RecordTap};
use wavelyne_audio::graph::{GraphBuilder, NodeKind, PanLaw, RenderPlan};
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::NoVoices;
use wavelyne_audio::record::{Arm, SampleRing};
use wavelyne_audio::schedule::{self, AudioSide};
use wavelyne_audio::transport::{LoopRegion, Timing, Transport};

// ⚠ An integration test binary links the whole crate's dependency list, so
// `unused_crate_dependencies` fires on every dependency this particular test
// does not name — and CI runs clippy with `-D warnings`. These three lines are
// the documented way to say "linked, deliberately not used here". ⛔ They are
// not an `#[allow]`: keeping the lint on means a dependency that becomes
// genuinely unused *by the library* is still a build failure.
use cpal as _;
use crossbeam_channel as _;
use flacenc as _;
use midir as _;
use wavelyne_studio as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
#[cfg(target_os = "windows")]
use windows as _;

// ─────────────────────────────────────────────────────────────────────────────
// The counting allocator
// ─────────────────────────────────────────────────────────────────────────────

thread_local! {
    /// Is this thread inside a measured window?
    static ARMED: Cell<bool> = const { Cell::new(false) };

    /// Allocations seen while this thread was armed.
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };

    /// Frees seen while this thread was armed.
    ///
    /// ⚠ A deallocation on the audio thread is as forbidden as an allocation,
    /// and it is the one people forget — dropping a `Box` is a free and nothing
    /// in the source says "allocate".
    static DEALLOCATIONS: Cell<usize> = const { Cell::new(0) };

    /// Bytes this thread holds that it took while armed: what was allocated less
    /// what was freed. ⚠ Signed: a window may free what was taken before it.
    static HELD: Cell<isize> = const { Cell::new(0) };
}

/// Adds one to a thread-local counter, from inside the allocator hook.
///
/// ⛔ `try_with`, not `with`. A thread-local is unavailable while the thread is
/// being torn down, and `with` **panics** there — inside the global allocator,
/// during unwinding, which aborts the process. The count is worthless at that
/// point anyway; what matters is that the allocation still happens.
fn bump(counter: &'static std::thread::LocalKey<Cell<usize>>) {
    let _ = counter.try_with(|cell| cell.set(cell.get() + 1));
}

/// Adds `bytes` taken (or, negative, given back) to what this thread holds. ⚠
/// `try_with`, for the reason [`bump`] gives.
fn weigh(taken: usize, given: usize) {
    let signed = |bytes: usize| isize::try_from(bytes).unwrap_or(isize::MAX);
    let _ = HELD.try_with(|cell| cell.set(cell.get() + signed(taken) - signed(given)));
}

/// Is this thread armed? ⚠ `false` if the thread-local is gone, for the same
/// reason as [`bump`].
fn is_armed() -> bool {
    ARMED.try_with(Cell::get).unwrap_or(false)
}

struct CountingAllocator;

// ⛔ `unsafe impl` is required by `GlobalAlloc` itself; every method here just
// forwards to `System` after bumping a counter.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if is_armed() {
            bump(&ALLOCATIONS);
            weigh(layout.size(), 0);
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if is_armed() {
            bump(&DEALLOCATIONS);
            weigh(0, layout.size());
        }
        unsafe { System.dealloc(ptr, layout) }
    }

    // ⛔ `realloc` is NOT left to the default implementation. The default calls
    // `alloc` then `dealloc`, which this hook would see — but only *sometimes*:
    // an allocator that can grow in place returns without calling either, and
    // `Vec::push` on a nearly-full vector is exactly that case. Counting it
    // here means a grow-in-place is caught too.
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if is_armed() {
            bump(&ALLOCATIONS);
            weigh(new_size, layout.size());
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if is_armed() {
            bump(&ALLOCATIONS);
            weigh(layout.size(), 0);
        }
        unsafe { System.alloc_zeroed(layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// What happened inside one measured window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Counted {
    allocations: usize,
    deallocations: usize,
}

impl Counted {
    fn is_clean(self) -> bool {
        self.allocations == 0 && self.deallocations == 0
    }
}

/// Runs `body` with the counter armed, and reports what it did.
///
/// ⚠ **Nothing between `set(true)` and `set(false)` may allocate except the code
/// under test.** That includes the closure's own captures, which is why callers
/// build everything they need *before* calling this.
fn armed<T>(body: impl FnOnce() -> T) -> (T, Counted) {
    ALLOCATIONS.with(|cell| cell.set(0));
    DEALLOCATIONS.with(|cell| cell.set(0));

    ARMED.with(|flag| flag.set(true));
    let value = body();
    ARMED.with(|flag| flag.set(false));

    (
        value,
        Counted {
            allocations: ALLOCATIONS.with(Cell::get),
            deallocations: DEALLOCATIONS.with(Cell::get),
        },
    )
}

/// Runs `body` with the counter armed, and reports the bytes it left held: what
/// it allocated less what it freed. ⚠ What it ASKED the allocator for, which is
/// what the process commits; a page never written is not yet in its working set.
fn weighed<T>(body: impl FnOnce() -> T) -> (T, isize) {
    HELD.with(|cell| cell.set(0));
    ARMED.with(|flag| flag.set(true));
    let value = body();
    ARMED.with(|flag| flag.set(false));
    (value, HELD.with(Cell::get))
}

// ─────────────────────────────────────────────────────────────────────────────
// Fixtures
// ─────────────────────────────────────────────────────────────────────────────

/// A plan shaped like a real session: `tracks` captures, each through a fader,
/// summed into a master fader, out to a stereo pair.
fn session(tracks: usize, frames: usize) -> Box<RenderPlan> {
    let mut builder = GraphBuilder::new();
    let mut faders = Vec::with_capacity(tracks);
    for index in 0..tracks {
        let capture = builder.add(
            NodeKind::Capture {
                channel: u16::try_from(index % 2).unwrap_or(0),
            },
            &[],
        );
        faders.push(builder.add(
            NodeKind::Gain {
                gain: 0.7,
                pan: 0.0,
                pan_law: PanLaw::Balance,
                automation: None,
                balance: None,
            },
            &[capture],
        ));
    }
    let bus = builder.add(NodeKind::Sum, &faders);
    let master = builder.add(
        NodeKind::Gain {
            gain: 0.9,
            pan: 0.0,
            pan_law: PanLaw::Balance,
            automation: None,
            balance: None,
        },
        &[bus],
    );
    builder.add(NodeKind::Emit { channel: 0 }, &[master]);
    builder.add(NodeKind::Emit { channel: 1 }, &[master]);
    // ⚠ `match` rather than `expect`: `allow-expect-in-tests` in `clippy.toml`
    // covers `#[test]` functions and `#[cfg(test)]` modules, and an integration
    // test's free helper is neither. The panic message is better anyway — it
    // names the build error instead of the word "builds".
    match builder.build(frames) {
        Ok(plan) => Box::new(plan),
        Err(error) => panic!("the session graph does not build: {error:?}"),
    }
}

/// A plan shaped like a session that is **playing**: `tracks` clip players, each
/// through a fader, summed into a master fader, out to a stereo pair.
///
/// ⛔ **TASK-053A's own requirement.** The roadmap is explicit: *"the counting
/// allocator over the new path, or the audio thread's one rule has been quietly
/// dropped."* `session` above builds captures, so every test in this file could
/// pass while clip playback allocated on every block — which is the shape of
/// gate that proves nothing about the code that was actually added.
fn playing_session(
    tracks: usize,
    frames: usize,
) -> (
    Box<RenderPlan>,
    std::sync::Arc<wavelyne_audio::player::PlayerBank>,
) {
    let bank = std::sync::Arc::new(wavelyne_audio::player::PlayerBank::new(tracks.max(1)));
    for slot in 0..tracks {
        if let Some(ring) = bank.ring(slot) {
            // ⚠ Filled here, off the measured window. A ring the callback
            // finds empty would take the underrun path and never exercise the
            // copy this test exists to measure.
            ring.push(&vec![0.25_f32; wavelyne_audio::player::RING_SAMPLES / 2]);
        }
    }

    let mut builder = GraphBuilder::new();
    let mut faders = Vec::with_capacity(tracks);
    for index in 0..tracks {
        let player = builder.add(
            NodeKind::Player {
                slot: u32::try_from(index).unwrap_or(0),
            },
            &[],
        );
        faders.push(builder.add(
            NodeKind::Gain {
                gain: 0.7,
                pan: 0.0,
                pan_law: PanLaw::Balance,
                automation: None,
                balance: None,
            },
            &[player],
        ));
    }
    let bus = builder.add(NodeKind::Sum, &faders);
    let master = builder.add(
        NodeKind::Gain {
            gain: 0.9,
            pan: 0.0,
            pan_law: PanLaw::Balance,
            automation: None,
            balance: None,
        },
        &[bus],
    );
    builder.add(NodeKind::Emit { channel: 0 }, &[master]);
    builder.add(NodeKind::Emit { channel: 1 }, &[master]);

    match builder.build(frames) {
        Ok(mut plan) => {
            plan.set_players(std::sync::Arc::clone(&bank));
            // ⚠ Rolling: a stopped transport plays no clips, deliberately.
            plan.set_rolling(true);
            (Box::new(plan), bank)
        }
        Err(error) => panic!("the playing graph does not build: {error:?}"),
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ THE CANARY — without this, every test below is a test of nothing
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn allocation_is_actually_detected() {
    // ⛔ **TRAP 1, permanently.** If `#[global_allocator]` stops being applied —
    // a `cfg`, a feature, a second allocator winning, a harness change — every
    // other assertion in this file silently becomes "zero allocations were
    // counted because nothing counts allocations". This is the one test that
    // fails in that world.
    let (_, counted) = armed(|| {
        let mut victim: Vec<u64> = Vec::new();
        for value in 0..64 {
            victim.push(value);
        }
        victim.len()
    });
    assert!(
        counted.allocations > 0,
        "the counting allocator did not see a Vec grow 64 times — it is not installed"
    );
}

#[test]
fn deallocation_is_actually_detected() {
    // The other half. Dropping a `Box` is a `free`, and a free on the audio
    // thread is exactly as forbidden as a malloc — it is the one people forget,
    // because nothing in the source says "allocate".
    let boxed: Box<[u8; 4096]> = Box::new([0; 4096]);
    let (_, counted) = armed(move || {
        drop(boxed);
    });
    assert!(
        counted.deallocations > 0,
        "the counting allocator did not see a Box drop — it is not installed"
    );
}

#[test]
fn the_arm_flag_closes_again() {
    // ⚠ A window that never closed would make every *later* test in this thread
    // count its own harness allocations and fail for no reason. Cheap to check,
    // and the failure it prevents is deeply confusing.
    let (_, _) = armed(|| ());
    // Allocate hard, outside any window. If the flag were stuck open this would
    // register, and every later test in this thread would fail for a reason that
    // has nothing to do with what it is testing.
    let mut noisy: Vec<u8> = Vec::new();
    for value in 0_u8..64 {
        noisy.push(value);
    }
    assert_eq!(noisy.len(), 64);
    assert_eq!(ALLOCATIONS.with(Cell::get), 0);
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ THE GATE
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn rendering_a_block_allocates_nothing() {
    let mut plan = session(16, 512);
    let input = vec![0.25_f32; 512 * 2];
    let mut output = vec![0.0_f32; 512 * 2];

    // ⚠ One block outside the window first. Nothing in `process` is lazy today,
    // but a first-call initialisation is the classic way this gate gets a
    // one-off allocation that only shows on the first block of a session — and
    // measuring the second block would hide it. So the *warm* call is measured
    // AND the cold one is measured separately, below.
    plan.process(
        &input,
        2,
        &mut output,
        2,
        512,
        &Meters::new(0),
        &wavelyne_audio::taps::Taps::none(),
    );

    let (frames, counted) = armed(|| {
        plan.process(
            &input,
            2,
            &mut output,
            2,
            512,
            &Meters::new(0),
            &wavelyne_audio::taps::Taps::none(),
        )
    });
    assert_eq!(frames, 512);
    assert!(
        counted.is_clean(),
        "process allocated {} and freed {} — Build Philosophy §3",
        counted.allocations,
        counted.deallocations
    );
}

#[test]
fn the_very_first_block_allocates_nothing_either() {
    // ⛔ The cold path, separately. A lazily-initialised anything inside
    // `process` would pass the warm test above and glitch the first block of
    // every session — which is the moment a producer presses play.
    let mut plan = session(16, 512);
    let input = vec![0.25_f32; 512 * 2];
    let mut output = vec![0.0_f32; 512 * 2];

    let (frames, counted) = armed(|| {
        plan.process(
            &input,
            2,
            &mut output,
            2,
            512,
            &Meters::new(0),
            &wavelyne_audio::taps::Taps::none(),
        )
    });
    assert_eq!(frames, 512);
    assert!(
        counted.is_clean(),
        "the first process call allocated {} and freed {}",
        counted.allocations,
        counted.deallocations
    );
}

#[test]
fn a_hundred_blocks_allocate_nothing() {
    // ⚠ One block could be clean by luck — a `Vec` with spare capacity does not
    // allocate until it runs out. A hundred is enough for any hidden growth to
    // cross a boundary.
    let mut plan = session(32, 256);
    let input = vec![0.1_f32; 256 * 2];
    let mut output = vec![0.0_f32; 256 * 2];
    plan.process(
        &input,
        2,
        &mut output,
        2,
        256,
        &Meters::new(0),
        &wavelyne_audio::taps::Taps::none(),
    );

    let (_, counted) = armed(|| {
        for _ in 0..100 {
            plan.process(
                &input,
                2,
                &mut output,
                2,
                256,
                &Meters::new(0),
                &wavelyne_audio::taps::Taps::none(),
            );
        }
    });
    assert!(
        counted.is_clean(),
        "100 blocks allocated {} and freed {}",
        counted.allocations,
        counted.deallocations
    );
}

#[test]
fn swapping_to_a_new_plan_allocates_nothing_and_frees_nothing() {
    // ⛔ **The whole reason `schedule.rs` exists.** The obvious implementation —
    // an `Arc<RenderPlan>` the audio thread loads each block — passes every
    // rendering test above and fails this one, because dropping the old plan is
    // a `free()` and the audio thread is sometimes the one holding the last
    // reference. Watched failing: replacing `Box::into_raw(old)` in
    // `take_pending` with `drop(old)` turns this red and nothing else.
    let (scheduler, mut audio): (_, AudioSide<RenderPlan>) = schedule::channel();
    scheduler.publish(session(8, 128));
    audio.take_pending();

    let input = vec![0.2_f32; 128 * 2];
    let mut output = vec![0.0_f32; 128 * 2];
    audio.render(
        &input,
        2,
        &mut output,
        2,
        128,
        &Meters::new(0),
        &wavelyne_audio::taps::Taps::none(),
    );

    // The scheduler builds the replacement — on this thread, before the window.
    scheduler.publish(session(9, 128));

    let (swapped, counted) = armed(|| {
        let swapped = audio.take_pending();
        audio.render(
            &input,
            2,
            &mut output,
            2,
            128,
            &Meters::new(0),
            &wavelyne_audio::taps::Taps::none(),
        );
        swapped
    });

    assert!(swapped, "the plan was not picked up");
    assert!(
        counted.is_clean(),
        "the swap allocated {} and freed {} — the old plan was dropped on the audio thread",
        counted.allocations,
        counted.deallocations
    );
}

#[test]
fn a_deferred_swap_allocates_nothing_either() {
    // The other branch of `take_pending`: nothing collected, so it declines.
    // ⚠ Bumping the deferral counter must not allocate, and neither must the
    // early return.
    let (scheduler, mut audio) = schedule::channel();
    scheduler.publish(session(4, 128));
    audio.take_pending();
    scheduler.publish(session(5, 128));
    audio.take_pending(); // fills the retirement slot
    scheduler.publish(session(6, 128));

    let (swapped, counted) = armed(|| audio.take_pending());
    assert!(!swapped, "it swapped with nowhere to retire to");
    assert!(counted.is_clean(), "a deferral allocated {counted:?}");
}

/// ⛔⛔ **THE AUDIO ↔ MIDI BALANCE GLIDING, AND A SWAP MID-GLIDE, ALLOCATE
/// NOTHING** — TASK-393B. The slider is read once a block from an atomic, each
/// side glides frame by frame, and a rebuilt plan takes over where the glide
/// stood: all of it on the audio thread, all of it under the counter.
#[test]
fn the_audio_midi_balance_gliding_allocates_nothing() {
    use wavelyne_audio::balance::{Balance, Side};

    /// A plan of an audio track and a MIDI track, each on its own side.
    fn balanced(slider: &std::sync::Arc<Balance>) -> Box<RenderPlan> {
        let mut builder = GraphBuilder::new();
        let mut faders = Vec::new();
        for side in [Side::Audio, Side::Midi] {
            let capture = builder.add(NodeKind::Capture { channel: 0 }, &[]);
            faders.push(builder.add(
                NodeKind::Gain {
                    gain: 0.7,
                    pan: 0.0,
                    pan_law: PanLaw::Balance,
                    automation: None,
                    balance: Some(side),
                },
                &[capture],
            ));
        }
        let bus = builder.add(NodeKind::Sum, &faders);
        builder.add(NodeKind::Emit { channel: 0 }, &[bus]);
        builder.add(NodeKind::Emit { channel: 1 }, &[bus]);
        match builder.build(128) {
            Ok(mut plan) => {
                plan.set_balance(std::sync::Arc::clone(slider));
                Box::new(plan)
            }
            Err(error) => panic!("the balanced graph does not build: {error:?}"),
        }
    }

    let slider = std::sync::Arc::new(Balance::new());
    let (scheduler, mut audio): (_, AudioSide<RenderPlan>) = schedule::channel();
    scheduler.publish(balanced(&slider));
    audio.take_pending();
    let input = vec![0.2_f32; 128 * 2];
    let mut output = vec![0.0_f32; 128 * 2];
    let meters = Meters::new(0);
    let taps = wavelyne_audio::taps::Taps::none();
    audio.render(&input, 2, &mut output, 2, 128, &meters, &taps);

    // ⚠ The slider moves and the replacement is built — on this thread,
    // before the window, as the seam does.
    slider.set(-1.0);
    scheduler.publish(balanced(&slider));

    let (_, counted) = armed(|| {
        audio.render(&input, 2, &mut output, 2, 128, &meters, &taps);
        let swapped = audio.take_pending();
        audio.render(&input, 2, &mut output, 2, 128, &meters, &taps);
        swapped
    });
    assert!(
        counted.is_clean(),
        "the balance's glide allocated {} and freed {} — Build Philosophy §3",
        counted.allocations,
        counted.deallocations
    );
}

#[test]
fn a_swap_that_carries_the_running_devices_allocates_nothing_and_frees_nothing() {
    // ⛔⛔ ST1. The swap now MOVES every running stock device from the old plan
    // into the new one — `Option::take` of a `Box`, the changed controls of an
    // effect moved with `set_param`, and the latency read back. All of it is on
    // the audio thread, so all of it is under the counter: a move that cloned,
    // a control list that grew, or an old slot dropped here instead of in the
    // scheduler would each show up as an allocation or a free.
    use wavelyne_audio::mixer::{ChainSlot, ChannelKind, Mixer, StockSlot};

    let slot = |type_id: &str, params: Vec<f64>, key: u8| -> ChainSlot {
        StockSlot {
            type_id: type_id.to_owned(),
            params,
            state: Vec::new(),
            samples: Vec::new(),
            key: Some([key; 16]),
        }
        .into()
    };
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(48_000.0);
    let vox = mixer.add(ChannelKind::Track, "Vox");
    let keys = mixer.add(ChannelKind::Track, "Keys");
    let chain = |mix: f64, cut: f64, lookahead: f64| -> Vec<ChainSlot> {
        let mut limiter = vec![-18.0, 4.0, 10.0, 100.0, 6.0, 0.0, 0.0, 0.0, 20.0];
        limiter.push(lookahead);
        vec![
            slot("channel_strip", vec![cut], 1),
            slot("compressor", limiter, 2),
            slot(
                "reverb",
                vec![
                    20.0, 4.0, 0.0, 80.0, 8.0, 1.2, 0.0, 100.0, 20.0, 20_000.0, 0.0, mix,
                ],
                3,
            ),
        ]
    };
    match mixer.get_mut(vox) {
        Some(strip) => {
            strip.input = Some(0);
            strip.monitor = true;
            strip.chain = chain(100.0, 20.0, 1.0);
        }
        None => panic!("the channel that was just added is not there"),
    }
    match mixer.get_mut(keys) {
        Some(strip) => {
            strip.notes = Some(0);
            strip.instrument = Some(slot("modelled_synth", Vec::new(), 4));
        }
        None => panic!("the channel that was just added is not there"),
    }

    let (scheduler, mut audio): (_, AudioSide<RenderPlan>) = schedule::channel();
    let publish = |mixer: &Mixer| {
        scheduler.collect();
        match mixer.to_graph_carrying(128, &mut NoVoices, scheduler.carry()) {
            Ok(plan) => scheduler.publish(Box::new(plan)),
            Err(error) => panic!("the plan did not build: {error:?}"),
        }
    };
    publish(&mixer);
    audio.take_pending();
    let input = vec![0.2_f32; 128];
    let mut output = vec![0.0_f32; 128 * 2];
    // ⚠ Built out here: a bank made inside `armed` is the fixture allocating,
    // not the swap — which is what the first run of this gate measured.
    let meters = Meters::new(4);
    audio.render(
        &input,
        1,
        &mut output,
        2,
        128,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
    );

    // ⚠ Three knobs moved — the EQ, the limiter's look-ahead (which moves its
    // latency) and the reverb's mix — so the swap has controls to move as well
    // as devices to carry.
    match mixer.get_mut(vox) {
        Some(strip) => strip.chain = chain(40.0, 90.0, 4.0),
        None => panic!("the strip went away"),
    }
    publish(&mixer);

    let (swapped, counted) = armed(|| {
        let swapped = audio.take_pending();
        audio.render(
            &input,
            1,
            &mut output,
            2,
            128,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
        swapped
    });
    assert!(swapped, "the plan was not picked up");
    assert!(
        counted.is_clean(),
        "carrying the running devices allocated {} and freed {} on the audio thread",
        counted.allocations,
        counted.deallocations
    );
    // ⚠ And it really carried: the limiter's new latency was read back by the
    // swap, which only a carried device can do.
    assert!(
        scheduler.latency_moved(),
        "nothing was carried, so this measured an ordinary swap"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ TASK-384A — the pool: the audio thread AND every worker
// ─────────────────────────────────────────────────────────────────────────────

/// What the pool's workers allocated and freed while rendering a lane, and how
/// many lanes they rendered, since the gate last read them.
static WORKER_ALLOCATIONS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static WORKER_DEALLOCATIONS: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);
static WORKER_LANES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// ⛔ A worker arms its own thread's counter for one lane — see `PoolHooks`.
fn worker_arms() {
    ALLOCATIONS.with(|cell| cell.set(0));
    DEALLOCATIONS.with(|cell| cell.set(0));
    ARMED.with(|flag| flag.set(true));
}

/// ⛔ And disarms it, adding what it saw to the gate's totals.
fn worker_disarms() {
    use std::sync::atomic::Ordering;
    ARMED.with(|flag| flag.set(false));
    WORKER_ALLOCATIONS.fetch_add(ALLOCATIONS.with(Cell::get), Ordering::SeqCst);
    WORKER_DEALLOCATIONS.fetch_add(DEALLOCATIONS.with(Cell::get), Ordering::SeqCst);
    WORKER_LANES.fetch_add(1, Ordering::SeqCst);
}

#[test]
fn rendering_lanes_on_the_pool_allocates_nothing_on_the_audio_thread_or_a_worker() {
    // ⛔⛔ TASK-384A: **the hand-off is the only new thing the audio thread
    // does, and it is under the counter** — the lanes lent their devices and
    // lines, sent, helped with, waited for, imported and traded back; a plan
    // that carries the running devices swapped in mid-stream. ⛔ **And the
    // workers are under it too**, through the pool's hooks around every lane:
    // a worker allocating is the audio thread waiting on an allocator.
    use wavelyne_audio::mixer::{ChainSlot, ChannelKind, Mixer, Send, StockSlot};
    use wavelyne_audio::pool::{PoolHooks, PoolOptions, RenderPool};
    use std::sync::atomic::Ordering;
    use std::sync::Arc;

    let slot = |type_id: &str, params: Vec<f64>, key: u8| -> ChainSlot {
        StockSlot {
            type_id: type_id.to_owned(),
            params,
            state: Vec::new(),
            samples: Vec::new(),
            key: Some([key; 16]),
        }
        .into()
    };
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(48_000.0);
    let room = mixer.add(ChannelKind::Group, "Room");
    let tracks: Vec<_> = ["fm_percussion", "drums", "cymbals", "fm_percussion"]
        .iter()
        .enumerate()
        .map(|(at, instrument)| {
            let id = mixer.add(ChannelKind::Track, format!("{instrument} {at}"));
            let key = u8::try_from(at * 8).unwrap_or(0);
            if let Some(strip) = mixer.get_mut(id) {
                strip.notes = Some(u32::try_from(at).unwrap_or(0));
                strip.instrument = Some(slot(instrument, Vec::new(), key + 1));
                strip.notes_chain = vec![slot("arpeggiator", Vec::new(), key + 2)];
                strip.chain = vec![
                    slot("bus_compressor", Vec::new(), key + 3),
                    slot("de_esser", Vec::new(), key + 4),
                ];
                strip.sends = vec![Send {
                    to: room,
                    gain_db: -9.0,
                    pre_fader: false,
                }];
            }
            id
        })
        .collect();
    if let Some(bus) = mixer.get_mut(room) {
        bus.chain = vec![slot("reverb", Vec::new(), 200)];
    }
    let notes = Arc::new(wavelyne_audio::notes::NoteBank::new(tracks.len()));
    for at in 0..tracks.len() {
        if let Some(ring) = notes.ring(at) {
            let mut events = Vec::new();
            for beat in 0..64_u64 {
                let root = 40 + u8::try_from(at * 5).unwrap_or(0);
                for note in [root, root + 4, root + 7] {
                    events.push(wavelyne_audio::notes::NoteEvent::on(
                        beat * 6_000,
                        note,
                        100,
                    ));
                }
                for note in [root, root + 4, root + 7] {
                    events.push(wavelyne_audio::notes::NoteEvent::off(
                        beat * 6_000 + 4_000,
                        note,
                    ));
                }
            }
            assert_eq!(ring.push(&events), events.len());
        }
    }

    // ⚠ Every block engaged: the gate would keep these light lanes here.
    let pool = Arc::new(RenderPool::with(PoolOptions {
        workers: 3,
        engage: 0.0,
        hooks: PoolHooks {
            before: worker_arms,
            after: worker_disarms,
        },
        ..PoolOptions::default()
    }));
    let (scheduler, mut audio): (_, AudioSide<RenderPlan>) = schedule::channel();
    let publish = |mixer: &Mixer| {
        scheduler.collect();
        match mixer.to_graph_carrying(256, &mut NoVoices, scheduler.carry()) {
            Ok(mut plan) => {
                assert!(
                    plan.lane_count() >= 4,
                    "⛔ the tracks are not lanes: {}",
                    plan.lane_count()
                );
                plan.set_notes(Arc::clone(&notes));
                plan.set_pool(Some(Arc::clone(&pool)));
                plan.set_rolling(true);
                scheduler.publish(Box::new(plan));
            }
            Err(error) => panic!("the plan did not build: {error:?}"),
        }
    };
    publish(&mixer);
    audio.take_pending();
    let input = vec![0.0_f32; 256];
    let mut output = vec![0.0_f32; 256 * 2];
    let meters = Meters::new(16);
    let mut at = 0_u64;
    let mut block = |audio: &mut AudioSide<RenderPlan>, frames: usize| {
        if let Some(plan) = audio.current() {
            plan.set_span(at, at + 100);
        }
        at += 100;
        audio.render(
            &input,
            1,
            &mut output,
            2,
            frames,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
    };
    // ⚠ Warmed: a device may allocate on its first block, and a worker's
    // scratch is paged in on its first lane.
    for frames in [256_usize, 17, 256, 1, 200, 256, 256, 256] {
        block(&mut audio, frames);
    }

    // ⛔⛔ **EVERY LANE A WORKER RENDERED, TALLIED BEFORE IT IS READ** — M3's
    // closeout, round two. ▶ This gate went red once under load ("no worker
    // rendered a lane") and green on the re-run: `ci:local` runs the test
    // binaries side by side. ⚠ Two races, both closed here rather than waited
    // out. The pool counts a lane (`lanes_on_workers`) BEFORE it hands it
    // back, and the worker's `after` hook tallies it AFTER — so a block can
    // end with a worker's tally still to come, and a warm-up lane's tally can
    // land after the counters were zeroed. So the hooks are let catch up to
    // the pool's own count before the counters are zeroed and again before
    // they are read; bounded, and a hook that never catches up is a red.
    let settle = |since: u64| {
        let started = std::time::Instant::now();
        loop {
            let tallied = u64::try_from(WORKER_LANES.load(Ordering::SeqCst)).unwrap_or(u64::MAX);
            if tallied >= pool.lanes_on_workers().saturating_sub(since) {
                return;
            }
            assert!(
                started.elapsed() < std::time::Duration::from_secs(30),
                "⛔ a worker's `after` hook never tallied the lane it rendered"
            );
            std::thread::yield_now();
        }
    };

    // ⚠ Every strip's pan moved: a new plan whose devices are all carried,
    // so the swap moves every lane's devices out of the plan it replaces.
    for &id in &tracks {
        if let Some(strip) = mixer.get_mut(id) {
            strip.pan = 0.25;
        }
    }
    publish(&mixer);
    settle(0);
    WORKER_ALLOCATIONS.store(0, Ordering::SeqCst);
    WORKER_DEALLOCATIONS.store(0, Ordering::SeqCst);
    WORKER_LANES.store(0, Ordering::SeqCst);
    let before = pool.lanes_on_workers();

    // ⛔ **Until a worker has rendered a lane, never fewer blocks than these
    // eight.** ▶ Under load the calling thread can drain a block's lanes
    // before a woken worker is scheduled, so a fixed eight blocks sometimes
    // reached no worker at all and measured nothing. ⚠ More blocks, inside
    // the SAME armed window — every one of them under the counter, so the
    // gate only grows — and a pool that never dispatches is still a red,
    // after `MORE` blocks rather than eight.
    const MORE: usize = 4_096;
    let ((swapped, extra), counted) = armed(|| {
        let swapped = audio.take_pending();
        for frames in [256_usize, 64, 3, 256, 128, 256, 255, 256] {
            block(&mut audio, frames);
        }
        let mut extra = 0_usize;
        while pool.lanes_on_workers() == before && extra < MORE {
            block(&mut audio, 256);
            extra += 1;
        }
        (swapped, extra)
    });
    settle(before);
    assert!(swapped, "the plan was not picked up");
    assert!(
        counted.is_clean(),
        "⛔ the audio thread allocated {} and freed {} handing lanes to the pool",
        counted.allocations,
        counted.deallocations
    );
    let (allocated, freed, lanes) = (
        WORKER_ALLOCATIONS.load(Ordering::SeqCst),
        WORKER_DEALLOCATIONS.load(Ordering::SeqCst),
        WORKER_LANES.load(Ordering::SeqCst),
    );
    // ⛔ The presence half: an absence is green over a pool that never woke.
    assert!(
        lanes > 0,
        "⛔ no worker rendered a lane in {} measured blocks, so it measured nothing",
        8 + extra
    );
    assert!(
        allocated == 0 && freed == 0,
        "⛔ the workers allocated {allocated} and freed {freed} rendering {lanes} lanes"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ TASK-638 — the performance meter's per-track timing, armed
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ A mixer of `tracks` tracks, each with two stock effects on its strip —
/// the shape the detail's heaviest tracks and devices are read from. ⚠ With
/// `input`, each track hears the device's input (and stays on the trunk, as a
/// `Capture` does); without, it is silent at its source and may render apart.
fn timed_mixer(tracks: usize, input: bool) -> wavelyne_audio::mixer::Mixer {
    use wavelyne_audio::mixer::{ChainSlot, ChannelKind, Mixer, StockSlot};
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(48_000.0);
    for at in 0..tracks {
        let id = mixer.add(ChannelKind::Track, format!("Track {at}"));
        if let Some(strip) = mixer.get_mut(id) {
            if input {
                strip.input = Some(0);
                strip.monitor = true;
            }
            let key = u8::try_from(at * 4).unwrap_or(0);
            strip.chain = ["bus_compressor", "de_esser"]
                .iter()
                .enumerate()
                .map(|(place, type_id)| -> ChainSlot {
                    StockSlot {
                        type_id: (*type_id).to_owned(),
                        params: Vec::new(),
                        state: Vec::new(),
                        samples: Vec::new(),
                        key: Some([key + u8::try_from(place).unwrap_or(0) + 1; 16]),
                    }
                    .into()
                })
                .collect();
        }
    }
    mixer
}

#[test]
fn timing_the_devices_through_the_callback_allocates_nothing() {
    // ⛔⛔ TASK-638 (the owner's answer to TASK-620: *"timed only while the
    // detail is open … held by `no_alloc` and a budget bench"*). **The whole
    // callback, with the timing armed**: the flag read once a block, a clock
    // read either side of every device, its word added to — and none of it may
    // reach the allocator. ⚠ The presence half follows the window: a gate over
    // a timing that never ran would be green over nothing.
    let mut click = wavelyne_audio::click::Metronome::new();
    let (scheduler, mut audio) = schedule::channel();
    let (_timing_scheduler, mut timing): (_, AudioSide<Timing>) = schedule::channel();
    let plan = match timed_mixer(6, true).to_graph(512, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    let profile = plan.profile();
    scheduler.publish(Box::new(plan));

    let mut transport = Transport::new(48_000);
    transport.play();
    let controls = Controls::default();
    controls.set_profiling(true);
    let meters = Meters::new(8);
    let input = vec![0.25_f32; 512];
    let mut output = vec![0.0_f32; 512 * 2];
    let mut render = |audio: &mut AudioSide<RenderPlan>,
                      timing: &mut AudioSide<Timing>,
                      transport: &mut Transport,
                      click: &mut wavelyne_audio::click::Metronome| {
        render_block(
            audio,
            timing,
            transport,
            &controls,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
            Block {
                input: &input,
                input_channels: 1,
                output: &mut output,
                output_channels: 2,
            },
            None,
            click,
        );
    };
    // ⚠ Warmed outside the window: the swap taken, and each device's first
    // block behind it.
    for _ in 0..4 {
        render(&mut audio, &mut timing, &mut transport, &mut click);
    }
    let _ = profile.take(5);

    let (_, counted) = armed(|| {
        for _ in 0..64 {
            render(&mut audio, &mut timing, &mut transport, &mut click);
        }
    });
    assert!(
        counted.is_clean(),
        "⛔ the callback allocated {} and freed {} over 64 blocks with its devices timed",
        counted.allocations,
        counted.deallocations
    );
    let taken = profile.take(5);
    assert_eq!(
        taken.frames,
        64 * 512,
        "⛔ the timing did not run in the window"
    );
    assert_eq!(
        taken.tracks.len(),
        5,
        "⛔ the heaviest five tracks: {taken:?}"
    );
    assert_eq!(
        taken.devices.len(),
        5,
        "⛔ the heaviest five devices: {taken:?}"
    );
    assert!(
        taken
            .devices
            .iter()
            .any(|device| device.nanos_per_frame > 0.0),
        "⛔ no device took any time: {taken:?}"
    );
}

/// ⛔ TASK-638's own worker counters — the pool gate's above are another test's,
/// and two tests zeroing one set of counters is the race this file's header
/// warns about.
static TIMED_ALLOCATIONS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static TIMED_DEALLOCATIONS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static TIMED_LANES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// ⛔ A worker arms its own thread's counter for one lane — see `PoolHooks`.
fn timed_worker_arms() {
    ALLOCATIONS.with(|cell| cell.set(0));
    DEALLOCATIONS.with(|cell| cell.set(0));
    ARMED.with(|flag| flag.set(true));
}

/// ⛔ And disarms it, adding what it saw to this gate's totals.
fn timed_worker_disarms() {
    use std::sync::atomic::Ordering;
    ARMED.with(|flag| flag.set(false));
    TIMED_ALLOCATIONS.fetch_add(ALLOCATIONS.with(Cell::get), Ordering::SeqCst);
    TIMED_DEALLOCATIONS.fetch_add(DEALLOCATIONS.with(Cell::get), Ordering::SeqCst);
    TIMED_LANES.fetch_add(1, Ordering::SeqCst);
}

#[test]
fn timing_the_devices_on_the_pool_allocates_nothing_on_a_worker_either() {
    // ⛔⛔ TASK-638: **a lane's devices are timed on whichever thread renders
    // it** — a pool worker adds to the plan's words exactly as the audio thread
    // does, and a worker allocating is the audio thread waiting on an
    // allocator. ⚠ Every block engaged, so the lanes go out.
    use wavelyne_audio::pool::{PoolHooks, PoolOptions, RenderPool};
    use std::sync::atomic::Ordering;
    use std::sync::Arc;

    let pool = Arc::new(RenderPool::with(PoolOptions {
        workers: 3,
        engage: 0.0,
        hooks: PoolHooks {
            before: timed_worker_arms,
            after: timed_worker_disarms,
        },
        ..PoolOptions::default()
    }));
    let (scheduler, mut audio): (_, AudioSide<RenderPlan>) = schedule::channel();
    let mut plan = match timed_mixer(8, false).to_graph(256, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    assert!(
        plan.lane_count() >= 4,
        "⛔ the tracks are not lanes: {}",
        plan.lane_count()
    );
    let profile = plan.profile();
    plan.set_pool(Some(Arc::clone(&pool)));
    plan.set_rolling(true);
    // ⚠ Armed on the plan itself: this drives the plan, not the callback that
    // would read the engine's flag onto it every block.
    plan.set_profiling(true);
    scheduler.publish(Box::new(plan));
    audio.take_pending();
    let input = vec![0.0_f32; 256];
    let mut output = vec![0.0_f32; 256 * 2];
    let meters = Meters::new(16);
    let mut at = 0_u64;
    let mut block = |audio: &mut AudioSide<RenderPlan>| {
        if let Some(plan) = audio.current() {
            plan.set_span(at, at + 100);
        }
        at += 100;
        audio.render(
            &input,
            1,
            &mut output,
            2,
            256,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
    };
    for _ in 0..8 {
        block(&mut audio);
    }
    // ⚠ The hooks let catch up to the pool's own count — see the pool gate.
    let settle = |since: u64| {
        let started = std::time::Instant::now();
        loop {
            let tallied = u64::try_from(TIMED_LANES.load(Ordering::SeqCst)).unwrap_or(u64::MAX);
            if tallied >= pool.lanes_on_workers().saturating_sub(since) {
                return;
            }
            assert!(
                started.elapsed() < std::time::Duration::from_secs(30),
                "⛔ a worker's `after` hook never tallied the lane it rendered"
            );
            std::thread::yield_now();
        }
    };
    settle(0);
    TIMED_ALLOCATIONS.store(0, Ordering::SeqCst);
    TIMED_DEALLOCATIONS.store(0, Ordering::SeqCst);
    TIMED_LANES.store(0, Ordering::SeqCst);
    let before = pool.lanes_on_workers();
    let _ = profile.take(5);

    const MORE: usize = 4_096;
    let (extra, counted) = armed(|| {
        let mut extra = 0_usize;
        for _ in 0..8 {
            block(&mut audio);
        }
        while pool.lanes_on_workers() == before && extra < MORE {
            block(&mut audio);
            extra += 1;
        }
        extra
    });
    settle(before);
    assert!(
        counted.is_clean(),
        "⛔ the audio thread allocated {} and freed {} timing lanes on the pool",
        counted.allocations,
        counted.deallocations
    );
    let (allocated, freed, lanes) = (
        TIMED_ALLOCATIONS.load(Ordering::SeqCst),
        TIMED_DEALLOCATIONS.load(Ordering::SeqCst),
        TIMED_LANES.load(Ordering::SeqCst),
    );
    assert!(
        lanes > 0,
        "⛔ no worker rendered a lane in {} measured blocks, so it measured nothing",
        8 + extra
    );
    assert!(
        allocated == 0 && freed == 0,
        "⛔ the workers allocated {allocated} and freed {freed} timing {lanes} lanes"
    );
    let taken = profile.take(5);
    assert!(taken.frames > 0, "⛔ the timing did not run on the pool");
    assert!(
        taken
            .devices
            .iter()
            .any(|device| device.nanos_per_frame > 0.0),
        "⛔ no device took any time on the pool: {taken:?}"
    );
}

#[test]
fn every_control_the_swap_may_move_allocates_nothing() {
    // ⛔⛔ ST1's other half. The swap moves an EFFECT's or a NOTE DEVICE's
    // changed controls on the audio thread (`rack::move_controls`); an
    // instrument's never, because four of them rebuild an engine inside
    // `set_param`. This holds every control on every device the swap is
    // allowed to touch to that promise — each at its minimum, its maximum and
    // its default — so a `set_param` that learns to allocate fails HERE rather
    // than in a producer's session.
    use wavelyne_dsp::device::{Domain, Status};
    use wavelyne_dsp::registry;

    let mut checked = 0_usize;
    let mut dirty: Vec<String> = Vec::new();
    for spec in registry::ALL
        .iter()
        .filter(|spec| spec.status == Status::Built && spec.domain != Domain::Instrument)
    {
        let Some(mut device) = registry::build(spec.type_id, 48_000.0, 512) else {
            continue;
        };
        // ⛔ TASK-679D: a control the device keeps off the audio thread
        // (`param_is_realtime`, a quality switch that builds or lets go memory)
        // is never moved by the swap — `rack::carries` builds the device fresh
        // instead — so it is not the swap's to hold. Asked before arming.
        let live: Vec<bool> = (0..spec.params.len())
            .map(|index| device.param_is_realtime(index))
            .collect();
        let ((), counted) = armed(|| {
            for (index, param) in spec.params.iter().enumerate() {
                if !live[index] {
                    continue;
                }
                for value in [param.min, param.max, param.default] {
                    device.set_param(index, value);
                }
            }
            let _ = device.latency_samples();
        });
        checked += 1;
        if !counted.is_clean() {
            dirty.push(format!("{} ({counted:?})", spec.type_id));
        }
    }
    assert!(checked > 20, "the sweep reached only {checked} devices");
    assert!(
        dirty.is_empty(),
        "moving a control allocated on the audio thread in: {dirty:?}"
    );
}

#[test]
fn reading_automation_allocates_nothing() {
    // ⛔ **TASK-058 under the one rule.** A curve is a fixed-size `Copy` value
    // for exactly this reason: it crosses the seam inside the plan and the
    // callback reads it per sample. A `Vec` there would be an allocation in the
    // callback every time a producer drew a fader move — the single worst
    // thing that could be added to this codebase, once per automation lane.
    let mut curve = wavelyne_audio::automation::Curve::flat(0.0);
    for at in 1..40 {
        curve.push(at * 20, 0.5);
    }

    let mut builder = wavelyne_audio::graph::GraphBuilder::new();
    let capture = builder.add(NodeKind::Capture { channel: 0 }, &[]);
    let at = builder.add_curve(curve);
    let fader = builder.add(
        NodeKind::Gain {
            gain: 1.0,
            pan: 0.0,
            pan_law: PanLaw::Balance,
            automation: Some(at),
            balance: None,
        },
        &[capture],
    );
    builder.add(NodeKind::Emit { channel: 0 }, &[fader]);
    let mut plan = match builder.build(256) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };

    let input = vec![1.0_f32; 256];
    let mut output = vec![0.0_f32; 256];
    let meters = Meters::new(0);
    // ⚠ Warm first, outside the window — the same rule every test here follows.
    plan.set_span(0, 800);
    plan.process(
        &input,
        1,
        &mut output,
        1,
        256,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
    );

    let ((), counted) = armed(|| {
        plan.set_span(800, 1_600);
        plan.process(
            &input,
            1,
            &mut output,
            1,
            256,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
    });
    assert!(
        counted.is_clean(),
        "reading automation allocated: {counted:?}"
    );
    assert!(
        output[0].abs() > 0.0,
        "the measured block rendered silence, so it measured nothing"
    );
}

#[test]
fn playing_clips_allocates_nothing() {
    // ⛔ **TASK-053A under the one rule.** A clip's samples come off a disk,
    // which is an open, a seek and a wait — all three of the things the callback
    // may not do. It does none of them: a worker reads ahead into a ring and
    // this node copies out of it. That claim is only worth anything if it is
    // measured, and it is measured here.
    let (mut plan, _bank) = playing_session(8, 256);
    let input = vec![0.0_f32; 256];
    let mut output = vec![0.0_f32; 512];
    let meters = Meters::new(8);

    // ⚠ Warm first, outside the window — the same rule the capture tests
    // follow, and then the *warm* call is what is measured.
    plan.process(
        &input,
        1,
        &mut output,
        2,
        256,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
    );

    let ((), counted) = armed(|| {
        plan.process(
            &input,
            1,
            &mut output,
            2,
            256,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
    });
    assert!(counted.is_clean(), "playing clips allocated: {counted:?}");
    assert!(
        output[0].abs() > 0.0,
        "the measured block rendered silence, so it measured nothing"
    );
}

#[test]
fn a_starved_player_allocates_nothing_either() {
    // ⛔ **The underrun path is the one that runs when a disk is slow**, which
    // is exactly when an allocation in the callback would be least forgivable.
    // A ring with nothing in it must still be a copy of zero samples.
    let (mut plan, bank) = playing_session(4, 256);
    let input = vec![0.0_f32; 256];
    let mut output = vec![0.0_f32; 512];
    let meters = Meters::new(4);
    plan.process(
        &input,
        1,
        &mut output,
        2,
        256,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
    );

    let mut sink = vec![0.0_f32; wavelyne_audio::player::RING_SAMPLES];
    for slot in 0..4 {
        if let Some(ring) = bank.ring(slot) {
            while !ring.is_empty() {
                ring.pop(&mut sink);
            }
        }
    }

    let ((), counted) = armed(|| {
        plan.process(
            &input,
            1,
            &mut output,
            2,
            256,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
    });
    assert!(
        counted.is_clean(),
        "a starved player allocated: {counted:?}"
    );
}

#[test]
fn a_player_seek_allocates_nothing_on_the_callback_side() {
    // ⚠ A producer dragging the playhead makes the worker abandon its
    // read-ahead, and the callback's half of that is one store. Measured,
    // because "one store" is a claim about code that could stop being true.
    let (mut plan, bank) = playing_session(4, 256);
    let input = vec![0.0_f32; 256];
    let mut output = vec![0.0_f32; 512];
    let meters = Meters::new(4);
    plan.process(
        &input,
        1,
        &mut output,
        2,
        256,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
    );

    bank.seek_all();
    for slot in 0..4 {
        if let Some(ring) = bank.ring(slot) {
            ring.push(&vec![0.5_f32; 4_096]);
        }
    }

    let ((), counted) = armed(|| {
        plan.process(
            &input,
            1,
            &mut output,
            2,
            256,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
    });
    assert!(counted.is_clean(), "taking a seek allocated: {counted:?}");
}

#[test]
fn rendering_silence_with_no_plan_allocates_nothing() {
    // ⚠ The state between the device opening and the project loading, which is
    // every cold start. It renders silence, and it must do so without touching
    // the allocator any more than a full graph does.
    let (_scheduler, mut audio) = schedule::channel();
    let mut output = vec![0.0_f32; 512 * 2];

    let (frames, counted) = armed(|| {
        audio.render(
            &[],
            0,
            &mut output,
            2,
            512,
            &Meters::new(0),
            &wavelyne_audio::taps::Taps::none(),
        )
    });
    assert_eq!(frames, 0);
    assert!(counted.is_clean(), "silence allocated {counted:?}");
}

#[test]
fn a_clamped_block_allocates_nothing() {
    // ⛔ The path that would be most tempting to "fix" with a `Vec::resize`. A
    // callback arriving with more frames than the plan was built for must clamp,
    // not grow — growing here is an allocation at the exact moment the device
    // changed shape under the engine.
    let mut plan = session(4, 64);
    let input = vec![0.1_f32; 1024 * 2];
    let mut output = vec![0.0_f32; 1024 * 2];
    plan.process(
        &input,
        2,
        &mut output,
        2,
        64,
        &Meters::new(0),
        &wavelyne_audio::taps::Taps::none(),
    );

    let (frames, counted) = armed(|| {
        plan.process(
            &input,
            2,
            &mut output,
            2,
            1024,
            &Meters::new(0),
            &wavelyne_audio::taps::Taps::none(),
        )
    });
    assert_eq!(frames, 64, "it did not clamp");
    assert!(counted.is_clean(), "a clamped block allocated {counted:?}");
}

#[test]
fn the_whole_callback_body_allocates_nothing() {
    // ⛔ Built here, OUTSIDE the armed region: the metronome's voice is
    // allocated when the stream opens, exactly like everything else the
    // callback touches. See `click.rs`.
    let mut click = wavelyne_audio::click::Metronome::new();
    // ⛔ **The gate that matters most in this file.** Every test above proves
    // one component clean; this is the thing cpal actually calls, with the
    // transport, the plan swap, the span walk and the meters all in it. A
    // component that allocates only when composed with another — a `Vec` in a
    // span loop, a temporary buffer to de-interleave for the meters — passes
    // every test above and fails here.
    let (scheduler, mut audio) = schedule::channel();
    // ⚠ The timing channel, alongside the plan channel. `render_block` takes
    // both because the transport cannot run against a tempo map nobody gave it.
    let (_timing_scheduler, mut timing): (_, AudioSide<Timing>) = schedule::channel();
    scheduler.publish(session(8, 512));

    let mut transport = Transport::new(48_000);
    transport.play();
    transport.set_metronome(true);
    let controls = Controls::default();
    let meters = Meters::new(2);

    let input = vec![0.25_f32; 512];
    let mut output = vec![0.0_f32; 512 * 2];

    // Warm-up outside the window, and the plan swap taken, so the measured
    // block is the steady state.
    render_block(
        &mut audio,
        &mut timing,
        &mut transport,
        &controls,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
        Block {
            input: &input,
            input_channels: 1,
            output: &mut output,
            output_channels: 2,
        },
        None,
        &mut click,
    );

    let (_, counted) = armed(|| {
        for _ in 0..64 {
            render_block(
                &mut audio,
                &mut timing,
                &mut transport,
                &controls,
                &meters,
                &wavelyne_audio::taps::Taps::none(),
                Block {
                    input: &input,
                    input_channels: 1,
                    output: &mut output,
                    output_channels: 2,
                },
                None,
                &mut click,
            );
        }
    });

    assert!(
        counted.is_clean(),
        "the callback allocated {} and freed {} over 64 blocks",
        counted.allocations,
        counted.deallocations
    );
}

#[test]
fn a_callback_that_swaps_the_plan_mid_stream_allocates_nothing() {
    // ⛔ Built here, OUTSIDE the armed region: the metronome's voice is
    // allocated when the stream opens, exactly like everything else the
    // callback touches. See `click.rs`.
    let mut click = wavelyne_audio::click::Metronome::new();
    // ⚠ The moment a user adds a track while listening. The swap and the block
    // that follows it are both inside the window.
    let (scheduler, mut audio) = schedule::channel();
    // ⚠ The timing channel, alongside the plan channel. `render_block` takes
    // both because the transport cannot run against a tempo map nobody gave it.
    let (_timing_scheduler, mut timing): (_, AudioSide<Timing>) = schedule::channel();
    scheduler.publish(session(4, 256));

    let mut transport = Transport::new(48_000);
    transport.play();
    let controls = Controls::default();
    let meters = Meters::new(2);
    let input = vec![0.25_f32; 256];
    let mut output = vec![0.0_f32; 256 * 2];

    render_block(
        &mut audio,
        &mut timing,
        &mut transport,
        &controls,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
        Block {
            input: &input,
            input_channels: 1,
            output: &mut output,
            output_channels: 2,
        },
        None,
        &mut click,
    );
    scheduler.publish(session(5, 256));

    let (_, counted) = armed(|| {
        render_block(
            &mut audio,
            &mut timing,
            &mut transport,
            &controls,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
            Block {
                input: &input,
                input_channels: 1,
                output: &mut output,
                output_channels: 2,
            },
            None,
            &mut click,
        );
    });
    assert!(counted.is_clean(), "the swap allocated {counted:?}");
}

#[test]
fn a_looping_callback_allocates_nothing_however_many_spans_it_walks() {
    // ⛔ Built here, OUTSIDE the armed region: the metronome's voice is
    // allocated when the stream opens, exactly like everything else the
    // callback touches. See `click.rs`.
    let mut click = wavelyne_audio::click::Metronome::new();
    // ⛔ A loop short enough to wrap several times inside one block is the path
    // most likely to reach for a `Vec` — the span list is a fixed array
    // precisely so that it cannot.
    let (scheduler, mut audio) = schedule::channel();
    // ⚠ The timing channel, alongside the plan channel. `render_block` takes
    // both because the transport cannot run against a tempo map nobody gave it.
    let (_timing_scheduler, mut timing): (_, AudioSide<Timing>) = schedule::channel();
    scheduler.publish(session(4, 512));

    let mut transport = Transport::new(48_000);
    transport.play();
    transport.set_metronome(true);
    transport.set_loop(Some(LoopRegion {
        start: 0,
        end: 2,
        enabled: true,
    }));
    let controls = Controls::default();
    let meters = Meters::new(2);
    let input = vec![0.25_f32; 512];
    let mut output = vec![0.0_f32; 512 * 2];

    render_block(
        &mut audio,
        &mut timing,
        &mut transport,
        &controls,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
        Block {
            input: &input,
            input_channels: 1,
            output: &mut output,
            output_channels: 2,
        },
        None,
        &mut click,
    );

    let (_, counted) = armed(|| {
        for _ in 0..32 {
            render_block(
                &mut audio,
                &mut timing,
                &mut transport,
                &controls,
                &meters,
                &wavelyne_audio::taps::Taps::none(),
                Block {
                    input: &input,
                    input_channels: 1,
                    output: &mut output,
                    output_channels: 2,
                },
                None,
                &mut click,
            );
        }
    });
    assert!(counted.is_clean(), "a wrapping block allocated {counted:?}");
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ § 4 GATE 1 — no stock device allocates on the audio thread
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **Every built device, run under the counting allocator** — the gate
/// `build-audio-midi-prompts.md` § 4 asks for first, and the one
/// `the_gate_suite` could only approximate.
///
/// ▶ **The allocator is process-wide**, which is why this lives here rather than
/// in `wavelyne-dsp`'s own suite: this test binary installs one, and a crate cannot
/// install a second. What `the_gate_suite` does instead is run every device at
/// four block sizes and every parameter extreme and assert the output is
/// finite — the *shape* this protects. **This is the measurement.**
///
/// ⚠ **Everything is built before the counter is armed.** Constructing a device
/// allocates by design; what must not allocate is `process`.
///
/// ⛔ **Every parameter extreme, not the defaults.** § 4: *"a look-ahead device
/// at maximum look-ahead and an FDN at maximum size are where a lazy
/// `Vec::resize` hides."* A device is only ever asked to grow by a setting
/// nobody tried.
#[test]
fn no_stock_device_allocates_while_it_is_processing() {
    // ⚠ Aliased: this file already has an `engine::Block`, and two things
    // called Block in one function is a reader tripping over a name.
    use wavelyne_dsp::device::{
        Block as DeviceBlock, Context, Domain, Expression, NoteMessage, Status, TimedNote, CHANNELS,
    };
    use wavelyne_dsp::registry;
    use wavelyne_dsp::sample::SampleData;

    const BLOCK: usize = 512;

    // ⛔⛔ **A CLIP AND A CHORD, BECAUSE THE GATE USED TO MEASURE NEITHER.**
    //
    // ▶ Until Phase 7's samplers this walked every built device with **no
    // sample loaded and no note sounding** — so a sampler's read head, a
    // grain cloud's pool and every instrument's voice loop were never once
    // under the counting allocator. The gate was green over the code that
    // could not run. ⚠ That is this project's own signature defect, found for
    // the fifth time; § 4 names it.
    //
    // ⚠ Two seconds is longer than the longest grain (500 ms) so a read that
    // runs off the end is the device's own business rather than the fixture's.
    let clip = std::sync::Arc::new(SampleData::from_lanes(
        (0..96_000)
            .map(|n| ((n % 480) as f32 / 240.0) - 1.0)
            .collect(),
        (0..96_000)
            .map(|n| ((n % 331) as f32 / 165.0) - 1.0)
            .collect(),
        48_000.0,
    ));
    // ⚠ A chord rather than one note: a voice pool that allocates when it runs
    // out of voices needs more than one voice claimed to show it.
    let chord: Vec<TimedNote> = [36_u8, 48, 55, 60, 64, 67, 72, 79]
        .iter()
        .map(|note| TimedNote {
            frame: 0,
            message: NoteMessage::on(*note, 0.8),
        })
        .collect();
    // ⛔⛔ **AND THE TRACK'S WHEELS, MOVED ONLY WHILE THE COUNTER IS ARMED** —
    // TASK-381. The pitch wheel, the mod wheel and channel pressure, at their
    // own frames inside the measured block and never in the warm-up: the first
    // move is the one that re-tunes a read head, rebuilds a drum's modes and —
    // on `Wavelyne Modelled Synth` — makes the vibrato route into the room `route_pitch`
    // reserved. Warmed past, that push would be measured by nothing.
    let wheels = |frame: u32, expression: Expression| TimedNote {
        frame,
        message: NoteMessage::Channel(expression),
    };
    // ⛔⛔ **AND NOTES STRUCK AT THEIR OWN PAN AND FINE PITCH** — TASK-398C,
    // the Pattern Rack's graph: two beside the chord, and two retriggers
    // mid-block — so a sampler's placed voice and `Wavelyne Drum Sampler`'s hit pan, gliding
    // across the block, are all under the counter.
    let placed = |frame: u32, note: u8, pan: i8, fine: i8| TimedNote {
        frame,
        message: NoteMessage::on_with(note, 0.8, pan, fine),
    };
    let mut played: Vec<TimedNote> = chord
        .iter()
        .copied()
        .chain([
            placed(0, 61, 0, 50),
            placed(0, 37, -75, 0),
            placed(192, 64, 100, 0),
            placed(320, 67, 0, -100),
        ])
        .chain([
            wheels(
                64,
                Expression::Bend {
                    semitones: 1.5,
                    position: 0.75,
                },
            ),
            wheels(128, Expression::Modulation { amount: 0.9 }),
            wheels(256, Expression::Pressure { amount: 0.6 }),
            wheels(
                384,
                Expression::Bend {
                    semitones: -2.0,
                    position: -1.0,
                },
            ),
        ])
        // ⛔⛔ TASK-437T: **a note's own timbre and pressure, and keys let go at their own
        // speed** — every instrument's per-note path and its stretched release, under the
        // counter.
        .chain([
            TimedNote {
                frame: 200,
                message: NoteMessage::Timbre {
                    note: 64,
                    amount: 0.7,
                },
            },
            TimedNote {
                frame: 200,
                message: NoteMessage::Pressure {
                    note: 64,
                    amount: 0.4,
                },
            },
            TimedNote {
                frame: 400,
                message: NoteMessage::off_with(60, 0.05),
            },
            TimedNote {
                frame: 448,
                message: NoteMessage::off_with(72, 1.0),
            },
        ])
        .collect();
    // ⚠ In time order, as a block's notes are.
    played.sort_by_key(|note| note.frame);
    let context = Context {
        sample_rate: 48_000.0,
        tempo_bpm: 120.0,
        rolling: true,
        ..Context::default()
    };

    let mut checked = 0_usize;
    let mut dirty: Vec<String> = Vec::new();
    for spec in registry::ALL.iter().filter(|s| s.status == Status::Built) {
        // ⚠ A note device writes notes rather than audio; its own bound is
        // `the_gate_suite`'s overflow gate.
        if spec.domain == Domain::Note {
            continue;
        }
        // ⛔ Every control at each end and at its default, one at a time — plus
        // one pass with **all of them at maximum together**, which is the case a
        // per-control sweep cannot reach and where a look-ahead buffer and an
        // FDN's longest line are both asked for at once.
        let mut settings: Vec<Vec<f64>> = Vec::new();
        for (index, param) in spec.params.iter().enumerate() {
            for value in [param.min, param.max] {
                let mut one: Vec<f64> = spec.params.iter().map(|p| p.default).collect();
                one[index] = value;
                settings.push(one);
            }
        }
        settings.push(spec.params.iter().map(|p| p.max).collect());
        settings.push(spec.params.iter().map(|p| p.min).collect());

        // ⛔⛔ **BUILT ONCE PER DEVICE, NOT ONCE PER SETTING.**
        //
        // ▶ **The gate measures `process`, and only `process`.** `set_param`,
        // `prepare` and `load_sample` all run off the audio thread and are all
        // entitled to allocate — so rebuilding the device for every setting was
        // paying full construction cost for something the counter never sees.
        //
        // ⚠ **It was not free.** `Wavelyne Section Player` constructs and primes twelve synth
        // engines in `prepare` and `Wavelyne Instrument Rack` eight; at twenty-four settings each
        // that is nearly five hundred engine constructions, and this test went
        // from twenty seconds to over twenty minutes. ⛔ A gate nobody can
        // afford to run is a gate that gets skipped, which is the same as not
        // having it.
        //
        // ⚠ **Every setting is still visited, in the same order**, and each one
        // still gets its own warm-up block before the counter arms — so a
        // device that allocates on the first block after a parameter change is
        // still caught.
        let Some(mut device) = registry::build(spec.type_id, 48_000.0, BLOCK) else {
            continue;
        };
        // ⛔ **Every slot filled.** A device with a slot and nothing in it takes
        // an early return, which is exactly the path that was being measured
        // before this gate learned to load one.
        for slot in 0..spec.samples.len() {
            device.load_sample(slot, Some(std::sync::Arc::clone(&clip)));
        }

        for values in settings {
            for (index, value) in values.iter().enumerate() {
                device.set_param(index, *value);
            }
            // ⚠ **Reset between settings**, so a voice left ringing by the
            // previous pass is not what the next one measures.
            device.reset();
            // ⚠ Built, set and WARMED before the counter is armed: a device is
            // entitled to allocate in `prepare` and on its first block, and a
            // smoother reaching its target is not an allocation either way.
            let mut lanes = vec![0.0_f64; BLOCK * CHANNELS];
            for (n, sample) in lanes.iter_mut().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let at = (n % BLOCK) as f64 / 48_000.0;
                *sample = 0.4 * (core::f64::consts::TAU * 220.0 * at).sin();
            }
            let mut warm = lanes.clone();
            {
                let (head, rest) = warm.split_at_mut(BLOCK);
                let mut block = DeviceBlock {
                    lanes: [head, rest],
                    // ⛔ **Struck in the WARM-UP block**, so the voices are
                    // ringing when the counter arms — and a device is still
                    // entitled to allocate on its first block.
                    notes: &chord,
                    context,
                };
                device.process(&mut block);
            }

            let (_, counted) = armed(|| {
                let (head, rest) = lanes.split_at_mut(BLOCK);
                let mut block = DeviceBlock {
                    lanes: [head, rest],
                    // ⛔ **And struck again while the counter is armed**, so
                    // claiming a voice — and stealing one, with eight already
                    // ringing — is measured rather than warmed past; and the
                    // wheels moved, see `played`.
                    notes: &played,
                    context,
                };
                device.process(&mut block);
            });
            checked += 1;
            if !counted.is_clean() {
                // ⚠ **The settings are named in the message.** Four of these
                // were found at once when the gate learned to load a sample
                // and strike a chord, and three of them only appeared at one
                // end of one control — a failure that does not say WHICH
                // setting is a failure nobody can act on.
                dirty.push(format!(
                    "{} allocated {} and freed {} at {values:?}",
                    spec.type_id, counted.allocations, counted.deallocations
                ));
            }
        }
    }

    assert!(
        dirty.is_empty(),
        "⛔ on the audio thread:\n  {}",
        dirty.join("\n  ")
    );
    // ⛔ **The presence half.** This gate asserts an ABSENCE, and an absence is
    // green against a roster nothing walked. § 4 names that trap by name.
    assert!(
        checked > 500,
        "only {checked} device settings were measured, which is not the roster"
    );
}

#[test]
fn wavelyne_eq_allocates_nothing_in_any_mode_over_many_frames() {
    // ⛔⛔ **TASK-621: every path of `Wavelyne EQ`, long enough for its frames to fire.** The roster
    // sweep above runs one 512-frame block a setting — shorter than a linear-phase hop (a quarter
    // of up to 32,768), so a frame's work (its static curve read, its dynamic bands designed, its
    // spectral bands moved, the side chain's frames read) would never be under the counter. Here
    // each mode runs 48 blocks armed (24,576 frames, three hops of the longest Resolution), with
    // dynamic, spectral, keyed, mid/side and brickwall bands sounding, a key in the side chain,
    // and Delta, Solo, Mix, Character and the mid/side-microphone input each taking their turn.
    use wavelyne_dsp::device::{Block as DeviceBlock, Context, CHANNELS};
    use wavelyne_dsp::registry;

    const BLOCK: usize = 512;
    let spec = registry::find("eq").expect("the EQ is on the roster");
    let id = |name: String| spec.index_of(&name).unwrap_or_else(|| panic!("{name}"));
    let mut bands: Vec<(usize, f64)> = Vec::new();
    // (band, shape, frequency, gain, slope, placement, dynamics, external)
    for (band, shape, freq, gain, slope, place, dynamics, external) in [
        (5, 2.0, 220.0, 6.0, 12.0, 0.0, 1.0, 0.0),
        (6, 2.0, 1_000.0, -3.0, 48.0, 3.0, 1.0, 1.0),
        (7, 2.0, 3_000.0, 0.0, 12.0, 0.0, 2.0, 0.0),
        (8, 1.0, 120.0, 4.0, 18.0, 4.0, 2.0, 1.0),
        (9, 0.0, 40.0, 0.0, 15.5, 1.0, 0.0, 0.0),
        (10, 4.0, 15_000.0, 0.0, 12.0, 2.0, 0.0, 0.0),
        (11, 8.0, 900.0, 3.0, 12.0, 0.0, 1.0, 0.0),
        (12, 6.0, 2_000.0, 0.0, 96.0, 0.0, 0.0, 0.0),
    ] {
        bands.extend([
            (id(format!("on{band}")), 1.0),
            (id(format!("shape{band}")), shape),
            (id(format!("freq{band}")), freq),
            (id(format!("gain{band}")), gain),
            (id(format!("slope{band}")), slope),
            (id(format!("place{band}")), place),
            (id(format!("dynamics{band}")), dynamics),
            (id(format!("key{band}")), external),
            (id(format!("threshold{band}")), -40.0),
            (id(format!("range{band}")), -9.0),
            (
                id(format!("auto_threshold{band}")),
                f64::from(band % 2 == 0),
            ),
        ]);
    }
    bands.push((id("brickwall10".into()), 1.0));
    bands.push((id("auto_release".into()), 1.0));
    let global = |name: &str, value: f64| (id(name.into()), value);
    let mut cases: Vec<Vec<(usize, f64)>> = Vec::new();
    for mode in [0.0, 1.0, 2.0] {
        for resolution in [0.0, 4.0] {
            let mut case = bands.clone();
            case.push(global("phase_mode", mode));
            case.push(global("resolution", resolution));
            cases.push(case);
        }
        for extra in [
            vec![global("delta", 1.0)],
            vec![global("solo_band", 6.0)],
            vec![global("solo_band", 6.0), global("solo_source", 1.0)],
            vec![
                global("mix", 40.0),
                global("character", 2.0),
                global("output_pan", 30.0),
            ],
            vec![
                global("character", 1.0),
                global("pan_mode", 1.0),
                global("output_pan", -50.0),
            ],
            vec![
                global("input_format", 1.0),
                global("polarity", 1.0),
                global("auto_gain", 1.0),
            ],
        ] {
            let mut case = bands.clone();
            case.push(global("phase_mode", mode));
            case.extend(extra);
            cases.push(case);
        }
    }

    let context = Context {
        sample_rate: 48_000.0,
        rolling: true,
        ..Context::default()
    };
    let signal: Vec<f64> = (0..BLOCK * 48)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let at = n as f64 / 48_000.0;
            0.3 * (core::f64::consts::TAU * 220.0 * at).sin()
                + 0.2 * (core::f64::consts::TAU * 3_100.0 * at).sin()
        })
        .collect();
    let key: Vec<f64> = signal.iter().map(|s| s * 2.0).collect();
    let mut dirty: Vec<String> = Vec::new();
    for case in &cases {
        let mut device = registry::build("eq", 48_000.0, BLOCK).expect("it builds");
        for (index, value) in case {
            device.set_param(*index, *value);
        }
        device.settle();
        let mut warm = vec![0.0_f64; BLOCK * CHANNELS];
        warm[..BLOCK].copy_from_slice(&signal[..BLOCK]);
        warm[BLOCK..].copy_from_slice(&signal[..BLOCK]);
        {
            let (head, rest) = warm.split_at_mut(BLOCK);
            let mut block = DeviceBlock {
                lanes: [head, rest],
                notes: &[],
                context,
            };
            device.process_keyed(&mut block, [&key[..BLOCK], &key[..BLOCK]]);
        }
        let mut lanes = vec![0.0_f64; BLOCK * CHANNELS];
        let (_, counted) = armed(|| {
            for piece in 0..48 {
                let span = piece * BLOCK..(piece + 1) * BLOCK;
                let (head, rest) = lanes.split_at_mut(BLOCK);
                head.copy_from_slice(&signal[span.clone()]);
                rest.copy_from_slice(&signal[span.clone()]);
                let mut block = DeviceBlock {
                    lanes: [head, rest],
                    notes: &[],
                    context,
                };
                if piece % 2 == 0 {
                    device.process_keyed(&mut block, [&key[span.clone()], &key[span]]);
                } else {
                    device.process(&mut block);
                }
            }
        });
        assert!(lanes.iter().all(|sample| sample.is_finite()));
        if !counted.is_clean() {
            dirty.push(format!(
                "allocated {} and freed {} at {case:?}",
                counted.allocations, counted.deallocations
            ));
        }
    }
    assert!(
        dirty.is_empty(),
        "⛔ Wavelyne EQ on the audio thread:\n  {}",
        dirty.join("\n  ")
    );
    assert_eq!(
        cases.len(),
        24,
        "the modes and their turns were not all measured"
    );
}

#[test]
fn the_drum_machine_with_every_pad_layered_allocates_nothing() {
    // ⛔⛔ **TASK-380: sixteen pads of four layers each, all sounding** —
    // Handscore's own gate for its drum machine (FR-085), here. The roster
    // sweep above loads a file on every pad and so never plays the machine's
    // own kits, a pad's layers, its shaping or a note off the grid: this does,
    // with the counter armed while every pad is struck again over the first
    // hits' tails (so voices are stolen and choked, not only claimed).
    use wavelyne_dsp::device::{Block as DeviceBlock, Context, NoteMessage, TimedNote, CHANNELS};
    use wavelyne_dsp::registry;

    const BLOCK: usize = 512;
    let kits = ["sub", "floor", "neon", "wire"];
    let sounds = ["kick", "snare", "hat_closed", "clap"];
    let mut pads = Vec::new();
    for pad in 0..16 {
        let layers: Vec<String> = (0..4)
            .map(|layer| {
                format!(
                    r#"{{"sample":{{"kind":"own","kit":"{}","sound":"{}"}},"tune":{},"edits":{{"reverse":{},"fadeInMs":2,"fadeOutMs":30,"normalise":true,"trimStart":0.01,"trimEnd":0.9}}}}"#,
                    kits[(pad + layer) % 4],
                    sounds[(pad + layer) % 4],
                    pad % 5,
                    layer == 3
                )
            })
            .collect();
        pads.push(format!(
            r#"{{"pad":{pad},"roundRobin":{},"tune":-3,"pitchAmount":7,"pitchDecayMs":80,"pan":0.3,"amp":{{"attackMs":1,"holdMs":20,"decayMs":200,"sustain":0.4,"releaseMs":300}},"filter":{{"kind":"lowPass","cutoffHz":900,"resonance":0.4,"envAmount":3,"envDecayMs":150}},"layers":[{}]}}"#,
            pad % 2 == 1,
            layers.join(",")
        ));
    }
    let block = format!(
        r#"{{"version":1,"kit":"neon","pads":[{}]}}"#,
        pads.join(",")
    );
    let mut device = registry::build("drum_machine", 48_000.0, BLOCK).expect("the drum machine");
    assert!(
        device.load_state(block.as_bytes()),
        "the layered block was refused"
    );

    // ⚠ Every pad, and three notes off the grid that the kit has.
    let notes: Vec<TimedNote> = (36_u8..52)
        .chain([27, 56, 75])
        .enumerate()
        .map(|(at, note)| TimedNote {
            frame: u32::try_from(at * 3).unwrap_or(0),
            message: NoteMessage::on(note, 0.4 + 0.03 * f32::from(note % 16)),
        })
        .collect();
    let context = Context {
        sample_rate: 48_000.0,
        tempo_bpm: 120.0,
        rolling: true,
        ..Context::default()
    };
    let mut lanes = vec![0.0_f64; BLOCK * CHANNELS];
    {
        let (head, rest) = lanes.split_at_mut(BLOCK);
        let mut warm = DeviceBlock {
            lanes: [head, rest],
            notes: &notes,
            context,
        };
        device.process(&mut warm);
    }
    let (_, counted) = armed(|| {
        for _ in 0..4 {
            let (head, rest) = lanes.split_at_mut(BLOCK);
            let mut again = DeviceBlock {
                lanes: [head, rest],
                notes: &notes,
                context,
            };
            device.process(&mut again);
        }
    });
    assert!(
        counted.is_clean(),
        "⛔ the drum machine allocated {} and freed {} on the audio thread",
        counted.allocations,
        counted.deallocations
    );
    // ⚠ The presence half: it sounded.
    assert!(
        lanes.iter().any(|sample| sample.abs() > 1e-3),
        "it played nothing"
    );
}

#[test]
fn the_engine_signature_forces_a_record_tap_to_be_supplied() {
    // ⛔ **The Phase Gate 2 defect, made structurally impossible.**
    //
    // Every piece of the recording path was built and tested at TASK-033 — the
    // ring, the writer thread, arm, punch, the crash-recoverable WAV — and the
    // production cpal callback passed `None`, so **none of it ever ran outside
    // the tests**. No test noticed, because every test called `render_block`
    // directly and supplied its own tap.
    //
    // ⚠ The fix is a type, not a test: `Engine::start` now **requires** an
    // `Arc<Arm>` and an `Arc<SampleRing>`, so a caller cannot forget to wire
    // recording — there is no argument they can pass that means "no tap". This
    // test exists to say so, and to fail loudly if a future change makes them
    // optional again.
    //
    // ⛔ It cannot call `Engine::start`: CI has no sound card. What it can do
    // is prove the shape, which is where the defect actually lived.
    /// The exact shape `Engine::start` must keep. ⛔ A tap is not optional.
    type StartsAnEngine =
        fn(
            AudioSide<RenderPlan>,
            AudioSide<Timing>,
            Transport,
            std::sync::Arc<Meters>,
            // ⛔ **And the radar's tap bank** — TASK-123. ⚠ Named in this shape gate
            // for the same reason the record tap is: the masking radar's samples
            // leave the audio thread through here and nowhere else, so a change that
            // dropped it would leave the Radar toggle drawing an empty matrix with
            // nothing to say it had stopped being fed.
            std::sync::Arc<wavelyne_audio::taps::Taps>,
            std::sync::Arc<Controls>,
            std::sync::Arc<Arm>,
            std::sync::Arc<SampleRing>,
            // ⛔ **And the device the producer chose** — TASK-097B. `None` is the
            // system's own pick. ⚠ Named in this shape gate because a change that
            // dropped it would silently return every session to
            // `default_output_device()`, with Settings ▸ Audio still showing a
            // picker that did nothing.
            Option<&str>,
            // ⛔ **And which rung the ladder granted** — TASK-097C. ⚠ Named here
            // because a change that dropped it would silently return every session
            // to ordinary shared mode with the panel still saying otherwise.
            wavelyne_audio::device::ShareMode,
        ) -> Result<wavelyne_audio::engine::Engine, wavelyne_audio::device::OpenError>;

    // ⚠ The coercion is the assertion: this only compiles while `start` takes
    // an `Arm` and a ring by value.
    let _: StartsAnEngine = wavelyne_audio::engine::Engine::start;
}

#[test]
fn a_take_written_through_the_ring_is_playable_afterwards() {
    // ⛔ Built here, OUTSIDE the armed region: the metronome's voice is
    // allocated when the stream opens, exactly like everything else the
    // callback touches. See `click.rs`.
    let mut click = wavelyne_audio::click::Metronome::new();
    // ⛔ The end-to-end shape the production path now takes: the callback
    // pushes into a ring, a writer thread drains it to disk, and the file opens.
    // `engine.rs`'s own tests prove the callback fills the ring; this proves the
    // other half joins up.
    let (scheduler, mut audio) = schedule::channel();
    // ⚠ The timing channel, alongside the plan channel. `render_block` takes
    // both because the transport cannot run against a tempo map nobody gave it.
    let (_timing_scheduler, mut timing): (_, AudioSide<Timing>) = schedule::channel();
    scheduler.publish(session(1, 128));

    let mut transport = Transport::new(48_000);
    transport.record();
    let controls = Controls::default();
    let meters = Meters::new(2);
    let arm = std::sync::Arc::new(Arm::default());
    arm.set_armed(true);

    let ring = std::sync::Arc::new(SampleRing::new(1 << 14));
    let mut path = std::env::temp_dir();
    path.push("wavelyne-gate2-endtoend.wav");
    let _ = std::fs::remove_file(&path);

    let take =
        wavelyne_audio::record::TakeSession::start(&path, 1, 48_000, std::sync::Arc::clone(&ring))
            .expect("opens the take");

    let input = vec![0.5_f32; 128];
    let mut output = vec![0.0_f32; 128 * 2];
    for _ in 0..8 {
        render_block(
            &mut audio,
            &mut timing,
            &mut transport,
            &controls,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
            Block {
                input: &input,
                input_channels: 1,
                output: &mut output,
                output_channels: 2,
            },
            Some(RecordTap {
                arm: &arm,
                ring: &ring,
            }),
            &mut click,
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
    }

    let finished = take.finish().expect("finishes");
    assert_eq!(
        finished.frames,
        8 * 128,
        "samples were lost on the way to disk"
    );
    assert_eq!(wavelyne_audio::wav::repair(&path), Ok(8 * 128));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn recording_a_block_allocates_nothing() {
    // ⛔ Built here, OUTSIDE the armed region: the metronome's voice is
    // allocated when the stream opens, exactly like everything else the
    // callback touches. See `click.rs`.
    let mut click = wavelyne_audio::click::Metronome::new();
    // ⛔ The take path, armed and rolling. It pushes one sample at a time into
    // the ring precisely so that de-interleaving the device buffer does not
    // need a temporary — and this is what proves the temporary is not there.
    let (scheduler, mut audio) = schedule::channel();
    // ⚠ The timing channel, alongside the plan channel. `render_block` takes
    // both because the transport cannot run against a tempo map nobody gave it.
    let (_timing_scheduler, mut timing): (_, AudioSide<Timing>) = schedule::channel();
    scheduler.publish(session(4, 512));

    let mut transport = Transport::new(48_000);
    transport.record();
    let controls = Controls::default();
    let meters = Meters::new(2);
    let arm = Arm::default();
    arm.set_armed(true);
    let ring = SampleRing::new(1 << 16);

    let input = vec![0.25_f32; 512 * 2];
    let mut output = vec![0.0_f32; 512 * 2];

    // Warm-up outside the window.
    render_block(
        &mut audio,
        &mut timing,
        &mut transport,
        &controls,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
        Block {
            input: &input,
            input_channels: 2,
            output: &mut output,
            output_channels: 2,
        },
        Some(RecordTap {
            arm: &arm,
            ring: &ring,
        }),
        &mut click,
    );
    let mut sink = vec![0.0_f32; 1 << 16];
    ring.drain(&mut sink);

    let (_, counted) = armed(|| {
        render_block(
            &mut audio,
            &mut timing,
            &mut transport,
            &controls,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
            Block {
                input: &input,
                input_channels: 2,
                output: &mut output,
                output_channels: 2,
            },
            Some(RecordTap {
                arm: &arm,
                ring: &ring,
            }),
            &mut click,
        );
    });

    assert!(
        !ring.is_empty(),
        "nothing was recorded — the gate measured nothing"
    );
    assert!(
        counted.is_clean(),
        "recording allocated {} and freed {}",
        counted.allocations,
        counted.deallocations
    );
}

#[test]
fn taking_a_meter_snapshot_allocates_nothing() {
    // ⚠ The UI’s side, not the audio thread’s — but it runs 60 times a second
    // for the life of the session, and a per-frame allocation there is a
    // per-frame garbage collection.
    let meters = Meters::new(64);
    for channel in 0..64 {
        meters.write(channel, &[0.5; 128]);
    }
    let mut buffer = vec![0_u8; meters.snapshot_len()];

    let (written, counted) = armed(|| {
        meters.snapshot_into(
            &mut buffer,
            wavelyne_audio::meter::Playhead::default(),
            wavelyne_audio::meter::Signals::default(),
        )
    });
    assert!(written.is_some());
    assert!(counted.is_clean(), "a snapshot allocated {counted:?}");
}

#[test]
fn delivering_notes_allocates_nothing() {
    // ⛔ **The note stream's end** — TASK-053A's other half. It drains a ring
    // into a scratch every block for the life of the session, and Phase 7's
    // instruments render from that scratch. A `Vec` per block here would be a
    // heap allocation between a producer and every note they play.
    let mut mixer = wavelyne_audio::mixer::Mixer::new();
    let channel = mixer.add(wavelyne_audio::mixer::ChannelKind::Track, "Keys");
    if let Some(strip) = mixer.get_mut(channel) {
        strip.notes = Some(0);
    }
    let Ok(mut plan) = mixer.to_graph(512, &mut NoVoices) else {
        panic!("the render plan does not build");
    };

    let bank = std::sync::Arc::new(wavelyne_audio::notes::NoteBank::new(1));
    if let Some(ring) = bank.ring(0) {
        let events: Vec<wavelyne_audio::notes::NoteEvent> = (0..64)
            .map(|at| wavelyne_audio::notes::NoteEvent::on(at, 60, 100))
            .collect();
        ring.push(&events);
    }
    plan.set_notes(std::sync::Arc::clone(&bank));
    plan.set_rolling(true);
    plan.set_span(0, 1_000);

    let input = vec![0.0_f32; 512 * 2];
    let mut output = vec![0.0_f32; 512 * 2];
    // ⚠ A cold block first, for the reason `rendering_a_block_allocates_nothing`
    // gives: a first-call initialisation only shows on the first block.
    plan.process(
        &input,
        2,
        &mut output,
        2,
        512,
        &Meters::new(0),
        &wavelyne_audio::taps::Taps::none(),
    );

    let (_, counted) = armed(|| {
        plan.process(
            &input,
            2,
            &mut output,
            2,
            512,
            &Meters::new(0),
            &wavelyne_audio::taps::Taps::none(),
        )
    });
    assert!(counted.is_clean(), "delivering notes allocated {counted:?}");
}

#[test]
fn fanning_a_snapshot_out_to_two_windows_allocates_nothing() {
    // ⛔ **The path that actually runs now** — TASK-063A, FR-008. Every
    // window's meters go through the fanout, sixty times a second each, for the
    // life of the session. ⚠ The first read of a window registers it and
    // sizes its accumulator, which is where the allocations belong; the gate is
    // about every frame after that.
    let meters = wavelyne_audio::meter::Meters::new(64);
    for channel in 0..64 {
        meters.write(channel, &[0.5; 128]);
    }
    let fanout = wavelyne_audio::meter::Fanout::new();
    let mut buffer = vec![0_u8; meters.snapshot_len()];

    // ⚠ Warm both windows up, and let both accumulators reach full width.
    for _ in 0..3 {
        for label in ["main", "panel-mixer"] {
            let _ = fanout.snapshot_into(
                &meters,
                label,
                &mut buffer,
                wavelyne_audio::meter::Playhead::default(),
                wavelyne_audio::meter::Signals::default(),
            );
        }
    }

    let (written, counted) = armed(|| {
        fanout.snapshot_into(
            &meters,
            "panel-mixer",
            &mut buffer,
            wavelyne_audio::meter::Playhead::default(),
            wavelyne_audio::meter::Signals::default(),
        )
    });
    assert!(written.is_some());
    assert!(
        counted.is_clean(),
        "a fanned snapshot allocated {counted:?}"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// The per-block budget
// ─────────────────────────────────────────────────────────────────────────────

/// The share of one block's wall-clock time the graph may take.
///
/// ⛔ **A share, not a microsecond count.** A fixed ceiling is a number that is
/// generous on the developer's machine and impossible on the slowest CI runner,
/// and the "fix" is always to raise it until it stops failing. A block at 48 kHz
/// and 128 frames is 2.67 ms of audio; taking more than a fifth of that to sum
/// thirty-two tracks means something is wrong with the code rather than with the
/// machine.
///
/// ⚠ Generous on purpose. This is a **regression** gate: its job is to notice a
/// change that makes rendering ten times more expensive, not to hold a
/// performance target. The number to watch is the one it prints.
const BUDGET_SHARE: f64 = 0.20;

/// Renders `blocks` blocks and returns the mean microseconds each one took.
fn cost_per_block(tracks: usize, frames: usize, blocks: usize) -> f64 {
    let mut plan = session(tracks, frames);
    let input = vec![0.15_f32; frames * 2];
    let mut output = vec![0.0_f32; frames * 2];
    // ⚠ A real bank, so the budget includes the metering taps the plan now
    // carries. Measuring with an empty one would time a graph the engine does
    // not run.
    let meters = Meters::new(tracks + 4);
    // ⚠ Warm-up outside the timing, so the first-touch page faults on the
    // scratch are not charged to the measurement.
    for _ in 0..16 {
        plan.process(
            &input,
            2,
            &mut output,
            2,
            frames,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
    }

    let started = Instant::now();
    for _ in 0..blocks {
        plan.process(
            &input,
            2,
            &mut output,
            2,
            frames,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
    }
    let elapsed = started.elapsed();

    #[allow(clippy::cast_precision_loss)]
    let mean = elapsed.as_secs_f64() * 1_000_000.0 / blocks as f64;
    mean
}

#[test]
fn the_per_block_cost_is_a_number_in_the_log_and_under_its_ceiling() {
    // ⛔ **It prints a table.** The guide's point: *"a regression then shows up
    // as a number in CI rather than as a click in somebody's session"*. Run with
    // `cargo test -- --nocapture` to read it.
    println!("\n  per-block cost, 48 kHz, 32 tracks into a bus into a master");
    println!("  ┌────────┬────────────┬────────────┬────────┐");
    println!("  │ frames │  budget µs │   actual µs│  share │");
    println!("  ├────────┼────────────┼────────────┼────────┤");

    let mut over: Vec<String> = Vec::new();
    for frames in [128_usize, 512] {
        let budget_us = f64::from(u32::try_from(frames).unwrap_or(u32::MAX)) / 48_000.0 * 1e6;
        let actual_us = cost_per_block(32, frames, 2_000);
        let share = actual_us / budget_us;
        // ⚠ The column is a percentage, so it is printed as one. The first
        // version printed the raw ratio with a `%` after it — every row read
        // "0.0%" whatever the cost was, which is a table that cannot show a
        // regression, which is the only thing it is for.
        let percent = share * 100.0;
        println!("  │ {frames:>6} │ {budget_us:>10.1} │ {actual_us:>10.1} │ {percent:>5.2}% │");
        if share > BUDGET_SHARE {
            over.push(format!(
                "{frames} frames took {actual_us:.1} µs, which is {:.0}% of the block \
                 (ceiling {:.0}%)",
                share * 100.0,
                BUDGET_SHARE * 100.0
            ));
        }
    }
    println!("  └────────┴────────────┴────────────┴────────┘\n");

    assert!(over.is_empty(), "over the per-block budget:\n  {over:?}");
}

#[test]
fn the_budget_test_is_measuring_something() {
    // ⛔ The canary again, in the other direction. A `cost_per_block` that
    // returned zero — a loop optimised away, a `frames` of nought, a plan that
    // renders nothing — would pass the budget test for ever with a beautiful
    // table of zeroes.
    let cost = cost_per_block(32, 512, 500);
    assert!(
        cost > 0.0,
        "the budget test measured {cost} µs per block, which means it measured nothing"
    );
}

#[test]
fn the_preview_does_not_allocate_while_it_mixes() {
    // ⛔⛔ **THE PREVIEW RUNS ON THE AUDIO THREAD LIKE EVERYTHING ELSE HERE.**
    //
    // ▶ It is mixed after the graph on every block of every session, so it is
    // under the same rule as `process`: no allocation, no free, no blocking
    // lock. ⚠ **Freeing is the one that is easy to miss.** Handing the voice a
    // new buffer replaces the old one, and dropping the last `Arc` to a
    // four-second stereo buffer calls the allocator — which is why the outgoing
    // buffer is parked for the app thread rather than dropped in `mix`.
    //
    // ⚠ Everything is built and warmed *before* the counter arms, exactly as
    // the device gate above does it.
    use wavelyne_audio::preview::{Direction, Preview, PREVIEW_CHANNELS};
    use std::sync::Arc;

    let preview = Preview::new();
    // ⛔⛔ **MOVED IN, NOT CLONED IN — OR THIS GATE CANNOT FAIL.**
    //
    // ⚠ Dropping an `Arc` only calls the allocator when it is the **last**
    // reference. If the test kept a clone alive, a `mix` that dropped the
    // outgoing buffer would merely decrement a counter, the allocator would
    // never be reached, and this would stay green over exactly the defect it
    // exists to catch. The preview must hold the only reference.
    let first: Arc<[f32]> = vec![0.25_f32; 4_096 * PREVIEW_CHANNELS].into();
    let second: Arc<[f32]> = vec![0.5_f32; 4_096 * PREVIEW_CHANNELS].into();
    const BLOCK: usize = 512;
    let mut out = vec![0.0_f32; BLOCK * PREVIEW_CHANNELS];

    // Warm it: the handover, a play and a wrap all happen once before anything
    // is measured.
    preview.load(first, 48_000.0);
    preview.set_looping(true);
    preview.mix(&mut out, PREVIEW_CHANNELS);
    let _ = preview.take_retired();

    let (_, counted) = armed(|| {
        for _ in 0..8 {
            preview.mix(&mut out, PREVIEW_CHANNELS);
        }
    });
    assert!(
        counted.is_clean(),
        "the preview allocated while mixing: {counted:?}"
    );

    // ⛔ **And while a buffer is being swapped underneath it**, which is the
    // path that frees.
    preview.load(second, 48_000.0);
    let (_, swapped) = armed(|| {
        for _ in 0..4 {
            preview.mix(&mut out, PREVIEW_CHANNELS);
        }
    });
    assert!(
        swapped.is_clean(),
        "the preview allocated or freed while taking a new buffer: {swapped:?}"
    );

    // ⚠ Reverse is a different index walk, so it is measured too.
    preview.set_direction(Direction::Reverse);
    let (_, reversed) = armed(|| {
        for _ in 0..4 {
            preview.mix(&mut out, PREVIEW_CHANNELS);
        }
    });
    assert!(
        reversed.is_clean(),
        "the preview allocated while playing backwards: {reversed:?}"
    );

    // ⚠ The parked buffer is collected here, off the measured window, which is
    // the whole point of parking it.
    assert!(
        preview.take_retired().is_some(),
        "the replaced buffer never reached the app thread, so it was freed on \
         the audio thread or leaked"
    );
}

/// ⛔⛔ **THE `unsafe_code` REGISTRY IN `Cargo.toml` NAMES EVERY SITE.**
///
/// ▸ **It said "two places … and nowhere else" while there were eight.** A
/// registry that has drifted is worse than none: it makes a site nobody reviewed
/// look like one somebody did, and it carried a bullet for a C++ bridge that had
/// already left the tree. Corrected with TASK-097C, 2026-09-03.
///
/// ⚠ **This walks the tree rather than trusting the list.** Every file in this
/// workspace holding `#![allow(unsafe_code)]` must be named in the comment
/// beside `unsafe_code = "warn"`, so the next site cannot be added in silence.
///
/// ⚠ `web/spike/` is deliberately out of scope — it declares its own
/// `[workspace]` and these lints do not reach it. So is any folder that is a
/// checkout of its own (a git worktree under `.claude/worktrees/`): it went red
/// on 2026-12-03 over the integration worktree's copy of `priority.rs`.
#[test]
fn the_unsafe_registry_is_complete() {
    fn walk(dir: &std::path::Path, found: &mut Vec<String>, root: &std::path::Path) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if path.is_dir() {
                // ⚠ Build output and the out-of-workspace spike.
                if name == "target" || name == "node_modules" || name == ".git" || name == "web" {
                    continue;
                }
                // ⚠ **And another checkout inside this one** — a git worktree under
                // `.claude/worktrees/` holds its own `.git` and its own copy of every
                // site, on another branch. Its registry is its own manifest's.
                if path.join(".git").exists() {
                    continue;
                }
                walk(&path, found, root);
            } else if name.ends_with(".rs") {
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                if text.contains("#![allow(unsafe_code)]") {
                    let shown = path
                        .strip_prefix(root)
                        .unwrap_or(&path)
                        .to_string_lossy()
                        .replace('\\', "/");
                    found.push(shown);
                }
            }
        }
    }

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(std::path::Path::parent)
        .expect("the workspace root is two levels above this crate")
        .to_path_buf();

    let manifest =
        std::fs::read_to_string(root.join("Cargo.toml")).expect("the workspace manifest is there");
    // ⛔ **The registry only**, not the whole file — otherwise a path mentioned
    // anywhere in `Cargo.toml` would satisfy the check.
    let registry = manifest
        .split("unsafe_code = ")
        .nth(1)
        .and_then(|rest| rest.split("unused_crate_dependencies").next())
        .expect("the unsafe_code lint and its comment are in the workspace manifest");

    let mut sites = Vec::new();
    walk(&root, &mut sites, &root);
    assert!(
        !sites.is_empty(),
        "the walk found no unsafe sites at all, so it is not looking where it thinks it is"
    );

    let missing: Vec<&String> = sites
        .iter()
        .filter(|site| {
            // ⚠ Matched on the file name as written in the registry, which wraps
            // long paths across comment lines.
            // ⚠ **Matched on the file NAME**, which is how the registry writes
            // the longer paths — it wraps them across comment lines. Testing the
            // full path as well could never change the verdict: a registry
            // containing the path contains the name.
            let file = site.rsplit('/').next().unwrap_or(site);
            !registry.contains(file)
        })
        .collect();

    assert!(
        missing.is_empty(),
        "these files allow unsafe code and the registry beside `unsafe_code = \"warn\"` in          Cargo.toml does not name them: {missing:?}
⛔ A new site is a conversation, not an edit."
    );
}

#[test]
fn every_note_device_plays_its_notes_without_allocating() {
    // ⛔⛔ **THE HALF OF THE ROSTER THE PROCESS SWEEP SKIPS.** The sweep above
    // walks every built device except `Domain::Note` — a note device writes
    // notes rather than audio — so the arpeggiators, the chord builders and
    // the humanisers ran on the audio thread with nothing counting what their
    // `process_notes` did. They now carry real per-block state (per-pitch
    // emitted tables, a transport-locked step clock, a humanise queue, an
    // ordered walk), and a table that grows on the first chord is a `Vec` on
    // the audio thread every time a producer plays one.
    //
    // ⚠ Rolling, with a playhead that moves at 120 BPM (25 frames a tick at
    // 960 ppq) and a section ahead, so the clock- and structure-driven paths
    // run; a chord, a note on and off inside the block, and a pressure — every
    // tenth block, so the between-notes paths run too.
    use wavelyne_dsp::device::{
        Context, Domain, Lookahead, NoteMessage, NoteStream, Status, TimedNote, MAX_BLOCK_NOTES,
    };
    use wavelyne_dsp::registry;

    const FRAMES: usize = 480;
    const BLOCKS: usize = 59;

    let on = |frame: u32, note: u8| TimedNote {
        frame,
        message: NoteMessage::on(note, 0.8),
    };
    let played = [
        // ⛔ A note struck at its own pan and fine pitch (TASK-398C) — which
        // every note device passes on, moves or voices.
        TimedNote {
            frame: 0,
            message: NoteMessage::on_with(60, 0.8, -50, 25),
        },
        on(0, 64),
        on(0, 67),
        on(100, 72),
        TimedNote {
            frame: 300,
            message: NoteMessage::off(72),
        },
        TimedNote {
            frame: 400,
            message: NoteMessage::Pressure {
                note: 60,
                amount: 0.5,
            },
        },
        // ⛔ And the track's wheels, which every note device passes on
        // (TASK-381).
        TimedNote {
            frame: 420,
            message: NoteMessage::Channel(wavelyne_dsp::device::Expression::Bend {
                semitones: 1.0,
                position: 0.5,
            }),
        },
        TimedNote {
            frame: 440,
            message: NoteMessage::Channel(wavelyne_dsp::device::Expression::Modulation {
                amount: 0.5,
            }),
        },
    ];
    let context = |block: usize| Context {
        sample_rate: 48_000.0,
        tempo_bpm: 120.0,
        ppq: 960,
        rolling: true,
        playhead_ticks: u64::try_from(block * FRAMES / 25).unwrap_or(u64::MAX),
        lookahead: Lookahead {
            next_section_ticks: Some(960),
            ..Lookahead::default()
        },
        ..Context::default()
    };
    // ⚠ Pre-sized, as the plan's own note scratch is: the device writes into
    // it and never grows it.
    let mut output = vec![
        TimedNote {
            frame: 0,
            message: NoteMessage::AllOff,
        };
        MAX_BLOCK_NOTES
    ];

    let mut checked = 0_usize;
    let mut dirty: Vec<String> = Vec::new();
    for spec in registry::ALL
        .iter()
        .filter(|spec| spec.status == Status::Built && spec.domain == Domain::Note)
    {
        let Some(mut device) = registry::build(spec.type_id, 48_000.0, FRAMES) else {
            continue;
        };
        // ⚠ Warmed outside the window, notes and all: a device is entitled to
        // allocate on its first block.
        {
            let mut stream = NoteStream::new(&played, &mut output, FRAMES, context(0));
            device.process_notes(&mut stream);
        }
        let ((), counted) = armed(|| {
            for block in 1..=BLOCKS {
                let input: &[TimedNote] = if block % 10 == 0 { &played } else { &[] };
                let mut stream = NoteStream::new(input, &mut output, FRAMES, context(block));
                device.process_notes(&mut stream);
            }
        });
        checked += 1;
        if !counted.is_clean() {
            dirty.push(format!(
                "{} allocated {} and freed {}",
                spec.type_id, counted.allocations, counted.deallocations
            ));
        }
    }

    assert!(
        dirty.is_empty(),
        "⛔ a note device allocated on the audio thread:
  {}",
        dirty.join(
            "
  "
        )
    );
    // ⛔ The presence half: an absence is green against a roster nothing walked.
    assert!(
        checked >= 16,
        "only {checked} note devices were measured, which is not the roster"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// The input side: rate conversion, settling, the take tap, flush-to-zero —
// CRPA9, CRPA10 and CRD20 (wave-2 A2)
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔⛔ **CONVERTING THE INPUT'S RATE ALLOCATES NOTHING** — CRPA9.
///
/// ▶ `record::InputFeed` runs in the INPUT callback, which is an audio thread
/// too: a 44.1 kHz microphone under a 48 kHz output is converted there, block
/// by block. Its filter and scratch are sized in `new`; this is the gate that
/// says `push` never reaches the allocator — including for a callback longer
/// than one internal chunk.
#[test]
fn converting_the_input_rate_allocates_nothing() {
    let ring = SampleRing::new(1 << 16);
    let mut feed = wavelyne_audio::record::InputFeed::new(44_100, 48_000, 2);
    assert!(feed.converting(), "the fixture is not converting anything");
    let block = vec![0.25_f32; 441 * 2];
    let long = vec![0.25_f32; 9_000 * 2];
    let mut out = vec![0.0_f32; 480 * 2];
    // Warm it once, outside the window.
    feed.push(&block, &ring);
    let _ = ring.drain(&mut out);

    let ((), counted) = armed(|| {
        for _ in 0..50 {
            feed.push(&block, &ring);
            let _ = ring.drain_live(&mut out, 2, false);
        }
        feed.push(&long, &ring);
    });
    assert!(
        counted.is_clean(),
        "⛔ converting the input's rate allocated on the input thread: {counted:?}"
    );
}

/// ⛔⛔ **SETTLING THE INPUT, TAPPING A TAKE BY FRAME, AND FLUSH-TO-ZERO
/// ALLOCATE NOTHING** — CRPA9, CRPA10 and CRD20.
///
/// ⚠ The three new things the output callback does: the input ring's backlog
/// is thrown away when the transport is not writing, the take is decided per
/// frame and pushed a lane at a time, and the block runs under a
/// `denormal::Guard` — constructed and dropped inside the window.
#[test]
fn settling_the_input_and_tapping_a_take_allocate_nothing() {
    let input = SampleRing::new(1 << 16);
    let take = SampleRing::new(1 << 16);
    let arm = Arm::default();
    arm.set_armed(true);
    arm.set_input(1);
    assert!(arm.set_punch(Some(wavelyne_audio::record::Punch {
        start: 100_000,
        end: 900_000,
    })));
    // ⚠ A backlog built from input-period pushes, as a real one is — a single
    // 20 000-sample push would itself be the "period" and nothing would settle.
    let period = vec![0.5_f32; 480 * 2];
    let interleaved = vec![0.5_f32; 512 * 2];
    let mut out = vec![0.0_f32; 512 * 2];
    for _ in 0..20 {
        input.push(&period);
    }

    let ((), counted) = armed(|| {
        let flush = wavelyne_audio::denormal::Guard::new();
        let _ = input.drain_live(&mut out, 2, true);
        let keep = wavelyne_audio::record::writable(&arm, 0, 2_621.44, 512, 0);
        let _ = take.push_lane(&interleaved, 2, arm.input(), keep);
        drop(flush);
    });
    assert!(
        counted.is_clean(),
        "⛔ settling, tapping or flushing allocated on the audio thread: {counted:?}"
    );
    assert!(
        !take.is_empty(),
        "the fixture tapped nothing, so it measured nothing"
    );
    // ⚠ R1 (review item 12): settled to a period plus the jitter slack —
    // this was `<= 480 * 2`, the old slack-free level.
    assert!(
        input.len() <= 480 * 2 + 2 * wavelyne_audio::record::JITTER_FRAMES,
        "the fixture settled nothing"
    );
}

/// ⛔⛔ **A LIVE NOTE FROM EITHER DOOR, DRAINED, ALLOCATES NOTHING** — TASK-034.
///
/// ▶ `LiveNotes` gained a lane per door (the virtual keyboard's and a MIDI
/// port's), a producer guard, and a clear the READER applies at its next
/// drain. The drain is the audio thread's and the push is `midir`'s real-time
/// thread; neither may allocate, and until now nothing counted either.
#[test]
fn a_live_note_from_either_door_allocates_nothing() {
    use wavelyne_audio::live::{Door, LiveNotes};
    use wavelyne_audio::midi::{decode, Filter, Message};

    let live = LiveNotes::new(4);
    let filter = Filter::default();
    // ⛔ And the track's wheels — a bend, the mod wheel and channel pressure,
    // decoded and queued on `midir`'s thread (TASK-381).
    let wire: [&[u8]; 6] = [
        &[0x90, 60, 100],
        &[0xB0, 64, 127],
        &[0xE0, 0x00, 0x60],
        &[0xB0, 1, 100],
        &[0xD0, 90],
        &[0x80, 60, 0],
    ];
    let mut out = [Message::AllNotesOff; 16];

    let (taken, counted) = armed(|| {
        for data in wire {
            if let Ok(message) = decode(data, &filter) {
                live.push_from(Door::Port, 1, message);
            }
        }
        live.push_from(Door::Screen, 1, Message::note_on(64, 90));
        live.clear_door(Door::Screen);
        live.push_from(
            Door::Screen,
            1,
            Message::NoteOff {
                note: 64,
                velocity: 0,
            },
        );
        live.drain(1, &mut out)
    });
    assert!(counted.is_clean(), "a live note allocated: {counted:?}");
    // ⚠ The port's on and off and its three wheels (the pedal going down is
    // refused by the note queue — only its lift is carried), and the screen's
    // release — the screen's note-on was cleared.
    assert_eq!(taken, 6);
}

/// ⛔⛔ **R1 (review item 4) — A SWAP THAT CARRIES THE COMPENSATION LINES
/// ALLOCATES NOTHING AND FREES NOTHING.**
///
/// ▶ `RenderPlan::take_over` now moves every `Delay` line's audio from the old
/// plan into the new one, on the audio thread. A line is a `Vec` of up to ten
/// seconds of samples: cloned, or dropped here instead of in the scheduler,
/// it would be the largest allocation the callback could ever make.
#[test]
fn a_swap_that_carries_the_compensation_lines_allocates_nothing() {
    use wavelyne_audio::mixer::{ChannelKind, Mixer, StockSlot};

    let mut mixer = Mixer::new();
    mixer.set_sample_rate(48_000.0);
    let vox = mixer.add(ChannelKind::Track, "Vox");
    let keys = mixer.add(ChannelKind::Track, "Keys");
    match mixer.get_mut(vox) {
        Some(strip) => {
            strip.input = Some(0);
            strip.monitor = true;
            // ⚠ A look-ahead limiter: it declares latency, so the keys are
            // levelled against it through compensation lines.
            strip.chain = vec![StockSlot {
                type_id: "compressor".to_owned(),
                params: vec![-18.0, 4.0, 10.0, 100.0, 6.0, 0.0, 0.0, 0.0, 20.0, 4.0],
                state: Vec::new(),
                samples: Vec::new(),
                key: Some([2; 16]),
            }
            .into()];
        }
        None => panic!("the channel that was just added is not there"),
    }
    match mixer.get_mut(keys) {
        Some(strip) => {
            strip.notes = Some(0);
            strip.instrument = Some(
                StockSlot {
                    type_id: "modelled_synth".to_owned(),
                    params: Vec::new(),
                    state: Vec::new(),
                    samples: Vec::new(),
                    key: Some([4; 16]),
                }
                .into(),
            );
        }
        None => panic!("the channel that was just added is not there"),
    }
    match mixer.to_graph(128, &mut NoVoices) {
        Ok(plan) => assert!(
            plan.total_delay_frames() > 0,
            "the fixture compensates nothing, so this would measure an ordinary swap"
        ),
        Err(error) => panic!("the plan did not build: {error:?}"),
    }

    let (scheduler, mut audio): (_, AudioSide<RenderPlan>) = schedule::channel();
    let publish = |mixer: &Mixer| {
        scheduler.collect();
        match mixer.to_graph_carrying(128, &mut NoVoices, scheduler.carry()) {
            Ok(plan) => scheduler.publish(Box::new(plan)),
            Err(error) => panic!("the plan did not build: {error:?}"),
        }
    };
    publish(&mixer);
    audio.take_pending();
    let input = vec![0.2_f32; 128];
    let mut output = vec![0.0_f32; 128 * 2];
    let meters = Meters::new(4);
    audio.render(
        &input,
        1,
        &mut output,
        2,
        128,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
    );

    // A fader move: the same graph, the same compensation, a new plan.
    match mixer.get_mut(keys) {
        Some(strip) => strip.gain_db = -6.0,
        None => panic!("the strip went away"),
    }
    publish(&mixer);

    let (swapped, counted) = armed(|| {
        let swapped = audio.take_pending();
        audio.render(
            &input,
            1,
            &mut output,
            2,
            128,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
        swapped
    });
    assert!(swapped, "the plan was not picked up");
    assert!(
        counted.is_clean(),
        "carrying the compensation lines allocated {} and freed {} on the audio thread",
        counted.allocations,
        counted.deallocations
    );
}

/// ⛔⛔ **THE INTERFACE SOUNDS ALLOCATE NOTHING AND FREE NOTHING** — playing,
/// overlapping, switched off mid-sound, silenced by a take, and taking a new
/// bank, which is the path that would free the old one.
///
/// ⚠ The banks are MOVED in, so the voice holds the only reference to the one
/// it plays: a hand-over that dropped it instead of giving it back would reach
/// the allocator and fail this, rather than merely decrement a count.
#[test]
fn the_interface_sounds_allocate_nothing_and_free_nothing() {
    use wavelyne_audio::uisfx::{UiSound, UiSoundBank, UiSoundVoice, UiSounds};
    use std::sync::Arc;

    let bank = |frames: usize| {
        Arc::new(UiSoundBank::new(
            48_000,
            std::array::from_fn(|_| vec![0.25_f32; frames]),
        ))
    };
    let shared = UiSounds::default();
    let mut voice = UiSoundVoice::new();
    let mut out = vec![0.0_f32; 512 * 2];
    shared.load(bank(4_096));
    // Warm it: the first hand-over happens before anything is measured.
    voice.mix(&shared, &mut out, 2, true);

    let ((), counted) = armed(|| {
        for sound in UiSound::ALL {
            shared.play(sound);
        }
        for _ in 0..8 {
            voice.mix(&shared, &mut out, 2, true);
        }
        shared.play(UiSound::ModalOpen);
        voice.mix(&shared, &mut out, 2, true);
        shared.set_on(false);
        voice.mix(&shared, &mut out, 2, true);
        shared.set_on(true);
        shared.play(UiSound::Still);
        voice.mix(&shared, &mut out, 2, false);
    });
    assert!(
        counted.is_clean(),
        "the interface sounds allocated or freed while mixing: {counted:?}"
    );

    shared.load(bank(2_048));
    let ((), swapped) = armed(|| {
        shared.play(UiSound::PanelShow);
        for _ in 0..4 {
            voice.mix(&shared, &mut out, 2, true);
        }
    });
    assert!(
        swapped.is_clean(),
        "⛔ the interface sounds freed the old bank on the audio thread: {swapped:?}"
    );
    assert!(voice.sounding() || out.iter().any(|&sample| sample != 0.0));
}

/// ⛔⛔ **THE STRIP'S SEVEN EFFECTS, UNDER THE ONE RULE** — Flipcopy's knob grid
/// on every mixer strip.
///
/// ▶ Three things the strip does on the audio thread, each under the counter:
/// a knob moved by the swap (`set_param`, every control the swap may move at
/// both ends, its default and a NaN); a block through every stage as it
/// ENGAGES, runs and DISENGAGES (an engage empties a delay line and a tank,
/// which must be a fill and never a fresh buffer); and a swap that carries a
/// running strip whose knobs moved, then renders through it.
///
/// ⛔ **And a character's engine** (TASK-864): Heat's character is the one
/// control the swap never moves (`param_is_realtime`), since choosing Tape,
/// Tube or Clip builds that device. Chosen off the thread, every block
/// through the device and every Heat move after it is under the counter too.
///
/// ⛔ **And Tame's** (TASK-867): its first move off zero builds `Wavelyne
/// Resonance`, so that one move is the swap's to refuse too. Built off the
/// thread, every block through it is under the counter: Tame turned, left at
/// zero until its engine rests, turned up again from cold, and a reset.
#[test]
fn the_strip_effects_allocate_nothing_on_the_audio_thread() {
    use wavelyne_audio::mixer::{ChannelKind, Mixer};
    use wavelyne_dsp::device::{Block as DeviceBlock, Context, StockDevice};
    use wavelyne_dsp::strip::{
        Character, StripFx, StripKnobs, COMPRESSOR_ON, COMPRESSOR_SOURCE, HEAT, HEAT_CHARACTER,
        PARAMS, TAME,
    };

    // ── A knob, moved where the swap moves it ───────────────────────────────
    let mut strip = StripFx::new(48_000.0, 512);
    let live: Vec<usize> = (0..PARAMS.len())
        .filter(|&index| strip.param_is_realtime(index))
        .collect();
    assert_eq!(
        live.len() + 2,
        PARAMS.len(),
        "only Heat's character and Tame's first move off zero stay off the audio thread"
    );
    assert!(!strip.param_is_realtime(HEAT_CHARACTER));
    assert!(!strip.param_is_realtime(TAME));
    let ((), counted) = armed(|| {
        for &index in &live {
            let param = &PARAMS[index];
            for value in [param.min, param.max, param.default, f64::NAN] {
                strip.set_param(index, value);
            }
        }
        let _ = strip.latency_samples();
    });
    assert!(
        counted.is_clean(),
        "moving a strip knob allocated {counted:?}"
    );

    // ── Every stage engaging, running and going back to rest ────────────────
    let mut samples = vec![0.25_f64; 512 * 2];
    let process = |strip: &mut StripFx, samples: &mut [f64]| {
        let mut block = DeviceBlock::split(samples, Context::default());
        strip.process(&mut block);
    };
    let ((), counted) = armed(|| {
        for &index in &live {
            let param = &PARAMS[index];
            strip.set_param(index, param.max * 0.5 + param.min * 0.25);
        }
        for _ in 0..16 {
            process(&mut strip, &mut samples);
        }
        for &index in &live {
            strip.set_param(index, 0.0);
        }
        // ⚠ Long enough for the glides to arrive and the echo to ring out;
        // the room keeps running, which is the stage still in the path.
        samples.fill(0.0);
        for _ in 0..200 {
            process(&mut strip, &mut samples);
        }
        // …and back in again, which empties every line it re-engages. ⚠ Echo
        // now stays in the path until its LINES hold nothing (CRR-3) — longer
        // than this loop — so `reset` takes every stage out first, and the
        // re-engage below really does empty the dirty lines under the counter.
        strip.reset();
        strip.set_param(wavelyne_dsp::strip::ECHO, 0.5);
        strip.set_param(wavelyne_dsp::strip::HEAT, 0.5);
        strip.set_param(wavelyne_dsp::strip::LOW, 6.0);
        for _ in 0..4 {
            process(&mut strip, &mut samples);
        }
    });
    assert!(
        counted.is_clean(),
        "the strip allocated {} and freed {} while processing",
        counted.allocations,
        counted.deallocations
    );

    // ── TASK-864: a character's engine, chosen off the thread ───────────────
    for character in [Character::Tape, Character::Tube, Character::Clip] {
        let mut strip = StripFx::new(48_000.0, 512);
        // ⚠ Here, uncounted: this is where the graph builds a strip, and it
        // builds the device.
        strip.set_param(HEAT_CHARACTER, character.value());
        strip.settle();
        assert!(strip.latency_samples() > 0, "{character:?} built no device");
        let mut samples = vec![0.25_f64; 512 * 2];
        let ((), counted) = armed(|| {
            // Heat at zero: the dry side, as late as the device.
            for _ in 0..4 {
                process(&mut strip, &mut samples);
            }
            for &index in &live {
                let param = &PARAMS[index];
                for value in [param.min, param.max, param.default, f64::NAN] {
                    strip.set_param(index, value);
                }
            }
            // Heat coming up, held, and going back to zero.
            strip.set_param(HEAT, 0.7);
            for _ in 0..16 {
                samples.fill(0.25);
                process(&mut strip, &mut samples);
            }
            strip.set_param(HEAT, 0.0);
            for _ in 0..16 {
                samples.fill(0.25);
                process(&mut strip, &mut samples);
            }
            strip.reset();
            strip.set_param(HEAT, 1.0);
            for _ in 0..4 {
                samples.fill(0.25);
                process(&mut strip, &mut samples);
            }
            let _ = strip.latency_samples();
        });
        assert!(
            counted.is_clean(),
            "⛔ {character:?}: the strip's engine allocated {} and freed {} on the audio thread",
            counted.allocations,
            counted.deallocations
        );
    }

    // ── TASK-867: Tame's engine, built off the thread ───────────────────────
    {
        let mut strip = StripFx::new(48_000.0, 512);
        // ⚠ Here, uncounted: Tame's first move off zero is where the graph
        // builds a strip, and it builds the device.
        strip.set_param(TAME, 0.4);
        strip.settle();
        assert!(strip.latency_samples() > 0, "Tame built no device");
        assert!(
            strip.param_is_realtime(TAME),
            "with its engine here, Tame is a knob like any other"
        );
        let mut samples = vec![0.25_f64; 512 * 2];
        let mut blocks = |strip: &mut StripFx, count: usize| {
            for _ in 0..count {
                samples.fill(0.25);
                process(strip, &mut samples);
            }
        };
        let ((), counted) = armed(|| {
            blocks(&mut strip, 8);
            for &index in &live {
                let param = &PARAMS[index];
                for value in [param.min, param.max, param.default, f64::NAN] {
                    strip.set_param(index, value);
                }
            }
            // Every source chosen on a compressor that is running.
            strip.set_param(COMPRESSOR_ON, 1.0);
            for source in 0..6 {
                strip.set_param(COMPRESSOR_SOURCE, f64::from(source));
                blocks(&mut strip, 2);
            }
            // Tame up, down to zero until its engine rests, and up from cold.
            strip.set_param(TAME, 1.0);
            blocks(&mut strip, 16);
            strip.set_param(TAME, 0.0);
            blocks(&mut strip, 64);
            strip.set_param(TAME, 0.6);
            blocks(&mut strip, 16);
            strip.reset();
            strip.set_param(TAME, 1.0);
            blocks(&mut strip, 4);
            let _ = strip.latency_samples();
        });
        assert!(
            counted.is_clean(),
            "⛔ Tame's engine allocated {} and freed {} on the audio thread",
            counted.allocations,
            counted.deallocations
        );
    }

    // ── A swap that carries a running strip whose knobs moved ───────────────
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(48_000.0);
    let vox = mixer.add(ChannelKind::Track, "Vox");
    let knobs = |room: f64, low: f64| StripKnobs {
        eq_low_db: low,
        eq_mid_db: -3.0,
        eq_high_db: 2.0,
        room,
        echo: 0.4,
        heat: 0.3,
        pitch_mod: 0.5,
        // ⛔ TASK-423: Granular and the strip compressor in the same swap.
        granular: 0.4,
        compressor_on: 1.0,
        compressor_threshold_db: -24.0,
        ..StripKnobs::default()
    };
    match mixer.get_mut(vox) {
        Some(channel) => {
            channel.input = Some(0);
            channel.monitor = true;
            channel.fx = knobs(0.6, 4.0);
        }
        None => panic!("the channel that was just added is not there"),
    }
    let (scheduler, mut audio): (_, AudioSide<RenderPlan>) = schedule::channel();
    let publish = |mixer: &Mixer| {
        scheduler.collect();
        match mixer.to_graph_carrying(128, &mut NoVoices, scheduler.carry()) {
            Ok(plan) => scheduler.publish(Box::new(plan)),
            Err(error) => panic!("the plan did not build: {error:?}"),
        }
    };
    publish(&mixer);
    audio.take_pending();
    let input = vec![0.2_f32; 128];
    let mut output = vec![0.0_f32; 128 * 2];
    let meters = Meters::new(4);
    for _ in 0..4 {
        audio.render(
            &input,
            1,
            &mut output,
            2,
            128,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
    }
    assert!(
        !scheduler.carry().is_empty(),
        "the strip was not left in the carry, so the swap below carries nothing"
    );
    match mixer.get_mut(vox) {
        Some(channel) => channel.fx = knobs(0.9, -6.0),
        None => panic!("the strip went away"),
    }
    publish(&mixer);
    let (swapped, counted) = armed(|| {
        let swapped = audio.take_pending();
        for _ in 0..4 {
            audio.render(
                &input,
                1,
                &mut output,
                2,
                128,
                &meters,
                &wavelyne_audio::taps::Taps::none(),
            );
        }
        swapped
    });
    assert!(swapped, "the plan was not picked up");
    assert!(
        counted.is_clean(),
        "carrying the strip allocated {} and freed {} on the audio thread",
        counted.allocations,
        counted.deallocations
    );
    assert!(output.iter().all(|sample| sample.is_finite()));
}

#[test]
fn the_guitar_amp_changes_voicing_without_allocating() {
    // ⛔ **TASK-379: the path the sweep above cannot reach.** That sweep sets a
    // control and RESETS before it measures, so the Wavelyne Guitar Amp's Model
    // crossfade — both voicings running at once, the incoming one reset
    // mid-song, a fade turned round half-way — never ran under its counter.
    // Here it runs armed: four changes over 64 blocks of 128 frames, the
    // second one back before the first fade (480 frames) has finished.
    use wavelyne_dsp::device::{Block as DeviceBlock, Context, CHANNELS};
    use wavelyne_dsp::registry;

    const BLOCK: usize = 128;
    let Some(mut device) = registry::build("guitar_amp", 48_000.0, BLOCK) else {
        panic!("the Wavelyne Guitar Amp did not build");
    };
    let Some(model) = device.spec().index_of("model") else {
        panic!("the Wavelyne Guitar Amp has no Model control");
    };
    let context = Context {
        sample_rate: 48_000.0,
        ..Context::default()
    };
    let source: Vec<f64> = (0..BLOCK * CHANNELS)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let at = (n % BLOCK) as f64 / 48_000.0;
            0.4 * (core::f64::consts::TAU * 110.0 * at).sin()
        })
        .collect();
    let mut lanes = source.clone();
    // ⚠ Warmed outside the window: a device may allocate on its first block.
    {
        let (head, rest) = lanes.split_at_mut(BLOCK);
        let mut frame = DeviceBlock {
            lanes: [head, rest],
            notes: &[],
            context,
        };
        device.process(&mut frame);
    }
    let ((), counted) = armed(|| {
        for block in 0..64 {
            match block {
                5 | 20 => device.set_param(model, 1.0),
                7 | 40 => device.set_param(model, 0.0),
                _ => {}
            }
            lanes.copy_from_slice(&source);
            let (head, rest) = lanes.split_at_mut(BLOCK);
            let mut frame = DeviceBlock {
                lanes: [head, rest],
                notes: &[],
                context,
            };
            device.process(&mut frame);
        }
    });
    assert!(
        counted.is_clean(),
        "a Model change allocated {} and freed {} on the audio thread",
        counted.allocations,
        counted.deallocations
    );
    // ⚠ The presence half: an amp that went silent allocates nothing too.
    assert!(lanes.iter().all(|sample| sample.is_finite()));
    assert!(lanes.iter().any(|sample| sample.abs() > 1e-3));
}

/// ⛔⛔ **THE AMP LINE'S NEW PATHS, ARMED** — TASK-648. The sweep sets one control and resets
/// before it measures, so it never runs a crossfade between two heads, the whole pedalboard
/// at once, the tuner reading a frame, the keyed compressor, the hosted effects in a chain,
/// the Amp Head's model fade, the Cabinet's eight microphones mixed or the Doubler's Voices
/// mode with its Mode crossfade. Here they run under the counter, the controls moved
/// mid-stream.
#[test]
fn the_amp_line_changes_models_pedals_and_microphones_without_allocating() {
    use wavelyne_dsp::device::{Block as DeviceBlock, Context, CHANNELS};
    use wavelyne_dsp::registry;

    const BLOCK: usize = 128;
    let context = Context {
        sample_rate: 48_000.0,
        ..Context::default()
    };
    let source: Vec<f64> = (0..BLOCK * CHANNELS)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let at = (n % BLOCK) as f64 / 48_000.0;
            0.4 * (core::f64::consts::TAU * 110.0 * at).sin()
        })
        .collect();
    let key: Vec<f64> = (0..BLOCK)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let at = n as f64 / 48_000.0;
            0.8 * (core::f64::consts::TAU * 60.0 * at).sin()
        })
        .collect();
    let index = |device: &dyn wavelyne_dsp::device::StockDevice, id: &str| {
        device
            .spec()
            .index_of(id)
            .unwrap_or_else(|| panic!("{} has no {id}", device.spec().type_id))
    };
    // Each device: the settings that switch its new paths on, then the changes made while
    // armed, by block.
    /// A device, the settings that switch its new paths on, and the changes made while armed
    /// (block, control, value).
    type Plan = (
        &'static str,
        Vec<(&'static str, f64)>,
        Vec<(usize, &'static str, f64)>,
    );
    let plans: [Plan; 4] = [
        (
            "guitar_amp",
            vec![
                ("tuner", 1.0),
                ("noise_gate", 1.0),
                ("gate_threshold", -70.0),
                ("compressor", 1.0),
                ("wah", 2.0),
                ("octave", 3.0),
                ("boost", 2.0),
                ("drive_pedal", 1.0),
                ("fuzz_pedal", 1.0),
                ("eq_pedal", 1.0),
                ("eq_800", 6.0),
                ("chorus_pedal", 1.0),
                ("doubler", 1.0),
                ("delay_pedal", 1.0),
                ("reverb_pedal", 1.0),
                ("limiter", 1.0),
                ("mix", 70.0),
                ("tremolo_depth", 50.0),
                ("sidechain", 3.0),
                ("reference_tone", 1.0),
            ],
            vec![
                (5, "model", 4.0),
                (12, "model", 10.0),
                (14, "model", 3.0),
                (30, "model", 0.0),
                (40, "model", 26.0),
                (44, "cabinet", 12.0),
                (50, "drive_type", 3.0),
                (52, "fuzz_type", 2.0),
                (55, "tuning", 6.0),
            ],
        ),
        (
            "amp_head",
            vec![("ripple", 50.0), ("tremolo_depth", 40.0), ("voltage", 85.0)],
            vec![
                (5, "model", 5.0),
                (12, "model", 12.0),
                (14, "model", 0.0),
                (30, "model", 25.0),
                (40, "rectifier", 2.0),
                (44, "supply", 0.9),
            ],
        ),
        (
            "cabinet",
            vec![
                ("cabinet", 10.0),
                ("mic2", 3.0),
                ("mic3", 9.0),
                ("mic3_cabinet", 6.0),
                ("mic3_delay", 0.4),
                ("mic4", 1.0),
                ("mic4_position", 2.0),
                ("bass", 4.0),
                ("treble", -3.0),
            ],
            vec![
                (5, "room", 1.0),
                (12, "mic4_solo", 1.0),
                (20, "mic2_polarity", 1.0),
                (30, "cabinet", 0.0),
                (40, "mic5", 15.0),
            ],
        ),
        // ⛔ Wavelyne Doubler's Voices mode (TASK-648): four voices, an octave, a feedback, the
        // shelves, Align Direct, and Mode changed both ways mid-stream (its crossfade).
        (
            "doubler",
            vec![
                ("mode", 1.0),
                ("voice3", 1.0),
                ("voice4", 1.0),
                ("voice1_octave", 1.0),
                ("voice2_feedback", 60.0),
                ("voice2_mod_depth", 50.0),
                ("voice2_mod_rate", 20.0),
                ("low_shelf_gain", 6.0),
                ("high_shelf_gain", -24.0),
                ("align_direct", 1.0),
                ("stereo_mode", 2.0),
                ("output", -3.0),
            ],
            vec![
                (5, "mode", 0.0),
                (8, "mode", 1.0),
                (12, "latency", 0.0),
                (20, "mod_reset", 1.0),
                (25, "stereo_mode", 1.0),
                (30, "voice3", 0.0),
                (40, "mode", 0.0),
                (50, "mode", 1.0),
            ],
        ),
    ];
    for (type_id, settings, changes) in plans {
        let Some(mut device) = registry::build(type_id, 48_000.0, BLOCK) else {
            panic!("{type_id} did not build");
        };
        for (id, value) in &settings {
            let at = index(device.as_ref(), id);
            device.set_param(at, *value);
        }
        device.settle();
        let mut lanes = source.clone();
        // ⚠ Warmed outside the window: a device may allocate on its first block.
        {
            let (head, rest) = lanes.split_at_mut(BLOCK);
            let mut frame = DeviceBlock {
                lanes: [head, rest],
                notes: &[],
                context,
            };
            device.process(&mut frame);
        }
        let moves: Vec<(usize, usize, f64)> = changes
            .iter()
            .map(|(block, id, value)| (*block, index(device.as_ref(), id), *value))
            .collect();
        let ((), counted) = armed(|| {
            for block in 0..64 {
                for (at, control, value) in &moves {
                    if *at == block {
                        device.set_param(*control, *value);
                    }
                }
                lanes.copy_from_slice(&source);
                let (head, rest) = lanes.split_at_mut(BLOCK);
                let mut frame = DeviceBlock {
                    lanes: [head, rest],
                    notes: &[],
                    context,
                };
                if block % 2 == 0 {
                    device.process_keyed(&mut frame, [&key, &key]);
                } else {
                    device.process(&mut frame);
                }
            }
        });
        assert!(
            counted.is_clean(),
            "{type_id} allocated {} and freed {} on the audio thread",
            counted.allocations,
            counted.deallocations
        );
        assert!(lanes.iter().all(|sample| sample.is_finite()), "{type_id}");
        assert!(
            lanes.iter().any(|sample| sample.abs() > 1e-4),
            "{type_id} went silent"
        );
    }
}

/// ⛔⛔ **THE LISTENING TAP ALLOCATES NOTHING** — TASK-405 (PRD § 7 *Listening*: the analysis
/// allocates nothing, and the audio thread's part of it least of all).
///
/// ▶ A lesson listening while the song plays and the metronome clicks, a stereo pair mixed to
/// one lane, a calibration's eight clicks sounding into the output — every block of it inside
/// the armed window: the spans and their samples into the tap's rings, the clicks struck, the
/// calibration begun and sounded. ⚠ The reader is drained between blocks OUTSIDE the window,
/// as the worker does on its own thread, so the rings never fill and the measured blocks take
/// the path that pushes.
#[test]
fn the_listening_tap_allocates_nothing() {
    let mut click = wavelyne_audio::click::Metronome::new();
    let (scheduler, mut audio) = schedule::channel();
    let (_timing_scheduler, mut timing): (_, AudioSide<Timing>) = schedule::channel();
    scheduler.publish(session(4, 512));

    let mut transport = Transport::new(48_000);
    transport.play();
    transport.set_metronome(true);
    let controls = Controls::default();
    let meters = Meters::new(2);
    // A stereo pair, mixed: the costlier path.
    let generation = controls.listen.open(0, 2);
    let input: Vec<f32> = (0..512)
        .flat_map(|n| [(n as f32 * 0.01).sin(), 0.1])
        .collect();
    let mut output = vec![0.0_f32; 512 * 2];
    let mut sink = vec![0.0_f32; 1 << 14];
    let mut drain = |controls: &Controls| {
        let mut spans = 0;
        while let Some(span) = controls.listen.next_span() {
            assert_eq!(span.generation, generation);
            let _ = controls.listen.read(&mut sink[..span.taken as usize]);
            spans += 1;
        }
        while controls.listen.next_beat().is_some() {}
        spans
    };

    // Warm-up outside the window, then a calibration asked for.
    render_block(
        &mut audio,
        &mut timing,
        &mut transport,
        &controls,
        &meters,
        &wavelyne_audio::taps::Taps::none(),
        Block {
            input: &input,
            input_channels: 2,
            output: &mut output,
            output_channels: 2,
        },
        None,
        &mut click,
    );
    drain(&controls);
    let run = controls.listen.calibrate(100, 2_400);

    let mut spans = 0;
    let mut worst = Counted {
        allocations: 0,
        deallocations: 0,
    };
    for _ in 0..64 {
        let (_, counted) = armed(|| {
            render_block(
                &mut audio,
                &mut timing,
                &mut transport,
                &controls,
                &meters,
                &wavelyne_audio::taps::Taps::none(),
                Block {
                    input: &input,
                    input_channels: 2,
                    output: &mut output,
                    output_channels: 2,
                },
                None,
                &mut click,
            );
        });
        worst.allocations += counted.allocations;
        worst.deallocations += counted.deallocations;
        spans += drain(&controls);
    }

    assert!(
        spans >= 64,
        "the tap pushed {spans} spans in 64 blocks — it measured nothing"
    );
    let sounding = controls.listen.sounding();
    assert_eq!(sounding.run, run, "the calibration was never begun");
    assert_eq!(
        sounding.sounded, 8,
        "the calibration's clicks never all sounded"
    );
    assert!(
        worst.is_clean(),
        "the listening tap allocated {} and freed {} over 64 blocks",
        worst.allocations,
        worst.deallocations
    );
}

/// ⛔⛔ **RETRO RECORD'S TAP ALLOCATES NOTHING** — TASK-481 (the roadmap's Verify: *"the ring's
/// tests (no allocation …)"*; the plan's NFR-001).
///
/// ▶ Capture on, the song playing through a loop that wraps mid-block (two spans a block), a
/// stereo pair taken from a four-lane interface, and the MIDI door pushing a message from its
/// own thread's side between blocks — every block inside the armed window. ⚠ The reader is
/// drained OUTSIDE the window, as the worker does on its own thread, so the ring never fills
/// and the measured blocks take the path that pushes.
#[test]
fn the_retro_record_tap_allocates_nothing() {
    let mut click = wavelyne_audio::click::Metronome::new();
    let (scheduler, mut audio) = schedule::channel();
    let (_timing_scheduler, mut timing): (_, AudioSide<Timing>) = schedule::channel();
    scheduler.publish(session(4, 512));

    let mut transport = Transport::new(48_000);
    assert!(
        transport.set_loop(Some(wavelyne_audio::transport::LoopRegion {
            start: 0,
            // ⚠ Ticks: 300 of them is 0.16 s at 120 BPM, a wrap every 15 blocks.
            end: 300,
            enabled: true,
        }))
    );
    transport.play();
    let controls = Controls::default();
    let meters = Meters::new(2);
    let generation = controls
        .retro
        .open(2, 2, wavelyne_audio::retro::Mode::Always);
    let input: Vec<f32> = (0..512)
        .flat_map(|n| [(n as f32 * 0.01).sin(), 0.1, 0.2, 0.3])
        .collect();
    let mut output = vec![0.0_f32; 512 * 2];
    let mut sink = vec![0.0_f32; 1 << 16];
    let mut drain = |controls: &Controls| {
        let mut spans = 0;
        while let Some(span) = controls.retro.next_span() {
            assert_eq!(span.generation, generation);
            let _ = controls.retro.read(&mut sink[..span.taken as usize * 2]);
            spans += 1;
        }
        while controls.retro.next_midi().is_some() {}
        spans
    };
    let mut block = |controls: &Controls, transport: &mut Transport| {
        render_block(
            &mut audio,
            &mut timing,
            transport,
            controls,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
            Block {
                input: &input,
                input_channels: 4,
                output: &mut output,
                output_channels: 2,
            },
            None,
            &mut click,
        );
    };
    // Warm-up outside the window.
    block(&controls, &mut transport);
    drain(&controls);

    let mut spans = 0;
    let mut worst = Counted {
        allocations: 0,
        deallocations: 0,
    };
    for _ in 0..64 {
        let (_, counted) = armed(|| {
            block(&controls, &mut transport);
            // ⚠ The MIDI door's push, on this thread for the count's sake.
            assert!(controls.retro.midi(&[0x90, 60, 100]));
        });
        worst.allocations += counted.allocations;
        worst.deallocations += counted.deallocations;
        spans += drain(&controls);
    }

    assert!(
        spans > 64,
        "the tap pushed {spans} spans in 64 looping blocks — it measured nothing"
    );
    assert_eq!(controls.retro.dropped(), 0);
    assert!(
        worst.is_clean(),
        "Retro Record's tap allocated {} and freed {} over 64 blocks",
        worst.allocations,
        worst.deallocations
    );
}

/// ⛔⛔ **A DUCKER HEARING ITS KEY, AND A DOUBLER RESEEDED, ALLOCATE NOTHING** — TASK-415,
/// TASK-416.
///
/// ▶ The side chain is new for a stock device: the plan widens the key track's strip into its
/// own scratch and hands `Wavelyne Ducker` two lanes of it every block
/// (`DeviceRack::process_keyed`), through the lines that level a late key with its signal.
/// And `Wavelyne Doubler` draws its voices again on the block the project's seed changes. ⚠
/// All of it inside the armed window: a keyed plan's blocks — the key late behind a
/// look-ahead limiter, so the alignment lines run — every keyed device's `process_keyed`
/// called directly, and a doubler reseeded on every block.
#[test]
fn a_keyed_ducker_and_a_reseeded_doubler_allocate_nothing() {
    use wavelyne_audio::mixer::{ChainSlot, ChannelKind, Mixer, StockSlot};
    use wavelyne_dsp::device::{Block as Lanes, Context, Status};
    use wavelyne_dsp::registry;

    const FRAMES: usize = 256;
    let stock = |type_id: &str| -> ChainSlot {
        StockSlot {
            type_id: type_id.to_owned(),
            params: Vec::new(),
            state: Vec::new(),
            samples: Vec::new(),
            key: None,
        }
        .into()
    };
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(48_000.0);
    let beat = mixer.add(ChannelKind::Track, "Beat");
    let bass = mixer.add(ChannelKind::Track, "Bass");
    for (id, chain) in [
        (beat, vec![stock("limiter")]),
        (bass, vec![stock("ducker"), stock("doubler")]),
    ] {
        if let Some(strip) = mixer.get_mut(id) {
            strip.input = Some(0);
            strip.monitor = true;
            strip.chain = chain;
        }
    }
    if let Some(strip) = mixer.get_mut(bass) {
        strip.key_from = Some(beat);
    }
    let mut plan = match mixer.to_graph(FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the keyed plan did not build: {error:?}"),
    };
    plan.set_rolling(true);
    let meters = Meters::new(4);
    let taps = wavelyne_audio::taps::Taps::none();
    let input: Vec<f32> = (0..FRAMES).map(|n| 0.5 * (n as f32 * 0.07).sin()).collect();
    let mut output = vec![0.0_f32; FRAMES * 2];
    // Warm-up outside the window.
    let _ = plan.process(&input, 1, &mut output, 2, FRAMES, &meters, &taps);
    let ((), counted) = armed(|| {
        for _ in 0..64 {
            let _ = plan.process(&input, 1, &mut output, 2, FRAMES, &meters, &taps);
        }
    });
    assert!(
        counted.is_clean(),
        "a keyed plan allocated on the audio thread: {counted:?}"
    );

    // Every device with a side-chain input, keyed directly.
    let signal: Vec<f64> = input.iter().map(|sample| f64::from(*sample)).collect();
    let key = signal.clone();
    let (mut left, mut right) = (signal.clone(), signal.clone());
    let mut keyed = 0_usize;
    for spec in registry::ALL
        .iter()
        .filter(|spec| spec.status == Status::Built && registry::takes_key(spec.type_id))
    {
        let Some(mut device) = registry::build(spec.type_id, 48_000.0, FRAMES) else {
            continue;
        };
        let context = Context {
            sample_rate: 48_000.0,
            rolling: true,
            ..Context::default()
        };
        let ((), counted) = armed(|| {
            for _ in 0..32 {
                let mut block = Lanes {
                    lanes: [&mut left[..], &mut right[..]],
                    notes: &[],
                    context,
                };
                device.process_keyed(&mut block, [&key[..], &key[..]]);
            }
        });
        assert!(
            counted.is_clean(),
            "{} allocated hearing its key: {counted:?}",
            spec.type_id
        );
        keyed += 1;
    }
    assert!(
        keyed >= 1,
        "no device on the roster takes a key, so this measured nothing"
    );

    // The doubler, its seed changed on every block.
    let Some(mut doubler) = registry::build("doubler", 48_000.0, FRAMES) else {
        panic!("the doubler did not build");
    };
    let at = |seed: u64| Context {
        sample_rate: 48_000.0,
        rolling: true,
        seed,
        ..Context::default()
    };
    doubler.process(&mut Lanes {
        lanes: [&mut left[..], &mut right[..]],
        notes: &[],
        context: at(0),
    });
    let ((), counted) = armed(|| {
        for seed in 1..=32 {
            doubler.process(&mut Lanes {
                lanes: [&mut left[..], &mut right[..]],
                notes: &[],
                context: at(seed),
            });
        }
    });
    assert!(
        counted.is_clean(),
        "the doubler allocated drawing its voices again: {counted:?}"
    );
}

/// ⛔⛔ **EVERY CARD SHOWN, AND THE AUDIO THREAD STILL ALLOCATES NOTHING** —
/// TASK-414 (FR-122): *"the audio thread copies a shown card's signal without
/// allocating."*
///
/// Every audio effect on the roster, each on a chain with its own key, the
/// ducker keyed from another track — and every one of their faces shown, the
/// bank's sixteen at a time: each set shown off the window, then blocks
/// rendered inside it, so the first block after a change (where every device
/// looks the bank over again) is measured too. ⚠ The presence half: every
/// shown face must have received its blocks, or this measured a tap that
/// never ran.
#[test]
fn every_shown_face_allocates_nothing() {
    use wavelyne_audio::faces::{Entry, FaceBank, MAX_SHOWN};
    use wavelyne_audio::mixer::{ChainSlot, ChannelKind, Mixer, StockSlot};
    use wavelyne_audio::rack::DeviceKey;
    use wavelyne_dsp::device::{Domain, Status};
    use wavelyne_dsp::registry;

    const FRAMES: usize = 128;
    const EACH: usize = 8;
    let effects: Vec<&str> = registry::ALL
        .iter()
        .filter(|spec| spec.status == Status::Built && spec.domain == Domain::Audio)
        .map(|spec| spec.type_id)
        .collect();
    assert!(effects.len() > 30, "only {} audio effects", effects.len());
    let key_of = |at: usize| {
        let mut bytes = [0x5a_u8; 16];
        bytes[..8].copy_from_slice(&(at as u64 + 1).to_be_bytes());
        bytes
    };
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(48_000.0);
    let mut tracks = Vec::new();
    for (track, chunk) in effects.chunks(EACH).enumerate() {
        let id = mixer.add(ChannelKind::Track, format!("Track {track}"));
        let chain: Vec<ChainSlot> = chunk
            .iter()
            .enumerate()
            .map(|(at, type_id)| {
                StockSlot {
                    type_id: (*type_id).to_owned(),
                    params: Vec::new(),
                    state: Vec::new(),
                    samples: Vec::new(),
                    key: Some(key_of(track * EACH + at)),
                }
                .into()
            })
            .collect();
        if let Some(strip) = mixer.get_mut(id) {
            strip.input = Some(0);
            strip.monitor = true;
            strip.chain = chain;
        }
        tracks.push(id);
    }
    // ⚠ Every track but the first keyed from it, so the ducker hears a key.
    for id in tracks.iter().skip(1) {
        if let Some(strip) = mixer.get_mut(*id) {
            strip.key_from = tracks.first().copied();
        }
    }
    let mut plan = match mixer.to_graph(FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan of every effect did not build: {error:?}"),
    };
    plan.set_rolling(true);
    let bank: &'static FaceBank = Box::leak(Box::new(FaceBank::new()));
    let taps = wavelyne_audio::taps::Taps::none().with_faces(bank);
    let meters = Meters::new(tracks.len() + 4);
    let input: Vec<f32> = (0..FRAMES).map(|n| 0.5 * (n as f32 * 0.07).sin()).collect();
    let mut output = vec![0.0_f32; FRAMES * 2];
    // Warm-up outside the window: every device's first block.
    for _ in 0..4 {
        let _ = plan.process(&input, 1, &mut output, 2, FRAMES, &meters, &taps);
    }
    let keys: Vec<DeviceKey> = (0..effects.len())
        .map(|at| DeviceKey::Device(key_of(at)))
        .collect();
    let mut history = vec![Entry::default(); 64];
    let mut seen = 0_usize;
    let mut keyed_seen = 0_usize;
    let mut heard = vec![0.0_f32; 1_024];
    for shown in keys.chunks(MAX_SHOWN) {
        assert_eq!(bank.show(shown), 0, "the bank refused a face");
        let ((), counted) = armed(|| {
            for _ in 0..16 {
                let _ = plan.process(&input, 1, &mut output, 2, FRAMES, &meters, &taps);
            }
        });
        assert!(
            counted.is_clean(),
            "⛔ rendering with {} faces shown allocated on the audio thread: {counted:?}",
            shown.len()
        );
        for key in shown {
            let Some(face) = bank.face(*key) else {
                panic!("a shown face lost its slot");
            };
            let read = face.history(0, &mut history);
            assert_eq!(
                read.filled, 16,
                "⛔ a shown face received {} of 16 blocks — the tap never ran for it",
                read.filled
            );
            // ⛔ TASK-635: a keyed device's face holds the key it heard (Wavelyne EQ's
            // side-chain spectrum) — every track but the first is keyed.
            let at = keys.iter().position(|held| held == key).unwrap_or(0);
            if at >= EACH && registry::takes_key(effects[at]) {
                assert!(
                    face.key_signal(&mut heard) > 0,
                    "⛔ {}'s face holds no key",
                    effects[at]
                );
                keyed_seen += 1;
            }
            seen += 1;
        }
    }
    assert_eq!(seen, effects.len(), "not every effect's face was shown");
    assert!(
        keyed_seen > 0,
        "no keyed device's face was read for its key"
    );
    // ⚠ And every face let go again: a hidden card costs a load, allocates
    // nothing, and receives nothing.
    bank.show(&[]);
    let ((), counted) = armed(|| {
        for _ in 0..16 {
            let _ = plan.process(&input, 1, &mut output, 2, FRAMES, &meters, &taps);
        }
    });
    assert!(
        counted.is_clean(),
        "letting every face go allocated: {counted:?}"
    );
    assert_eq!(bank.shown(), 0);
}

/// ⛔⛔ **EVERY INSTRUMENT'S FACE SHOWN, PLAYING, AND THE AUDIO THREAD STILL ALLOCATES NOTHING**
/// — the M12–M14 release-window probe (2026-11-14).
///
/// ▶ An instrument runs through `DeviceRack::process_notes_out`, which took no face, so no
/// instrument's face was ever drawn live (Wavelyne Wavetable's spectrum never came). That door
/// now copies around the instrument as [`every_shown_face_allocates_nothing`]'s effects are
/// copied — and this holds it to the same zero: every instrument on the roster on a track of its
/// own, a note held on each, every face shown sixteen at a time, each set shown off the window
/// and its blocks rendered inside it. ⚠ The presence half: every shown face received its blocks.
#[test]
fn every_shown_instrument_face_allocates_nothing() {
    use std::sync::Arc;

    use wavelyne_audio::faces::{Entry, FaceBank, MAX_SHOWN};
    use wavelyne_audio::live::{LiveNotes, Target};
    use wavelyne_audio::midi::Message;
    use wavelyne_audio::mixer::{ChannelKind, Mixer, StockSlot};
    use wavelyne_audio::rack::DeviceKey;
    use wavelyne_dsp::device::{Domain, Status};
    use wavelyne_dsp::registry;

    const FRAMES: usize = 128;
    let instruments: Vec<&str> = registry::ALL
        .iter()
        .filter(|spec| spec.status == Status::Built && spec.domain == Domain::Instrument)
        .map(|spec| spec.type_id)
        .collect();
    assert!(
        instruments.len() > 10,
        "only {} instruments",
        instruments.len()
    );
    let key_of = |at: usize| {
        let mut bytes = [0x6b_u8; 16];
        bytes[..8].copy_from_slice(&(at as u64 + 1).to_be_bytes());
        bytes
    };
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(48_000.0);
    let mut tracks = Vec::new();
    for (at, type_id) in instruments.iter().enumerate() {
        let id = mixer.add(ChannelKind::Track, *type_id);
        if let Some(strip) = mixer.get_mut(id) {
            strip.notes = Some(u32::try_from(at).unwrap_or(u32::MAX));
            strip.instrument = Some(
                StockSlot {
                    type_id: (*type_id).to_owned(),
                    params: Vec::new(),
                    state: Vec::new(),
                    samples: Vec::new(),
                    key: Some(key_of(at)),
                }
                .into(),
            );
        }
        tracks.push(id);
    }
    let mut plan = match mixer.to_graph(FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan of every instrument did not build: {error:?}"),
    };
    plan.set_rolling(true);
    // ⚠ A note held on every instrument, so each face copies something it played.
    let lanes = tracks.len() + 1;
    let target = Target::new(lanes);
    target.follow(&mixer);
    let live = Arc::new(LiveNotes::new(lanes));
    plan.set_live(Arc::clone(&live));
    for id in &tracks {
        let Some(lane) = target.lane_of(*id) else {
            panic!("an instrument's track has no lane");
        };
        assert!(live.push(lane, Message::note_on(57, 100)));
    }
    let bank: &'static FaceBank = Box::leak(Box::new(FaceBank::new()));
    let taps = wavelyne_audio::taps::Taps::none().with_faces(bank);
    let meters = Meters::new(tracks.len() + 4);
    let input = vec![0.0_f32; FRAMES];
    let mut output = vec![0.0_f32; FRAMES * 2];
    // Warm-up outside the window: every instrument's first blocks, and the notes taken.
    for _ in 0..4 {
        let _ = plan.process(&input, 1, &mut output, 2, FRAMES, &meters, &taps);
    }
    let keys: Vec<DeviceKey> = (0..instruments.len())
        .map(|at| DeviceKey::Device(key_of(at)))
        .collect();
    let mut history = vec![Entry::default(); 64];
    let mut seen = 0_usize;
    for shown in keys.chunks(MAX_SHOWN) {
        assert_eq!(bank.show(shown), 0, "the bank refused a face");
        let ((), counted) = armed(|| {
            for _ in 0..16 {
                let _ = plan.process(&input, 1, &mut output, 2, FRAMES, &meters, &taps);
            }
        });
        assert!(
            counted.is_clean(),
            "⛔ rendering with {} instruments' faces shown allocated on the audio thread: {counted:?}",
            shown.len()
        );
        for key in shown {
            let Some(face) = bank.face(*key) else {
                panic!("a shown face lost its slot");
            };
            let read = face.history(0, &mut history);
            assert_eq!(
                read.filled, 16,
                "⛔ an instrument's shown face received {} of 16 blocks — the tap never ran for it",
                read.filled
            );
            seen += 1;
        }
    }
    assert_eq!(
        seen,
        instruments.len(),
        "not every instrument's face was shown"
    );
    bank.show(&[]);
    assert_eq!(bank.shown(), 0);
}

#[test]
fn device_wave_one_allocates_nothing_on_its_own_paths() {
    // ⛔⛔ **TASK-450: `no_alloc` over every new `process`** — the paths the two roster sweeps
    // above cannot reach: Wavelyne Kick Carve HEARING its key (`process_keyed`, the bank and
    // the bell both), Wavelyne Groove handed clip notes READ AHEAD and holding them across
    // blocks, Wavelyne Glide mid-slide with its range handshake, and Wavelyne Chord Trigger's
    // strum spilling into the next block. ⚠ Each warmed outside the window; each measured over
    // many blocks with notes and keys arriving inside it.
    use wavelyne_dsp::device::{
        Block as DeviceBlock, Context, NoteMessage, NoteStream, ReadAhead, TimedNote, CHANNELS,
        MAX_BLOCK_NOTES,
    };
    use wavelyne_dsp::registry;

    const FRAMES: usize = 256;
    let context = |block: usize| Context {
        sample_rate: 48_000.0,
        tempo_bpm: 120.0,
        ppq: 960,
        rolling: true,
        playhead_ticks: u64::try_from(block * FRAMES / 25).unwrap_or(u64::MAX),
        ..Context::default()
    };
    let spec_of = |type_id: &str| registry::find(type_id).expect("on the roster");
    let set = |type_id: &str, values: &[(&str, f64)]| -> Vec<(usize, f64)> {
        values
            .iter()
            .map(|(id, value)| (spec_of(type_id).index_of(id).expect("a control"), *value))
            .collect()
    };

    // ── Kick Carve, keyed, in both modes ────────────────────────────────────
    for mode in [0.0, 1.0] {
        let mut device = registry::build_with(
            "kick_carve",
            &set(
                "kick_carve",
                &[("mode", mode), ("lookahead", 5.0), ("mid_only", mode)],
            ),
            48_000.0,
            FRAMES,
        )
        .expect("it builds");
        let key: Vec<f64> = (0..FRAMES * 40)
            .map(|n| {
                let t = (n % 12_000) as f64 / 48_000.0;
                0.8 * (core::f64::consts::TAU * 52.0 * t).sin() * (-t / 0.1).exp()
            })
            .collect();
        let mut lanes = vec![0.3_f64; FRAMES * CHANNELS];
        let mut run = |device: &mut Box<dyn wavelyne_dsp::device::StockDevice>, block: usize| {
            let (head, rest) = lanes.split_at_mut(FRAMES);
            let keyed = &key[block * FRAMES..(block + 1) * FRAMES];
            let mut frame = DeviceBlock {
                lanes: [head, rest],
                notes: &[],
                context: context(block),
            };
            device.process_keyed(&mut frame, [keyed, keyed]);
        };
        run(&mut device, 0);
        let ((), counted) = armed(|| {
            for block in 1..40 {
                run(&mut device, block);
            }
        });
        assert!(
            counted.is_clean(),
            "⛔ Kick Carve keyed (mode {mode}) allocated: {counted:?}"
        );
    }

    // ── The Groove Kit's own pattern, round a loop (488.2: VB-1, VB-7) ──────
    // ⚠ The roster sweeps build it at its defaults, pattern Off, so they never reach `due`.
    // Here: Half-Time in Punk Rush (notes pushed early) round a half-bar loop, each block cut at
    // the loop's end as `Transport::advance` cuts one — Play from the top (warmed), then the
    // pass playing, the next pass's start laid past the end (`ahead`), and every wrap.
    {
        let kit = spec_of("groove_kit");
        let rush = kit.params[kit.index_of("feel_a").expect("a control")]
            .choices
            .iter()
            .position(|choice| *choice == "Punk Rush")
            .expect("a feel") as f64;
        let mut device = registry::build_with(
            "groove_kit",
            &set("groove_kit", &[("pattern", 2.0), ("feel_a", rush)]),
            48_000.0,
            FRAMES,
        )
        .expect("it builds");
        // ⚠ 120 BPM at 48 kHz is 25 frames a tick: the half-bar loop is 48,000 frames.
        const PER_TICK: usize = 25;
        const LOOP: (u64, u64) = (0, 1_920);
        let length = 1_920 * PER_TICK;
        let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
        let mut at = 0_usize;
        let mut run = |device: &mut Box<dyn wavelyne_dsp::device::StockDevice>| {
            let mut done = 0;
            while done < FRAMES {
                let span = (FRAMES - done).min(length - at);
                let (head, rest) = lanes.split_at_mut(FRAMES);
                let mut block = DeviceBlock {
                    lanes: [&mut head[..span], &mut rest[..span]],
                    notes: &[],
                    context: Context {
                        playhead_ticks: u64::try_from(at / PER_TICK).unwrap_or(u64::MAX),
                        loop_span: Some(LOOP),
                        ..context(0)
                    },
                };
                device.process(&mut block);
                done += span;
                at = (at + span) % length;
            }
        };
        run(&mut device);
        // ⚠ 400 blocks of 256: just over two passes, so two wraps inside the window.
        let ((), counted) = armed(|| {
            for _ in 1..400 {
                run(&mut device);
            }
        });
        assert!(
            counted.is_clean(),
            "⛔ the Groove Kit's pattern round a loop allocated: {counted:?}"
        );
    }

    // ── The note devices, on their own paths ────────────────────────────────
    let mut output = vec![
        TimedNote {
            frame: 0,
            message: NoteMessage::AllOff,
        };
        MAX_BLOCK_NOTES
    ];
    let notes: Vec<TimedNote> = [36_u8, 38, 42, 46, 49, 50, 30, 33]
        .iter()
        .enumerate()
        .flat_map(|(at, note)| {
            let frame = u32::try_from(at * 31).unwrap_or(0);
            [
                TimedNote {
                    frame,
                    message: NoteMessage::on(*note, 0.8),
                },
                TimedNote {
                    frame: frame + 2_000,
                    message: NoteMessage::off(*note),
                },
            ]
        })
        .collect();
    let mut sorted = notes.clone();
    sorted.sort_by_key(|note| note.frame);
    for (type_id, values, ahead) in [
        (
            "groove",
            vec![("feel_a", 39.0), ("feel_b", 12.0), ("blend", 40.0)],
            true,
        ),
        ("groove", vec![("lookahead", 5.0)], false),
        (
            "glide",
            vec![("rule", 0.0), ("time", 40.0), ("split", 127.0)],
            false,
        ),
        (
            "chord_trigger",
            vec![("strum", 60.0), ("latch", 1.0), ("bass_split", 30.0)],
            false,
        ),
    ] {
        let mut device = registry::build_with(type_id, &set(type_id, &values), 48_000.0, FRAMES)
            .expect("builds");
        let reach = device.reads_ahead_frames();
        let mut play = |device: &mut Box<dyn wavelyne_dsp::device::StockDevice>, block: usize| {
            // ⚠ Every fifth block a bar's worth of notes, the read-ahead ones past the block.
            let input: &[TimedNote] = if block.is_multiple_of(5) {
                &sorted
            } else {
                &[]
            };
            let mut stream = NoteStream::new(input, &mut output, FRAMES, context(block));
            if ahead {
                stream.ahead = ReadAhead {
                    scheduled: input.len(),
                    frames: reach,
                };
            }
            device.process_notes(&mut stream);
        };
        play(&mut device, 0);
        let ((), counted) = armed(|| {
            for block in 1..60 {
                play(&mut device, block);
            }
        });
        assert!(
            counted.is_clean(),
            "⛔ {type_id} {values:?} allocated on the audio thread: {counted:?}"
        );
    }
}

#[test]
fn device_wave_two_siren_allocates_nothing_on_its_own_paths() {
    // ⛔⛔ **TASK-470 (the Siren and Dispersion Delay's share): `no_alloc` over the paths the two
    // roster sweeps cannot reach** — Wavelyne Siren at its heaviest with its own block handed
    // over (a full matrix, a tied and accented 32-step pattern), eight voices and the ninth
    // stealing, the wheels and a note's own bend moving, the transport looping back; and Wavelyne
    // Dispersion Delay at 512 stages with its controls TURNED on the audio thread — the count
    // between 64 and 512, the band every block, so every block redesigns, matches and glides.
    // ⚠ Each warmed outside the window.
    use wavelyne_dsp::device::{
        Block as DeviceBlock, Context, Expression, NoteMessage, TimedNote, CHANNELS,
    };
    use wavelyne_dsp::devices::siren::state::{
        SirenDestination, SirenSlot, SirenSource, SirenState, SirenStep, DESTINATIONS, SOURCES,
    };
    use wavelyne_dsp::registry;

    const FRAMES: usize = 128;
    let context = |block: usize| Context {
        sample_rate: 48_000.0,
        tempo_bpm: 140.0,
        ppq: 960,
        rolling: true,
        // ⚠ A loop: every 50 blocks the playhead jumps back to the top.
        playhead_ticks: u64::try_from((block % 50) * FRAMES * 140 * 960 / 60 / 48_000).unwrap_or(0),
        seed: 77,
        ..Context::default()
    };
    let spec_of = |type_id: &str| registry::find(type_id).expect("on the roster");
    let set = |type_id: &str, values: &[(&str, f64)]| -> Vec<(usize, f64)> {
        values
            .iter()
            .map(|(id, value)| (spec_of(type_id).index_of(id).expect("a control"), *value))
            .collect()
    };

    // ── Wavelyne Siren ─────────────────────────────────────────────────────────
    let mut siren = registry::build_with(
        "siren",
        &set(
            "siren",
            &[
                ("mode", 2.0),
                ("shape", 3.0),
                ("rotor", 10.0),
                ("oversampling", 2.0),
                ("pattern", 1.0),
                ("steps", 32.0),
                ("pattern_rate", 6.0),
                ("rate", 40.0),
                ("lfo2_shape", 5.0),
                ("lfo3_shape", 5.0),
                ("lfo3_rate", 40.0),
                ("swing", 30.0),
            ],
        ),
        48_000.0,
        FRAMES,
    )
    .expect("it builds");
    let mut state = SirenState::default();
    for (at, slot) in state.matrix.iter_mut().enumerate() {
        *slot = SirenSlot {
            source: SOURCES[1 + at % (SOURCES.len() - 1)],
            destination: DESTINATIONS[1 + at % (DESTINATIONS.len() - 1)],
            depth: 0.3,
        };
    }
    state.matrix[0] = SirenSlot {
        source: SirenSource::Random,
        destination: SirenDestination::Pitch,
        depth: 0.2,
    };
    for (at, step) in state.pattern.iter_mut().enumerate() {
        *step = SirenStep {
            gate: at % 5 != 4,
            pitch: i8::try_from(at % 12).unwrap_or(0),
            accent: at % 3 == 0,
            tie: at % 7 == 0,
        };
    }
    assert!(
        siren.load_state(&state.encode()),
        "the siren refused its block"
    );
    let chord: Vec<TimedNote> = (0..9_u8)
        .map(|n| TimedNote {
            frame: u32::from(n) * 9,
            message: NoteMessage::on(48 + n * 3, 0.9),
        })
        .chain([
            TimedNote {
                frame: 100,
                message: NoteMessage::Channel(Expression::Bend {
                    semitones: 1.5,
                    position: 0.75,
                }),
            },
            TimedNote {
                frame: 101,
                message: NoteMessage::Channel(Expression::Modulation { amount: 0.6 }),
            },
            TimedNote {
                frame: 102,
                message: NoteMessage::Bend {
                    note: 51,
                    semitones: -2.0,
                },
            },
        ])
        .collect();
    // ⛔ TASK-437T: each key let go at its own speed — a stretched release each.
    let release: Vec<TimedNote> = (0..9_u8)
        .map(|n| TimedNote {
            frame: u32::from(n) * 5,
            message: NoteMessage::off_with(48 + n * 3, f32::from(n) / 8.0),
        })
        .chain([TimedNote {
            frame: 90,
            message: NoteMessage::AllOff,
        }])
        .collect();
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut play = |device: &mut Box<dyn wavelyne_dsp::device::StockDevice>, block: usize| {
        let notes: &[TimedNote] = match block % 40 {
            1 => &chord,
            30 => &release,
            _ => &[],
        };
        let (head, rest) = lanes.split_at_mut(FRAMES);
        let mut frame = DeviceBlock {
            lanes: [head, rest],
            notes,
            context: context(block),
        };
        device.process(&mut frame);
    };
    play(&mut siren, 0);
    let ((), counted) = armed(|| {
        for block in 1..240 {
            play(&mut siren, block);
        }
    });
    assert!(
        counted.is_clean(),
        "⛔ Wavelyne Siren allocated: {counted:?}"
    );

    // ── Wavelyne Dispersion Delay, its controls turned as it plays ────────────
    let values = [
        ("stages", 512.0),
        ("stereo_offset", 100.0),
        ("feedback", 98.0),
        ("echo_feedback", 100.0),
        ("wow", 100.0),
        ("flutter", 100.0),
        ("saturation", 18.0),
        ("spread", 50.0),
    ];
    let mut dispersion = registry::build_with(
        "dispersion_delay",
        &set("dispersion_delay", &values),
        48_000.0,
        FRAMES,
    )
    .expect("it builds");
    let stages = spec_of("dispersion_delay")
        .index_of("stages")
        .expect("stages");
    let low = spec_of("dispersion_delay").index_of("low").expect("low");
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut run = |device: &mut Box<dyn wavelyne_dsp::device::StockDevice>, block: usize| {
        for (n, sample) in lanes.iter_mut().enumerate() {
            *sample = if n % 997 == 0 { 0.9 } else { 0.0 };
        }
        let (head, rest) = lanes.split_at_mut(FRAMES);
        let mut frame = DeviceBlock {
            lanes: [head, rest],
            notes: &[],
            context: context(block),
        };
        device.process(&mut frame);
    };
    run(&mut dispersion, 0);
    let ((), counted) = armed(|| {
        for block in 1..240 {
            if block % 20 == 0 {
                dispersion.set_param(stages, if block % 40 == 0 { 512.0 } else { 64.0 });
            }
            #[allow(clippy::cast_precision_loss)]
            dispersion.set_param(low, 60.0 + (block % 30) as f64 * 4.0);
            run(&mut dispersion, block);
        }
    });
    assert!(
        counted.is_clean(),
        "⛔ Wavelyne Dispersion Delay allocated: {counted:?}"
    );
}

#[test]
fn wavelyne_storm_allocates_nothing_on_its_own_paths() {
    // ⛔⛔ **TASK-470, Wavelyne Storm's share: `no_alloc` over its own paths** — each tier at its
    // heaviest over a full map (the Supercell preset's five zones and four bolts), the weather
    // held, strike keys and the flash generator firing, CC 1, CC 11, CC 74 and the wheel moving,
    // an all-off and the weather struck again; and ⛔ TASK-469: **the tier changed INSIDE the
    // measured window** — a tier change is a number, never a table built or a byte allocated.
    use wavelyne_dsp::device::{
        Block as DeviceBlock, Context, Expression, NoteMessage, TimedNote, CHANNELS,
    };
    use wavelyne_dsp::devices::storm::{controls, presets};
    use wavelyne_dsp::registry;

    const FRAMES: usize = 256;
    let supercell = presets::all()
        .into_iter()
        .find(|preset| preset.name == "Supercell")
        .expect("the Supercell preset");
    let context = Context {
        sample_rate: 48_000.0,
        tempo_bpm: 120.0,
        rolling: true,
        ..Context::default()
    };
    let note = |frame: u32, message: NoteMessage| TimedNote { frame, message };
    let script = |block: usize| -> Vec<TimedNote> {
        match block % 8 {
            0 => vec![
                note(0, NoteMessage::on(64, 1.0)),
                note(9, NoteMessage::on(36, 1.0)),
            ],
            1 => vec![note(
                3,
                NoteMessage::Channel(Expression::Controller {
                    controller: 11,
                    value: 40,
                }),
            )],
            2 => vec![note(
                5,
                NoteMessage::Channel(Expression::Controller {
                    controller: 74,
                    value: 120,
                }),
            )],
            3 => vec![note(
                7,
                NoteMessage::Channel(Expression::Modulation { amount: 0.8 }),
            )],
            4 => vec![note(
                11,
                NoteMessage::Channel(Expression::Bend {
                    semitones: 1.5,
                    position: 0.75,
                }),
            )],
            5 => vec![
                note(2, NoteMessage::on(37, 0.9)),
                note(40, NoteMessage::on(72, 0.7)),
            ],
            6 => vec![note(1, NoteMessage::off(72))],
            _ => vec![note(0, NoteMessage::on(38, 1.0))],
        }
    };
    let scripts: Vec<Vec<TimedNote>> = (0..96).map(script).collect();
    let all_off = vec![
        note(0, NoteMessage::AllOff),
        note(1, NoteMessage::on(64, 1.0)),
    ];
    for tier in 0..3_usize {
        let mut set = supercell.controls.clone();
        #[allow(clippy::cast_precision_loss)]
        let quality = tier as f64;
        set.extend([
            (controls::RAIN, 100.0),
            (controls::STORM, 100.0),
            (controls::WIND, 100.0),
            (controls::FLASH_RATE, 30.0),
            (controls::STROKES, 6.0),
            (controls::ECHO, 100.0),
            (controls::QUALITY, quality),
        ]);
        let spec = registry::find("storm").expect("on the roster");
        let saved: Vec<(usize, f64)> = set
            .iter()
            .map(|(index, value)| (*index, spec.params[*index].clamp(*value)))
            .collect();
        let mut device =
            registry::build_with("storm", &saved, 48_000.0, FRAMES).expect("it builds");
        assert!(
            device.load_state(&supercell.map.encode()),
            "the map was refused"
        );
        let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
        let mut run = |device: &mut Box<dyn wavelyne_dsp::device::StockDevice>,
                       notes: &[TimedNote]| {
            let (head, rest) = lanes.split_at_mut(FRAMES);
            let mut block = DeviceBlock {
                lanes: [head, rest],
                notes,
                context,
            };
            device.process(&mut block);
        };
        run(&mut device, &scripts[0]);
        let ((), counted) = armed(|| {
            for (block, notes) in scripts.iter().enumerate().skip(1) {
                if block == 48 {
                    // ⛔ The tier moved on the audio thread, mid-storm.
                    #[allow(clippy::cast_precision_loss)]
                    device.set_param(controls::QUALITY, ((tier + 1) % 3) as f64);
                }
                if block == 72 {
                    run(&mut device, &all_off);
                } else {
                    run(&mut device, notes);
                }
            }
        });
        assert!(
            counted.is_clean(),
            "⛔ Wavelyne Storm at tier {tier} allocated on the audio thread: {counted:?}"
        );
    }
}

#[test]
fn the_low_end_pair_allocates_nothing_on_its_own_paths() {
    // ⛔⛔ **TASK-613: `no_alloc` over Wavelyne Sub's and Wavelyne Width's every path** — the
    // ones the roster sweeps, which build each at its defaults, cannot reach: Sub 2 by each of its
    // three methods, mono and stereo, Tone's four characters with the oversampler on and off,
    // Steady, Low Mute, the solos and Bypass crossfading; Width's widths, solos, monitors, level
    // match, its link's floor and Active crossfading — every control turned ON THE AUDIO THREAD
    // between blocks, as an automation lane turns it. ⚠ Each device warmed outside the window.
    use wavelyne_dsp::device::{Block as DeviceBlock, Context, StockDevice, CHANNELS};
    use wavelyne_dsp::registry;

    const FRAMES: usize = 256;
    let context = Context {
        sample_rate: 48_000.0,
        rolling: true,
        ..Context::default()
    };
    // Each step: (control, value) set before that block.
    let sub_steps: &[(&str, f64)] = &[
        ("sub2_on", 1.0),
        ("quality", 0.0),
        ("stereo", 1.0),
        ("tone", 80.0),
        ("character", 3.0),
        ("oversample", 1.0),
        ("steady", 100.0),
        ("low_mute", 1.0),
        ("sub1_solo", 1.0),
        ("sub2_solo", 1.0),
        ("quality", 1.0),
        ("character", 1.0),
        ("oversample", 0.0),
        ("sub1_mode", 1.0),
        ("quality", 2.0),
        ("character", 2.0),
        ("stereo", 0.0),
        ("bypass", 1.0),
        ("shift", -24.0),
        ("bypass", 0.0),
        ("crossover", 300.0),
        ("high_pass", 40.0),
        ("low_pass", 200.0),
        ("polarity", 1.0),
        ("smooth", 0.0),
    ];
    let width_steps: &[(&str, f64)] = &[
        ("low_width", 200.0),
        ("mid_width", 200.0),
        ("high_width", 0.0),
        ("strength", 10.0),
        ("crossover1", 120.0),
        ("link", 1.0),
        ("solo_mid", 1.0),
        ("monitor", 1.0),
        ("monitor", 2.0),
        ("level_match", 1.0),
        ("monitor", 0.0),
        ("solo_mid", 0.0),
        ("power", 0.0),
        ("power", 1.0),
        ("crossover2", 12_000.0),
        ("output", -6.0),
    ];
    for (type_id, steps) in [("sub", sub_steps), ("width", width_steps)] {
        let spec = registry::find(type_id).expect("on the roster");
        let mut device: Box<dyn StockDevice> =
            registry::build_with(type_id, &[], 48_000.0, FRAMES).expect("it builds");
        let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
        let mut phase = 0.0_f64;
        let mut run = |device: &mut Box<dyn StockDevice>, block: usize| {
            for n in 0..FRAMES {
                #[allow(clippy::cast_precision_loss)]
                let t = (block * FRAMES + n) as f64 / 48_000.0;
                phase += (55.0 + 10.0 * (core::f64::consts::TAU * t).sin()) / 48_000.0;
                let x = 0.4 * (core::f64::consts::TAU * phase).sin();
                lanes[n] = x;
                lanes[FRAMES + n] = 0.8 * x;
            }
            let (head, rest) = lanes.split_at_mut(FRAMES);
            let mut frame = DeviceBlock {
                lanes: [head, rest],
                notes: &[],
                context,
            };
            device.process(&mut frame);
        };
        for block in 0..8 {
            run(&mut device, block);
        }
        let ((), counted) = armed(|| {
            for (at, (id, value)) in steps.iter().enumerate() {
                device.set_param(spec.index_of(id).expect("a control"), *value);
                for block in 0..4 {
                    run(&mut device, 8 + at * 4 + block);
                }
            }
        });
        assert!(
            counted.is_clean(),
            "⛔ {type_id} allocated on the audio thread with its controls turned: {counted:?}"
        );
    }
}

#[test]
fn the_multiband_and_the_de_esser_allocate_nothing_on_their_own_paths() {
    // ⛔⛔ **TASK-625 and TASK-626: `no_alloc` over every new process path** — Wavelyne
    // Multiband in each crossover phase (the linear phase's frames included), six bands, floating
    // ones, expansion, each trigger region and the key, mid and side bands, every release law,
    // lookahead, 2× and 4×, listening, the up-and-down mode; Wavelyne De-Esser in Level and
    // Voice detection (the voice frames, YIN, the decision), Split, Wide and Highs, full band, the
    // key, mid and side, lookahead, 2× and 4×, both listens — every control turned ON THE AUDIO
    // THREAD between blocks, HEARING A KEY, as an automation lane and a routed key would. ⚠ Each
    // device warmed outside the window. ⛔ TASK-679D: Wavelyne Multiband's Crossover Phase is
    // kept off the audio thread (it builds or lets go the linear phase's frames; the graph builds
    // the multiband fresh when it moves), so its walk runs once in each phase, built in it off the
    // thread as the graph builds it.
    use wavelyne_dsp::device::{Block as DeviceBlock, Context, StockDevice, CHANNELS};
    use wavelyne_dsp::registry;

    const FRAMES: usize = 256;
    let context = Context {
        sample_rate: 48_000.0,
        rolling: true,
        ..Context::default()
    };
    let multiband_steps: &[(&str, f64)] = &[
        ("bands", 6.0),
        ("band2_ratio_up", 3.0),
        ("band3_threshold", -40.0),
        ("slope", 4.0),
        ("band5_floating", 1.0),
        ("band5_ratio_down", 8.0),
        ("band5_threshold", -50.0),
        ("band2_mode", 1.0),
        ("band2_channels", 1.0),
        ("band4_channels", 2.0),
        ("band6_mid_side", -60.0),
        ("band3_link", 30.0),
        ("band1_trigger", 1.0),
        ("band4_detect", 1.0),
        ("band6_detect", 2.0),
        ("release_mode", 1.0),
        ("release_mode", 2.0),
        ("release_mode", 3.0),
        ("lookahead", 12.0),
        ("band3_lookahead", 40.0),
        ("oversampling", 1.0),
        ("oversampling", 2.0),
        ("band2_state", 2.0),
        ("listen", 1.0),
        ("listen", 2.0),
        ("listen", 0.0),
        ("band2_state", 3.0),
        ("band1_state", 1.0),
        ("mode", 1.0),
        ("depth", 180.0),
        ("time", 400.0),
        ("input", 6.0),
        ("upward", 50.0),
        ("slope", 0.0),
        ("oversampling", 0.0),
        ("bands", 1.0),
    ];
    let de_esser_steps: &[(&str, f64)] = &[
        ("threshold", -40.0),
        ("detection", 1.0),
        ("mode", 1.0),
        ("mode", 2.0),
        ("full_band", 50.0),
        ("split_phase", 1.0),
        ("lookahead", 8.0),
        ("trigger", 1.0),
        ("channels", 1.0),
        ("channels", 2.0),
        ("stereo_link", 20.0),
        ("channels", 0.0),
        ("detect_shape", 1.0),
        ("oversampling", 1.0),
        ("oversampling", 2.0),
        ("mode", 0.0),
        ("threshold", -60.0),
        ("listen", 1.0),
        ("listen", 2.0),
        ("detection", 0.0),
        ("shape_sense", 100.0),
        ("oversampling", 0.0),
    ];
    for (type_id, steps, phase_set) in [
        ("multiband", multiband_steps, Some(0.0)),
        ("multiband", multiband_steps, Some(1.0)),
        ("multiband", multiband_steps, Some(2.0)),
        ("de_esser", de_esser_steps, None),
    ] {
        let spec = registry::find(type_id).expect("on the roster");
        let built: Vec<(usize, f64)> = phase_set
            .map(|phase| (spec.index_of("crossover_phase").expect("a control"), phase))
            .into_iter()
            .collect();
        let mut device: Box<dyn StockDevice> =
            registry::build_with(type_id, &built, 48_000.0, FRAMES).expect("it builds");
        let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
        let mut key = vec![0.0_f64; FRAMES];
        let mut phase = 0.0_f64;
        let mut seed = 0x9e37_79b9_u32;
        let mut run = |device: &mut Box<dyn StockDevice>, block: usize| {
            for n in 0..FRAMES {
                #[allow(clippy::cast_precision_loss)]
                let t = (block * FRAMES + n) as f64 / 48_000.0;
                phase += (180.0 + 40.0 * (core::f64::consts::TAU * t).sin()) / 48_000.0;
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let hiss = (f64::from(seed >> 8) / f64::from(1_u32 << 24) - 0.5) * 0.4;
                // ⚠ A voice with an "s" every quarter second, so the de-esser's voice frames find
                // both kinds.
                let s = if (block * FRAMES + n) % 12_000 < 2_400 {
                    hiss
                } else {
                    0.0
                };
                let x = 0.4 * (core::f64::consts::TAU * phase).sin() + s;
                lanes[n] = x;
                lanes[FRAMES + n] = 0.7 * x - 0.1 * s;
                key[n] = 0.5 * (core::f64::consts::TAU * phase * 2.0).sin();
            }
            let (head, rest) = lanes.split_at_mut(FRAMES);
            let mut frame = DeviceBlock {
                lanes: [head, rest],
                notes: &[],
                context,
            };
            device.process_keyed(&mut frame, [&key[..], &key[..]]);
        };
        for block in 0..8 {
            run(&mut device, block);
        }
        let ((), counted) = armed(|| {
            for (at, (id, value)) in steps.iter().enumerate() {
                device.set_param(spec.index_of(id).expect("a control"), *value);
                for block in 0..4 {
                    run(&mut device, 8 + at * 4 + block);
                }
            }
        });
        assert!(
            counted.is_clean(),
            "⛔ {type_id} (crossover phase {phase_set:?}) allocated on the audio thread with its \
             controls turned: {counted:?}"
        );
    }
}

#[test]
fn wavelyne_wavetable_allocates_nothing_at_full_polyphony() {
    // ⛔⛔ **TASK-661's Verify: `no_alloc` at full polyphony** — 32 voices of three oscillators of
    // sixteen copies each, 4× oversampled, every source on (the sub, the noise), both filters in
    // series, every bus sent to, a warp in every slot (the sync, FM and PM from other sources, a
    // filter warp, a second-read warp), a matrix routed, a file's table in a slot — then, under
    // the counter: a voice stolen at every note past the 32nd, keys let go at their own speeds,
    // the wheels and every MPE axis moved, an all-off, and controls turned between blocks as an
    // automation lane turns them (the voice mode, the kind, the table, the quality). ⚠ The synth
    // and its patch are built and warmed outside the window.
    use wavelyne_dsp::device::{
        Block as DeviceBlock, Context, Expression, NoteMessage, StockDevice, TimedNote, CHANNELS,
    };
    use wavelyne_dsp::devices::wavetable::engine::modulation::mseg::Mseg;
    use wavelyne_dsp::devices::wavetable::engine::modulation::shape::{Point, Shape};
    use wavelyne_dsp::devices::wavetable::engine::modulation::{Matrix, Shaping, Slot, SourceId};
    use wavelyne_dsp::devices::wavetable::engine::params::{filter, osc};
    use wavelyne_dsp::devices::wavetable::engine::state::{Envelopes, Lfos, PatchState};
    use wavelyne_dsp::registry;
    use wavelyne_dsp::sample::SampleData;

    const FRAMES: usize = 256;
    let spec = registry::find("wavetable").expect("on the roster");
    let id = |name: &str| spec.index_of(name).expect("a control");
    let mut values: Vec<(usize, f64)> = vec![
        (id("voices"), 32.0),
        (id("oversampling"), 2.0),
        (id("glide"), 40.0),
        (id("sub_on"), 1.0),
        (id("noise_on"), 1.0),
        (id("noise_bus2"), 30.0),
        (id("filter1_on"), 1.0),
        (id("filter2_on"), 1.0),
        (id("filter_routing"), 0.0),
        (id("filter1_bus1"), 40.0),
        (id("env1_release"), 300.0),
        (id("lfo1_mode"), 1.0),
        (id("bus1_route"), 1.0),
        // ⛔ TASK-669's sources, every family running: envelopes looping and one-shot, LFOs
        // drawn, on a path, chaotic, sustain-looped, song-locked, mono and mono legato, smoothed
        // and swung; the multi-segment envelopes; a sample-and-hold; math; the variation.
        (id("env2_mode"), 2.0),
        (id("env3_mode"), 1.0),
        (id("env3_delay"), 20.0),
        (id("env4_tempo"), 1.0),
        (id("lfo2_shape"), 6.0),
        (id("lfo2_smooth"), 50.0),
        (id("lfo3_shape"), 7.0),
        (id("lfo3_mode"), 3.0),
        (id("lfo4_shape"), 8.0),
        (id("lfo4_voices"), 1.0),
        (id("lfo4_mode"), 1.0),
        (id("lfo5_shape"), 9.0),
        (id("lfo5_mode"), 5.0),
        (id("lfo6_swing"), 70.0),
        (id("lfo6_voices"), 2.0),
        (id("lfo6_mode"), 1.0),
        (id("lfo7_sync"), 18.0),
        (id("mseg2_loop"), 1.0),
        (id("random1_kind"), 7.0),
        (id("random1_input"), 7.0),
        (id("random2_kind"), 3.0),
        (id("random2_voices"), 1.0),
        (id("math1_operation"), 7.0),
        (id("math1_input_a"), 43.0),
        (id("math2_operation"), 15.0),
        (id("math2_input_a"), 6.0),
        (id("math2_input_b"), 12.0),
        (id("tracker2_glide"), 30.0),
        (id("voice_pan_variation"), 40.0),
        (id("voice_detune_variation"), 10.0),
        (id("voice_cutoff_variation"), 20.0),
        (id("voice_envelope_variation"), 20.0),
    ];
    for (n, warps) in [(1, [1.0, 19.0]), (2, [22.0, 25.0]), (3, [17.0, 11.0])] {
        let field = |name: &str| id(&format!("osc{n}_{name}"));
        values.extend([
            (field("on"), 1.0),
            (field("unison"), 16.0),
            (field("detune"), 50.0),
            (field("position_spread"), 50.0),
            (field("warp_spread"), 30.0),
            (field("warp1"), warps[0]),
            (field("warp1_amount"), 40.0),
            (field("warp1_source"), f64::from((n % 3) as u8)),
            (field("warp2"), warps[1]),
            (field("warp2_amount"), 30.0),
            (field("warp2_source"), 5.0),
            (field("bus1"), 20.0),
            (field("table"), 5.0),
        ]);
    }
    let mut synth: Box<dyn StockDevice> =
        registry::build_with("wavetable", &values, 48_000.0, FRAMES).expect("it builds");
    let to = |index: usize| u16::try_from(index).expect("a small index");
    let slot = |source, destination, amount| Slot {
        source,
        destination,
        amount,
        curve: 0.25,
        aux: SourceId::VELOCITY,
        bipolar: false,
    };
    let mut slots = vec![
        slot(SourceId::ENV1, to(filter::index(0, filter::CUTOFF)), 0.4),
        slot(SourceId::LFO1, to(osc::index(0, osc::POSITION)), 0.3),
        slot(SourceId::MPE_PRESSURE, to(osc::index(1, osc::LEVEL)), 0.5),
        slot(
            SourceId::MPE_TIMBRE,
            to(osc::index(2, osc::WARP1_AMOUNT)),
            0.5,
        ),
        slot(SourceId::MOD_WHEEL, to(osc::index(0, osc::COARSE)), 0.1),
        slot(
            SourceId::MACRO1,
            to(filter::index(1, filter::RESONANCE)),
            0.2,
        ),
    ];
    // ⛔ TASK-669: every other source routed, slewed (the shaping beside the slots).
    let spread = [
        to(osc::index(0, osc::LEVEL)),
        to(osc::index(1, osc::PAN)),
        to(osc::index(2, osc::POSITION)),
        to(filter::index(1, filter::CUTOFF)),
    ];
    let more: Vec<SourceId> = (2..=4)
        .chain(9..=17)
        .chain(43..=74)
        .chain(128..=137)
        .map(SourceId)
        .take(58)
        .collect();
    for (at, source) in more.iter().enumerate() {
        slots.push(slot(*source, spread[at % spread.len()], 0.05));
    }
    let shaping = (0..slots.len())
        .map(|at| Shaping {
            rise: if at % 3 == 0 { 0.05 } else { 0.0 },
            fall: if at % 3 == 0 { 0.1 } else { 0.0 },
            ..Shaping::default()
        })
        .collect();
    let mut lfos = Lfos::default();
    let drawn = Shape::new(vec![
        Point::at(0.0, 0.5),
        Point::at(0.3, -1.0),
        Point::at(0.7, 1.0),
    ])
    .expect("a sound shape");
    lfos.drawn[1] = drawn.clone();
    lfos.paths[2] = drawn;
    let mut envelopes = Envelopes::default();
    envelopes.msegs[1] = Some(Mseg::default());
    envelopes.voice_table = vec![[0.5, -0.5], [0.25, 1.0]];
    // ⛔ TASK-674: drawn Curve Maps on osc 1's second slot and osc 2's first — the warps are
    // turned to Curve Map under the counter (below), osc 2 then made granular.
    let fold = Shape::new(vec![
        Point::at(0.0, 0.5),
        Point::at(0.5, -1.0),
        Point::at(1.0, 1.0),
    ])
    .expect("a sound curve");
    envelopes.warp_curves[0][1] = fold.clone();
    envelopes.warp_curves[1][0] = fold;
    let state = PatchState {
        matrix: Matrix::with_shaping(slots, shaping).expect("a sound matrix"),
        lfos,
        envelopes,
        ..PatchState::default()
    };
    assert!(
        synth.load_state(&state.encode()),
        "the synth refused its patch"
    );
    let file: Vec<f32> = (0..2_048 * 8)
        .map(|n| ((n % 2_048) as f32 / 1_024.0) - 1.0)
        .collect();
    synth.load_sample(
        2,
        Some(std::sync::Arc::new(SampleData::from_lanes(
            file.clone(),
            file,
            48_000.0,
        ))),
    );
    let context = |block: usize| Context {
        sample_rate: 48_000.0,
        tempo_bpm: 128.0,
        ppq: 960,
        rolling: true,
        playhead_ticks: u64::try_from(block * FRAMES * 2).unwrap_or(0),
        seed: 9,
        ..Context::default()
    };
    // Thirty-two keys down in the warm-up, so the pool is full when the counter arms.
    let full: Vec<TimedNote> = (0..32_u8)
        .map(|n| TimedNote {
            frame: u32::from(n) * 3,
            message: NoteMessage::on(36 + n, 0.8),
        })
        .collect();
    // Under the counter: eight more (eight voices stolen), every axis moved, keys let go.
    let crowd: Vec<TimedNote> = (0..8_u8)
        .map(|n| TimedNote {
            frame: u32::from(n) * 7,
            message: NoteMessage::on(70 + n, 0.9),
        })
        .chain([
            TimedNote {
                frame: 80,
                message: NoteMessage::Channel(Expression::Bend {
                    semitones: 2.0,
                    position: 1.0,
                }),
            },
            TimedNote {
                frame: 90,
                message: NoteMessage::Channel(Expression::Modulation { amount: 0.7 }),
            },
            TimedNote {
                frame: 91,
                message: NoteMessage::Channel(Expression::Pressure { amount: 0.5 }),
            },
            TimedNote {
                frame: 100,
                message: NoteMessage::Pressure {
                    note: 70,
                    amount: 0.8,
                },
            },
            TimedNote {
                frame: 101,
                message: NoteMessage::Timbre {
                    note: 71,
                    amount: -0.6,
                },
            },
            TimedNote {
                frame: 102,
                message: NoteMessage::Bend {
                    note: 72,
                    semitones: 1.5,
                },
            },
        ])
        .collect();
    let release: Vec<TimedNote> = (0..16_u8)
        .map(|n| TimedNote {
            frame: u32::from(n) * 4,
            message: NoteMessage::off_with(36 + n, f32::from(n) / 15.0),
        })
        .chain([TimedNote {
            frame: 200,
            message: NoteMessage::AllOff,
        }])
        .collect();
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut play = |device: &mut Box<dyn StockDevice>, block: usize, notes: &[TimedNote]| {
        let (head, rest) = lanes.split_at_mut(FRAMES);
        let mut frame = DeviceBlock {
            lanes: [head, rest],
            notes,
            context: context(block),
        };
        device.process(&mut frame);
    };
    play(&mut synth, 0, &full);
    for block in 1..4 {
        play(&mut synth, block, &[]);
    }
    let turns = [
        (id("osc1_warp2"), 12.0),
        (id("osc2_warp1"), 12.0),
        (id("osc1_table"), 7.0),
        (id("osc3_table"), 0.0),
        (id("osc2_kind"), 3.0),
        (id("oversampling"), 1.0),
        (id("voice_mode"), 1.0),
        (id("voice_mode"), 2.0),
        (id("voice_mode"), 0.0),
        (id("filter1_type"), 3.0),
    ];
    let ((), counted) = armed(|| {
        play(&mut synth, 4, &crowd);
        for block in 5..12 {
            play(&mut synth, block, &[]);
        }
        for (at, (index, value)) in turns.iter().enumerate() {
            synth.set_param(*index, *value);
            play(&mut synth, 12 + at, &crowd);
        }
        play(&mut synth, 30, &release);
        for block in 31..40 {
            play(&mut synth, block, &[]);
        }
    });
    assert!(
        counted.is_clean(),
        "⛔ Wavelyne Wavetable allocated on the audio thread at full polyphony: {counted:?}"
    );
}

#[test]
fn wavelyne_resonance_allocates_nothing_on_its_own_paths() {
    // ⛔⛔ **TASK-631 and TASK-632: `no_alloc` over Wavelyne Resonance's every path** — the ones
    // the roster sweeps, which build it at its defaults and never key it, cannot reach: Smooth in
    // both characters and Balance, every Quality (a new frame, its latency and its tables) and
    // every Update Rate (a new hop) switched ON THE AUDIO THREAD between blocks, Mid/Side, the
    // link, the leans, the tilts, Listen, Delta, Bypass, and a key arriving on half the blocks —
    // with a sensitivity curve whose node is being listened to. ⚠ The curve is loaded and the
    // device warmed outside the window: `load_state` allocates by contract, off the thread.
    use wavelyne_dsp::device::{Block as DeviceBlock, Context, StockDevice, CHANNELS};
    use wavelyne_dsp::registry;

    const FRAMES: usize = 256;
    let context = Context {
        sample_rate: 48_000.0,
        rolling: true,
        ..Context::default()
    };
    let steps: &[(&str, f64)] = &[
        ("amount", 150.0),
        ("character", 1.0),
        ("quality", 0.0),
        ("update_rate", 3.0),
        ("processing", 1.0),
        ("stereo_link", 0.0),
        ("stereo_lean", -60.0),
        ("precision", 90.0),
        ("precision_tilt", 80.0),
        ("attack_tilt", -50.0),
        ("release_tilt", 50.0),
        ("focus", 40.0),
        ("quality", 2.0),
        ("update_rate", 0.0),
        ("mode", 1.0),
        ("listening_level", 30.0),
        ("spectral_lean", 70.0),
        ("lift_share", -40.0),
        ("low_freq", 8_000.0),
        ("high_freq", 300.0),
        ("update_rate", 2.0),
        ("quality", 1.0),
        ("listen", 1.0),
        ("listen", 0.0),
        ("delta", 1.0),
        ("bypass", 1.0),
        ("bypass", 0.0),
        ("sidechain", 0.0),
        ("mode", 0.0),
        ("makeup", 6.0),
        ("mix", 40.0),
    ];
    let spec = registry::find("resonance").expect("on the roster");
    let mut device: Box<dyn StockDevice> =
        registry::build_with("resonance", &[], 48_000.0, FRAMES).expect("it builds");
    let curve = br#"{"version":1,"nodes":[{"shape":"bell","hz":3200,"db":6,"q":2},{"shape":"low_cut","hz":80,"db":0,"q":0.7,"slope":24,"focus":-0.5},{"shape":"band_pass","hz":2000,"db":0,"q":1,"listen":"removed"}]}"#;
    assert!(device.load_state(curve), "the curve was refused");
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut key = [vec![0.0_f64; FRAMES], vec![0.0_f64; FRAMES]];
    let mut phase = 0.0_f64;
    let mut run = |device: &mut Box<dyn StockDevice>, block: usize| {
        for n in 0..FRAMES {
            #[allow(clippy::cast_precision_loss)]
            let t = (block * FRAMES + n) as f64 / 48_000.0;
            phase += 3_200.0 / 48_000.0;
            let ring = 0.3 * (core::f64::consts::TAU * phase).sin();
            let hiss = 0.05 * (core::f64::consts::TAU * 7_919.0 * t).sin();
            lanes[n] = ring + hiss;
            lanes[FRAMES + n] = 0.7 * ring - hiss;
            key[0][n] = 0.4 * (core::f64::consts::TAU * 1_000.0 * t).sin();
            key[1][n] = key[0][n];
        }
        let (head, rest) = lanes.split_at_mut(FRAMES);
        let mut frame = DeviceBlock {
            lanes: [head, rest],
            notes: &[],
            context,
        };
        if block.is_multiple_of(2) {
            device.process_keyed(&mut frame, [key[0].as_slice(), key[1].as_slice()]);
        } else {
            device.process(&mut frame);
        }
    };
    for block in 0..40 {
        run(&mut device, block);
    }
    let ((), counted) = armed(|| {
        for (at, (id, value)) in steps.iter().enumerate() {
            device.set_param(spec.index_of(id).expect("a control"), *value);
            for block in 0..24 {
                run(&mut device, 40 + at * 24 + block);
            }
        }
    });
    assert!(
        counted.is_clean(),
        "⛔ Wavelyne Resonance allocated on the audio thread with its controls turned: {counted:?}"
    );
}

/// ⛔⛔ **TASK-622 and TASK-623: `no_alloc` over every path the two compressors grew** — every
/// style, the opto cell and the programme release, oversampling at each factor with a colour
/// inside it, mid and side, an unlinked and a filtered link, the key, the tempo pulse with the
/// playhead moving, held notes, the side-chain EQ, the auditions, the guard and the noise; the
/// bus compressor's mastering mode with its frequency lean, its gentle key high-passes, each
/// target, the colours, the fade, feed-back and its key. ⚠ Each warmed outside the window and
/// measured over many blocks, its controls moved inside it as a producer moves them.
#[test]
fn the_flagship_compressors_allocate_nothing_on_any_path() {
    use wavelyne_dsp::device::{
        Block as DeviceBlock, Context, NoteMessage, StockDevice, TimedNote, CHANNELS,
    };
    use wavelyne_dsp::registry;

    const FRAMES: usize = 480;
    let context = |block: usize| Context {
        sample_rate: 48_000.0,
        tempo_bpm: 125.0,
        ppq: 960,
        rolling: true,
        playhead_ticks: u64::try_from(block * 20).unwrap_or(u64::MAX),
        ..Context::default()
    };
    const NOTES_ON: [TimedNote; 1] = [TimedNote {
        frame: 7,
        message: NoteMessage::on(60, 0.9),
    }];
    const NOTES_OFF: [TimedNote; 1] = [TimedNote {
        frame: 300,
        message: NoteMessage::off(60),
    }];
    /// The notes block `block` carries: a held note on, later off.
    fn notes_for(block: usize) -> &'static [TimedNote] {
        match block % 8 {
            1 => &NOTES_ON,
            5 => &NOTES_OFF,
            _ => &[],
        }
    }
    // A block of signal and of key, built OUTSIDE any measured window.
    let signal = |block: usize| {
        let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
        let mut key = vec![0.0_f64; FRAMES];
        for n in 0..FRAMES {
            let t = (block * FRAMES + n) as f64 / 48_000.0;
            let x =
                0.6 * (core::f64::consts::TAU * 180.0 * t).sin() * (1.0 + (t * 3.0).sin()) / 2.0;
            lanes[n] = x;
            lanes[FRAMES + n] = 0.7 * x - 0.1 * (core::f64::consts::TAU * 2_300.0 * t).sin();
            key[n] = 0.8 * (core::f64::consts::TAU * 60.0 * t).sin();
        }
        (lanes, key)
    };
    // ⚠ Two blocks in three with a key and one without: both doors.
    let play = |device: &mut Box<dyn StockDevice>, block: usize, lanes: &mut [f64], key: &[f64]| {
        let (head, rest) = lanes.split_at_mut(FRAMES);
        let mut frame = DeviceBlock {
            lanes: [head, rest],
            notes: notes_for(block),
            context: context(block),
        };
        if block.is_multiple_of(3) {
            device.process(&mut frame);
        } else {
            device.process_keyed(&mut frame, [key, key]);
        }
    };
    let mut measured = 0_usize;
    let mut check = |type_id: &str, settings: &[(&str, f64)], moves: &[(&str, f64)]| {
        let spec = registry::find(type_id).expect("on the roster");
        let saved: Vec<(usize, f64)> = settings
            .iter()
            .map(|(id, value)| (spec.index_of(id).expect("a control"), *value))
            .collect();
        let moves: Vec<(usize, f64)> = moves
            .iter()
            .map(|(id, value)| (spec.index_of(id).expect("a control"), *value))
            .collect();
        let mut device =
            registry::build_with(type_id, &saved, 48_000.0, FRAMES).expect("it builds");
        for block in 0..4 {
            let (mut lanes, key) = signal(block);
            play(&mut device, block, &mut lanes, &key);
        }
        // ⚠ The inputs are built before the window: only the device is measured.
        let mut inputs: Vec<(Vec<f64>, Vec<f64>)> = (4..36).map(signal).collect();
        let ((), counted) = armed(|| {
            for (at, (lanes, key)) in inputs.iter_mut().enumerate() {
                if at.is_multiple_of(8) {
                    if let Some((index, value)) = moves.get((at / 8) % moves.len().max(1)) {
                        device.set_param(*index, *value);
                    }
                }
                play(&mut device, at + 4, lanes, key);
            }
        });
        assert!(
            counted.is_clean(),
            "⛔ {type_id} {settings:?} allocated on the audio thread: {counted:?}"
        );
        measured += 1;
    };
    // ── Wavelyne Compressor: every style, then every path around them ─────────────────────
    for (style, cell) in [
        (0.0, 0.0),
        (0.0, 1.0),
        (0.0, 2.0),
        (0.0, 3.0),
        (1.0, 0.0),
        (2.0, 0.0),
        (3.0, 0.0),
        (4.0, 0.0),
        (5.0, 0.0),
        (6.0, 0.0),
        (7.0, 0.0),
        (8.0, 0.0),
        (9.0, 0.0),
        (10.0, 0.0),
    ] {
        check(
            "compressor",
            &[("style", style), ("cell", cell), ("threshold", -30.0)],
            &[("auto_release", 1.0), ("hold", 120.0), ("limit", 1.0)],
        );
    }
    // ⛔ The Three-Band style on Wavelyne Multiband's engine (the integration follow-ups):
    // its oversampling, its lookahead held inside a Lookahead Max, every channel mode (the key
    // crossed over for each heard from the other), every trigger and both auditions.
    check(
        "compressor",
        &[
            ("style", 10.0),
            ("threshold", -36.0),
            ("oversampling", 4.0),
            ("lookahead_max", 12.0),
            ("lookahead", 6.0),
        ],
        &[
            ("channel_mode", 1.0),
            ("channel_mode", 4.0),
            ("channel_mode", 5.0),
            ("oversampling", 1.0),
        ],
    );
    check(
        "compressor",
        &[("style", 10.0), ("trigger", 1.0), ("audition", 1.0)],
        &[("trigger", 2.0), ("trigger", 3.0), ("audition", 2.0)],
    );
    for oversampling in 1..=4 {
        check(
            "compressor",
            &[
                ("oversampling", f64::from(oversampling)),
                ("character", f64::from(oversampling + 1)),
                ("drive", 12.0),
                ("threshold", -30.0),
            ],
            &[("character_position", 1.0), ("character", 2.0)],
        );
    }
    check(
        "compressor",
        &[
            ("channel_mode", 1.0),
            ("stereo_link", 40.0),
            ("link_filter", 3.0),
            ("auto_threshold", 1.0),
            ("auto_makeup", 1.0),
            ("makeup", 6.0),
            ("makeup_balance", 60.0),
        ],
        &[
            ("channel_mode", 4.0),
            ("channel_mode", 0.0),
            ("link_filter", 1.0),
        ],
    );
    check(
        "compressor",
        &[("trigger", 1.0), ("audition", 1.0), ("sidechain_gain", 6.0)],
        &[("trigger", 2.0), ("trigger", 3.0), ("audition", 2.0)],
    );
    check(
        "compressor",
        &[
            ("key_shape1", 1.0),
            ("key_shape2", 8.0),
            ("key_place2", 1.0),
            ("key_shape3", 3.0),
            ("key_place3", 2.0),
            ("expander_threshold", -50.0),
            ("upward_expansion", 30.0),
        ],
        &[("key_freq3", 3_000.0), ("key_shape6", 7.0)],
    );
    check(
        "compressor",
        &[
            ("clip_guard", 1.0),
            ("makeup", 18.0),
            ("circuit_noise", 3.0),
            ("dry", 0.0),
            ("mix", 60.0),
            ("exaggerate", 160.0),
            ("lookahead_max", 20.0),
            ("lookahead", 8.0),
        ],
        &[("lookahead", 2.0), ("circuit_noise", 1.0), ("input", 9.0)],
    );
    // ⛔ The five ranges widened on 2026-11-14 (TASK-620's second table), at their new ends and
    // moved across the whole of each while it plays.
    check(
        "compressor",
        &[
            ("ratio", 50.0),
            ("attack", 0.005),
            ("release", 5_000.0),
            ("knee", 72.0),
            ("makeup", -60.0),
            ("threshold", -40.0),
        ],
        &[
            ("release", 5.0),
            ("attack", 300.0),
            ("ratio", 1.0),
            ("knee", 0.0),
            ("makeup", 24.0),
        ],
    );
    // ── Wavelyne Bus Compressor ───────────────────────────────────────────────────────────
    check(
        "bus_compressor",
        &[("threshold", -30.0)],
        &[("release", 2.0), ("release", 4.0), ("topology", 1.0)],
    );
    check(
        "bus_compressor",
        &[
            ("mode", 1.0),
            ("ratio_shape", 4.0),
            ("ratio_shape_amount", 80.0),
            ("depth_timing", -60.0),
            ("threshold", -30.0),
        ],
        &[
            ("ratio_shape", 2.0),
            ("peak_offset", 0.0),
            ("peak_offset", 24.0),
        ],
    );
    check(
        "bus_compressor",
        &[
            ("sidechain_slope", 2.0),
            ("target", 2.0),
            ("analogue", 1.0),
            ("low_colour", 1.0),
            ("high_colour", 1.0),
            ("trigger", 1.0),
        ],
        &[
            ("target", 1.0),
            ("target", 5.0),
            ("sidechain_slope", 1.0),
            ("delta", 1.0),
        ],
    );
    check(
        "bus_compressor",
        &[
            ("fade", 1.0),
            ("fade_time", 1.0),
            ("stereo_sensitivity", 20.0),
        ],
        &[("fade", 2.0), ("fade", 0.0)],
    );
    assert!(measured >= 25, "only {measured} settings were measured");
}

#[test]
fn wavelyne_wavetable_racks_allocate_nothing() {
    // ⛔⛔ **TASK-671's Verify: `no_alloc` over the effects racks** — every bus full: the master
    // with Wavelyne's own devices hosted (an EQ, a compressor, a reverb), a three-band
    // transparent splitter whose bands hold a drive, a chorus and a delay, a convolver turned
    // minimum phase, a frequency shifter with feedback and a retrigger, and the synth's filter;
    // bus 1 a linear-phase splitter with a phaser and a flanger; bus 2 a mid/side splitter and a
    // convolver playing the producer's own impulse. Macro, mod-wheel and pressure routes on
    // hosted and own controls. Under the counter: notes (each retriggering the shifter), every
    // route's source moved between blocks and inside them, a context carrying what other tracks
    // sound, and a reset. ⚠ The synth, its racks and the impulse are built outside the window.
    use wavelyne_dsp::device::{
        Block as DeviceBlock, Context, Expression, NoteMessage, PitchSet, StockDevice, TimedNote,
        TrackPulse, CHANNELS,
    };
    use wavelyne_dsp::devices::wavetable::engine::state::rack::{
        Chain, Module, Rack, Route, SOURCE_MACRO1, SOURCE_MOD_WHEEL, SOURCE_PRESSURE,
    };
    use wavelyne_dsp::devices::wavetable::engine::state::PatchState;
    use wavelyne_dsp::devices::wavetable::{rack::units, SAMPLE_SLOTS};
    use wavelyne_dsp::registry;
    use wavelyne_dsp::sample::SampleData;

    const FRAMES: usize = 256;
    let spec = registry::find("wavetable").expect("on the roster");
    let id = |name: &str| spec.index_of(name).expect("a control");
    let values: Vec<(usize, f64)> = vec![
        (id("voices"), 8.0),
        (id("osc1_bus1"), 50.0),
        (id("osc1_bus2"), 50.0),
        (id("sub_on"), 1.0),
        (id("sub_bus2"), 40.0),
    ];
    let mut synth: Box<dyn StockDevice> =
        registry::build_with("wavetable", &values, 48_000.0, FRAMES).expect("it builds");
    let module = |kind: &str, controls: &[f64]| Module {
        controls: controls.to_vec(),
        ..Module::new(kind)
    };
    let route = |control: u16, source: u8, amount: f64| Route {
        control,
        source,
        amount,
    };
    let mut eq = module("eq", &[]);
    eq.routes = vec![route(0, SOURCE_MACRO1, 0.4)];
    let mut split = module(units::SPLIT, &[1.0, 300.0, 3_000.0, 0.0]);
    split.routes = vec![
        route(1, SOURCE_MACRO1 + 1, 0.3),
        route(5, SOURCE_PRESSURE, -0.5),
    ];
    split.bands = vec![
        Chain {
            modules: vec![module("drive", &[])],
        },
        Chain {
            modules: vec![module("chorus", &[])],
        },
        Chain {
            modules: vec![module("delay", &[])],
        },
    ];
    let mut convolver = module(
        units::CONVOLVER,
        &[
            6.0, 40.0, 10.0, 0.0, 120.0, 5.0, 60.0, 40.0, 80.0, 12_000.0, 1.0,
        ],
    );
    convolver.routes = vec![
        route(1, SOURCE_MOD_WHEEL, 0.5),
        route(8, SOURCE_MACRO1, 0.2),
    ];
    let mut shifter = module(
        units::SHIFTER,
        &[40.0, 0.0, 50.0, 60.0, 20.0, 3.0, 1.0, 70.0],
    );
    shifter.routes = vec![
        route(0, SOURCE_MACRO1 + 2, 0.4),
        route(4, SOURCE_MOD_WHEEL, 0.2),
    ];
    // ⚠ With its Shape, Stereo and Clean Drive (the integration follow-ups), Shape and Stereo on
    // routes too.
    let mut filter = module(
        units::FILTER,
        &[1.0, 900.0, 40.0, 30.0, 80.0, 40.0, 7.0, 1.0],
    );
    filter.routes = vec![
        route(1, SOURCE_PRESSURE, 0.3),
        route(5, SOURCE_MOD_WHEEL, -0.4),
        route(6, SOURCE_MACRO1 + 3, 0.5),
    ];
    let mut linear = module(units::SPLIT, &[0.0, 800.0, 3_000.0, 1.0]);
    linear.bands = vec![
        Chain {
            modules: vec![module("phaser", &[])],
        },
        Chain {
            modules: vec![module("flanger", &[])],
        },
    ];
    let mut sides = module(units::SPLIT, &[3.0]);
    sides.bands = vec![
        Chain {
            modules: vec![module("utility", &[])],
        },
        Chain {
            modules: vec![module("reverb", &[])],
        },
    ];
    let state = PatchState {
        rack: Rack {
            chains: [
                Chain {
                    modules: vec![
                        eq,
                        module("compressor", &[]),
                        split,
                        convolver,
                        shifter,
                        filter,
                        module("reverb", &[]),
                    ],
                },
                Chain {
                    modules: vec![linear],
                },
                Chain {
                    modules: vec![sides, module(units::CONVOLVER, &[0.0, 50.0])],
                },
            ],
        },
        ..PatchState::default()
    };
    assert!(
        synth.load_state(&state.encode()),
        "the synth refused its racks"
    );
    let slot = SAMPLE_SLOTS
        .iter()
        .position(|slot| slot.id == "fx_impulse1")
        .expect("an impulse slot");
    let impulse: Vec<f32> = (0..9_000)
        .map(|n| 0.9_f32.powi(n / 50) * if n % 3 == 0 { 1.0 } else { -0.5 })
        .collect();
    synth.load_sample(
        slot,
        Some(std::sync::Arc::new(SampleData::from_lanes(
            impulse.clone(),
            impulse,
            48_000.0,
        ))),
    );
    assert!(
        synth.latency_samples() > 0,
        "the linear-phase split on bus 1 declares nothing"
    );
    let macros = [id("macro1"), id("macro2"), id("macro3")];
    let sounding = vec![PitchSet::default(); 12];
    let pulse = vec![TrackPulse::default(); 12];
    let context = |block: usize| Context {
        sample_rate: 48_000.0,
        tempo_bpm: 124.0,
        ppq: 960,
        rolling: true,
        playhead_ticks: u64::try_from(block * FRAMES * 2).unwrap_or(0),
        seed: 3,
        sounding: &sounding,
        sounding_soon: &sounding,
        sounding_ahead: &sounding,
        pulse: &pulse,
        ..Context::default()
    };
    let chord: Vec<TimedNote> = (0..4_u8)
        .map(|n| TimedNote {
            frame: u32::from(n) * 50,
            message: NoteMessage::on(48 + n * 4, 0.8),
        })
        .collect();
    let moves: Vec<TimedNote> = vec![
        TimedNote {
            frame: 10,
            message: NoteMessage::Channel(Expression::Modulation { amount: 0.8 }),
        },
        TimedNote {
            frame: 20,
            message: NoteMessage::Channel(Expression::Pressure { amount: 0.6 }),
        },
        TimedNote {
            frame: 30,
            message: NoteMessage::on(72, 0.9),
        },
    ];
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut play = |device: &mut Box<dyn StockDevice>, block: usize, notes: &[TimedNote]| {
        let (head, rest) = lanes.split_at_mut(FRAMES);
        let mut frame = DeviceBlock {
            lanes: [head, rest],
            notes,
            context: context(block),
        };
        device.process(&mut frame);
    };
    play(&mut synth, 0, &chord);
    for block in 1..6 {
        play(&mut synth, block, &[]);
    }
    let ((), counted) = armed(|| {
        for block in 6..40 {
            if block % 5 == 0 {
                for knob in macros {
                    #[allow(clippy::cast_precision_loss)]
                    let value = (block * 7 % 100) as f64;
                    synth.set_param(knob, value);
                }
            }
            let notes: &[TimedNote] = if block % 7 == 0 { &moves } else { &[] };
            play(&mut synth, block, notes);
        }
        synth.reset();
        play(&mut synth, 40, &chord);
        for block in 41..48 {
            play(&mut synth, block, &[]);
        }
    });
    assert!(
        counted.is_clean(),
        "⛔ Wavelyne Wavetable's racks allocated on the audio thread: {counted:?}"
    );
}

#[test]
fn wavelyne_wavetable_filters_allocate_nothing_through_every_type() {
    // ⛔⛔ **TASK-668's Verify: `no_alloc`** — thirty-two voices into both filter units, each
    // morphing into a second type, every type of the 111 (the frequency shifter installed by the
    // device among them) taken by both units and by both morphs in turn, as an automation lane
    // would turn them between blocks, with the stereo offset, the shape, the drive and full
    // resonance moving too; then the keys let go and an all-off. ⚠ The synth is built and warmed
    // outside the window.
    use wavelyne_dsp::device::{
        Block as DeviceBlock, Context, NoteMessage, StockDevice, TimedNote, CHANNELS,
    };
    use wavelyne_dsp::devices::wavetable::engine::filter::TYPE_NAMES;
    use wavelyne_dsp::registry;

    const FRAMES: usize = 128;
    let spec = registry::find("wavetable").expect("on the roster");
    let id = |name: &str| spec.index_of(name).expect("a control");
    let values: Vec<(usize, f64)> = vec![
        (id("voices"), 32.0),
        (id("noise_on"), 1.0),
        (id("noise_loop"), 1.0),
        (id("noise_route"), 2.0),
        (id("osc1_route"), 2.0),
        (id("filter1_on"), 1.0),
        (id("filter2_on"), 1.0),
        (id("filter1_morph"), 50.0),
        (id("filter2_morph"), 50.0),
        (id("filter1_stereo"), 7.0),
        (id("filter2_stereo"), -5.0),
        (id("filter1_drive"), 60.0),
        (id("filter2_clean"), 1.0),
        (id("filter2_drive"), 40.0),
        (id("env1_release"), 200.0),
    ];
    let mut synth: Box<dyn StockDevice> =
        registry::build_with("wavetable", &values, 48_000.0, FRAMES).expect("it builds");
    let context = |block: usize| Context {
        sample_rate: 48_000.0,
        tempo_bpm: 120.0,
        ppq: 960,
        rolling: true,
        playhead_ticks: u64::try_from(block * FRAMES * 2).unwrap_or(0),
        seed: 5,
        ..Context::default()
    };
    let full: Vec<TimedNote> = (0..32_u8)
        .map(|n| TimedNote {
            frame: u32::from(n),
            message: NoteMessage::on(36 + n, 0.9),
        })
        .collect();
    let release: Vec<TimedNote> = (0..32_u8)
        .map(|n| TimedNote {
            frame: u32::from(n) * 2,
            message: NoteMessage::off_with(36 + n, 0.5),
        })
        .chain([TimedNote {
            frame: 100,
            message: NoteMessage::AllOff,
        }])
        .collect();
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut play = |device: &mut Box<dyn StockDevice>, block: usize, notes: &[TimedNote]| {
        let (head, rest) = lanes.split_at_mut(FRAMES);
        let mut frame = DeviceBlock {
            lanes: [head, rest],
            notes,
            context: context(block),
        };
        device.process(&mut frame);
    };
    play(&mut synth, 0, &full);
    for block in 1..4 {
        play(&mut synth, block, &[]);
    }
    let count = TYPE_NAMES.len();
    let ((), counted) = armed(|| {
        let mut block = 4;
        for at in 0..count {
            #[allow(clippy::cast_precision_loss)]
            let (a, b) = (at as f64, ((at * 7 + 3) % count) as f64);
            synth.set_param(id("filter1_type"), a);
            synth.set_param(id("filter2_type"), b);
            synth.set_param(id("filter1_morph_type"), b);
            synth.set_param(id("filter2_morph_type"), a);
            #[allow(clippy::cast_precision_loss)]
            let sweep = (at % 11) as f64 / 10.0;
            synth.set_param(id("filter1_resonance"), 100.0 * sweep);
            synth.set_param(id("filter2_resonance"), 100.0);
            synth.set_param(id("filter1_shape"), 200.0 * sweep - 100.0);
            synth.set_param(id("filter2_shape"), 100.0 - 200.0 * sweep);
            synth.set_param(id("filter1_cutoff"), 20.0 * 1_000.0_f64.powf(sweep));
            play(&mut synth, block, &[]);
            block += 1;
        }
        play(&mut synth, block, &release);
        for next in block + 1..block + 6 {
            play(&mut synth, next, &[]);
        }
    });
    assert!(
        counted.is_clean(),
        "⛔ Wavelyne Wavetable's filters allocated on the audio thread: {counted:?}"
    );
}

#[test]
fn wavelyne_wavetable_plays_an_edited_table_allocating_nothing() {
    // ⛔⛔ **TASK-663's `no_alloc`**: the editor's whole path ends at the audio thread as a
    // table in an oscillator's slot and a recipe in the patch. So: a 256-frame table made in the
    // editor (a formula over the whole table, a drawn keyframe, a spectral morph), loaded into
    // all three slots as its export loads, its recipe in the patch's `TBLS` — then, under the
    // counter, 32 voices of three 8-copy oscillators swept through every frame while keys go
    // down and up. ⚠ The editing and the loading are off the audio thread, outside the window.
    use wavelyne_dsp::device::{
        Block as DeviceBlock, Context, NoteMessage, StockDevice, TimedNote, CHANNELS,
    };
    use wavelyne_dsp::devices::wavetable::engine::state::PatchState;
    use wavelyne_dsp::devices::wavetable::tables::editor::{Command, MorphBy, Point, TableEditor};
    use wavelyne_dsp::registry;
    use wavelyne_dsp::sample::SampleData;

    const FRAMES: usize = 256;
    let mut editor = TableEditor::default();
    for command in [
        Command::New { frames: 2 },
        Command::Formula {
            text: "sin(2 * pi * x)".to_owned(),
            harmonics: false,
            frame: Some(0),
        },
        Command::Draw {
            frame: 1,
            points: vec![
                Point {
                    x: 0.0,
                    y: -1.0,
                    curve: 0.0,
                    segment: Default::default(),
                },
                Point {
                    x: 0.5,
                    y: 1.0,
                    curve: 0.5,
                    segment: Default::default(),
                },
            ],
            mirror: Default::default(),
        },
        Command::SpreadKeys { frames: 256 },
        Command::Morph {
            by: MorphBy::Spectral,
        },
    ] {
        editor.apply(command).expect("the editor takes it");
    }
    assert_eq!(editor.frames().count(), 256);
    let spec = registry::find("wavetable").expect("on the roster");
    let id = |name: &str| spec.index_of(name).expect("a control");
    let mut values: Vec<(usize, f64)> = vec![(id("voices"), 32.0), (id("env1_release"), 80.0)];
    for n in 1..=3 {
        values.extend([
            (id(&format!("osc{n}_on")), 1.0),
            (id(&format!("osc{n}_table")), 0.0),
            (id(&format!("osc{n}_unison")), 8.0),
            (id(&format!("osc{n}_position_spread")), 60.0),
        ]);
    }
    let mut synth: Box<dyn StockDevice> =
        registry::build_with("wavetable", &values, 48_000.0, FRAMES).expect("it builds");
    let file = editor.frames().samples().to_vec();
    for slot in 0..3 {
        synth.load_sample(
            slot,
            Some(std::sync::Arc::new(SampleData::from_lanes(
                file.clone(),
                file.clone(),
                48_000.0,
            ))),
        );
    }
    let mut state = PatchState::default();
    state.tables.recipes[0] = Some(editor.recipe());
    assert!(
        synth.load_state(&state.encode()),
        "the synth refused its recipe"
    );
    let context = Context {
        sample_rate: 48_000.0,
        rolling: true,
        ..Context::default()
    };
    let chord: Vec<TimedNote> = (0..32_u8)
        .map(|n| TimedNote {
            frame: u32::from(n) * 5,
            message: NoteMessage::on(30 + 2 * n, 0.7),
        })
        .collect();
    let release: Vec<TimedNote> = (0..32_u8)
        .map(|n| TimedNote {
            frame: u32::from(n) * 3,
            message: NoteMessage::off_with(30 + 2 * n, 0.5),
        })
        .collect();
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut play = |device: &mut Box<dyn StockDevice>, notes: &[TimedNote]| {
        let (head, rest) = lanes.split_at_mut(FRAMES);
        device.process(&mut DeviceBlock {
            lanes: [head, rest],
            notes,
            context,
        });
    };
    play(&mut synth, &chord);
    for _ in 0..3 {
        play(&mut synth, &[]);
    }
    let positions: Vec<(usize, f64)> = (0..24)
        .map(|step| {
            (
                id(&format!("osc{}_position", step % 3 + 1)),
                f64::from(step) / 23.0 * 100.0,
            )
        })
        .collect();
    let ((), counted) = armed(|| {
        for (index, value) in &positions {
            synth.set_param(*index, *value);
            play(&mut synth, &[]);
        }
        play(&mut synth, &release);
        play(&mut synth, &chord);
        for _ in 0..6 {
            play(&mut synth, &[]);
        }
    });
    assert!(
        counted.is_clean(),
        "⛔ Wavelyne Wavetable allocated on the audio thread playing an edited table: {counted:?}"
    );
}

#[test]
fn wavelyne_wavetable_note_stage_tuning_and_layers_allocate_nothing() {
    // ⛔⛔ **TASK-670's and TASK-672's `no_alloc`**: the arpeggiator (orders turned through,
    // latch, a step pattern with a tie, chance) and the clip sequencer (poly, random slices, a
    // launch grid) playing at once, the keyboard transposing and snapping, a key switch played, a
    // Scala scale on a keyboard map applied after modulation, an oscillator stepped by it, the
    // concert pitch moved, two layers split with their own transposes, a note's own bend smoothed
    // — keys struck and let go, an all-off, and the controls turned between blocks, all under the
    // counter. ⚠ The patch is loaded and the synth warmed outside the window.
    use wavelyne_dsp::device::{
        Block as DeviceBlock, Context, NoteMessage, StockDevice, TimedNote, CHANNELS,
    };
    use wavelyne_dsp::devices::wavetable::engine::state::arpeggios::{
        Lane, Pattern, Steps, NOTE, REST, TIE,
    };
    use wavelyne_dsp::devices::wavetable::engine::state::clips::{Clip, ClipNote};
    use wavelyne_dsp::devices::wavetable::engine::state::{
        Arpeggios, Clips, PatchState, TuningData,
    };
    use wavelyne_dsp::devices::wavetable::engine::tuning::scala::{KeyboardMap, Scale};
    use wavelyne_dsp::registry;

    const FRAMES: usize = 256;
    let spec = registry::find("wavetable").expect("on the roster");
    let id = |name: &str| spec.index_of(name).expect("a control");
    let values: Vec<(usize, f64)> = vec![
        (id("voices"), 32.0),
        (id("arp"), 1.0),
        (id("arp_rate"), 13.0),
        (id("arp_octaves"), 3.0),
        (id("arp_chance"), 80.0),
        (id("arp_gate"), 150.0),
        (id("clips"), 1.0),
        (id("clip_key_high"), 59.0),
        (id("clip_polyphony"), 1.0),
        (id("clip_playback"), 1.0),
        (id("clip_launch"), 1.0),
        (id("key_switch"), 1.0),
        (id("transpose"), 2.0),
        (id("scale"), 4.0),
        (id("tuning"), 2.0),
        (id("bend_smoothing"), 40.0),
        (id("layer_mode"), 2.0),
        (id("split_key"), 64.0),
        (id("osc2_on"), 1.0),
        (id("osc2_layer"), 1.0),
        (id("sub_on"), 1.0),
        (id("sub_layer"), 1.0),
        (id("layer2_transpose"), 12.0),
        (id("osc1_pitch_mode"), 2.0),
        (id("swing"), 30.0),
    ];
    let mut synth: Box<dyn StockDevice> =
        registry::build_with("wavetable", &values, 48_000.0, FRAMES).expect("it builds");
    let mut patterns = Arpeggios::default();
    patterns.patterns[0] = Pattern::default().with(
        Lane::Trigger,
        Steps::new(Lane::Trigger, &[NOTE, TIE, REST, NOTE]).expect("a rhythm"),
    );
    let mut clips = Clips::default();
    clips.clips[0] = Clip::new(
        384,
        (0..16_u16)
            .map(|n| ClipNote {
                start: n * 24,
                length: 30,
                pitch: 48 + u8::try_from(n).unwrap_or(0),
                velocity: 100,
            })
            .collect(),
    )
    .expect("a clip");
    let state = PatchState {
        arpeggios: patterns,
        clips,
        tuning: TuningData {
            scale: Some(Scale::equal(19, 1_200.0)),
            map: Some(KeyboardMap::default()),
        },
        ..PatchState::default()
    };
    assert!(
        synth.load_state(&state.encode()),
        "the synth refused its patch"
    );
    let context = |block: usize| Context {
        sample_rate: 48_000.0,
        tempo_bpm: 140.0,
        ppq: 960,
        rolling: true,
        playhead_ticks: u64::try_from(block * FRAMES * 140 / 3_000).unwrap_or(0),
        seed: 5,
        ..Context::default()
    };
    let keys: Vec<TimedNote> = (0..12_u8)
        .map(|n| TimedNote {
            frame: u32::from(n) * 9,
            message: NoteMessage::on(40 + n * 3, 0.5 + f32::from(n) / 30.0),
        })
        .chain([
            TimedNote {
                frame: 120,
                message: NoteMessage::on(3, 1.0), // the key switch
            },
            TimedNote {
                frame: 130,
                message: NoteMessage::Bend {
                    note: 70,
                    semitones: 1.0,
                },
            },
        ])
        .collect();
    let lift: Vec<TimedNote> = (0..12_u8)
        .map(|n| TimedNote {
            frame: u32::from(n) * 11,
            message: NoteMessage::off_with(40 + n * 3, 0.5),
        })
        .chain([TimedNote {
            frame: 200,
            message: NoteMessage::off_with(3, 0.5),
        }])
        .collect();
    let all_off = [TimedNote {
        frame: 10,
        message: NoteMessage::AllOff,
    }];
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut play = |device: &mut Box<dyn StockDevice>, block: usize, notes: &[TimedNote]| {
        let (head, rest) = lanes.split_at_mut(FRAMES);
        let mut frame = DeviceBlock {
            lanes: [head, rest],
            notes,
            context: context(block),
        };
        device.process(&mut frame);
    };
    play(&mut synth, 0, &keys);
    for block in 1..6 {
        play(&mut synth, block, &[]);
    }
    play(&mut synth, 6, &lift);
    let turns = [
        (id("arp_mode"), 10.0),
        (id("arp_mode"), 9.0),
        (id("arp_latch"), 1.0),
        (id("clip_playback"), 2.0),
        (id("clip_polyphony"), 0.0),
        (id("tuning"), 1.0),
        (id("concert_pitch"), 432.0),
        (id("layer_mode"), 1.0),
        (id("arp_restart"), 3.0),
        (id("clips"), 0.0),
        (id("arp"), 0.0),
    ];
    let ((), counted) = armed(|| {
        play(&mut synth, 7, &keys);
        for block in 8..14 {
            play(&mut synth, block, &[]);
        }
        for (at, (index, value)) in turns.iter().enumerate() {
            synth.set_param(*index, *value);
            play(&mut synth, 14 + at * 3, &keys);
            play(&mut synth, 15 + at * 3, &[]);
            play(&mut synth, 16 + at * 3, &lift);
        }
        play(&mut synth, 60, &all_off);
        for block in 61..66 {
            play(&mut synth, block, &[]);
        }
    });
    assert!(
        counted.is_clean(),
        "⛔ Wavelyne Wavetable's note stage, tuning or layers allocated on the audio thread: \
         {counted:?}"
    );
}

#[test]
fn wavelyne_wavetables_sample_multisample_and_granular_kinds_allocate_nothing() {
    // ⛔⛔ **TASK-664 and TASK-665's `no_alloc`**: oscillator 1 a sample looping back and forth
    // with a crossfaded seam and slices, oscillator 2 a dense sprayed granular cloud of sixteen
    // unison copies, oscillator 3 a library multisample with round robins — 32 voices of them.
    // Under the counter: notes struck past the pool (voices stolen), released at their own speeds
    // (the sustain loop letting go), every loop mode, slice mode and kind turned between blocks
    // as an automation lane turns them, and an all-off. ⚠ The samples arrive and the multisample
    // renders outside the window, as the app hands them in off the audio thread.
    use wavelyne_dsp::device::{
        Block as DeviceBlock, Context, NoteMessage, StockDevice, TimedNote, CHANNELS,
    };
    use wavelyne_dsp::devices::wavetable::engine::state::sample::{Layout, SampleZones};
    use wavelyne_dsp::devices::wavetable::engine::state::PatchState;
    use wavelyne_dsp::devices::wavetable::kinds::FIRST_SLOT;
    use wavelyne_dsp::registry;
    use wavelyne_dsp::sample::SampleData;

    const FRAMES: usize = 256;
    let spec = registry::find("wavetable").expect("on the roster");
    let id = |name: &str| spec.index_of(name).expect("a control");
    let values: Vec<(usize, f64)> = vec![
        (id("voices"), 32.0),
        (id("env1_release"), 200.0),
        (id("osc1_kind"), 1.0),
        (id("osc1_loop_mode"), 2.0),
        (id("osc1_loop_start"), 20.0),
        (id("osc1_loop_end"), 70.0),
        (id("osc1_loop_crossfade"), 60.0),
        (id("osc1_slice_mode"), 1.0),
        (id("osc1_unison"), 4.0),
        (id("osc1_warp1"), 23.0),
        (id("osc1_warp1_amount"), 40.0),
        (id("osc2_on"), 1.0),
        (id("osc2_kind"), 3.0),
        (id("osc2_unison"), 16.0),
        (id("osc2_grain_density"), 32.0),
        (id("osc2_grain_size"), 30.0),
        (id("osc2_grain_spray"), 40.0),
        (id("osc2_grain_pitch_spray"), 5.0),
        (id("osc2_grain_reverse"), 50.0),
        (id("osc2_grain_chord"), 4.0),
        (id("osc3_on"), 1.0),
        (id("osc3_kind"), 2.0),
        (id("osc3_loop_mode"), 4.0),
        (id("osc3_round_robin"), 1.0),
    ];
    let mut synth: Box<dyn StockDevice> =
        registry::build_with("wavetable", &values, 48_000.0, FRAMES).expect("it builds");
    let instrument = wavelyne_dsp::secretarium::catalogue()
        .iter()
        .find(|row| row.pitched)
        .expect("a pitched instrument");
    let mut zones = SampleZones::default();
    zones.oscillators[0].slices = vec![0.0, 0.3, 0.6];
    zones.oscillators[0].root = 57.0;
    zones.oscillators[2].instrument = instrument.id.clone();
    zones.oscillators[2].layout = Layout {
        step: 12,
        low: 36,
        high: 84,
        layers: 1,
        takes: 2,
        hold: 0.5,
    };
    let state = PatchState {
        samples: zones,
        ..PatchState::default()
    };
    assert!(
        synth.load_state(&state.encode()),
        "the synth refused its patch"
    );
    let file: Vec<f32> = (0..48_000_u16)
        .map(|n| (f32::from(n) * 0.031).sin() * 0.5)
        .collect();
    for oscillator in 0..2 {
        synth.load_sample(
            FIRST_SLOT + oscillator,
            Some(std::sync::Arc::new(SampleData::from_lanes(
                file.clone(),
                file.clone(),
                44_100.0,
            ))),
        );
    }
    let context = |block: usize| Context {
        sample_rate: 48_000.0,
        tempo_bpm: 128.0,
        ppq: 960,
        rolling: true,
        playhead_ticks: u64::try_from(block * FRAMES * 2).unwrap_or(0),
        seed: 3,
        ..Context::default()
    };
    let full: Vec<TimedNote> = (0..32_u8)
        .map(|n| TimedNote {
            frame: u32::from(n) * 3,
            message: NoteMessage::on(36 + n, 0.3 + f32::from(n) / 50.0),
        })
        .collect();
    let crowd: Vec<TimedNote> = (0..8_u8)
        .map(|n| TimedNote {
            frame: u32::from(n) * 9,
            message: NoteMessage::on(60 + n, 0.9),
        })
        .collect();
    let release: Vec<TimedNote> = (0..24_u8)
        .map(|n| TimedNote {
            frame: u32::from(n) * 5,
            message: NoteMessage::off_with(36 + n, f32::from(n) / 23.0),
        })
        .chain([TimedNote {
            frame: 200,
            message: NoteMessage::AllOff,
        }])
        .collect();
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut play = |device: &mut Box<dyn StockDevice>, block: usize, notes: &[TimedNote]| {
        let (head, rest) = lanes.split_at_mut(FRAMES);
        let mut frame = DeviceBlock {
            lanes: [head, rest],
            notes,
            context: context(block),
        };
        device.process(&mut frame);
    };
    play(&mut synth, 0, &full);
    for block in 1..4 {
        play(&mut synth, block, &[]);
    }
    let turns = [
        (id("osc1_loop_mode"), 3.0),
        (id("osc1_loop_mode"), 5.0),
        (id("osc1_slice_mode"), 3.0),
        (id("osc1_sample_speed"), -60.0),
        (id("osc1_tempo_lock"), 1.0),
        (id("osc2_grain_freeze"), 1.0),
        (id("osc2_grain_sync"), 6.0),
        (id("osc2_grain_window"), 8.0),
        (id("osc3_timbre_shift"), 7.0),
        (id("osc1_kind"), 3.0),
        (id("osc2_kind"), 2.0),
        (id("osc3_kind"), 1.0),
    ];
    let ((), counted) = armed(|| {
        play(&mut synth, 4, &crowd);
        for block in 5..12 {
            play(&mut synth, block, &[]);
        }
        for (at, (index, value)) in turns.iter().enumerate() {
            synth.set_param(*index, *value);
            play(&mut synth, 12 + at, &crowd);
        }
        play(&mut synth, 30, &release);
        for block in 31..40 {
            play(&mut synth, block, &[]);
        }
    });
    assert!(
        counted.is_clean(),
        "⛔ Wavelyne Wavetable's sample kinds allocated on the audio thread: {counted:?}"
    );
}

#[test]
fn the_limiter_allocates_nothing_on_its_own_paths() {
    // ⛔⛔ **TASK-624: `no_alloc` over Wavelyne Limiter's every path** — the ones the roster
    // sweeps, which build it at its defaults and move one control at a time, cannot reach in
    // turn: each of the eight algorithms (Dense's oversampled pre-clip among them), every
    // detector factor to 32×, the links, unity gain, the DC filter, the requantiser at every
    // depth with each dither and shaping, the meter run, paused and reset, the multiband mode
    // with its crossovers, gains, priorities, separation and solo, and an outside key — every
    // control turned ON THE AUDIO THREAD between blocks, as an automation lane turns it, and the
    // transport stopped and started for the meter's auto reset. ⚠ Warmed outside the window.
    // ⛔ TASK-679D: Crossover Phase is the one control kept off the audio thread (it builds or lets
    // go the linear split's bank; the graph builds the limiter fresh when it moves), so the whole
    // walk runs twice — on a limiter built in Minimum phase and on one built in Linear, each built
    // off the thread as the graph builds it.
    use wavelyne_dsp::device::{Block as DeviceBlock, Context, StockDevice, CHANNELS};
    use wavelyne_dsp::registry;

    const FRAMES: usize = 256;
    let spec = registry::find("limiter").expect("on the roster");
    let steps: &[(&str, f64)] = &[
        ("gain", 12.0),
        ("character", 1.0),
        ("character", 2.0),
        ("character", 3.0),
        ("oversample", 4.0),
        ("character", 4.0),
        ("character", 5.0),
        ("oversample", 5.0),
        ("character", 6.0),
        ("attack", 120.0),
        ("character", 7.0),
        ("transient_link", 20.0),
        ("release_link", 60.0),
        ("unity_gain", 1.0),
        ("dc_filter", 1.0),
        ("bit_depth", 5.0),
        ("noise_shaping", 1.0),
        ("noise_shaping", 2.0),
        ("noise_shaping", 3.0),
        ("dither", 2.0),
        ("bit_depth", 7.0),
        ("dither", 0.0),
        ("meter", 1.0),
        ("meter", 2.0),
        ("meter", 0.0),
        ("lookahead", 10.0),
        ("multiband", 1.0),
        ("crossover1", 300.0),
        ("crossover2", 250.0),
        ("crossover4", 16_000.0),
        ("band3_gain", 6.0),
        ("band2_priority", -12.0),
        ("priority_link", 1.0),
        ("separation", 0.0),
        ("separation", 100.0),
        ("band_solo", 3.0),
        ("band_solo", 0.0),
        ("oversample", 0.0),
        ("delta", 1.0),
        ("multiband", 0.0),
        ("character", 5.0),
    ];
    let phase = spec.index_of("crossover_phase").expect("a control");
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut key = vec![0.0_f64; FRAMES];
    let mut run = |device: &mut Box<dyn StockDevice>, block: usize, rolling: bool, keyed: bool| {
        for n in 0..FRAMES {
            #[allow(clippy::cast_precision_loss)]
            let t = (block * FRAMES + n) as f64 / 48_000.0;
            let x = 1.4f64.mul_add(
                (core::f64::consts::TAU * 110.0 * t).sin(),
                0.4 * (core::f64::consts::TAU * 7_000.0 * t).sin(),
            );
            lanes[n] = x;
            lanes[FRAMES + n] = (-0.8f64).mul_add(x, 0.1);
            key[n] = 2.0 * (core::f64::consts::TAU * 55.0 * t).sin();
        }
        let (head, rest) = lanes.split_at_mut(FRAMES);
        let mut frame = DeviceBlock {
            lanes: [head, rest],
            notes: &[],
            context: Context {
                sample_rate: 48_000.0,
                rolling,
                ..Context::default()
            },
        };
        if keyed {
            device.process_keyed(&mut frame, [&key[..], &key[..]]);
        } else {
            device.process(&mut frame);
        }
    };
    for (name, crossover_phase) in [("Minimum", 0.0), ("Linear", 1.0)] {
        let mut device: Box<dyn StockDevice> =
            registry::build_with("limiter", &[(phase, crossover_phase)], 48_000.0, FRAMES)
                .expect("it builds");
        assert!(
            !device.param_is_realtime(phase),
            "⛔ Crossover Phase builds memory and must be kept off the audio thread"
        );
        for block in 0..8 {
            run(&mut device, block, true, false);
        }
        let ((), counted) = armed(|| {
            for (at, (id, value)) in steps.iter().enumerate() {
                device.set_param(spec.index_of(id).expect("a control"), *value);
                for block in 0..4 {
                    // ⚠ Every fifth step stopped and started (the meter's auto reset), every
                    // third keyed by another track.
                    let rolling = !(at.is_multiple_of(5) && block == 0);
                    run(
                        &mut device,
                        8 + at * 4 + block,
                        rolling,
                        at.is_multiple_of(3),
                    );
                }
            }
        });
        assert!(
            counted.is_clean(),
            "⛔ Wavelyne Limiter ({name} phase) allocated on the audio thread with its controls \
             turned: {counted:?}"
        );
    }
}

#[test]
fn wavelyne_wavetable_spectral_allocates_nothing() {
    // ⛔⛔ **TASK-666's Verify: `no_alloc`** — the three oscillators all Spectral at sixteen copies:
    // a sample with hits in it (its transients met, each a run of phase resets), the patch's
    // image scanned back and forth, the table at its position; the band and every spectral
    // filter shape, a drawn and a table mask; both warp slots, every spectral warp in turn, two
    // of them listening to another oscillator (Vocode, Mask); the waveform warps on the output;
    // the scan tempo-locked; 32 voices and their steals. ⚠ The synth, its sample's analysis and
    // its image are built and warmed outside the window.
    use wavelyne_dsp::device::{
        Block as DeviceBlock, Context, NoteMessage, StockDevice, TimedNote,
    };
    use wavelyne_dsp::devices::wavetable::engine::params::kinds::spectral;
    use wavelyne_dsp::devices::wavetable::engine::state::{
        PatchState, Spectral, SpectralImage, IMAGE_ROWS, MASK_POINTS,
    };
    use wavelyne_dsp::registry;
    use wavelyne_dsp::sample::SampleData;

    const FRAMES: usize = 256;
    let spec = registry::find("wavetable").expect("on the roster");
    let id = |name: &str| spec.index_of(name).expect("a control");
    let mut values: Vec<(usize, f64)> = vec![
        (id("voices"), 32.0),
        (id("env1_release"), 200.0),
        (id("filter1_on"), 1.0),
    ];
    for (n, source, filter, warps) in [
        (1, spectral::SOURCE_SAMPLE, 9.0, [1.0, 16.0]),
        (2, spectral::SOURCE_IMAGE, 6.0, [4.0, 17.0]),
        (3, spectral::SOURCE_TABLE, 10.0, [6.0, 14.0]),
    ] {
        let field = |name: &str| id(&format!("osc{n}_{name}"));
        values.extend([
            (field("on"), 1.0),
            (field("kind"), 4.0),
            (field("table"), 5.0),
            (field("unison"), 16.0),
            (field("detune"), 40.0),
            (field("position_spread"), 30.0),
            (field("warp_spread"), 20.0),
            (field("warp1"), 28.0),
            (field("warp1_amount"), 40.0),
            (field("warp2"), 25.0),
            (field("warp2_amount"), 30.0),
            (field("warp2_source"), f64::from((n % 3) as u8)),
            (field("spectral_source"), source as f64),
            (field("spectral_sync"), 3.0),
            (field("spectral_loop"), 2.0),
            (field("spectral_low_cut"), 60.0),
            (field("spectral_high_cut"), 9_000.0),
            (field("spectral_filter"), filter),
            (field("spectral_warp1"), warps[0]),
            (field("spectral_warp1_amount"), 50.0),
            (field("spectral_warp2"), warps[1]),
            (field("spectral_warp2_amount"), 70.0),
        ]);
    }
    let mut synth: Box<dyn StockDevice> =
        registry::build_with("wavetable", &values, 48_000.0, FRAMES).expect("it builds");
    let image: Vec<u8> = (0..8 * IMAGE_ROWS)
        .map(|n| u8::try_from((n * 37) % 256).unwrap_or(0))
        .collect();
    let state = PatchState {
        spectral: Spectral {
            masks: [Some([200; MASK_POINTS]), None, Some([90; MASK_POINTS])],
            image: SpectralImage::new(8, image),
        },
        ..PatchState::default()
    };
    assert!(
        synth.load_state(&state.encode()),
        "the synth refused its patch"
    );
    // A held tone with a hit every quarter second: transients to meet.
    let sample: Vec<f32> = (0..48_000 * 2)
        .map(|n| {
            #[allow(clippy::cast_precision_loss)]
            let t = n as f32 / 48_000.0;
            let tone = 0.3 * (core::f32::consts::TAU * 220.0 * t).sin();
            let hit = if n % 12_000 < 24 { 0.8 } else { 0.0 };
            tone + hit
        })
        .collect();
    let slot = spec
        .samples
        .iter()
        .position(|slot| slot.id == "osc1_spectral")
        .expect("the spectral slot");
    synth.load_sample(
        slot,
        Some(std::sync::Arc::new(SampleData::from_lanes(
            sample.clone(),
            sample,
            48_000.0,
        ))),
    );
    let context = |block: usize| Context {
        sample_rate: 48_000.0,
        tempo_bpm: 128.0,
        ppq: 960,
        rolling: true,
        playhead_ticks: u64::try_from(block * FRAMES * 2).unwrap_or(0),
        seed: 9,
        ..Context::default()
    };
    let full: Vec<TimedNote> = (0..32_u8)
        .map(|n| TimedNote {
            frame: u32::from(n) * 3,
            message: NoteMessage::on(36 + n, 0.8),
        })
        .collect();
    let crowd: Vec<TimedNote> = (0..8_u8)
        .map(|n| TimedNote {
            frame: u32::from(n) * 7,
            message: NoteMessage::on(70 + n, 0.9),
        })
        .collect();
    let mut lanes = vec![0.0_f64; FRAMES * 2];
    let mut play = |device: &mut Box<dyn StockDevice>, block: usize, notes: &[TimedNote]| {
        let (head, rest) = lanes.split_at_mut(FRAMES);
        let mut frame = DeviceBlock {
            lanes: [head, rest],
            notes,
            context: context(block),
        };
        device.process(&mut frame);
    };
    play(&mut synth, 0, &full);
    for block in 1..4 {
        play(&mut synth, block, &[]);
    }
    let ((), counted) = armed(|| {
        play(&mut synth, 4, &crowd);
        // Every spectral warp in turn in each slot, every filter shape, every source.
        for warp in 0..spectral::WARPS.len() {
            let value = warp as f64;
            synth.set_param(id("osc1_spectral_warp1"), value);
            synth.set_param(id("osc2_spectral_warp2"), value);
            synth.set_param(
                id("osc3_spectral_filter"),
                (warp % spectral::FILTERS.len()) as f64,
            );
            synth.set_param(
                id("osc3_spectral_source"),
                (warp % spectral::SOURCES.len()) as f64,
            );
            play(&mut synth, 5 + warp, &[]);
        }
        play(&mut synth, 30, &crowd);
        for block in 31..40 {
            play(&mut synth, block, &[]);
        }
    });
    assert!(
        counted.is_clean(),
        "⛔ Wavelyne Wavetable's spectral oscillators allocated on the audio thread: {counted:?}"
    );
}

#[test]
fn the_tape_and_the_clipper_allocate_nothing_on_their_own_paths() {
    // ⛔⛔ **TASK-641: `no_alloc` over Wavelyne Tape's and Wavelyne Clipper's every new path**
    // — the ones a roster sweep at the defaults cannot reach. The Tape: the calibration, auto gain,
    // the treble saturation, the circuits at no headroom, each path, the record and playback
    // curves, pre-emphasis, modulation noise, auto mute off, the wobble's rates, crosstalk, the
    // gap, both azimuths, a track per side, the varispeed, the soft clip, every compander type in
    // and out, the echo in each mode (free and synced, filtered, alone, offset) and the Stop and
    // back. The Clipper: Swell over its family, with its room and in three bands at every factor,
    // Slam with its squash, grit, release, high cut and link, the rounded knee and delta — every
    // control turned ON THE AUDIO THREAD between blocks. ⚠ Each device warmed outside the window.
    use wavelyne_dsp::device::{Block as DeviceBlock, Context, StockDevice, CHANNELS};
    use wavelyne_dsp::registry;

    const FRAMES: usize = 256;
    let context = Context {
        sample_rate: 48_000.0,
        tempo_bpm: 120.0,
        rolling: true,
        ..Context::default()
    };
    let tape_steps: &[(&str, f64)] = &[
        ("calibration", 700.0),
        ("auto_gain", 1.0),
        ("saturation", 80.0),
        ("headroom", 0.0),
        ("path", 1.0),
        ("path", 2.0),
        ("path", 0.0),
        ("record_eq", 3.0),
        ("playback_eq", 2.0),
        ("pre_emphasis", 60.0),
        ("modulation_noise", -60.0),
        ("auto_mute", 0.0),
        ("wow_rate", 300.0),
        ("flutter_rate", 50.0),
        ("crosstalk", -30.0),
        ("gap_width", 4.5),
        ("left_azimuth", 2.0),
        ("right_azimuth", -2.0),
        ("stereo_tracks", 1.0),
        ("varispeed", -75.0),
        ("formulation", 3.0),
        ("soft_clip", 1.0),
        ("encoder", 1.0),
        ("encoder", 2.0),
        ("encoder", 3.0),
        ("encoder", 4.0),
        ("encoder", 5.0),
        ("decoder", 3.0),
        ("decoder", 0.0),
        ("compander_mix", 50.0),
        ("echo", 1.0),
        ("echo", 2.0),
        ("echo_time", 5.0),
        ("echo_sync", 3.0),
        ("echo", 3.0),
        ("echo_feedback", 100.0),
        ("echo_low_cut", 500.0),
        ("echo_high_cut", 2_000.0),
        ("echo_routing", 1.0),
        ("echo_offset", 20.0),
        ("transport", 1.0),
        ("stop_time", 100.0),
        ("transport", 0.0),
        ("input", 18.0),
        ("hiss", -50.0),
    ];
    let clipper_steps: &[(&str, f64)] = &[
        ("mode", 1.0),
        ("curve", -50.0),
        ("internal_headroom", 1.0),
        ("bands", 1.0),
        ("oversample", 3.0),
        ("oversample", 0.0),
        ("curve", 50.0),
        ("bands", 0.0),
        ("mode", 2.0),
        ("squash", 100.0),
        ("grit", 100.0),
        ("release", 1.0),
        ("high_cut", 2_000.0),
        ("channel_link", 0.0),
        ("knee", 2.0),
        ("knee_width", 6.0),
        ("knee", 0.0),
        ("mode", 0.0),
        ("delta", 1.0),
    ];
    for (type_id, steps) in [("tape", tape_steps), ("clipper", clipper_steps)] {
        let spec = registry::find(type_id).expect("on the roster");
        let mut device: Box<dyn StockDevice> =
            registry::build_with(type_id, &[], 48_000.0, FRAMES).expect("it builds");
        let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
        let mut phase = 0.0_f64;
        let mut run = |device: &mut Box<dyn StockDevice>, block: usize| {
            for n in 0..FRAMES {
                #[allow(clippy::cast_precision_loss)]
                let t = (block * FRAMES + n) as f64 / 48_000.0;
                phase += (220.0 + 40.0 * (core::f64::consts::TAU * t).sin()) / 48_000.0;
                let x = 0.5 * (core::f64::consts::TAU * phase).sin();
                lanes[n] = x;
                lanes[FRAMES + n] = 0.7 * x;
            }
            let (head, rest) = lanes.split_at_mut(FRAMES);
            let mut frame = DeviceBlock {
                lanes: [head, rest],
                notes: &[],
                context,
            };
            device.process(&mut frame);
        };
        for block in 0..8 {
            run(&mut device, block);
        }
        let ((), counted) = armed(|| {
            for (at, (id, value)) in steps.iter().enumerate() {
                device.set_param(spec.index_of(id).expect("a control"), *value);
                for block in 0..4 {
                    run(&mut device, 8 + at * 4 + block);
                }
            }
        });
        assert!(
            counted.is_clean(),
            "⛔ {type_id} allocated on the audio thread with its controls turned: {counted:?}"
        );
    }
}

/// ⛔⛔ **THE GATES AND THE TRANSIENT SHAPER, EVERY NEW PATH, ALLOCATE NOTHING** — TASK-627,
/// TASK-630.
///
/// ▶ The roster sweep above moves one control at a time with no key and no notes sounding; these
/// paths need more at once: `Wavelyne Gate` oversampled with its look-ahead, keyed, mid/side,
/// cross-linked and opened by another track's note, in every style; `Wavelyne Smart Gate` keyed
/// in every style with its mix part-way; `Wavelyne Transient Shaper` over one to four bands in
/// every shape and guard, and spectral at every window and update rate, unlinked in mid/side. ⚠
/// Each setting gets a warm-up block outside the window (a newly chosen oversampler or window
/// starts there), then two blocks keyed and two plain inside it.
#[test]
fn the_gates_and_the_transient_shaper_allocate_nothing_in_any_mode() {
    use wavelyne_dsp::device::{Block as Lanes, Context, PitchSet, StockDevice, CHANNELS};
    use wavelyne_dsp::registry;

    const FRAMES: usize = 480;
    let mut chord = PitchSet::new();
    chord.insert(60);
    let sounding = [PitchSet::new(), PitchSet::new(), chord];
    let context = Context {
        sample_rate: 48_000.0,
        rolling: true,
        sounding: &sounding,
        ..Context::default()
    };
    let signal: Vec<f64> = (0..FRAMES)
        .map(|n| {
            let t = n as f64 / 48_000.0;
            let burst = if n % 160 < 8 { 0.6 } else { 0.0 };
            0.2f64.mul_add((std::f64::consts::TAU * 330.0 * t).sin(), burst)
        })
        .collect();
    let key: Vec<f64> = signal.iter().map(|s| s * 0.5).collect();
    let other: Vec<f64> = signal.iter().map(|s| -s * 0.7).collect();
    // ⚠ The lanes are made here, outside the window, and refilled by copying: a `clone` inside
    // it would be the test's own allocation counted against the device.
    let mut left = vec![0.0_f64; FRAMES];
    let mut right = vec![0.0_f64; FRAMES];
    let mut run = |device: &mut Box<dyn StockDevice>, keyed: bool| {
        left.copy_from_slice(&signal);
        right.copy_from_slice(&other);
        let mut block = Lanes {
            lanes: [&mut left[..], &mut right[..]],
            notes: &[],
            context,
        };
        if keyed {
            let lanes: [&[f64]; CHANNELS] = [&key, &key];
            device.process_keyed(&mut block, lanes);
        } else {
            device.process(&mut block);
        }
    };
    let index = |type_id: &str, id: &str| -> usize {
        registry::find(type_id)
            .and_then(|spec| spec.index_of(id))
            .unwrap_or_else(|| panic!("{type_id} has no {id}"))
    };
    // Each device, the settings it is driven through, in turn.
    type Setting = Vec<(&'static str, f64)>;
    let mut cases: Vec<(&str, Setting)> = Vec::new();
    for style in 0..6 {
        for oversampling in 0..3 {
            cases.push((
                "gate",
                vec![
                    ("style", f64::from(style)),
                    ("oversampling", f64::from(oversampling)),
                    ("lookahead", 10.0),
                    ("trigger", 1.0),
                    ("channel_mode", 1.0),
                    ("stereo_link", -60.0),
                    ("note_trigger", 2.0),
                    ("dry_level", -6.0),
                    ("sidechain_slope", 2.0),
                ],
            ));
        }
    }
    cases.push(("gate", vec![("listen", 1.0), ("oversampling", 2.0)]));
    for style in 0..4 {
        cases.push((
            "smart_gate",
            vec![
                ("style", f64::from(style)),
                ("trigger", 1.0),
                ("mix", 40.0),
                ("sidechain_slope", 1.0),
            ],
        ));
    }
    for bands in 1..=4 {
        for shape in 0..4 {
            cases.push((
                "transient_shaper",
                vec![
                    ("bands", f64::from(bands)),
                    ("attack", 9.0),
                    ("sustain", -6.0),
                    ("attack_shape", f64::from(shape)),
                    ("sustain_shape", f64::from(shape)),
                    ("guard_mode", f64::from(shape % 3)),
                    ("auto_pad", 1.0),
                    ("channel_mode", f64::from(shape % 2)),
                    ("stereo_link", 30.0),
                    ("delta", f64::from(u8::from(shape == 3))),
                ],
            ));
        }
    }
    for window in 0..3 {
        for rate in 0..3 {
            cases.push((
                "transient_shaper",
                vec![
                    ("mode", 1.0),
                    ("attack", -9.0),
                    ("window_size", f64::from(window)),
                    ("update_rate", f64::from(rate)),
                    ("channel_mode", 1.0),
                    ("stereo_link", 0.0),
                    ("stereo_lean", 40.0),
                    ("precision", 20.0),
                    ("guard_mode", 2.0),
                ],
            ));
        }
    }
    let mut dirty = Vec::new();
    for (type_id, setting) in &cases {
        let Some(mut device) = registry::build(type_id, 48_000.0, FRAMES) else {
            panic!("{type_id} did not build");
        };
        for (id, value) in setting {
            device.set_param(index(type_id, id), *value);
        }
        run(&mut device, true);
        let ((), counted) = armed(|| {
            for keyed in [true, false, true, false] {
                run(&mut device, keyed);
            }
        });
        if !counted.is_clean() {
            dirty.push(format!("{type_id} at {setting:?}: {counted:?}"));
        }
    }
    assert!(
        dirty.is_empty(),
        "⛔ on the audio thread:\n  {}",
        dirty.join("\n  ")
    );
    // ⚠ The presence half: every case was driven.
    assert!(cases.len() >= 40, "only {} cases", cases.len());
}

#[test]
fn the_modulation_effects_and_the_filter_allocate_nothing_on_their_own_paths() {
    // ⛔⛔ **TASK-644/645: `no_alloc` over Wavelyne Chorus's, Flanger's, Phaser's and Filter's
    // new paths** — the ones the roster sweeps, which build each at its defaults, cannot reach:
    // the chorus's doubler (every style, its voices' long delays and syncs, its feedback), its
    // ensemble buttons and diffuse modes; the flanger's nine modes; the phaser's styles, editor,
    // drive and every modulation source; the filter's four filters in every routing and split,
    // its styles, shapes and slopes, every modulation source, MIDI notes and wheels inside the
    // block, and its side chain. Every control turned ON THE AUDIO THREAD between blocks, as an
    // automation lane turns it. ⚠ Each device warmed outside the window.
    use wavelyne_dsp::device::{
        Block as DeviceBlock, Context, Expression, NoteMessage, StockDevice, TimedNote, CHANNELS,
    };
    use wavelyne_dsp::registry;

    const FRAMES: usize = 256;
    let context = Context {
        sample_rate: 48_000.0,
        rolling: true,
        ..Context::default()
    };
    let notes = [
        TimedNote {
            frame: 10,
            message: NoteMessage::on(60, 0.9),
        },
        TimedNote {
            frame: 40,
            message: NoteMessage::Channel(Expression::Modulation { amount: 0.6 }),
        },
        TimedNote {
            frame: 90,
            message: NoteMessage::Channel(Expression::Controller {
                controller: 1,
                value: 99,
            }),
        },
        TimedNote {
            frame: 200,
            message: NoteMessage::Off {
                note: 60,
                velocity: 0.5,
            },
        },
    ];
    let chorus: &[(&str, f64)] = &[
        ("mode", 1.0),
        ("doubler_style", 1.0),
        ("detune", 30.0),
        ("drift", 200.0),
        ("low_keep", 300.0),
        ("up_delay", 1_500.0),
        ("down_sync", 3.0),
        ("feedback", 80.0),
        ("voice_balance", -40.0),
        ("tone", 3_000.0),
        ("doubler_style", 2.0),
        ("mode", 2.0),
        ("ensemble_4", 1.0),
        ("ensemble_2", 1.0),
        ("mode", 3.0),
        ("mode", 4.0),
        ("mode", 0.0),
    ];
    let flanger: &[(&str, f64)] = &[
        ("mode", 1.0),
        ("direction", 1.0),
        ("mode", 2.0),
        ("mode", 3.0),
        ("mode", 4.0),
        ("mode", 5.0),
        ("pre_delay", 200.0),
        ("mode", 6.0),
        ("seed", 7.0),
        ("mode", 7.0),
        ("mode", 8.0),
        ("feedback", -90.0),
    ];
    let phaser: &[(&str, f64)] = &[
        ("style", 17.0),
        ("style", 36.0),
        ("style", 45.0),
        ("style", 69.0),
        ("peaks", 3.0),
        ("resonance_offset", 60.0),
        ("notch_colour", 2.0),
        ("intensity", 2.0),
        ("circuit_polarity", 2.0),
        ("resonance_polarity", 2.0),
        ("character", 7.0),
        ("input_drive", 18.0),
        ("output_drive", 12.0),
        ("mod_depth", 4.0),
        ("mod_source", 1.0),
        ("mod_source", 2.0),
        ("mod_source", 3.0),
        ("mod_source", 4.0),
        ("trigger_source", 2.0),
        ("mod_source", 5.0),
        ("mod_source", 6.0),
        ("mod_source", 7.0),
        ("midi_source", 5.0),
        ("mod_source", 8.0),
        ("lfo_range", 1.0),
        ("mod_phase", 1.0),
        ("frequency_offset", 1.0),
        ("resonance_mod", 50.0),
        ("offset_mod", 50.0),
        ("style", 0.0),
    ];
    let filter: &[(&str, f64)] = &[
        ("filter_count", 3.0),
        ("routing", 1.0),
        ("routing", 2.0),
        ("routing", 3.0),
        ("channel_split", 1.0),
        ("channel_split", 2.0),
        ("filter1_style", 4.0),
        ("filter1_shape", 2.0),
        ("filter1_slope", 3.0),
        ("filter1_character", 7.0),
        ("filter2_style", 7.0),
        ("filter2_shape", 7.0),
        ("filter3_slope", 0.0),
        ("filter3_style", 10.0),
        ("filter4_delay", 30.0),
        ("filter4_pan", -60.0),
        ("filter2_character", 5.0),
        ("mod_source", 1.0),
        ("mod_source", 2.0),
        ("key_source", 1.0),
        ("mod_source", 3.0),
        ("mod_source", 4.0),
        ("mod_source", 5.0),
        ("trigger_source", 1.0),
        ("mod_source", 6.0),
        ("mod_source", 7.0),
        ("midi_source", 4.0),
        ("mod_source", 8.0),
        ("level_mod", 6.0),
        ("resonance_mod", 40.0),
        ("lfo_range", 1.0),
        ("input", 12.0),
        ("output", -6.0),
    ];
    for (type_id, steps) in [
        ("chorus", chorus),
        ("flanger", flanger),
        ("phaser", phaser),
        ("filter", filter),
    ] {
        let spec = registry::find(type_id).expect("on the roster");
        let mut device: Box<dyn StockDevice> =
            registry::build_with(type_id, &[], 48_000.0, FRAMES).expect("it builds");
        // ⚠ What the controls cannot hold, handed over off the audio thread.
        let _ = device.load_state(
            br#"{"pattern":[true,false,true,true],"steps":[{"value":0.5},{"value":-1.0,"random":true}],"drawn":[{"x":0.0,"y":-1.0},{"x":0.5,"y":1.0,"law":"exponential"}]}"#,
        );
        let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
        let key = vec![0.3_f64; FRAMES];
        let mut run = |device: &mut Box<dyn StockDevice>, block: usize| {
            for n in 0..FRAMES {
                #[allow(clippy::cast_precision_loss)]
                let t = (block * FRAMES + n) as f64 / 48_000.0;
                let x = 0.4 * (core::f64::consts::TAU * 220.0 * t).sin();
                lanes[n] = x;
                lanes[FRAMES + n] = 0.7 * x;
            }
            let (head, rest) = lanes.split_at_mut(FRAMES);
            let mut frame = DeviceBlock {
                lanes: [head, rest],
                notes: &notes,
                context: Context {
                    playhead_ticks: (block * FRAMES) as u64,
                    ..context
                },
            };
            if block.is_multiple_of(2) {
                device.process(&mut frame);
            } else {
                device.process_keyed(&mut frame, [&key[..], &key[..]]);
            }
        };
        for block in 0..8 {
            run(&mut device, block);
        }
        let ((), counted) = armed(|| {
            for (at, (id, value)) in steps.iter().enumerate() {
                device.set_param(spec.index_of(id).expect("a control"), *value);
                for block in 0..3 {
                    run(&mut device, 8 + at * 3 + block);
                }
            }
        });
        assert!(
            counted.is_clean(),
            "⛔ {type_id} allocated on the audio thread with its controls turned: {counted:?}"
        );
    }
}

#[test]
fn wavelyne_voice_changer_allocates_nothing_on_its_own_paths() {
    // ⛔⛔ **TASK-650's Verify: `no_alloc` over Wavelyne Voice Changer's every path** — a sung
    // vowel through each mode (Shift, Snap to Scale, Monotone), the formants moved up and down and
    // linked, every root and a scale or two, the drive, the mix, the output, and the low-latency
    // mode switched on and off (a ring reset and a new delay, never a new ring) — every control
    // turned ON THE AUDIO THREAD between blocks, as an automation lane turns it, with keys struck,
    // let go, bent and all let go inside the blocks. ⚠ Built and warmed outside the window.
    use wavelyne_dsp::device::{
        Block as DeviceBlock, Context, Expression, NoteMessage, StockDevice, TimedNote, CHANNELS,
        READINGS,
    };
    use wavelyne_dsp::registry;

    const FRAMES: usize = 256;
    let spec = registry::find("voice_changer").expect("on the roster");
    let id = |name: &str| spec.index_of(name).expect("a control");
    let mut device: Box<dyn StockDevice> =
        registry::build_with("voice_changer", &[], 48_000.0, FRAMES).expect("it builds");
    let context = Context {
        sample_rate: 48_000.0,
        rolling: true,
        ..Context::default()
    };
    let keys: Vec<TimedNote> = [
        (0, NoteMessage::on(64, 0.8)),
        (40, NoteMessage::on(67, 0.8)),
        (
            90,
            NoteMessage::Channel(Expression::Bend {
                semitones: 1.0,
                position: 0.5,
            }),
        ),
        (150, NoteMessage::off(67)),
        (200, NoteMessage::on(60, 0.0)),
    ]
    .into_iter()
    .map(|(frame, message)| TimedNote { frame, message })
    .collect();
    let all_off = [TimedNote {
        frame: 10,
        message: NoteMessage::AllOff,
    }];
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut phase = 0.0_f64;
    let mut readings = [0.0_f32; READINGS];
    let mut run = |device: &mut Box<dyn StockDevice>, notes: &[TimedNote]| {
        for n in 0..FRAMES {
            phase = (phase + 196.0 / 48_000.0).fract();
            let x: f64 = (1..=12)
                .map(|k| {
                    let k = f64::from(k);
                    (core::f64::consts::TAU * k * phase).sin() / k
                })
                .sum();
            lanes[n] = 0.1 * x;
            lanes[FRAMES + n] = 0.1 * x;
        }
        let (head, rest) = lanes.split_at_mut(FRAMES);
        let mut frame = DeviceBlock {
            lanes: [head, rest],
            notes,
            context,
        };
        device.process(&mut frame);
        device.readings(&mut readings);
    };
    for _ in 0..16 {
        run(&mut device, &[]);
    }
    let steps: &[(&str, f64)] = &[
        ("pitch", 7.0),
        ("formant", 5.0),
        ("formant_link", 1.0),
        ("mode", 1.0),
        ("root", 9.0),
        ("scale", 6.0),
        ("pitch", -12.0),
        ("drive", 100.0),
        ("mix", 40.0),
        ("output", -6.0),
        ("mode", 2.0),
        ("formant", -12.0),
        ("low_latency", 1.0),
        ("mode", 0.0),
        ("pitch", 24.0),
        ("low_latency", 0.0),
        ("formant_link", 0.0),
        ("drive", 0.0),
        ("pitch", 0.0),
        ("formant", 0.0),
    ];
    let ((), counted) = armed(|| {
        for (at, (name, value)) in steps.iter().enumerate() {
            device.set_param(id(name), *value);
            for block in 0..6 {
                let notes: &[TimedNote] = match (at % 3, block) {
                    (0, 1) => &keys,
                    (1, 4) => &all_off,
                    _ => &[],
                };
                run(&mut device, notes);
            }
        }
        device.reset();
        run(&mut device, &keys);
    });
    assert!(
        counted.is_clean(),
        "⛔ Wavelyne Voice Changer allocated on the audio thread with its controls turned: {counted:?}"
    );
}

#[test]
fn the_flagship_reverbs_allocate_nothing_on_their_own_paths() {
    // ⛔⛔ **TASK-643: `no_alloc` over Wavelyne Reverb's, Plate's and Room's every path**
    // — the ones the roster sweep, which moves one control at a time from the
    // defaults, cannot reach: each of the twenty-two modes through each colour era, the
    // early field drifting, the shaped tail, the decay-rate EQ and the post EQ's every
    // shape, the dynamics, the sweep, the echoes, freeze and the dry delay; the plate's
    // every type, the damper, infinite, twin sheets, the auto-decay and the noise; the
    // room's every chamber, its loudspeaker and microphones, the tape echo running away
    // and the filters — every control turned ON THE AUDIO THREAD between blocks, as an
    // automation lane turns it. ⚠ Each device warmed outside the window.
    use wavelyne_dsp::device::{Block as DeviceBlock, Context, StockDevice, CHANNELS};
    use wavelyne_dsp::registry;

    const FRAMES: usize = 256;
    let context = Context {
        sample_rate: 48_000.0,
        tempo_bpm: 96.0,
        rolling: true,
        seed: 11,
        ..Context::default()
    };
    // ⚠ Every band of both EQs: the decay bands each shape in turn, the post
    // bands each shape, the steepest slope, every placement.
    let band_ids: Vec<(String, f64)> = (1..=6_usize)
        .flat_map(|band| {
            #[allow(clippy::cast_precision_loss)]
            let at = |n: usize| (n % 6) as f64;
            [
                (format!("decay_eq{band}_shape"), at(band - 1) % 4.0 + 1.0),
                (format!("band{band}_shape"), at(band - 1) + 1.0),
                (format!("band{band}_slope"), 6.0),
                (format!("band{band}_placement"), at(band - 1) % 5.0),
            ]
        })
        .collect();
    let mut reverb_steps: Vec<(&str, f64)> = Vec::new();
    for mode in 0..22_u8 {
        reverb_steps.push(("mode", f64::from(mode)));
        reverb_steps.push(("era", f64::from(mode % 3)));
    }
    reverb_steps.extend_from_slice(&[
        ("mode", 7.0),
        ("early_level", 12.0),
        ("early_feedback", 90.0),
        ("early_pattern", 9.0),
        ("mode", 14.0),
        ("tail_shape", -100.0),
        ("break_time", 40.0),
        ("mode", 0.0),
        ("decay_mode", 1.0),
        ("attack", 2_000.0),
        ("late_diffusion", 0.0),
        ("character", 100.0),
        ("thickness", 100.0),
        ("brightness", -100.0),
        ("distance", 100.0),
        ("cross_feed", 100.0),
        ("duck", 24.0),
        ("compression", 100.0),
        ("de_ess", 100.0),
        ("auto_gate", 1.0),
        ("gate_sync", 5.0),
        ("predelay_sync", 7.0),
        ("input_echoes", 7.0),
        ("echo_route", 1.0),
        ("output_echoes", 100.0),
        ("output_chorus", 100.0),
        ("drive", 24.0),
        ("analog", 1.0),
        ("bit_depth", 8.0),
        ("input_motion", 100.0),
        ("sweep", 1.0),
        ("sweep", 2.0),
        ("sweep_sync", 7.0),
        ("early_tone", -80.0),
        ("pan", -100.0),
        ("balance", 1.0),
        ("dry_delay", 160.0),
        ("bypass", 1.0),
        ("bypass", 0.0),
        ("freeze", 1.0),
        ("freeze", 0.0),
    ]);
    for (id, value) in &band_ids {
        reverb_steps.push((id.as_str(), *value));
    }
    reverb_steps.push(("auto_gain", 1.0));
    let mut plate_steps: Vec<(&str, f64)> = Vec::new();
    for plate in 0..15_u8 {
        plate_steps.push(("plate", f64::from(plate)));
    }
    plate_steps.extend_from_slice(&[
        ("damper", 6.0),
        ("decay", 40.0),
        ("infinite", 1.0),
        ("infinite", 0.0),
        ("preamp", 1.0),
        ("preamp", 2.0),
        ("preamp", 3.0),
        ("input", 18.0),
        ("drive", 100.0),
        ("noise", -40.0),
        ("bass_cut", 3.0),
        ("treble", 12.0),
        ("low_cut_slope", 0.0),
        ("high_cut_slope", 2.0),
        ("warble", 100.0),
        ("inputs", 1.0),
        ("inputs", 2.0),
        ("cross_feed", 100.0),
        ("balance", -1.0),
        ("mix_law", 1.0),
        ("decay_ducking", 1.0),
        ("threshold", -60.0),
        ("post_eq", 1.0),
        ("band1_gain", 12.0),
        ("band3_gain", -12.0),
        ("chorus", 100.0),
        ("chorus_position", 0.0),
        ("chorus_position", 1.0),
    ]);
    let room_steps: &[(&str, f64)] = &[
        ("chamber", 1.0),
        ("speaker", 1.0),
        ("speaker_facing", 1.0),
        ("mic_position", 2.0),
        ("mics", 1.0),
        ("chamber", 2.0),
        ("chamber", 3.0),
        ("decay_scale", 150.0),
        ("echo", 1.0),
        ("echo_feedback", 120.0),
        ("loop_drive", 24.0),
        ("loop_high_cut", 3_500.0),
        ("loop_low_cut", 6_400.0),
        ("loop_bell", 6.0),
        ("amp_mod", 100.0),
        ("pitch_mod", 100.0),
        ("sync", 10.0),
        ("echo_offset", 50.0),
        ("room_eq", 1.0),
        ("bell", 10.0),
        ("bell_frequency", 2.0),
        ("echo_blend", 50.0),
        ("input", 18.0),
        ("output", -24.0),
        ("chamber", 0.0),
    ];
    for (type_id, steps) in [
        ("reverb", reverb_steps.as_slice()),
        ("plate", plate_steps.as_slice()),
        ("room", room_steps),
    ] {
        let spec = registry::find(type_id).expect("on the roster");
        let mut device: Box<dyn StockDevice> =
            registry::build_with(type_id, &[], 48_000.0, FRAMES).expect("it builds");
        let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
        let mut phase = 0.0_f64;
        let mut run = |device: &mut Box<dyn StockDevice>, block: usize| {
            for n in 0..FRAMES {
                #[allow(clippy::cast_precision_loss)]
                let t = (block * FRAMES + n) as f64 / 48_000.0;
                phase += (220.0 + 40.0 * (core::f64::consts::TAU * 0.5 * t).sin()) / 48_000.0;
                let x = 0.5 * (core::f64::consts::TAU * phase).sin();
                lanes[n] = x;
                lanes[FRAMES + n] = -0.7 * x;
            }
            let (head, rest) = lanes.split_at_mut(FRAMES);
            let mut frame = DeviceBlock {
                lanes: [head, rest],
                notes: &[],
                context,
            };
            device.process(&mut frame);
        };
        for block in 0..8 {
            run(&mut device, block);
        }
        let ((), counted) = armed(|| {
            for (at, (id, value)) in steps.iter().enumerate() {
                device.set_param(spec.index_of(id).expect("a control"), *value);
                for block in 0..3 {
                    run(&mut device, 8 + at * 3 + block);
                }
            }
        });
        assert!(
            counted.is_clean(),
            "⛔ {type_id} allocated on the audio thread with its controls turned: {counted:?}"
        );
    }
}

#[test]
fn wavelyne_echo_reverb_allocates_nothing_on_its_own_paths() {
    // ⛔⛔ **TASK-651's Verify: `no_alloc` over Wavelyne Echo Reverb's every path** — the ones
    // the roster sweeps, which build it at its defaults, cannot reach: all twenty-two modes
    // switched on the audio thread (each switch fades, empties the network and rewires it), the
    // Delay synced and dotted at a tempo that moves, Warp and Density gliding, Feedback at
    // 100 %, Freeze and Input Mute held and let go, every shimmer way at ±24, Swell, Resonance,
    // Colour, the pre-delay's echoes back through the space, Mono Input and a swapped Width —
    // every control turned BETWEEN blocks, as an automation lane turns it. ⚠ Warmed outside the
    // window, under a signal loud enough to work the limiter in the loop.
    use wavelyne_dsp::device::{Block as DeviceBlock, Context, StockDevice, CHANNELS};
    use wavelyne_dsp::registry;

    const FRAMES: usize = 256;
    let spec = registry::find("echo_reverb").expect("on the roster");
    let at = |id: &str| spec.index_of(id).expect("a control");
    let heavy = [
        (at("feedback"), 100.0),
        (at("density"), 100.0),
        (at("mod_depth"), 80.0),
        (at("mod_rate"), 4.0),
        (at("shimmer_mode"), 4.0),
        (at("shimmer"), 70.0),
        (at("shimmer_pitch"), 24.0),
        (at("swell"), 50.0),
        (at("resonance"), 80.0),
        (at("colour"), 2.0),
        (at("predelay"), 300.0),
        (at("predelay_feedback"), 70.0),
        (at("echo_path"), 1.0),
        (at("space_level"), 70.0),
        (at("mix"), 100.0),
    ];
    let mut device: Box<dyn StockDevice> =
        registry::build_with("echo_reverb", &heavy, 48_000.0, FRAMES).expect("it builds");
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut phase = 0.0_f64;
    let mut run = |device: &mut Box<dyn StockDevice>, block: usize| {
        for n in 0..FRAMES {
            phase += 330.0 / 48_000.0;
            let x = 0.9 * (core::f64::consts::TAU * phase).sin();
            lanes[n] = if (block / 8).is_multiple_of(2) {
                x
            } else {
                0.0
            };
            lanes[FRAMES + n] = -0.7 * x;
        }
        #[allow(clippy::cast_precision_loss)]
        let tempo = 90.0 + (block % 7) as f64 * 10.0;
        let context = Context {
            sample_rate: 48_000.0,
            tempo_bpm: tempo,
            rolling: true,
            ..Context::default()
        };
        let (head, rest) = lanes.split_at_mut(FRAMES);
        let mut frame = DeviceBlock {
            lanes: [head, rest],
            notes: &[],
            context,
        };
        device.process(&mut frame);
    };
    for block in 0..64 {
        run(&mut device, block);
    }
    let steps: Vec<(&str, f64)> = vec![
        ("sync", 3.0),
        ("dotted", 1.0),
        ("warp", 100.0),
        ("density", 0.0),
        ("freeze", 1.0),
        ("freeze", 0.0),
        ("input_mute", 1.0),
        ("input_mute", 0.0),
        ("shimmer_mode", 1.0),
        ("shimmer_pitch", -24.0),
        ("shimmer_mode", 2.0),
        ("shimmer_mode", 3.0),
        ("shimmer_mode", 0.0),
        ("echo_path", 0.0),
        ("mono_input", 1.0),
        ("width", -100.0),
        ("low_cut", 800.0),
        ("high_cut", 900.0),
        ("colour", 3.0),
        ("swell", 100.0),
        ("predelay_sync", 2.0),
        ("delay", 2_000.0),
        ("sync", 0.0),
    ];
    let ((), counted) = armed(|| {
        let mut block = 64;
        for (id, value) in &steps {
            device.set_param(at(id), *value);
            for _ in 0..4 {
                run(&mut device, block);
                block += 1;
            }
        }
        for mode in 0..22_u32 {
            device.set_param(at("mode"), f64::from(mode));
            for _ in 0..4 {
                run(&mut device, block);
                block += 1;
            }
        }
    });
    assert!(
        counted.is_clean(),
        "⛔ Wavelyne Echo Reverb allocated on the audio thread with its controls turned: {counted:?}"
    );
}

#[test]
fn wavelyne_shaper_allocates_nothing_on_any_of_its_paths() {
    // ⛔⛔ **TASK-649's Verify: `no_alloc` over every one of Wavelyne Shaper's paths** — all eleven
    // shapers on, in three bands, a drawn curve and a bank slot loaded, the side-chain keying the
    // detector and the followers, MIDI notes restarting curves and loading and letting go of bank
    // slots, transients restarting the time shaper through its click guard, a block longer than
    // its piece, and, between blocks, every kind's choices turned as an automation lane turns
    // them (the drive's curves, the filter's types and slopes, the noises, the comb's engines, the
    // pitch grains, the time ranges and the slow-downs, the duck shapes). ⚠ Built, loaded and
    // warmed outside the window.
    use wavelyne_dsp::device::{
        Block as DeviceBlock, Context, NoteMessage, StockDevice, TimedNote, CHANNELS,
    };
    use wavelyne_dsp::devices::shaper::controls::KIND_IDS;
    use wavelyne_dsp::devices::shaper::state::{encode, BankSlot, ShaperState};
    use wavelyne_dsp::devices::shaper::{controls::kind, shapes};
    use wavelyne_dsp::registry;

    const FRAMES: usize = 1_500;
    let spec = registry::find("shaper").expect("on the roster");
    let id = |name: &str| spec.index_of(name).expect("a control");
    let mut values: Vec<(usize, f64)> = Vec::new();
    for kind_id in KIND_IDS {
        values.push((id(&format!("{kind_id}_on")), 1.0));
        values.push((id(&format!("{kind_id}_bands")), 1.0));
        values.push((id(&format!("{kind_id}_follow")), 60.0));
    }
    values.extend([
        (id("time_trigger"), 2.0),
        (id("volume_trigger"), 1.0),
        (id("bank"), 2.0),
        (id("bank_sync"), 1.0),
        (id("detector_source"), 1.0),
        (id("follow_source"), 1.0),
        (id("pan_random"), 50.0),
        (id("pan_delay_mix"), 50.0),
        (id("crush_dither"), 40.0),
        (id("crush_jitter"), 40.0),
        (id("crush_anti_alias"), 1.0),
        (id("crush_darken"), 50.0),
        (id("drive_bias"), 20.0),
        (id("drive_expand"), 30.0),
        (id("drive_tone"), 40.0),
        (id("filter_character"), 1.0),
        (id("time_quality"), 1.0),
        (id("swing"), 30.0),
        (id("velocity_width"), 50.0),
        // ⚠ The register rows' paths (TASK-649): the divider, the followers' shape, hold and push
        // on the rate, the volume's glide, the slow-down's fade, a noise per band, the reverb's
        // dry and a bank change's restart.
        (id("trigger_divide"), 2.0),
        (id("follow_threshold"), -40.0),
        (id("follow_offset"), 10.0),
        (id("follow_range"), 1.0),
        (id("follow_rate"), 1.0),
        (id("follow_hold"), 30.0),
        (id("volume_attack"), 20.0),
        (id("volume_release"), 50.0),
        (id("volume_tension"), -50.0),
        (id("half_time_fade"), 3.0),
        (id("noise_mid_type"), 30.0),
        (id("noise_high_type"), 55.0),
        (id("reverb_dry"), 70.0),
        (id("bank_restart"), 1.0),
        (id("comb_spread"), 12.0),
    ]);
    let mut device: Box<dyn StockDevice> =
        registry::build_with("shaper", &values, 48_000.0, FRAMES).expect("it builds");
    let mut state = ShaperState::default();
    state.curves[kind::TIME][0][1] = Some(shapes::stutter(8));
    state.bank[1] = Some(BankSlot {
        kind: kind::FILTER,
        lane: 0,
        band: None,
        curve: shapes::square(),
    });
    assert!(device.load_state(&encode(&state)));
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut key = vec![0.0_f64; FRAMES];
    let context = Context {
        sample_rate: 48_000.0,
        rolling: true,
        ..Context::default()
    };
    let mut run = |device: &mut Box<dyn StockDevice>, block: usize, notes: &[TimedNote]| {
        for n in 0..FRAMES {
            #[allow(clippy::cast_precision_loss)]
            let t = (block * FRAMES + n) as f64 / 48_000.0;
            let x = 0.4 * (core::f64::consts::TAU * 110.0 * t).sin()
                + if n % 700 == 0 { 0.5 } else { 0.0 };
            lanes[n] = x;
            lanes[FRAMES + n] = 0.8 * x;
            key[n] = if n % 900 < 40 { 0.9 } else { 0.0 };
        }
        let (head, rest) = lanes.split_at_mut(FRAMES);
        let mut frame = DeviceBlock {
            lanes: [head, rest],
            notes,
            context,
        };
        device.process_keyed(&mut frame, [key.as_slice(), key.as_slice()]);
    };
    let strike = [
        TimedNote {
            frame: 10,
            message: NoteMessage::on(62, 0.9),
        },
        TimedNote {
            frame: 600,
            message: NoteMessage::off(62),
        },
        TimedNote {
            frame: 900,
            message: NoteMessage::on(60, 0.4),
        },
    ];
    for block in 0..8 {
        run(&mut device, block, &strike);
    }
    let turns: Vec<(usize, f64)> = vec![
        (id("drive_curve"), 6.0),
        (id("drive_curve"), 10.0),
        (id("filter_type"), 4.0),
        (id("filter_slope"), 0.0),
        (id("filter_slope"), 2.0),
        (id("noise_type"), 13.0),
        (id("noise_type"), 8.0),
        (id("noise_type"), 19.0),
        (id("noise_type"), 25.0),
        (id("comb_mode"), 4.0),
        (id("pitch_grain"), 2.0),
        (id("time_range"), 6.0),
        (id("half_time"), 2.0),
        (id("volume_duck"), 7.0),
        (id("pan_law"), 4.0),
        (id("volume_band_slope"), 0.0),
        (id("reverb_clear"), 1.0),
        (id("bank"), 1.0),
        (id("bank"), 3.0),
        (id("half_time"), 0.0),
        (id("trigger_steps"), 2.0),
        (id("follow_response"), 1.0),
        (id("noise_type"), 40.0),
        (id("noise_type"), 59.0),
        (id("listen"), 1.0),
        (id("listen"), 2.0),
        (id("listen"), 0.0),
    ];
    let ((), counted) = armed(|| {
        for (at, (index, value)) in turns.iter().enumerate() {
            device.set_param(*index, *value);
            run(&mut device, 8 + at, &strike);
            run(&mut device, 9 + at, &[]);
        }
    });
    assert!(
        counted.is_clean(),
        "⛔ Wavelyne Shaper allocated on the audio thread: {counted:?}"
    );
}

/// ⛔ `Wavelyne Stutter`'s bank as its own data blob (`STS1`): pattern 1 with every lane on all
/// sixteen steps in blocks of four, the lanes in their own order, neutral mixers, one lock.
fn stutter_bank() -> Vec<u8> {
    let mut out = b"STS1".to_vec();
    for pattern in 0..12 {
        out.extend_from_slice(&0_u32.to_le_bytes());
        for _ in 0..19 {
            let (on, start): (u32, u32) = if pattern == 0 {
                (0xFFFF, 0x1111)
            } else {
                (0, 0)
            };
            out.extend_from_slice(&on.to_le_bytes());
            out.extend_from_slice(&start.to_le_bytes());
        }
    }
    out.extend((0_u8..19).collect::<Vec<u8>>());
    // ⛔ TASK-654's seams: every lane's mixer as the face can set it — each filter, a pan, a level
    // up to double, and each timing (even, triplet, dotted, free).
    for lane in 0_u8..19 {
        out.push(lane % 5);
        let pan = f32::from(lane % 3) - 1.0;
        let volume = f32::from(lane % 3) * 0.5 + 0.5;
        for value in [1_000.0_f32, 0.707, 1.0, pan, volume] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.push(lane % 4);
    }
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&[0, 18, 0, 0, 6]);
    for value in [0.5_f32, 0.5, 2.0] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out
}

/// ⛔ `Wavelyne Lo-Fi`'s own data blob (`LFS1`) as its face writes it (TASK-654's seams): the
/// five movable modules in another order (Crush, Drift, Grit, Ambience, Loss) and three locked.
fn lo_fi_order() -> Vec<u8> {
    let mut out = b"LFS1".to_vec();
    out.extend_from_slice(&[2, 0, 1, 3, 4]);
    out.push(0b10_0101);
    out
}

/// ⛔ `Wavelyne Pitch Delay`'s morph and shapes as its own data blob (`PDS1`): one corner moving
/// the feedback and the pitch, and a drawn shape moving the mix.
fn pitch_delay_morph() -> Vec<u8> {
    let mut out = b"PDS1".to_vec();
    for corner in 0..4 {
        if corner == 3 {
            out.push(2);
            out.push(8);
            out.extend_from_slice(&80.0_f64.to_le_bytes());
            out.push(4);
            out.extend_from_slice(&7.0_f64.to_le_bytes());
        } else {
            out.push(0);
        }
    }
    for shape in 0..2 {
        if shape == 0 {
            out.push(2);
            for value in [0.0_f32, 0.0, 0.0, 0.5, 1.0, 0.0] {
                out.extend_from_slice(&value.to_le_bytes());
            }
            out.push(1);
            out.push(11);
            out.extend_from_slice(&0.5_f32.to_le_bytes());
        } else {
            out.push(0);
            out.push(0);
        }
    }
    out
}

#[test]
fn m13_pitch_delay_lo_fi_and_stutter_allocate_nothing_on_their_own_paths() {
    // ⛔⛔ **TASK-646, TASK-647, TASK-652: `no_alloc` over every new path** — Wavelyne Pitch
    // Delay's splice and grains, its stereo offsets, routings, gate/duck, morph and drawn shapes,
    // and each effect slot's hosted device switched on; Wavelyne Lo-Fi's six modules, every
    // noise bed and ambience, the codec, the echo with every module in its loop, pitched and
    // reversed, the varispeed and the record stop, and a re-seed; Wavelyne Stutter's nineteen
    // lanes playing their blocks, the triggers, a Steps change re-solving its table, and a
    // re-seed — every control turned ON THE AUDIO THREAD between blocks. ⚠ Each warmed first.
    use wavelyne_dsp::device::{Block as DeviceBlock, Context, StockDevice, CHANNELS};
    use wavelyne_dsp::registry;

    const FRAMES: usize = 256;
    let context = Context {
        sample_rate: 48_000.0,
        rolling: true,
        ..Context::default()
    };
    let pitch_steps: &[(&str, f64)] = &[
        ("engine", 1.0),
        ("splice", 120.0),
        ("pitch", 7.0),
        ("reverse", 50.0),
        ("pitch_offset", 600.0),
        ("splice_offset", 30.0),
        ("delay_offset", 30.0),
        ("feedback_mode", 1.0),
        ("feedback_mode", 2.0),
        ("splice_sync", 3.0),
        ("gate_duck", -80.0),
        ("gate_target", 2.0),
        ("low_cut", 300.0),
        ("effect1", 1.0),
        ("effect1", 2.0),
        ("effect1", 3.0),
        ("effect1", 4.0),
        ("effect2", 5.0),
        ("effect2", 6.0),
        ("effect2", 7.0),
        ("compressor", 80.0),
        ("morph_x", 70.0),
        ("morph_y", 40.0),
        ("lfo1_sync", 3.0),
        ("shape_humanise", 50.0),
        ("engine", 0.0),
        ("scale", 3.0),
        ("pitch_spray", 12.0),
        ("grain_count", 4.0),
        ("grain_offset", 40.0),
        ("grain_shape", 10.0),
        ("grain_shape", 90.0),
        ("stretch", 3.0),
        ("density_spray", 50.0),
        ("size_spray", 50.0),
        ("size_lock", 1.0),
        ("offset_lock", 1.0),
        ("grain_mix", 60.0),
        ("retrigger", 3.0),
        ("octave", 1.0),
        ("seed", 42.0),
    ];
    let mut lo_fi_steps: Vec<(&str, f64)> = Vec::new();
    for bed in 1..8 {
        lo_fi_steps.push(("noise_bed", f64::from(bed)));
    }
    lo_fi_steps.extend_from_slice(&[
        ("noise_follow", 60.0),
        ("noise_duck", 60.0),
        ("noise_routing", 1.0),
        ("scratches", 60.0),
        ("hum", -40.0),
        ("motor_rumble", -40.0),
        ("surface_movement", 50.0),
        ("drift_range", 2.0),
        ("drift_stereo", 50.0),
        ("drift_mix", 50.0),
        ("drift_sync", 2.0),
        ("drift_shape", 50.0),
        ("drift_warp", 50.0),
        ("drift_spread", 50.0),
        ("drift_movement", 50.0),
        ("grit_drive", 18.0),
        ("overload", 50.0),
        ("grit_low", 300.0),
        ("grit_type", 2.0),
        ("grit_movement", 50.0),
        ("sample_rate", 6_000.0),
        ("bits", 8.0),
        ("crush_smooth", 40.0),
        ("crush_low", 200.0),
        ("cut_out", 40.0),
        ("crush_drive", 6.0),
        ("crush_movement", 50.0),
        ("ambience", 1.0),
        ("ambience_type", 20.0),
        ("tail_stretch", 60.0),
        ("ambience_duck", 50.0),
        ("ambience_movement", 50.0),
        ("wander", 50.0),
        ("level_flutter", 50.0),
        ("loss_stereo", 1.0),
        ("codec", 70.0),
        ("loss_movement", 50.0),
        ("low_cut", 80.0),
        ("high_cut", 9_000.0),
        ("cut_slope", 1.0),
        ("tone", 50.0),
        ("tone_voicing", 2.0),
        ("era", 3.0),
        ("glue", 50.0),
        ("soft_clip", 1.0),
        ("width", 150.0),
        ("level_match", 1.0),
        ("echo_mix", 50.0),
        ("echo_loop", 31.0),
        ("echo_pitch", 12.0),
        ("echo_reverse", 1.0),
        ("varispeed", 1.0),
        ("record_stop", 1.0),
        ("record_stop", 0.0),
        ("amount", 60.0),
        ("seed", 7.0),
    ]);
    let stutter_steps: &[(&str, f64)] = &[
        ("density", 60.0),
        ("swing", 40.0),
        ("repeat_pattern", 6.0),
        ("repeat_end", 3.0),
        ("repeat_capture", 1.0),
        ("repeat_capture", 2.0),
        ("repeat_size", 0.0),
        ("reverse_mode", 1.0),
        ("stop_order", 2.0),
        ("stretch_window", 4.0),
        ("scratch_curve", 3.0),
        ("scratch_curve", 4.0),
        ("scratch_position", 60.0),
        ("pitch_glide", 50.0),
        ("shuffle_chance", 80.0),
        ("ring_follow", 50.0),
        ("crush_rate_mode", 3.0),
        ("distortion_mode", 2.0),
        ("vowel_blend", 50.0),
        ("mod_mode", 1.0),
        ("tuned_chord", 7.0),
        ("spectral_lines", 32.0),
        ("level_limiter", 2.0),
        ("mix_law", 1.0),
        ("pan", 30.0),
        ("steps", 8.0),
        ("trigger", 3.0),
        ("pattern_slot", 0.0),
        ("seed", 3.0),
    ];
    let states = [
        ("pitch_delay", Some(pitch_delay_morph()), pitch_steps),
        ("lo_fi", Some(lo_fi_order()), lo_fi_steps.as_slice()),
        ("stutter", Some(stutter_bank()), stutter_steps),
    ];
    for (type_id, state, steps) in states {
        let spec = registry::find(type_id).expect("on the roster");
        let mut device: Box<dyn StockDevice> =
            registry::build_with(type_id, &[], 48_000.0, FRAMES).expect("it builds");
        if let Some(state) = state {
            assert!(device.load_state(&state), "{type_id} refused its own data");
        }
        let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
        let mut phase = 0.0_f64;
        let mut run = |device: &mut Box<dyn StockDevice>, block: usize| {
            for n in 0..FRAMES {
                #[allow(clippy::cast_precision_loss)]
                let t = (block * FRAMES + n) as f64 / 48_000.0;
                phase += (220.0 + 40.0 * (core::f64::consts::TAU * t).sin()) / 48_000.0;
                let x = 0.4 * (core::f64::consts::TAU * phase).sin();
                lanes[n] = x;
                lanes[FRAMES + n] = 0.7 * x;
            }
            let (head, rest) = lanes.split_at_mut(FRAMES);
            let mut frame = DeviceBlock {
                lanes: [head, rest],
                notes: &[],
                context,
            };
            device.process(&mut frame);
        };
        for block in 0..16 {
            run(&mut device, block);
        }
        let ((), counted) = armed(|| {
            for (at, (id, value)) in steps.iter().enumerate() {
                device.set_param(spec.index_of(id).expect("a control"), *value);
                for block in 0..4 {
                    run(&mut device, 16 + at * 4 + block);
                }
            }
        });
        assert!(
            counted.is_clean(),
            "⛔ {type_id} allocated on the audio thread with its controls turned: {counted:?}"
        );
    }
}

#[test]
fn the_program_eq_the_channel_strip_and_the_utility_allocate_nothing_on_any_path() {
    // ⛔⛔ **M12's TASK-628, TASK-629 and TASK-633: every new path at once.** The roster sweep
    // moves one control at a time from the defaults, so a Channel Strip with its console, both
    // dynamics, the dynamic bands, the saturation, the EQ in the key and the external key all
    // running together — or a Program EQ with every section, a colour and the variation — is
    // a combination it never reaches. Each is built, set, warmed (a redesign after a move runs
    // on the first block) and then measured over a plain block and a keyed one; then a control
    // is moved while armed, so the redesign itself is under the counter too.
    use wavelyne_dsp::device::{Block as DeviceBlock, Context, StockDevice, CHANNELS};
    use wavelyne_dsp::registry;

    const BLOCK: usize = 512;
    let index = |type_id: &str, id: &str| -> usize {
        registry::find(type_id)
            .and_then(|spec| spec.index_of(id))
            .unwrap_or_else(|| panic!("{type_id} has no control {id}"))
    };
    let mut cases: Vec<(&str, Vec<(&str, f64)>)> = Vec::new();
    // The Program EQ: every section, then each colour driven, the EQ out, the variation.
    let every_section = vec![
        ("low_boost", 8.0),
        ("low_cut", 6.0),
        ("high_boost", 5.0),
        ("high_cut", 4.0),
        ("low_peak", 4.0),
        ("dip", 5.0),
        ("high_peak", 3.0),
        ("tone_low", 6.0),
        ("tone_mid", -4.0),
        ("tone_high", 5.0),
        ("tone_low_phase", 1.0),
        ("tone_steps", 1.0),
        ("air", 6.0),
        ("tilt", 3.0),
        ("tilt_mode", 1.0),
        ("high_pass", 40.0),
        ("high_pass_slope", 1.0),
        ("low_pass", 12_000.0),
        ("low_pass_slope", 1.0),
        ("boost_saturation", 1.0),
        ("auto_gain", 1.0),
        ("variation", 1.0),
        ("seed", 42.0),
        ("hum", 2.0),
        ("mid_side", 1.0),
        ("drive", 12.0),
    ];
    for stage in 0..10 {
        let mut controls = every_section.clone();
        controls.push(("stage", f64::from(stage)));
        controls.push(("tone_curve", f64::from(stage % 6)));
        cases.push(("program_eq", controls));
    }
    cases.push((
        "program_eq",
        vec![("eq_in", 0.0), ("stage", 9.0), ("hum", 1.0)],
    ));
    // The Channel Strip: each family, each compressor character, each console, every section.
    for family in 0..8 {
        let controls = vec![
            ("eq_family", f64::from(family)),
            ("low_gain", 6.0),
            ("low_mid_gain", -5.0),
            ("high_mid_gain", 4.0),
            ("high_gain", 3.0),
            ("graphic_250", 4.0),
            ("graphic_4k", -3.0),
            ("low_shape", f64::from(family % 3)),
            ("high_shape", f64::from((family + 1) % 3)),
            ("split_q", 1.0),
            ("low_mid_range", 1.0),
            ("high_mid_range", 1.0),
            ("eq_channels", f64::from(family % 3)),
            ("hp_slope", f64::from(family % 4)),
            ("low_pass", 9_000.0),
            ("lp_slope", f64::from((family + 2) % 4)),
            ("low_resonance", f64::from(family % 3)),
            ("section_order", f64::from(family * 17)),
            ("eq_to_key", f64::from(family % 3)),
            ("comp_on", 1.0),
            ("comp_character", f64::from(family % 6)),
            ("comp_threshold", -30.0),
            ("comp_attack_mode", f64::from(family % 3)),
            ("comp_release_mode", f64::from((family + 1) % 3)),
            ("comp_key_hp", 120.0),
            ("comp_key_shelf", 6.0),
            ("comp_key_bell", -6.0),
            ("comp_mix", 60.0),
            ("gate_on", 1.0),
            ("gate_mode", f64::from(family % 2)),
            ("gate_threshold", -20.0),
            ("gate_invert", f64::from((family / 2) % 2)),
            ("gate_key_hp", 200.0),
            ("gate_key_lp", 8_000.0),
            ("dyn_stereo", f64::from(family % 3)),
            ("external_key", f64::from(family % 2)),
            ("key_listen", f64::from(family % 3)),
            ("dyn1_on", 1.0),
            ("dyn1_shape", f64::from(family % 4)),
            ("dyn1_threshold", -40.0),
            ("dyn2_on", 1.0),
            ("dyn2_shape", f64::from((family + 2) % 4)),
            ("dyn2_threshold", -40.0),
            ("sat_character", f64::from(family % 4)),
            ("sat_amount", 60.0),
            ("console", f64::from(family % 5)),
            ("console_stage", f64::from(family % 2)),
            ("drive", 9.0),
            ("mic_input", 1.0),
            ("preamp_gain", 20.0),
            ("console_channel", f64::from(family + 3)),
            ("matched_pair", f64::from(family % 2)),
            ("input_trim", 3.0),
            ("polarity", 1.0),
            ("monitor", f64::from(family % 6)),
        ];
        cases.push(("channel_strip", controls));
    }
    // The Utility: Spread in both styles, Asymmetry, Image Rotation, the matrix both ways.
    for (style, matrix) in [(0.0, 1.0), (1.0, 2.0)] {
        cases.push((
            "utility",
            vec![
                ("spread", 80.0),
                ("spread_style", style),
                ("asymmetry", -60.0),
                ("image_rotation", 20.0),
                ("ms_matrix", matrix),
                ("width", 150.0),
                ("mono_below", 150.0),
                ("rotate", 45.0),
                ("dc_filter", 1.0),
                ("mid_trim", 2.0),
                ("mid_pan", 0.4),
                ("side_pan", -0.3),
            ],
        ));
    }

    let context = Context {
        sample_rate: 48_000.0,
        tempo_bpm: 120.0,
        rolling: true,
        ..Context::default()
    };
    let signal = |n: usize, hz: f64| -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let at = (n % BLOCK) as f64 / 48_000.0;
        0.5 * (core::f64::consts::TAU * hz * at).sin()
    };
    let key: Vec<f64> = (0..BLOCK).map(|n| signal(n, 90.0)).collect();
    // ⚠ The lanes are reserved here, outside every armed window, and only refilled inside.
    let mut lanes = vec![0.0_f64; BLOCK * CHANNELS];
    let run = |device: &mut dyn StockDevice, lanes: &mut [f64], keyed: bool| {
        for (n, sample) in lanes.iter_mut().enumerate() {
            *sample = signal(n, 220.0);
        }
        let (head, rest) = lanes.split_at_mut(BLOCK);
        let mut block = DeviceBlock {
            lanes: [head, rest],
            notes: &[],
            context,
        };
        if keyed {
            device.process_keyed(&mut block, [key.as_slice(), key.as_slice()]);
        } else {
            device.process(&mut block);
        }
    };
    let mut checked = 0_usize;
    let mut dirty: Vec<String> = Vec::new();
    for (type_id, controls) in &cases {
        let mut device = registry::build(type_id, 48_000.0, BLOCK).expect("built");
        for (id, value) in controls {
            device.set_param(index(type_id, id), *value);
        }
        device.reset();
        run(device.as_mut(), &mut lanes, false);
        run(device.as_mut(), &mut lanes, true);
        let moved = index(type_id, controls[0].0);
        let ((), counted) = armed(|| {
            run(device.as_mut(), &mut lanes, false);
            run(device.as_mut(), &mut lanes, true);
            // ⚠ A control moved while armed: the redesign on the next block is measured.
            device.set_param(moved, controls[0].1 * 0.5);
            run(device.as_mut(), &mut lanes, true);
        });
        checked += 1;
        if !counted.is_clean() {
            dirty.push(format!("{type_id} {controls:?}: {counted:?}"));
        }
    }
    assert!(
        dirty.is_empty(),
        "⛔ on the audio thread:\n  {}",
        dirty.join("\n  ")
    );
    assert!(checked >= 21, "only {checked} combinations were measured");
}

/// ⛔⛔ **M12's TASK-629: the engine names every device it builds** — the one door hands a chain
/// device its project `DeviceId` (`StockDevice::set_identity`), so two `Wavelyne Channel
/// Strip`s at their Auto with the console on are two console channels (two tracks never match
/// exactly), and the same id built again in a new session is the same channel (every run).
#[test]
fn the_engine_hands_each_device_its_identity() {
    use wavelyne_audio::mixer::{ChainSlot, ChannelKind, Mixer, StockSlot};
    use wavelyne_dsp::device::identity_seed;

    let spec = wavelyne_dsp::registry::find("channel_strip").expect("in the roster");
    let mut params = spec.defaults();
    let console = spec
        .params
        .iter()
        .position(|param| param.id == "console")
        .expect("a console control");
    params[console] = 1.0;
    let render = |key: [u8; 16]| -> Vec<f32> {
        let strip: ChainSlot = StockSlot {
            type_id: "channel_strip".to_owned(),
            params: params.clone(),
            state: Vec::new(),
            samples: Vec::new(),
            key: Some(key),
        }
        .into();
        let mut mixer = Mixer::new();
        mixer.set_sample_rate(48_000.0);
        let vox = mixer.add(ChannelKind::Track, "Vox");
        match mixer.get_mut(vox) {
            Some(channel) => {
                channel.input = Some(0);
                channel.monitor = true;
                channel.chain = vec![strip];
            }
            None => panic!("the channel that was just added is not there"),
        }
        let (scheduler, mut audio): (_, AudioSide<RenderPlan>) = schedule::channel();
        match mixer.to_graph(128, &mut NoVoices) {
            Ok(plan) => scheduler.publish(Box::new(plan)),
            Err(error) => panic!("the plan did not build: {error:?}"),
        }
        audio.take_pending();
        let meters = Meters::new(4);
        #[allow(clippy::cast_precision_loss)]
        let input: Vec<f32> = (0..128).map(|i| (i as f32 * 0.07).sin() * 0.3).collect();
        let mut output = vec![0.0_f32; 128 * 2];
        let mut heard = Vec::new();
        for _ in 0..40 {
            audio.render(
                &input,
                1,
                &mut output,
                2,
                128,
                &meters,
                &wavelyne_audio::taps::Taps::none(),
            );
            heard.extend_from_slice(&output);
        }
        heard
    };
    let channel_of = |key: [u8; 16]| identity_seed(key) % 96;
    let a = [0x21_u8; 16];
    let b = (0..=255_u8)
        .map(|k| {
            let mut b = a;
            b[5] = k;
            b
        })
        .find(|b| channel_of(*b) != channel_of(a))
        .expect("another channel");
    let first = render(a);
    assert!(
        first.iter().any(|s| s.abs() > 1e-3),
        "nothing was heard, so this proves nothing"
    );
    assert_eq!(first, render(a), "one device built twice is two channels");
    assert_ne!(first, render(b), "two devices are one channel");
}

/// ⛔⛔ **TASK-641: `no_alloc` over every path Wavelyne Saturator, Wavelyne Drive and Wavelyne
/// Tube Saturator grew** — the roster's sweep builds each at its defaults with no key, no notes
/// and no file, and reaches none of them. Here: the Saturator's six bands in both crossover
/// phases at every oversampling factor, every special style, the four-corner blend, the loop
/// ringing and endless, the dynamics both ways, mid/side, the convolution stage on the
/// producer's own file and three generated impulses in either order, the post filter singing,
/// the air, the level match and the limiter, and the modulation — LFOs free and synced with
/// random steps, an envelope and the MIDI sources moved by notes in the block, a follower on the
/// key, a macro, a slot moving a slot; the Drive's seven circuits, the boost, the bump, the
/// steep high cut and the auto gain; the Tube Saturator's two stages, both inputs, the hiss and
/// the tone stack — every control switched ON THE AUDIO THREAD between blocks. ⚠ The file and
/// the device's own data are loaded and the devices warmed outside the window: `load_sample` and
/// `load_state` allocate by contract, off the thread.
#[test]
fn the_saturators_allocate_nothing_on_any_path() {
    use wavelyne_dsp::device::{
        Block as DeviceBlock, Context, Expression, NoteMessage, StockDevice, TimedNote, CHANNELS,
    };
    use wavelyne_dsp::registry;
    use wavelyne_dsp::sample::SampleData;

    const FRAMES: usize = 256;
    let context = Context {
        sample_rate: 48_000.0,
        rolling: true,
        ..Context::default()
    };
    let notes = [
        TimedNote {
            frame: 17,
            message: NoteMessage::on(60, 0.9),
        },
        TimedNote {
            frame: 90,
            message: NoteMessage::Channel(Expression::Controller {
                controller: 74,
                value: 100,
            }),
        },
        TimedNote {
            frame: 140,
            message: NoteMessage::Channel(Expression::Bend {
                semitones: 2.0,
                position: 0.5,
            }),
        },
        TimedNote {
            frame: 200,
            message: NoteMessage::off(60),
        },
    ];
    let saturator: &[(&str, f64)] = &[
        ("bands", 6.0),
        ("band2_style", 23.0),
        ("band3_style", 24.0),
        ("band4_style", 28.0),
        ("band5_style", 31.0),
        ("band6_style", 34.0),
        ("band1_style", 26.0),
        ("band2_feedback", 80.0),
        ("band2_feedback_freq", 900.0),
        ("endless", 1.0),
        ("band3_dynamics", 70.0),
        ("band4_dynamics", -70.0),
        ("band1_blend_x", 40.0),
        ("band1_blend_y", 60.0),
        ("band5_tilt", 6.0),
        ("band6_bass", 6.0),
        ("band6_presence", -4.0),
        ("band2_drive_balance", 50.0),
        ("channels", 1.0),
        ("crossover_mode", 1.0),
        ("slope", 3.0),
        ("oversample", 0.0),
        ("oversample", 4.0),
        ("crossover_mode", 0.0),
        ("slope", 0.0),
        ("oversample", 2.0),
        ("convolution", 1.0),
        ("convolution_x", 70.0),
        ("convolution_y", 30.0),
        ("convolution_width", 160.0),
        ("order", 1.0),
        ("filter_on", 1.0),
        ("filter_resonance", 100.0),
        ("filter_drive", 18.0),
        ("air", 1.0),
        ("air_body", 60.0),
        ("air_link", 1.0),
        ("auto_gain", 1.0),
        ("limiter", 1.0),
        ("lfo1_rate", 5.0),
        ("mod1_source", 1.0),
        ("mod1_target", 26.0),
        ("mod1_amount", 40.0),
        ("lfo2_sync", 9.0),
        ("lfo2_mode", 1.0),
        ("mod2_source", 2.0),
        ("mod2_target", 10.0),
        ("mod2_amount", -30.0),
        ("env1_trigger", 8.0),
        ("mod3_source", 5.0),
        ("mod3_target", 8.0),
        ("mod3_amount", 20.0),
        ("follower1_source", 1.0),
        ("follower1_mode", 1.0),
        ("mod4_source", 7.0),
        ("mod4_target", 21.0),
        ("mod4_amount", 50.0),
        ("midi1_kind", 4.0),
        ("midi1_controller", 74.0),
        ("mod5_source", 9.0),
        ("mod5_target", 19.0),
        ("mod5_amount", 60.0),
        ("midi2_kind", 1.0),
        ("macro1", 80.0),
        ("macro1_polarity", 1.0),
        ("mod6_source", 11.0),
        ("mod6_target", 128.0),
        ("mod6_amount", -50.0),
        ("oversample", 3.0),
        ("bands", 2.0),
    ];
    let drive: &[(&str, f64)] = &[
        ("circuit", 1.0),
        ("boost", 1.0),
        ("circuit", 2.0),
        ("low_bump", 1.0),
        ("circuit", 3.0),
        ("high_cut", 4_000.0),
        ("steep", 1.0),
        ("circuit", 4.0),
        ("auto_gain", 1.0),
        ("circuit", 5.0),
        ("oversample", 2.0),
        ("circuit", 6.0),
        ("tilt", -6.0),
        ("oversample", 0.0),
        ("circuit", 0.0),
        ("bias", 0.4),
    ];
    let tube: &[(&str, f64)] = &[
        ("stages", 0.0),
        ("stages", 1.0),
        ("second_stage", 18.0),
        ("input_type", 1.0),
        ("circuit_noise", 1.0),
        ("bass", 8.0),
        ("treble", -6.0),
        ("bass", -8.0),
        ("oversample", 2.0),
        ("oversample", 0.0),
        ("bias", 0.5),
    ];
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut key = [vec![0.0_f64; FRAMES], vec![0.0_f64; FRAMES]];
    let mut phase = 0.0_f64;
    let mut run = |device: &mut Box<dyn StockDevice>, block: usize| {
        for n in 0..FRAMES {
            #[allow(clippy::cast_precision_loss)]
            let t = (block * FRAMES + n) as f64 / 48_000.0;
            phase += 220.0 / 48_000.0;
            let tone = 0.4 * (core::f64::consts::TAU * phase).sin();
            let fizz = 0.05 * (core::f64::consts::TAU * 6_100.0 * t).sin();
            lanes[n] = tone + fizz;
            lanes[FRAMES + n] = 0.6 * tone - fizz;
            key[0][n] = 0.3 * (core::f64::consts::TAU * 3.0 * t).sin().abs();
            key[1][n] = key[0][n];
        }
        let (head, rest) = lanes.split_at_mut(FRAMES);
        let here: &[TimedNote] = if block.is_multiple_of(3) { &notes } else { &[] };
        let mut frame = DeviceBlock {
            lanes: [head, rest],
            notes: here,
            context,
        };
        if block.is_multiple_of(2) {
            device.process_keyed(&mut frame, [key[0].as_slice(), key[1].as_slice()]);
        } else {
            device.process(&mut frame);
        }
    };
    for (type_id, steps) in [
        ("saturator", saturator),
        ("drive", drive),
        ("tube_saturator", tube),
    ] {
        let spec = registry::find(type_id).expect("on the roster");
        let mut device: Box<dyn StockDevice> =
            registry::build_with(type_id, &[], 48_000.0, FRAMES).expect("it builds");
        if type_id == "saturator" {
            // ⚠ The device's own data written out by hand — the magic, the version, four LFOs
            // of sixteen steps (every third one random) and the four impulse corners: the
            // producer's file and three generated ones.
            let mut state = b"OSAT".to_vec();
            state.push(1);
            for _ in 0..4 {
                for step in 0_u8..16 {
                    let value = f32::from(step) / 8.0 - 1.0;
                    state.extend_from_slice(&value.to_le_bytes());
                    state.push(u8::from(step % 3 == 0));
                }
            }
            state.extend_from_slice(&[254, 3, 7, 10]);
            let file = std::sync::Arc::new(SampleData::from_lanes(
                (0..4_800).map(|n| 0.9_f32.powi(n)).collect(),
                (0..4_800).map(|n| 0.8_f32.powi(n)).collect(),
                48_000.0,
            ));
            device.load_sample(0, Some(file));
            assert!(device.load_state(&state), "the state was refused");
        }
        for block in 0..30 {
            run(&mut device, block);
        }
        let ((), counted) = armed(|| {
            for (at, (id, value)) in steps.iter().enumerate() {
                device.set_param(spec.index_of(id).expect("a control"), *value);
                for block in 0..12 {
                    run(&mut device, 30 + at * 12 + block);
                }
            }
            device.reset();
            for block in 0..12 {
                run(&mut device, 2_000 + block);
            }
        });
        assert!(
            counted.is_clean(),
            "⛔ {type_id} allocated on the audio thread with its controls turned: {counted:?}"
        );
    }
}

#[test]
fn the_echoes_allocate_nothing_on_their_own_paths() {
    // ⛔⛔ **TASK-642: `no_alloc` over Wavelyne Tape Echo's and Wavelyne Delay's every path** —
    // the ones the roster sweeps, which build each at its defaults and play no notes, cannot
    // reach: the Tape Echo's five modes, a rhythm of sixteen taps, every one of its forty-five
    // styles (the tape engine, the bucket brigade, the shifters, the phaser), its time changes,
    // multiplier, freeze and wobble targets, and its MIDI control with notes in the block; the
    // Delay's sixty-four taps and chop shapes, all six filters in every type and style, the pitch
    // in and after the loop, every routing and channel mode, and the modulation matrix with an
    // LFO on the time and a note's envelope on the input — every control turned ON THE AUDIO
    // THREAD between blocks, as an automation lane turns it. ⚠ Each device warmed outside the
    // window.
    use wavelyne_dsp::device::{
        Block as DeviceBlock, Context, NoteMessage, StockDevice, TimedNote, CHANNELS,
    };
    use wavelyne_dsp::registry;

    const FRAMES: usize = 256;
    let context = Context {
        sample_rate: 48_000.0,
        tempo_bpm: 117.0,
        rolling: true,
        ..Context::default()
    };
    let notes = [
        TimedNote {
            frame: 16,
            message: NoteMessage::on(24, 0.9),
        },
        TimedNote {
            frame: 64,
            message: NoteMessage::on(37, 0.9),
        },
        TimedNote {
            frame: 128,
            message: NoteMessage::on(60, 0.9),
        },
        TimedNote {
            frame: 200,
            message: NoteMessage::off(60),
        },
    ];
    let mut spool_steps: Vec<(&str, f64)> = vec![
        ("time", 40.0),
        ("feedback", 110.0),
        ("mode", 1.0),
        ("mode", 2.0),
        ("mode", 4.0),
        ("mode", 3.0),
        ("repeats", 16.0),
        ("grid", 3.0),
        ("pattern_length", 8.0),
        ("tap_pan", 1.0),
        ("tap_shape", 5.0),
        ("sync", 13.0),
        ("groove", 100.0),
        ("feel", -30.0),
        ("feel", 30.0),
        ("mode", 0.0),
        ("heads", 3.0),
        ("medium", 1.0),
        ("time_change", 1.0),
        ("time", 400.0),
        ("time_change", 2.0),
        ("time", 90.0),
        ("multiplier", 3.0),
        ("adjust", 60.0),
        ("multiplier", 0.0),
        ("wobble", 100.0),
        ("wobble_target", 1.0),
        ("wobble_shape", 5.0),
        ("wobble_target", 2.0),
        ("diffusion", 80.0),
        ("diffusion_place", 1.0),
        ("saturation_type", 6.0),
        ("output_saturation", 18.0),
        ("cut_place", 1.0),
        ("low_decay", -6.0),
        ("high_shelf", 6.0),
        ("prime", 1.0),
        ("auto_gain", 1.0),
        ("duck", 12.0),
        ("midi_control", 1.0),
        ("freeze", 1.0),
        ("freeze", 0.0),
    ];
    for style in 1..45 {
        spool_steps.push(("style", f64::from(style)));
    }
    let relay_steps: Vec<(&str, f64)> = vec![
        ("time", 300.0),
        ("feedback", 200.0),
        ("taps", 64.0),
        ("spread", 80.0),
        ("taper", -60.0),
        ("pre_delay", 50.0),
        ("tap_width", 100.0),
        ("smear", 70.0),
        ("tone", -50.0),
        ("tone", 50.0),
        ("tap_feedback", 1.0),
        ("chop", 100.0),
        ("chop_shape", 4.0),
        ("chop_shape", 5.0),
        ("chop_shape", 6.0),
        ("chop_sync", 9.0),
        ("filter1_type", 1.0),
        ("filter1_style", 9.0),
        ("filter1_q", 40.0),
        ("filter2_type", 3.0),
        ("filter2_slope", 2.0),
        ("filter3_type", 4.0),
        ("filter4_type", 5.0),
        ("filter5_type", 6.0),
        ("filter6_type", 7.0),
        ("filter1_stereo", 12.0),
        ("filter_routing", 1.0),
        ("filter_routing", 2.0),
        ("filter_place", 1.0),
        ("drive", 18.0),
        ("lo_fi", 80.0),
        ("dynamics", 100.0),
        ("dynamics", -100.0),
        ("pitch", 7.0),
        ("pitch_place", 1.0),
        ("mirror", 1.0),
        ("routing", 1.0),
        ("routing", 2.0),
        ("routing", 4.0),
        ("routing", 5.0),
        ("routing", 6.0),
        ("cross_feedback", 50.0),
        ("feedback_balance", -40.0),
        ("channels", 1.0),
        ("channels", 2.0),
        ("link", 0.0),
        ("time2", 777.0),
        ("time_change", 1.0),
        ("time", 120.0),
        ("width", 200.0),
        ("balance", 30.0),
        ("input_pan", -50.0),
        ("output", -6.0),
        ("lfo1_rate", 5.0),
        ("mod1_source", 1.0),
        ("mod1_target", 0.0),
        ("mod1_amount", 10.0),
        ("env1_trigger", 2.0),
        ("mod2_source", 5.0),
        ("mod2_target", 33.0),
        ("mod2_amount", -30.0),
        ("follower1_source", 1.0),
        ("mod3_source", 7.0),
        ("mod3_target", 1.0),
        ("mod3_amount", 40.0),
        ("freeze", 1.0),
        ("freeze", 0.0),
    ];
    for (type_id, steps) in [("tape_echo", spool_steps), ("delay", relay_steps)] {
        let spec = registry::find(type_id).expect("on the roster");
        let mut device: Box<dyn StockDevice> =
            registry::build_with(type_id, &[], 48_000.0, FRAMES).expect("it builds");
        let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
        let mut phase = 0.0_f64;
        let mut run = |device: &mut Box<dyn StockDevice>, block: usize| {
            for n in 0..FRAMES {
                #[allow(clippy::cast_precision_loss)]
                let t = (block * FRAMES + n) as f64 / 48_000.0;
                phase += (330.0 + 60.0 * (core::f64::consts::TAU * t).sin()) / 48_000.0;
                // ⚠ A burst every eighth block, so the onsets, the gates and the duckers move.
                let gate = if block % 8 < 2 { 0.6 } else { 0.0 };
                let x = gate * (core::f64::consts::TAU * phase).sin();
                lanes[n] = x;
                lanes[FRAMES + n] = 0.7 * x;
            }
            let (head, rest) = lanes.split_at_mut(FRAMES);
            let mut frame = DeviceBlock {
                lanes: [head, rest],
                notes: if block.is_multiple_of(3) { &notes } else { &[] },
                context,
            };
            device.process(&mut frame);
        };
        for block in 0..8 {
            run(&mut device, block);
        }
        let ((), counted) = armed(|| {
            for (at, (id, value)) in steps.iter().enumerate() {
                device.set_param(spec.index_of(id).expect("a control"), *value);
                for block in 0..3 {
                    run(&mut device, 8 + at * 3 + block);
                }
            }
        });
        assert!(
            counted.is_clean(),
            "⛔ {type_id} allocated on the audio thread with its controls turned: {counted:?}"
        );
    }
}

/// ⛔⛔ **AN EFFECT THAT HEARS ITS TRACK'S NOTES, ON THE AUDIO THREAD, ALLOCATES NOTHING** — the
/// routing the M12–M14 effects were proved without (`an_effect_hears_its_tracks_notes.rs`).
///
/// Two tracks, every path the notes take to an effect: a lane (the voice through `Wavelyne
/// Scale`, then `Wavelyne Voice Changer` in Monotone and `Wavelyne Compressor` on its Notes
/// trigger) and the trunk (the interface through `Wavelyne Phaser`, its Filter's MIDI source and
/// a hosted effect with a note input), the clip's notes struck and let go across the blocks and a
/// key played by hand. ⚠ Built and warmed outside the window. ⛔ The presence half: the hosted
/// effect counts what it was handed inside the window, and the voice's track renders as a lane,
/// or this measured a route that never ran.
#[test]
fn an_effect_hearing_its_tracks_notes_allocates_nothing() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    use wavelyne_audio::mixer::{ChainSlot, ChannelKind, HostedSlot, Mixer, StockSlot, Voices};
    use wavelyne_audio::notes::{NoteBank, NoteEvent};
    use wavelyne_audio::rack::ForeignDevice;
    use wavelyne_dsp::device::{Context, TimedNote};

    const FRAMES: usize = 256;
    const COUNTING: [u8; 16] = [7; 16];

    /// A hosted effect with a note input that counts the notes it is handed — atomically, so
    /// counting allocates nothing.
    struct Counting(Arc<AtomicUsize>);

    impl ForeignDevice for Counting {
        fn process_foreign(
            &mut self,
            _samples: &mut [f64],
            notes: &[TimedNote],
            _events_out: &mut Vec<TimedNote>,
            _context: Context,
        ) {
            self.0.fetch_add(notes.len(), Ordering::Relaxed);
        }

        fn takes_notes(&self) -> bool {
            true
        }

        fn latency_samples(&self) -> u32 {
            0
        }

        fn name(&self) -> &str {
            "Counting"
        }
    }

    struct Plugins(Arc<AtomicUsize>);

    impl Voices for Plugins {
        fn take(&mut self, key: [u8; 16]) -> Option<Box<dyn ForeignDevice>> {
            (key == COUNTING)
                .then(|| Box::new(Counting(Arc::clone(&self.0))) as Box<dyn ForeignDevice>)
        }
    }

    let stock = |type_id: &str, controls: &[(&str, f64)]| -> ChainSlot {
        let Some(spec) = wavelyne_dsp::registry::find(type_id) else {
            panic!("{type_id} is not on the roster");
        };
        let mut params = spec.defaults();
        for (id, value) in controls {
            if let Some(at) = spec.index_of(id) {
                params[at] = *value;
            }
        }
        StockSlot {
            type_id: type_id.to_owned(),
            params,
            state: Vec::new(),
            samples: Vec::new(),
            key: None,
        }
        .into()
    };
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(48_000.0);
    let lead = mixer.add(ChannelKind::Track, "Lead");
    let pad = mixer.add(ChannelKind::Track, "Pad");
    if let Some(strip) = mixer.get_mut(lead) {
        strip.player = Some(0);
        strip.notes = Some(0);
        strip.notes_chain = vec![stock("scale", &[("direction", 1.0)])];
        strip.chain = vec![
            stock("voice_changer", &[("mode", 2.0)]),
            stock("compressor", &[("trigger", 3.0), ("threshold", -20.0)]),
        ];
    }
    if let Some(strip) = mixer.get_mut(pad) {
        strip.input = Some(0);
        strip.monitor = true;
        strip.notes = Some(1);
        strip.chain = vec![
            stock("phaser", &[]),
            stock("filter", &[]),
            HostedSlot {
                key: COUNTING,
                name: "Counting".to_owned(),
                latency: 0,
            }
            .into(),
        ];
    }
    let heard = Arc::new(AtomicUsize::new(0));
    let mut plan = match mixer.to_graph(FRAMES, &mut Plugins(Arc::clone(&heard))) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    assert!(
        plan.lane_count() >= 1,
        "the voice's track did not render as a lane, so the lane's path is not measured"
    );

    // ⛔ A clip on each track: a key struck and let go every 100 subticks, over 40 blocks.
    let bank = Arc::new(NoteBank::new(2));
    for slot in 0..2 {
        if let Some(ring) = bank.ring(slot) {
            let events: Vec<NoteEvent> = (0..100_u64)
                .map(|at| {
                    let note = 48 + u8::try_from(at % 24).unwrap_or(0);
                    if at % 2 == 0 {
                        NoteEvent::on(at * 100 + 7, note, 100)
                    } else {
                        NoteEvent::off(at * 100 + 7, note - 1)
                    }
                })
                .collect();
            ring.push(&events);
        }
    }
    let players = Arc::new(wavelyne_audio::player::PlayerBank::new(2));
    let live = Arc::new(wavelyne_audio::live::LiveNotes::new(4));
    plan.set_notes(Arc::clone(&bank));
    plan.set_players(Arc::clone(&players));
    plan.set_live(Arc::clone(&live));
    plan.set_rolling(true);
    let meters = Meters::new(4);
    let taps = wavelyne_audio::taps::Taps::none();
    let input: Vec<f32> = (0..FRAMES).map(|n| 0.3 * (n as f32 * 0.05).sin()).collect();
    let voice: Vec<f32> = (0..FRAMES * 2)
        .map(|n| 0.2 * ((n / 2) as f32 * 0.03).sin())
        .collect();
    let mut output = vec![0.0_f32; FRAMES * 2];
    let feed = |block: u64| {
        if let Some(ring) = players.ring(0) {
            ring.push(&voice);
        }
        let from = block * FRAMES as u64;
        (from, from + FRAMES as u64)
    };
    // Warm-up outside the window: a block, the plan's first.
    let (from, to) = feed(0);
    plan.set_span(from, to);
    let _ = plan.process(&input, 1, &mut output, 2, FRAMES, &meters, &taps);
    // ⚠ The key is pushed here, off the audio thread; the block inside the window drains it.
    let lane = mixer.index_of(pad).unwrap_or(0);
    assert!(live.push(lane, wavelyne_audio::midi::Message::note_on(72, 90)));
    let before = heard.load(Ordering::Relaxed);
    let spans: Vec<(u64, u64)> = (1..40).map(feed).collect();
    let ((), counted) = armed(|| {
        for (from, to) in &spans {
            plan.set_span(*from, *to);
            let _ = plan.process(&input, 1, &mut output, 2, FRAMES, &meters, &taps);
        }
    });
    assert!(
        counted.is_clean(),
        "⛔ handing a track's notes to its effects allocated on the audio thread: {counted:?}"
    );
    assert!(
        heard.load(Ordering::Relaxed) > before + 10,
        "the hosted effect was handed no notes inside the window, so this measured nothing"
    );
}

/// ⛔⛔ **WHAT EACH DEVICE HOLDS ONCE BUILT** — TASK-679D (the owner, 2026-11-14:
/// *"i want this project to be fast and nimble, not slow and hogging the ram"*).
///
/// ▶ The release app, measured: a session of eight tracks and twenty-four
/// devices took the app from 55 MB to 311 MB. A device's memory is taken when it
/// is built (`prepare`), all of it, so that the audio thread never allocates;
/// what it takes there is what a rack costs. This builds every stock device as
/// the app does, twice, and weighs both: the second build is what ONE MORE of it
/// holds, and what the first took beyond that is taken once for every instance
/// (a kit's samples, a table shared behind an `Arc`).
///
/// ⚠ Printed, heaviest first (`-- --nocapture`), and held to a ceiling: a device
/// that learns to take more than [`CEILING`] for each instance fails here, with
/// its name. ⚠ What it ASKS for, which is what the process commits: a line it
/// has not yet written to is not in the working set until it is.
#[test]
fn no_device_holds_more_than_its_ceiling() {
    use wavelyne_dsp::device::Status;
    use wavelyne_dsp::registry;

    /// ⛔ The most one more of any device may hold, built at 48 kHz for a block
    /// of 512: a little over what the heaviest holds today (Wavelyne Stutter,
    /// its four bars at the slowest tempo), so none can grow past it unseen.
    /// ⚠ TASK-679F: 112 MiB until the delay lines held exactly what they were
    /// asked for and a Stutter's lane rings only the lanes a pattern plays —
    /// the Stutter 105 MB → 52, the Shaper 45 → 42, Pitch Delay 26 → 20.
    const CEILING: isize = 56 * 1024 * 1024;

    // `(the device, what one more holds, what the first took once)`.
    let mut held: Vec<(&str, isize, isize)> = Vec::new();
    for spec in registry::ALL
        .iter()
        .filter(|spec| spec.status == Status::Built)
    {
        let (first, with_shared) = weighed(|| registry::build(spec.type_id, 48_000.0, 512));
        let (second, alone) = weighed(|| registry::build(spec.type_id, 48_000.0, 512));
        if first.is_some() && second.is_some() {
            held.push((spec.type_id, alone, with_shared - alone));
        }
        drop(second);
        drop(first);
    }
    held.sort_by_key(|(_, alone, _)| std::cmp::Reverse(*alone));
    let each: isize = held.iter().map(|(_, alone, _)| *alone).sum();
    let once: isize = held.iter().map(|(_, _, once)| *once).sum();
    println!(
        "{} devices: one of each holds {} KiB, and {} KiB more is taken once",
        held.len(),
        each / 1024,
        once / 1024
    );
    for (type_id, alone, once) in &held {
        println!(
            "{:>10} KiB  {type_id}  (+{} KiB once)",
            alone / 1024,
            once / 1024
        );
    }
    assert!(held.len() > 80, "the roster built {} devices", held.len());
    let over: Vec<String> = held
        .iter()
        .filter(|(_, alone, _)| *alone > CEILING)
        .map(|(type_id, alone, _)| format!("{type_id} ({} KiB)", alone / 1024))
        .collect();
    assert!(
        over.is_empty(),
        "⛔ over the {} KiB one more of a device may hold once built: {}",
        CEILING / 1024,
        over.join(", ")
    );
}

/// ⛔⛔ **THE LISTENING CORRECTION ALLOCATES NOTHING ON THE AUDIO THREAD** — TASK-868 (a
/// headphone's curve on what the producer hears; `wavelyne_audio::correction`).
///
/// The equaliser is built off the thread, one for every plan. Under the counter: blocks with
/// the key off (the equaliser not run), the key pressed and faded in, pressed off until it
/// rests, on again from cold (a reset, and for linear phase the wait while it is fed its
/// latency); then a swap to a plan for the same curve (the playing equaliser taken over, two
/// pointers) and to a plan for another (the playing one kept as the outgoing side while the two
/// cross), and the blocks after each.
#[test]
fn the_listening_correction_allocates_nothing_on_the_audio_thread() {
    use wavelyne_audio::correction::Correction;
    use wavelyne_audio::mixer::{ChannelKind, Mixer};
    use wavelyne_dsp::devices::{eq_correction_controls, CorrectionBand, CorrectionShape};
    use std::sync::atomic::Ordering;

    // ⚠ Made-up curves. Never a real model's numbers.
    let curve = |gain_db: f64, linear_phase: bool| {
        eq_correction_controls(
            &[
                CorrectionBand {
                    shape: CorrectionShape::LowShelf,
                    hz: 110.0,
                    gain_db,
                    q: 0.7,
                },
                CorrectionBand {
                    shape: CorrectionShape::Bell,
                    hz: 3_000.0,
                    gain_db: -gain_db,
                    q: 2.0,
                },
            ],
            -6.0,
            linear_phase,
        )
    };
    for (what, first, second) in [
        ("the same curve", curve(6.0, false), curve(6.0, false)),
        ("another curve", curve(6.0, false), curve(-6.0, false)),
        (
            "linear phase, the same curve",
            curve(6.0, true),
            curve(6.0, true),
        ),
        (
            "linear phase, another curve",
            curve(6.0, true),
            curve(-3.0, true),
        ),
    ] {
        let mut mixer = Mixer::new();
        mixer.set_sample_rate(48_000.0);
        let vox = mixer.add(ChannelKind::Track, "Vox");
        match mixer.get_mut(vox) {
            Some(channel) => {
                channel.input = Some(0);
                channel.monitor = true;
            }
            None => panic!("the channel that was just added is not there"),
        }
        let (scheduler, mut audio): (_, AudioSide<RenderPlan>) = schedule::channel();
        let key = Correction::key();
        // ⚠ Here, uncounted: this is the live publish, off the audio thread, and it builds
        // the equaliser.
        let publish = |controls: &[f64]| {
            scheduler.collect();
            let mut plan = match mixer.to_graph_carrying(128, &mut NoVoices, scheduler.carry()) {
                Ok(plan) => plan,
                Err(error) => panic!("the plan did not build: {error:?}"),
            };
            let correction =
                Correction::build(controls, 48_000.0, 128, std::sync::Arc::clone(&key));
            assert!(correction.is_some(), "{what}: the equaliser was not built");
            plan.set_correction(correction);
            scheduler.publish(Box::new(plan));
        };
        publish(&first);
        assert!(audio.take_pending(), "{what}: the plan was not picked up");
        let input = vec![0.2_f32; 128];
        let mut output = vec![0.0_f32; 128 * 2];
        let meters = Meters::new(4);
        let mut blocks = |audio: &mut AudioSide<RenderPlan>, count: usize| {
            for _ in 0..count {
                audio.render(
                    &input,
                    1,
                    &mut output,
                    2,
                    128,
                    &meters,
                    &wavelyne_audio::taps::Taps::none(),
                );
            }
        };
        let ((), counted) = armed(|| {
            blocks(&mut audio, 4);
            key.store(true, Ordering::Relaxed);
            blocks(&mut audio, 80);
            key.store(false, Ordering::Relaxed);
            blocks(&mut audio, 40);
            key.store(true, Ordering::Relaxed);
            blocks(&mut audio, 80);
        });
        assert!(
            counted.is_clean(),
            "⛔ {what}: the correction allocated {} and freed {} on the audio thread",
            counted.allocations,
            counted.deallocations
        );
        publish(&second);
        let (swapped, counted) = armed(|| {
            let swapped = audio.take_pending();
            blocks(&mut audio, 80);
            swapped
        });
        assert!(swapped, "{what}: the next plan was not picked up");
        assert!(
            counted.is_clean(),
            "⛔ {what}: the swap allocated {} and freed {} on the audio thread",
            counted.allocations,
            counted.deallocations
        );
    }
}
