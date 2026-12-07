//! ⛔ `Amp::process` and `Amp::reset` never allocate and never free: they run on
//! the audio thread. Held to zero by a counting allocator, across many blocks of
//! every length — none, one sample, shorter than `max_block`, as long, longer,
//! sixteen times longer — for both voices at 44.1, 48 and 96 kHz, through both
//! `Amp::process` and the `f64` path a host graph runs, `Amp::process_f64`.
//!
//! ## How the counting works
//!
//! Wavelyne's way, as `crates/wavelyne-audio/tests/audio_thread.rs` does it
//! (and says why at length): a global allocator wrapping the system one, with a
//! counter that is **armed** around exactly the call being measured, because the
//! harness itself allocates constantly. ⛔ The arm flag and both counters are
//! **thread-local** and `const`-initialised: the harness runs other tests on
//! other threads at the same time, a shared counter is how that file once
//! reported an allocation nobody made, and a lazily-initialised thread-local
//! would recurse into the allocator on its first touch.
//!
//! ⚠ Imported from Freally Handscore's `amp/` in Phase M1 (TASK-316). Its own
//! counter added frees into the same number, did not count `alloc_zeroed`, and
//! allowed `unsafe` for the whole file; here a free is counted apart (dropping a
//! `Box` is a free, and nothing in the source says "allocate"), every way in is
//! counted, and `unsafe` is allowed on the one `impl` that needs it.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use wavelyne_amp::{Amp, Voice};

