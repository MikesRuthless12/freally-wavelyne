//! ⛔⛔ **WHAT A DEVICE HOLDS** — TASK-679D's RAM rule (the owner, 2026-11-14: *"i want this
//! project to be fast and nimble, not slow and hogging the ram and cpu usage across the board"*):
//! a device holds the memory its settings use, not the memory its dearest setting would.
//!
//! ▶ A byte-counting allocator, armed on this test's thread only, reads what building a device
//! leaves held (allocated less freed) and what a control's move frees.
//!
//! - **Wavelyne Limiter's linear-phase crossover bank** (about 0.75 MB at 48 kHz: the frame's
//!   rings for two lanes and every band, the planned transform, the spectra, the band curves and
//!   the key's alignment line sized for a frame) was built in `prepare` whatever Crossover Phase
//!   said, and every master builds a limiter. It is held only while Linear is chosen; the switch
//!   is kept off the audio thread (`StockDevice::param_is_realtime`), so the graph builds the
//!   limiter fresh when it moves.

#![allow(clippy::expect_used)]

use freally_library as _;
use png as _;
use serde as _;
use serde_json as _;
use synth as _;
use thiserror as _;
use toml as _;
use ts_rs as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_tune as _;
use wavelyne_wavetable as _;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use wavelyne_dsp::device::StockDevice;
use wavelyne_dsp::registry;

thread_local! {
    /// Whether this thread's allocations are being counted.
    static ARMED: Cell<bool> = const { Cell::new(false) };
    /// Bytes allocated less bytes freed while armed.
    static HELD: Cell<isize> = const { Cell::new(0) };
}

/// Adds `bytes` to this thread's count, if it is armed. ⚠ `try_with`: a thread being torn down
/// has no thread-locals, and a panic inside the allocator aborts.
fn count(bytes: isize) {
    let armed = ARMED.try_with(Cell::get).unwrap_or(false);
    if armed {
        let _ = HELD.try_with(|held| held.set(held.get() + bytes));
    }
}

/// A size as a signed count.
fn signed(size: usize) -> isize {
    isize::try_from(size).unwrap_or(isize::MAX)
}

struct Counting;

// ⛔ `unsafe impl` is required by `GlobalAlloc` itself; every method counts and forwards to
// `System`.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(signed(layout.size()));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count(-signed(layout.size()));
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count(signed(layout.size()));
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count(signed(new_size) - signed(layout.size()));
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Runs `body` with this thread's count armed; answers its value and the bytes it left held.
fn held<T>(body: impl FnOnce() -> T) -> (T, isize) {
    HELD.with(|held| held.set(0));
    ARMED.with(|armed| armed.set(true));
    let value = body();
    ARMED.with(|armed| armed.set(false));
    (value, HELD.with(Cell::get))
}

/// The limiter built at 48 kHz with `set` (by id) over its defaults, as the graph builds it.
fn limiter(set: &[(&str, f64)]) -> Box<dyn StockDevice> {
    let spec = registry::find("limiter").expect("on the roster");
    let saved: Vec<(usize, f64)> = set
        .iter()
        .map(|(id, value)| (spec.index_of(id).expect("a control"), *value))
        .collect();
    registry::build_with("limiter", &saved, 48_000.0, 512).expect("it builds")
}

/// ⚠ The bank at 48 kHz is about 0.75 MB; a margin under it, so the test reads the bank and not
/// the allocator's rounding.
const BANK_AT_LEAST: isize = 600_000;

/// ⛔⛔ **TASK-679D: Wavelyne Limiter holds its linear-phase bank only while Linear is chosen.**
#[test]
fn a_limiter_holds_its_linear_phase_bank_only_while_linear_is_chosen() {
    let (_plain, plain) = held(|| limiter(&[]));
    let (_minimum, minimum) = held(|| limiter(&[("multiband", 1.0)]));
    let (mut linear, with_bank) = held(|| limiter(&[("multiband", 1.0), ("crossover_phase", 1.0)]));
    println!(
        "Wavelyne Limiter holds {plain} bytes at its defaults, {minimum} multiband in Minimum \
         phase, {with_bank} in Linear"
    );
    assert!(
        with_bank - plain >= BANK_AT_LEAST,
        "⛔ a limiter at its defaults (Minimum phase) holds the linear-phase bank: {plain} bytes \
         against {with_bank} in Linear"
    );
    assert!(
        with_bank - minimum >= BANK_AT_LEAST,
        "⛔ a multiband limiter in Minimum phase holds the linear-phase bank: {minimum} bytes \
         against {with_bank} in Linear"
    );
    // ⛔ Turned back to Minimum (off the audio thread, as the graph does), the bank is let go.
    let index = registry::find("limiter")
        .and_then(|spec| spec.index_of("crossover_phase"))
        .expect("a control");
    let ((), moved) = held(|| linear.set_param(index, 0.0));
    assert!(
        moved <= -BANK_AT_LEAST,
        "⛔ Linear turned back to Minimum kept the bank: {moved} bytes"
    );
    assert_eq!(
        linear.latency_samples(),
        limiter(&[("multiband", 1.0)]).latency_samples()
    );
}

