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

use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::sync::Arc;

use ronin_audio::device::{Direction, ShareMode, LOW_LATENCY_STREAM_IS_BUILT};
use ronin_audio::wasapi;

// ⚠ An integration test binary links the whole crate's dependency list.
use cpal as _;
use flacenc as _;
use midir as _;
use ronin_dsp as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
#[cfg(target_os = "windows")]
use windows as _;

/// ⛔⛔ **ONE LOW-LATENCY STREAM AT A TIME — THE PRODUCT NEVER OPENS TWO.**
///
/// ⚠ **This was a real red in `ci:local` and the gate was at fault, not the
/// code.** Two tests in this binary each open every endpoint; run concurrently
/// they fight over the same device, and the block count on the shared one fell
/// from ~25 in 250 ms to **6**, then to **0** under `ci:local`'s four test
/// lanes. ▸ Ronin opens exactly one output stream, so a gate that opens two is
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
fn outputs() -> Vec<ronin_audio::device::DeviceInfo> {
    ronin_audio::device::enumerate()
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
        let counted = Arc::clone(&blocks);
        let sized = Arc::clone(&frames);

        // ⛔ **Silence, deliberately.** This gate proves the stream runs, and a
        // test that made a noise on somebody's speakers would be a test nobody
        // runs twice.
        let stream = acquired.start(Box::new(move |buffer, count| {
            counted.fetch_add(1, Ordering::Relaxed);
            sized.store(count as u32, Ordering::Relaxed);
            buffer.fill(0.0);
        }));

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
        drop(stream);

        assert!(
            arrived && ran >= 2,
            "{} asked for {ran} block(s) in {FIRST_BLOCK_DEADLINE:?} — the stream              opened but the device is not driving it",
            device.name
        );
        let each = frames.load(Ordering::Relaxed);
        assert!(each > 0, "{} asked for blocks of zero frames", device.name);
        eprintln!(
            "[low-latency] {:?}: period {period}, {ran} blocks,              {each} frames each",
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

    let granted = ronin_audio::device::negotiate(&fast, ShareMode::LowLatencyShared, 48_000);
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
/// normal — the exact number is Windows' business, not Ronin's.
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
        let stream = acquired.start(Box::new(move |buffer, _frames| {
            // SAFETY: reading the calling thread's own priority.
            let mine = unsafe { GetThreadPriority(GetCurrentThread()) };
            from_thread.store(mine, Ordering::Relaxed);
            buffer.fill(0.0);
        }));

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

/// ⛔ **AND THE CALL HAS A CALLER IN THE SHIPPED PATH.**
///
/// ▸ **This project's signature defect is a correct mechanism nothing calls**,
/// and the measurement above needs hardware. This one does not: it reads the
/// **production half** of `wasapi.rs` with comment lines stripped, so a gate can
/// never pass on prose that merely mentions the API.
#[test]
fn the_pro_audio_registration_is_in_the_shipped_code() {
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

    // ⛔⛔ **THE CALL, NOT THE NAME.** ⚠ The first draft of this gate asserted
    // the bare identifier and stayed GREEN with the registration deleted — it
    // was matching the `use` line. A gate that can be satisfied by an import is
    // a gate that proves the API exists, which nobody doubted.
    assert!(
        code.contains("AvSetMmThreadCharacteristicsW(w!(\"Pro Audio\")"),
        "nothing in wasapi.rs registers the render thread with the Pro Audio MMCSS task"
    );
    assert!(
        code.contains("AvRevertMmThreadCharacteristics(handle)"),
        "the MMCSS registration is never handed back"
    );
}
