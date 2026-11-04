//! ⛔⛔ **A LESSON'S HEARING, WITHIN ITS BUDGET** — TASK-405, `@perf.listen` (PRD § 7
//! *Listening*: the lesson's analysis takes ≤ 5 % of a 128-sample block at 48 kHz, runs only
//! the detectors the course needs, and allocates nothing).
//!
//! - **Allocates nothing**: [`Hearing::hear`] — the listener, the placing, the metronome's clicks
//!   told apart — counted by an allocator armed around exactly that call, over every kind.
//! - **Within 5 % of a block**: each kind's time per 128-sample block at 48 kHz over its
//!   fixture, each block's least of five runs (the machine's interruptions out), its mean
//!   against 5 % of the block's 2.67 ms. ⚠ The mean, because the analysis runs on Wavelyne's
//!   listening worker, not the audio thread: what it costs the machine is its share of the
//!   time, and a hop's FFT lands on one 128-sample block in two. The worst block is printed
//!   beside it.

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::time::Instant;

use wavelyne_listensynth::fixture;
use wavelyne_score::listen::hearing::{Hearing, Placed, Stretch};
use wavelyne_score::listen::ListenKind;

thread_local! {
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

/// Counts this thread's allocations, frees and reallocations while armed.
struct Counting;

// ⛔ `unsafe impl` is what `GlobalAlloc` requires; each method forwards to `System` after
// counting (the way `crates/wavelyne-audio/tests/audio_thread.rs` does it).
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count();
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc_zeroed(layout) }
    }
}

fn count() {
    if ARMED.try_with(Cell::get).unwrap_or(false) {
        let _ = ALLOCATIONS.try_with(|c| c.set(c.get() + 1));
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const RATE: f32 = 48_000.0;
const BLOCK: usize = 128;

/// Each kind, over the fixture it is for.
const KINDS: [(ListenKind, &str); 8] = [
    (ListenKind::Notes, "piano-melody"),
    (ListenKind::Sung, "sung-scale-female"),
    (ListenKind::Chords, "guitar-chords"),
    (ListenKind::Kit, "kit-strokes"),
    (ListenKind::Syllables, "syllables-110"),
    (ListenKind::Onsets, "piano-melody"),
    (ListenKind::Tuner, "sine-sweep"),
    (ListenKind::Latency, "loopback-click-12ms"),
];

/// The song playing at 120 BPM from the first sample.
fn stretch(at: u64) -> Stretch {
    Stretch {
        at,
        tick: at as f64 * 0.04,
        per_sample: 0.04,
        playing: true,
    }
}

/// ⛔ `Hearing::hear`, every kind, every block after the first second — allocates nothing.
#[test]
fn hearing_allocates_nothing() {
    for (kind, name) in KINDS {
        let f = fixture(name, RATE).unwrap_or_else(|| panic!("listensynth renders {name}"));
        let mut hearing = Hearing::new(RATE, kind);
        hearing.set_latency(600);
        let mut placed: Vec<Placed> = Vec::with_capacity(1 << 14);
        let blocks: Vec<&[f32]> = f.samples.chunks_exact(BLOCK).collect();
        let warm = (RATE as usize / BLOCK).min(blocks.len());
        for (b, block) in blocks[..warm].iter().enumerate() {
            hearing.hear(stretch((b * BLOCK) as u64), block, &mut |p| placed.push(p));
        }
        // Clicks of a metronome, so the held-and-released path runs too.
        for beat in 0..8_u64 {
            hearing.beat(beat * 24_000, beat.is_multiple_of(4));
        }
        ALLOCATIONS.with(|c| c.set(0));
        ARMED.with(|a| a.set(true));
        for (b, block) in blocks.iter().enumerate().skip(warm) {
            hearing.hear(stretch((b * BLOCK) as u64), block, &mut |p| {
                if placed.len() < placed.capacity() {
                    placed.push(p);
                }
            });
        }
        let _ = hearing.tuning();
        let _ = hearing.take_peak();
        ARMED.with(|a| a.set(false));
        let allocations = ALLOCATIONS.with(Cell::get);
        assert_eq!(
            allocations, 0,
            "⛔ hearing {kind:?} over {name} allocated {allocations} times"
        );
        assert!(
            !placed.is_empty() || kind == ListenKind::Tuner,
            "{kind:?} over {name} heard nothing — the gate measured nothing"
        );
    }
}

/// ⛔ `@perf.listen`: each kind's mean time per 128-sample block at 48 kHz — the least of five
/// runs, block by block — within 5 % of the block's own length.
#[test]
fn perf_listen_each_kind_within_five_percent_of_a_block() {
    let period_us = BLOCK as f64 / f64::from(RATE) * 1e6;
    let budget_us = period_us * 0.05;
    eprintln!("| Kind | Fixture | Mean µs | % of a block | Worst µs |");
    eprintln!("|---|---|---|---|---|");
    let mut over = Vec::new();
    for (kind, name) in KINDS {
        let f = fixture(name, RATE).unwrap_or_else(|| panic!("listensynth renders {name}"));
        let blocks: Vec<&[f32]> = f.samples.chunks_exact(BLOCK).collect();
        let mut least = vec![f64::MAX; blocks.len()];
        for _ in 0..5 {
            let mut hearing = Hearing::new(RATE, kind);
            let mut heard = 0_usize;
            for (b, block) in blocks.iter().enumerate() {
                let t = Instant::now();
                hearing.hear(stretch((b * BLOCK) as u64), block, &mut |_| heard += 1);
                least[b] = least[b].min(t.elapsed().as_secs_f64() * 1e6);
            }
            assert!(
                heard > 0 || kind == ListenKind::Tuner,
                "{kind:?} heard nothing"
            );
        }
        let mean = least.iter().sum::<f64>() / least.len() as f64;
        let worst = least.iter().copied().fold(0.0, f64::max);
        eprintln!(
            "| {kind:?} | {name} | {mean:.2} | {:.2} % | {worst:.1} |",
            mean / period_us * 100.0
        );
        if mean > budget_us {
            over.push(format!(
                "{kind:?}: {mean:.1} µs a block, over {budget_us:.1}"
            ));
        }
    }
    assert!(over.is_empty(), "⛔ over PRD § 7's 5 %: {over:#?}");
}