/// The EQ built at 48 kHz with `set` (by id) over its defaults, as the graph builds it.
fn eq(set: &[(&str, f64)]) -> Box<dyn StockDevice> {
    let spec = registry::find("eq").expect("on the roster");
    let saved: Vec<(usize, f64)> = set
        .iter()
        .map(|(id, value)| (spec.index_of(id).expect("a control"), *value))
        .collect();
    registry::build_with("eq", &saved, 48_000.0, 512).expect("it builds")
}

/// ⚠ Both channels' frames at Maximum (32,768 at 48 kHz) are about 3.3 MB with every lane's
/// static curve; a margin under it.
const EQ_LINEAR_AT_LEAST: isize = 3_000_000;

/// ⛔⛔ **TASK-679D: Wavelyne EQ holds its linear-phase frames only while Linear phase is
/// chosen, and only as long as its Resolution asks** — the most used device on the roster, on
/// nearly every track.
#[test]
fn an_eq_holds_its_linear_phase_frames_only_while_linear_is_chosen() {
    let (_plain, plain) = held(|| eq(&[]));
    let (_medium, medium) = held(|| eq(&[("phase_mode", 2.0), ("resolution", 1.0)]));
    let (mut maximum, longest) = held(|| eq(&[("phase_mode", 2.0), ("resolution", 4.0)]));
    println!(
        "Wavelyne EQ holds {plain} bytes at its defaults (zero latency), {medium} in Linear at \
         Medium, {longest} in Linear at Maximum"
    );
    assert!(
        longest - plain >= EQ_LINEAR_AT_LEAST,
        "⛔ an EQ in zero latency holds the linear-phase frames: {plain} bytes against {longest} \
         in Linear at Maximum"
    );
    assert!(
        longest - medium >= EQ_LINEAR_AT_LEAST / 2,
        "⛔ an EQ at Medium holds Maximum's frames: {medium} bytes against {longest}"
    );
    // ⛔ Turned back to zero latency (off the audio thread, as the graph does), they are let go.
    let index = registry::find("eq")
        .and_then(|spec| spec.index_of("phase_mode"))
        .expect("a control");
    let ((), moved) = held(|| maximum.set_param(index, 0.0));
    assert!(
        moved <= -EQ_LINEAR_AT_LEAST,
        "⛔ Linear turned back to zero latency kept the frames: {moved} bytes"
    );
    assert_eq!(maximum.latency_samples(), 0);
}

/// ⛔⛔ **TASK-679D: Wavelyne Multiband holds its linear phase's frames only while Linear is
/// chosen** — about 3 MB at 48 kHz (sized for 4x), built in every multiband before.
#[test]
fn a_multiband_holds_its_linear_phase_frames_only_while_linear_is_chosen() {
    let build = |phase: f64| {
        let spec = registry::find("multiband").expect("on the roster");
        let index = spec.index_of("crossover_phase").expect("a control");
        registry::build_with("multiband", &[(index, phase)], 48_000.0, 512).expect("it builds")
    };
    let (_minimum, minimum) = held(|| build(0.0));
    let (_adaptive, adaptive) = held(|| build(2.0));
    let (mut linear, with_frames) = held(|| build(1.0));
    println!(
        "Wavelyne Multiband holds {minimum} bytes in Minimum phase, {adaptive} in Adaptive, \
         {with_frames} in Linear"
    );
    for (name, bytes) in [("Minimum", minimum), ("Adaptive", adaptive)] {
        assert!(
            with_frames - bytes >= 2_500_000,
            "⛔ a multiband in {name} phase holds the linear phase's frames: {bytes} bytes against \
             {with_frames} in Linear"
        );
    }
    let index = registry::find("multiband")
        .and_then(|spec| spec.index_of("crossover_phase"))
        .expect("a control");
    let ((), moved) = held(|| linear.set_param(index, 0.0));
    assert!(
        moved <= -2_500_000,
        "⛔ Linear turned back to Minimum kept the frames: {moved} bytes"
    );
    assert_eq!(linear.latency_samples(), build(0.0).latency_samples());
}
