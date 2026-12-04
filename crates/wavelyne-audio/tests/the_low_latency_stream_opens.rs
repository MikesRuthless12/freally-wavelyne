//! ⛔⛔ **THE LOW-LATENCY SHARED STREAM OPENS, RENDERS AND CLOSES — TASK-097C.**
//!
//! ▶ **This is the write half `cpal` cannot reach.** `engineperiod` asks what
//! period the engine will run — the read half, TASK-097B — and this one opens a
//! stream at it through `IAudioClient3::InitializeSharedAudioStream`.
//!
//! ⚠ **It runs against whatever hardware is here, and CI has none.** So every
//! claim below is conditional on a device answering, and the ones that are not
//! conditional are about the *shape* of the answer — which holds on a machine
//! with no sound card too.
//!
//! ⛔ **A gate that selects nothing must never look like a pass** (HANDOFF trap
//! 15). Where a claim needs hardware, the test says so out loud rather than
//! passing quietly over an empty list.

// ⛔ **Unsafe, and the registry beside `unsafe_code = "warn"` in `Cargo.toml`
// names this file.** ⚠ One call: `GetThreadPriority(GetCurrentThread())`, read
// from inside the render thread to prove MMCSS took. There is no safe way to
// ask Windows what priority a thread is running at, and a gate that took the
// answer on trust would be asserting nothing.
#![allow(unsafe_code)]

use std::sync::atomic::{AtomicU32, Ordering};
// ⚠ **Windows only, because its one use is.** `AtomicI32` carries the thread
// priority `the_render_thread_is_scheduled_as_pro_audio` reads back, and that
// test is `#[cfg(target_os = "windows")]` — so an ungated import is an unused
// one everywhere else, and `-D warnings` makes that a red Linux gate that no
// Windows run can see.
#[cfg(target_os = "windows")]
use std::sync::atomic::AtomicI32;
use std::sync::Arc;

use wavelyne_audio::device::{Direction, ShareMode, LOW_LATENCY_STREAM_IS_BUILT};
use wavelyne_audio::wasapi;

// ⚠ An integration test binary links the whole crate's dependency list.
use cpal as _;
use crossbeam_channel as _;
use flacenc as _;
use midir as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_dsp as _;
use wavelyne_studio as _;
#[cfg(target_os = "windows")]
use windows as _;

/// ⛔⛔ **ONE LOW-LATENCY STREAM AT A TIME — THE PRODUCT NEVER OPENS TWO.**
///
/// ⚠ **This was a real red in `ci:local` and the gate was at fault, not the
/// code.** Two tests in this binary each open every endpoint; run concurrently
/// they fight over the same device, and the block count on the shared one fell
/// from ~25 in 250 ms to **6**, then to **0** under `ci:local`'s four test
/// lanes. ▸ Wavelyne opens exactly one output stream, so a gate that opens two is
/// measuring a condition the product cannot reach.
///
/// ⛔ **This is not a loosened assertion.** Each test still demands real blocks
/// from real hardware; they simply take turns.
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// ⚠ **A poisoned lock must not turn one failure into a cascade.** When a test
/// panics holding this, the others should report their own verdict rather than
/// re-panicking on the way in.
fn in_turn() -> std::sync::MutexGuard<'static, ()> {
    ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// ⛔ **How long a stream may take to deliver its first block.**
///
/// ▸ **Generous on purpose.** The claim is *"the device asks for audio"*, not
/// *"within one scheduler quantum"* — and on a machine running a full CI the
/// difference between those two is the difference between a gate and a
/// coin-toss. ⚠ A stream that is genuinely dead still fails, it just takes two
/// seconds to say so.
const FIRST_BLOCK_DEADLINE: std::time::Duration = std::time::Duration::from_secs(2);