thread_local! {
    /// Is this thread inside a measured window?
    static ARMED: Cell<bool> = const { Cell::new(false) };
    /// Allocations (and reallocations) seen while this thread was armed.
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
    /// Frees seen while this thread was armed.
    static DEALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

/// Adds one to a thread-local counter, from inside the allocator hook.
///
/// ⛔ `try_with`, not `with`: a thread-local is gone while its thread is torn
/// down, and `with` would panic inside the global allocator, which aborts.
fn bump(counter: &'static std::thread::LocalKey<Cell<usize>>) {
    let _ = counter.try_with(|cell| cell.set(cell.get() + 1));
}

/// Is this thread armed? ⚠ `false` once the thread-local is gone.
fn is_armed() -> bool {
    ARMED.try_with(Cell::get).unwrap_or(false)
}

struct CountingAllocator;

// ⛔ `unsafe impl` is required by `GlobalAlloc` itself; every method here only
// bumps a counter and forwards to `System`, unchanged.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if is_armed() {
            bump(&ALLOCATIONS);
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if is_armed() {
            bump(&DEALLOCATIONS);
        }
        unsafe { System.dealloc(ptr, layout) }
    }

    // ⛔ Not left to the default, which would be seen only when the block
    // cannot grow in place: a `Vec::push` that grows in place is still an
    // allocation on the audio thread.
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if is_armed() {
            bump(&ALLOCATIONS);
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if is_armed() {
            bump(&ALLOCATIONS);
        }
        unsafe { System.alloc_zeroed(layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// What `body` allocated and freed on this thread: `(allocations, frees)`.
///
/// ⚠ Nothing inside the window may allocate but the code under test, so every
/// buffer is built before it opens.
fn armed(body: impl FnOnce()) -> (usize, usize) {
    ALLOCATIONS.with(|cell| cell.set(0));
    DEALLOCATIONS.with(|cell| cell.set(0));
    ARMED.with(|flag| flag.set(true));
    body();
    ARMED.with(|flag| flag.set(false));
    (ALLOCATIONS.with(Cell::get), DEALLOCATIONS.with(Cell::get))
}

const MAX_BLOCK: usize = 512;
const RATES: [f32; 3] = [44_100.0, 48_000.0, 96_000.0];
/// None, one sample, short, exact, one over, much longer (in pieces).
const BLOCKS: [usize; 7] = [0, 1, 64, 300, MAX_BLOCK, MAX_BLOCK + 1, 16 * MAX_BLOCK];

/// A loud, noisy signal (a seeded xorshift), so every stage works.
fn noise(len: usize) -> Vec<f32> {
    let mut state: u64 = 0x2545_f491_4f6c_dd1d;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            #[allow(clippy::cast_precision_loss)]
            let unit = (state >> 40) as f32 / (1u32 << 24) as f32;
            (unit * 2.0 - 1.0) * 0.5
        })
        .collect()
}

#[test]
fn process_and_reset_never_allocate() {
    let longest = BLOCKS.iter().copied().max().unwrap_or(0);
    let input = noise(longest);
    let wide_input: Vec<f64> = input.iter().map(|&x| f64::from(x)).collect();
    let mut left = vec![0.0f32; longest];
    let mut right = vec![0.0f32; longest];
    let mut wide_left = vec![0.0f64; longest];
    let mut wide_right = vec![0.0f64; longest];
    for voice in [Voice::Crunch, Voice::HighGain] {
        for rate in RATES {
            let mut amp = Amp::new(voice, rate, MAX_BLOCK);
            let counted = armed(|| {
                for round in 0..200 {
                    for block in BLOCKS {
                        left[..block].copy_from_slice(&input[..block]);
                        right[..block].copy_from_slice(&input[..block]);
                        amp.process(&mut left[..block], &mut right[..block]);
                        // ⛔ And the `f64` path the device runs (TASK-379).
                        wide_left[..block].copy_from_slice(&wide_input[..block]);
                        wide_right[..block].copy_from_slice(&wide_input[..block]);
                        amp.process_f64(&mut wide_left[..block], &mut wide_right[..block]);
                    }
                    if round % 50 == 49 {
                        amp.reset();
                    }
                }
            });
            assert_eq!(
                counted,
                (0, 0),
                "{voice:?} at {rate} Hz: (allocations, frees) in process/reset"
            );
        }
    }
}

/// ⛔⛔ **TASK-648: the heads, the pedals and a host's knobs, under the counter.** Every head
/// model through every block length with the whole pedalboard in its oversampler, its
/// controls moved and its model changed between blocks; Handscore's amp with its knobs turned
/// and its cabinet switched.
#[test]
fn the_heads_pedals_and_knobs_never_allocate() {
    use wavelyne_amp::{
        AmpTone, Boost, DrivePedal, FuzzPedal, GraphicEq, Head, HeadControls, Octave, Wah, WahMode,
        HEAD_MODELS, OVERSAMPLING,
    };
    let longest = BLOCKS.iter().copied().max().unwrap_or(0);
    let input: Vec<f64> = noise(longest).iter().map(|&x| f64::from(x)).collect();
    let mut buf = vec![0.0f64; longest];
    let over = 48_000.0 * OVERSAMPLING as f64;
    let mut head = Head::new(0, 48_000.0, MAX_BLOCK);
    let mut drive = DrivePedal::new(over);
    let mut fuzz = FuzzPedal::new(over);
    let mut boost = Boost::new(over);
    let mut wah = Wah::new(over);
    let mut octave = Octave::new(over);
    let mut eq = GraphicEq::new(over);
    let mut amp = Amp::new(Voice::Crunch, 48_000.0, MAX_BLOCK);
    let (mut left, mut right) = (vec![0.0f64; longest], vec![0.0f64; longest]);
    let counted = armed(|| {
        for model in 0..HEAD_MODELS {
            head.set_model(model);
            #[allow(clippy::cast_precision_loss)]
            let turn = model as f64 / HEAD_MODELS as f64;
            head.set_controls(&HeadControls {
                gain: turn,
                bass: 1.0 - turn,
                treble: turn,
                ..HeadControls::default()
            });
            drive.set(model % 6, turn, 0.5, 0.0);
            fuzz.set(model % 4, turn, 0.5, -6.0);
            boost.set(model % 3, 12.0);
            wah.set(WahMode::Auto, turn, 0.8);
            octave.set(0.5, 0.5);
            eq.set([turn * 10.0; 7]);
            for block in BLOCKS {
                buf[..block].copy_from_slice(&input[..block]);
                head.process_with(&mut buf[..block], &mut |top: &mut [f64]| {
                    drive.run(top);
                    fuzz.run(top);
                    boost.run(top);
                    wah.run(top);
                    octave.run(top);
                    eq.run(top);
                });
            }
            amp.set_tone(&AmpTone {
                gain_db: turn * 12.0,
                bass_db: 3.0,
                ..AmpTone::default()
            });
            amp.set_cabinet(model % 2 == 0);
            for block in BLOCKS {
                left[..block].copy_from_slice(&input[..block]);
                right[..block].copy_from_slice(&input[..block]);
                amp.process_f64_with(&mut left[..block], &mut right[..block], &mut |top| {
                    drive.run(top);
                });
            }
        }
        head.reset();
    });
    assert_eq!(
        counted,
        (0, 0),
        "(allocations, frees) in the heads and pedals"
    );
}

/// ⛔ **The counter counts.** Without this, a `#[global_allocator]` that stops
/// being registered turns the test above into a green test of nothing.
#[test]
fn an_allocation_is_actually_detected() {
    let (allocations, frees) = armed(|| drop(std::hint::black_box(vec![0u8; 64])));
    assert!(
        allocations > 0,
        "an allocation inside the window was not seen"
    );
    assert!(frees > 0, "a free inside the window was not seen");
}