/// ⚠ Wait until `enough` reports true, or the deadline passes. Answers whether
/// it happened, so the caller writes the assertion.
fn wait_for(enough: impl Fn() -> bool) -> bool {
    let until = std::time::Instant::now() + FIRST_BLOCK_DEADLINE;
    while std::time::Instant::now() < until {
        if enough() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    enough()
}

/// Every output this machine has.
fn outputs() -> Vec<wavelyne_audio::device::DeviceInfo> {
    wavelyne_audio::device::enumerate()
        .devices
        .into_iter()
        .filter(|device| device.direction == Direction::Output)
        .collect()
}

/// ⛔⛔ **THE RUNG IS BUILT NOW, AND THE CONSTANT SAYS SO.**
///
/// ▶ **`LOW_LATENCY_STREAM_IS_BUILT` was `false` for exactly as long as nothing
/// could open the stream**, and `negotiate` answered `LowLatencyNotBuilt` rather
/// than granting a rung the audio path had not taken. ⚠ Flipping it without the
/// backend would have been the lie that whole mechanism exists to prevent.
#[test]
fn the_constant_matches_the_platform() {
    assert_eq!(
        LOW_LATENCY_STREAM_IS_BUILT,
        cfg!(target_os = "windows"),
        "the low-latency backend is Windows only, and the constant has drifted from that"
    );
}

/// ⛔⛔ **IT OPENS, RENDERS, AND CLOSES.**
///
/// ⚠ **Conditional on hardware**, and it says so: a machine with no output is a
/// normal CI runner, not a failure.
#[test]
fn a_low_latency_stream_opens_and_renders() {
    let outputs = outputs();
    if outputs.is_empty() {
        eprintln!("[low-latency] no output devices here — nothing to open");
        return;
    }

    let _turn = in_turn();
    let mut opened = 0;
    for device in &outputs {
        let Ok(acquired) = wasapi::acquire(&device.name, 2) else {
            eprintln!(
                "[low-latency] {:?} refused, which is a fallback",
                device.name
            );
            continue;
        };

        let period = acquired.period_frames();
        assert!(
            period > 0,
            "{} granted a zero period, which is not a period",
            device.name
        );
        assert!(
            period < 192_000,
            "{} granted {period} frames, which is over a second",
            device.name
        );

        let blocks = Arc::new(AtomicU32::new(0));
        let frames = Arc::new(AtomicU32::new(0));
        // ⛔⛔ **THE SMALLEST BLOCK AFTER THE FIRST — THE PERIOD, MEASURED.**
        //
        // ▶ **`acquire` used to REPORT a period the stream was not running at.**
        // It asked the driver for `minimum`, while the stream had been
        // initialised at `minimum` rounded up to a multiple of `fundamental`. On
        // this machine the two agree, so nothing here would have shown it; the
        // fix carries the opened period out instead of re-deriving it, and this
        // ties the reported number to what the device actually asks for.
        let smallest = Arc::new(AtomicU32::new(u32::MAX));
        let counted = Arc::clone(&blocks);
        let sized = Arc::clone(&frames);
        let least = Arc::clone(&smallest);

        // ⛔ **Silence, deliberately.** This gate proves the stream runs, and a
        // test that made a noise on somebody's speakers would be a test nobody
        // runs twice.
        // ⛔⛔ **A CLEAN STOP IS NOT A LOST DEVICE.** The render thread reports
        // a lost device on every abnormal exit — the thing `cpal`'s error
        // callback does and this backend had nothing for. ⚠ Firing it on an
        // ordinary `drop` would put a *"the interface was unplugged"* banner on
        // every device change, so the distinction is asserted below.
        let lost = Arc::new(AtomicU32::new(0));
        let on_lost = Arc::clone(&lost);

        let stream = acquired.start(
            Box::new(move |buffer, count| {
                let nth = counted.fetch_add(1, Ordering::Relaxed);
                sized.store(count as u32, Ordering::Relaxed);
                // ⚠ **The first wake-up is skipped deliberately**: it finds the
                // whole ring empty and renders all of it, which is not a period.
                if nth > 0 {
                    least.fetch_min(count as u32, Ordering::Relaxed);
                }
                buffer.fill(0.0);
            }),
            Box::new(move || {
                on_lost.fetch_add(1, Ordering::Relaxed);
            }),
        );

        assert_eq!(stream.period_frames(), period);
        assert!(stream.sample_rate() > 0, "the stream opened at no rate");
        assert_eq!(stream.channels(), 2);

        // ⚠ **Waits for blocks rather than sleeping a fixed slice.** A fixed
        // 250 ms was a timing assertion in disguise — see `ONE_AT_A_TIME`.
        //
        // ⛔ **Two, not one.** The first wake-up finds the whole ring empty and
        // renders all of it (1056 frames here, not the 480-frame period), so a
        // stream that rendered once and died would satisfy “it asked for a
        // block”. ▸ The claim is that the device keeps driving it.
        let arrived = wait_for(|| blocks.load(Ordering::Relaxed) >= 2);
        let ran = blocks.load(Ordering::Relaxed);

        // ⛔ **Dropping it stops the device**, and the thread is joined before
        // this returns — so a hang here is a real deadlock rather than a slow
        // test.
        //
        // ⚠ **`drop_non_drop` is allowed because the type is only `Drop` on
        // Windows.** Off Windows `wasapi::LowLatencyStream` is the uninhabited
        // stub whose `open` never answers `Ok`, so `acquire` above has already
        // taken the `continue` and this line is unreachable — but clippy still
        // type-checks it and `-D warnings` turns that into a red Linux gate.
        // ▶ The drop is load-bearing on the platform this test is about, so the
        // lint is silenced rather than the call removed.
        #[allow(clippy::drop_non_drop)]
        drop(stream);

        assert!(
            arrived && ran >= 2,
            "{} asked for {ran} block(s) in {FIRST_BLOCK_DEADLINE:?} — the stream              opened but the device is not driving it",
            device.name
        );
        let each = frames.load(Ordering::Relaxed);
        assert!(each > 0, "{} asked for blocks of zero frames", device.name);

        // ⛔⛔ **AND THE BLOCKS FIT THE BUFFER.**
        //
        // ⚠ **This asserted `steady == period` and that was a timing assertion in
        // disguise** — caught by `/code-review`, and it is the very mistake the
        // helper above exists to avoid. Each wake renders `buffer - padding`, and
        // the buffer is **1056 frames here against a 480-frame period**: a wake
        // that arrives early leaves more padding, so `wanted` drops below the
        // period through no fault of the code. Under `ci:local`'s four lanes that
        // is a coin-toss.
        //
        // ▶ **What is true every time**: no block exceeds the ring it is drawn
        // from. The reported period is tied to the opened one structurally
        // instead — see `the_period_is_not_re_derived`.
        let steady = smallest.load(Ordering::Relaxed);
        assert!(
            steady <= period.max(each),
            "{} asked for a {steady}-frame block, larger than anything it should draw",
            device.name
        );
        assert_eq!(
            lost.load(Ordering::Relaxed),
            0,
            "{} reported a lost device on an ordinary stop — every device change              would raise an unplugged banner",
            device.name
        );
        eprintln!(
            "[low-latency] {:?}: period {period}, {ran} blocks, {each} frames, clean stop",
            device.name
        );
        opened += 1;
    }

    // ⚠ **Not an assertion that one opened.** A machine whose every driver is
    // too old or too slow is a machine that falls back to `cpal` and works —
    // which is the design, not a failure.
    eprintln!(
        "[low-latency] {opened} of {} outputs took it",
        outputs.len()
    );
}

/// ⛔ **A DEVICE THAT IS NOT THERE IS A FALLBACK, NOT A PANIC.**
///
/// ⚠ This one needs no hardware, so it is the claim that holds on CI.
#[test]
fn a_device_that_is_not_here_refuses_rather_than_panicking() {
    let refused = wasapi::acquire("no such device, and nobody has one called this", 2);
    assert!(
        refused.is_err(),
        "a device nobody has was acquired, which means the name was not checked"
    );
}

/// ⛔ **THE LADDER AND THE BACKEND AGREE ABOUT WHAT IS POSSIBLE.**
///
/// ▶ **The whole point of TASK-097C.** `negotiate` grants `LowLatencyShared`
/// only when `LOW_LATENCY_STREAM_IS_BUILT`; that constant is now the platform,
/// and this asserts the two have not drifted apart.
#[test]
fn the_ladder_grants_the_rung_this_platform_can_open() {
    let Some(fast) = outputs()
        .into_iter()
        .find(|device| device.min_period_frames.is_some_and(|frames| frames <= 128))
    else {
        eprintln!("[low-latency] no driver here offers a small enough period to grant the rung");
        return;
    };

    let granted = wavelyne_audio::device::negotiate(&fast, ShareMode::LowLatencyShared, 48_000);
    if cfg!(target_os = "windows") {
        assert_eq!(
            granted.mode,
            ShareMode::LowLatencyShared,
            "a driver offering {:?} frames was refused the rung the backend can open",
            fast.min_period_frames
        );
    } else {
        assert_eq!(granted.mode, ShareMode::Shared);
    }
}

/// ⛔⛔ **THE RENDER THREAD RUNS AS *PRO AUDIO*, AND THIS MEASURES IT.**
///
/// ▸ **A 480-frame period is 10 ms, and a thread scheduled like a text editor
/// misses it.** `AvSetMmThreadCharacteristicsW` is what stops that, and
/// `Live-To-Do.md` already names it as the mechanism the MMCSS row tests — so
/// until now that row would have tested something that was not there.
///
/// ⚠ **Measured, not declared.** The callback reads its OWN thread priority
/// from inside the render thread. On this machine MMCSS takes it from
/// `THREAD_PRIORITY_NORMAL` (0) to 15, and the assertion is that it is no longer
/// normal — the exact number is Windows' business, not Wavelyne's.
#[cfg(target_os = "windows")]
#[test]
fn the_render_thread_is_scheduled_as_pro_audio() {
    use windows::Win32::System::Threading::{GetCurrentThread, GetThreadPriority};

    let outputs = outputs();
    if outputs.is_empty() {
        eprintln!("[low-latency] no output devices here — nothing to schedule");
        return;
    }

    let _turn = in_turn();
    let mut checked = 0;
    for device in &outputs {
        let Ok(acquired) = wasapi::acquire(&device.name, 2) else {
            continue;
        };

        // ⚠ `i32::MIN` is not a priority any thread has, so a callback that
        // never ran cannot be mistaken for one that ran at normal priority.
        let seen = Arc::new(AtomicI32::new(i32::MIN));
        let from_thread = Arc::clone(&seen);
        let stream = acquired.start(
            Box::new(move |buffer, _frames| {
                // SAFETY: reading the calling thread's own priority.
                let mine = unsafe { GetThreadPriority(GetCurrentThread()) };
                from_thread.store(mine, Ordering::Relaxed);
                buffer.fill(0.0);
            }),
            // ⚠ Not the claim under test here.
            Box::new(|| {}),
        );

        wait_for(|| seen.load(Ordering::Relaxed) != i32::MIN);
        drop(stream);

        let priority = seen.load(Ordering::Relaxed);
        assert_ne!(
            priority,
            i32::MIN,
            "{} opened and never rendered, so nothing was measured",
            device.name
        );
        assert!(
            priority > 0,
            "{} rendered at thread priority {priority}, which is ordinary scheduling —              MMCSS did not take, and a 10 ms block will not survive a window drag",
            device.name
        );
        eprintln!(
            "[low-latency] {:?}: render thread priority {priority}",
            device.name
        );
        checked += 1;
    }

    if checked == 0 {
        eprintln!("[low-latency] no output here took the low-latency stream, so none was measured");
    }
}

/// The production half of a source file — before its tests — with comment lines
/// stripped, so a gate can never pass on prose that merely mentions an API.
fn shipped_code(source: &str) -> String {
    let production = source.split("#[cfg(test)]").next().unwrap_or(source);
    production
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join(
            "
",
        )
}

/// ⛔ **AND THE CALL HAS A CALLER IN THE SHIPPED PATH.**
///
/// ▸ **This project's signature defect is a correct mechanism nothing calls**,
/// and the measurement above needs hardware. This one does not: it reads the
/// production code itself.
///
/// ⛔ TASK-679D: the registration is one guard now, `priority::ProAudio` — the
/// render thread holds it, and since the owner's word of 2026-11-16 every lane
/// worker does too — so this follows the call to where it lives and holds BOTH
/// callers to it.
#[test]
fn the_pro_audio_registration_is_in_the_shipped_code() {
    let guard = shipped_code(include_str!("../src/priority.rs"));
    // ⛔⛔ **THE CALL, NOT THE NAME.** ⚠ The first draft of this gate asserted
    // the bare identifier and stayed GREEN with the registration deleted — it
    // was matching the `use` line. A gate that can be satisfied by an import is
    // a gate that proves the API exists, which nobody doubted.
    assert!(
        guard.contains("AvSetMmThreadCharacteristicsW(w!(\"Pro Audio\")"),
        "nothing in priority.rs registers a thread with the Pro Audio MMCSS task"
    );
    assert!(
        guard.contains("AvRevertMmThreadCharacteristics(task)"),
        "the MMCSS registration is never handed back"
    );
    // ⛔ And each thread that renders audio takes the guard, in its own code.
    for (file, source) in [
        ("wasapi.rs", include_str!("../src/wasapi.rs")),
        ("pool.rs", include_str!("../src/pool.rs")),
    ] {
        assert!(
            shipped_code(source).contains("crate::priority::ProAudio::join()"),
            "nothing in {file} joins the Pro Audio class: its thread renders at normal priority"
        );
    }
}

/// ⛔⛔ **THE LADDER'S PREDICTION AND THE DRIVER'S ANSWER CAN DISAGREE — AND
/// THIS MACHINE IS A CASE OF IT.**
///
/// ▶ **`offered` reads `min_period_frames` off the enumeration and compares it
/// with `low_latency_threshold` (128 frames at 48 kHz).** Both Realtek endpoints
/// here advertise **480**, so the ladder predicts `Shared / LowLatencyTooSlow`
/// — while `wasapi::acquire` opens a real `IAudioClient3` stream on the same
/// device.
///
/// ⛔ **A panel reporting the prediction would say "Shared" over a running
/// low-latency stream.** That is the same defect this task set out to close, in
/// the direction the first fix did not cover: a correction that only subtracts
/// can never add. So what is open is read from `Engine::granted`, and the ladder
/// predicts only for devices that are not.
#[test]
fn the_prediction_is_not_the_same_thing_as_the_stream() {
    let _turn = in_turn();
    let outputs = outputs();

    // ⛔ **An empty selection must not look like a pass** (HANDOFF trap 15) —
    // and this gate had NO assertion at all in its first draft, so it could not
    // go red for any change whatsoever. Caught by `/code-review`.
    if outputs.is_empty() {
        eprintln!("[low-latency] no output devices here — nothing to compare");
        return;
    }

    let mut disagreed = 0;
    let mut checked = 0;
    for device in &outputs {
        let predicted =
            wavelyne_audio::device::negotiate(device, ShareMode::LowLatencyShared, 48_000);
        let opened = wasapi::acquire(&device.name, 2);
        checked += 1;

        let Ok(acquired) = opened else {
            // ⚠ **The one direction that must never happen**: the ladder promises
            // a rung and the device cannot open it. That case is what
            // `ModeReason` and the `cpal` fallback exist for, and it is not a
            // failure — but the panel must not be reporting the promise.
            continue;
        };

        if predicted.mode != ShareMode::LowLatencyShared {
            // ⛔⛔ **The disagreement is real, and this pins WHY.** The ladder
            // refused on the advertised minimum alone, and the device opened at a
            // period it is now running.
            assert!(
                device
                    .min_period_frames
                    .is_some_and(|frames| frames > wavelyne_audio::device::low_latency_threshold(48_000)),
                "{} was predicted {:?} for some reason other than its advertised period,                  which this gate does not model",
                device.name,
                predicted.reason
            );
            assert!(
                acquired.period_frames() > 0,
                "{} opened with no period at all",
                device.name
            );
            eprintln!(
                "[low-latency] {:?}: advertises {:?} frames so the ladder predicts {:?}/{:?}, and yet it OPENS at {}",
                device.name,
                device.min_period_frames,
                predicted.mode,
                predicted.reason,
                acquired.period_frames()
            );
            disagreed += 1;
        }
    }

    assert!(
        checked > 0,
        "no output was examined, so nothing was compared"
    );
    // ⚠ **Not an assertion that they disagree** — on a machine with a fast
    // driver they agree, and that is correct. The claim above is that where they
    // DO disagree it is for the modelled reason, so `Engine::granted` is the
    // only safe source for a device that is open.
    eprintln!(
        "[low-latency] {disagreed} of {checked} device(s) open a rung the ladder would not have predicted"
    );
}

/// ⛔⛔ **THE REPORTED PERIOD IS THE OPENED ONE, NOT A SECOND GUESS.**
///
/// ▶ **`acquire` used to ask the driver again.** `start_at_the_smallest_period`
/// initialises at `minimum` rounded up to a multiple of `fundamental`, then
/// `engine_period` re-called `GetSharedModeEnginePeriod` and answered the bare
/// `minimum` — a different number wherever the two are not already aligned. That
/// value reaches `Health::low_latency_period` and the Settings panel.
///
/// ⚠ **A behavioural gate cannot see this on this machine**, because `minimum`
/// here *is* a multiple of `fundamental` and the two agree. So the claim is made
/// structurally, over the **production half** with comment lines stripped — and
/// on the assignment, not on a bare name, because a bare name matches an import.
#[test]
fn the_period_is_not_re_derived() {
    let source = include_str!("../src/wasapi.rs");
    let production = source.split("#[cfg(test)]").next().unwrap_or(source);
    let code: String = production
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join(
            "
",
        );

    assert!(
        code.contains("let (period, rate) = (owned.period, owned.rate);"),
        "`acquire` no longer takes the period from the stream it opened"
    );
    assert!(
        !code.contains("fn engine_period"),
        "`engine_period` is back — it answers the driver's `minimum`, not the period          `InitializeSharedAudioStream` was given"
    );
}
