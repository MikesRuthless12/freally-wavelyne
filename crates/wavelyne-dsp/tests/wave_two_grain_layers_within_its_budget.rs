//! ⛔⛔ **WAVELYNE GRAIN LAYERS WITHIN ITS BUDGETS** — TASK-470's share (PRD § 7, *The devices
//! (M8–M10)*: each new device's CPU at its heaviest setting, no allocation, its latency reported)
//! and TASK-464's Verify (*`no_alloc` at the grain cap*).
//!
//! - **The CPU, at its heaviest**: eight layers each holding a file, sixteen voices struck, every
//!   layer at 400 grains a second of 500 ms — far past the Grain Cap at its ceiling, so the pool is full and
//!   sheds — read in the High tier (the 16-tap sinc stretched by a +7-semitone transposition) with
//!   every LFO and both envelopes in the matrix. Run for two seconds in 128-frame blocks at 48 kHz,
//!   each block's least time over [`PASSES`] fresh runs (wave 1's measure, `wave_one_within_its_
//!   budget.rs`, and for its reason: the machine is shared at half its threads). ⛔ The line is wave
//!   1's: the mean under a quarter of the block's period, no block over the whole of it.
//! - ⛔ **No allocation** on its paths: `process` (strikes, releases, steals, every expression
//!   message, a knob turned mid-stream) and `set_param`, held to zero by a counting allocator armed
//!   around exactly those calls — Wavelyne's way (`wavelyne-audio`'s `audio_thread.rs`,
//!   `wavelyne-studio`'s `no_alloc.rs`): thread-local, `const`-initialised, `try_with`.
//! - **Its latency**: none, declared and asserted.

// ⚠ `built` is a helper, not a `#[test]`, so `allow-expect-in-tests` does not reach it: a
// device missing from the roster is the test failing, said by name (wave one's way).
#![allow(clippy::expect_used)]

// ⚠ The crate's own dependencies are not this test binary's — named rather than the lint weakened.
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
use std::sync::Arc;
use std::time::{Duration, Instant};

use wavelyne_dsp::device::{
    Block, Context, Expression, NoteMessage, StockDevice, TimedNote, CHANNELS,
};
use wavelyne_dsp::registry;
use wavelyne_dsp::sample::SampleData;
use wavelyne_dsp::testing;

thread_local! {
    /// Is this thread inside a measured window?
    static ARMED: Cell<bool> = const { Cell::new(false) };
    /// Allocations (and reallocations) seen while armed.
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
    /// Frees seen while armed.
    static FREES: Cell<usize> = const { Cell::new(0) };
}

/// Adds one to a thread-local counter, from inside the allocator. ⛔ `try_with`: a thread-local
/// is gone while its thread is torn down, and `with` would panic inside the allocator.
fn bump(counter: &'static std::thread::LocalKey<Cell<usize>>) {
    let _ = counter.try_with(|cell| cell.set(cell.get() + 1));
}

fn armed() -> bool {
    ARMED.try_with(Cell::get).unwrap_or(false)
}

struct Counting;

// ⛔ `GlobalAlloc` is an `unsafe` trait; every method only bumps a counter and forwards to
// `System`, unchanged — `wavelyne-studio`'s `no_alloc.rs` does exactly this.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if armed() {
            bump(&ALLOCATIONS);
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if armed() {
            bump(&ALLOCATIONS);
        }
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if armed() {
            bump(&FREES);
        }
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if armed() {
            bump(&ALLOCATIONS);
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// Runs `work` armed; answers what it allocated and freed.
fn counted(work: impl FnOnce()) -> (usize, usize) {
    ALLOCATIONS.with(|cell| cell.set(0));
    FREES.with(|cell| cell.set(0));
    ARMED.with(|cell| cell.set(true));
    work();
    ARMED.with(|cell| cell.set(false));
    (ALLOCATIONS.with(Cell::get), FREES.with(Cell::get))
}

const RATE: f64 = 48_000.0;
const FRAMES: usize = 128;
const BLOCKS: usize = 750;
/// Fresh runs; each block keeps its least time.
const PASSES: usize = 5;

/// A two-second file: a tone and its octave, different on each layer.
fn file(layer: usize) -> Arc<SampleData> {
    let freq = 110.0 * (1.0 + layer as f64 * 0.37);
    let lane: Vec<f32> = (0..96_000)
        .map(|n| {
            let t = n as f64 / RATE;
            (0.4 * (core::f64::consts::TAU * freq * t).sin()
                + 0.2 * (core::f64::consts::TAU * 2.0 * freq * t).sin()) as f32
        })
        .collect();
    Arc::new(SampleData::from_lanes(lane.clone(), lane, RATE))
}

/// A control's index by its id.
fn at(id: &str) -> usize {
    registry::find("grain_layers")
        .and_then(|spec| spec.index_of(id))
        .unwrap_or_else(|| panic!("{id} is not a control"))
}

/// ⛔ **The heaviest setting**: High, the cap as asked (past its ceiling, clamped to it), sixteen voices, eight dense layers of long
/// grains, the LFOs and envelopes all in the matrix, erosion and fold moving the column.
fn heaviest(quality: f64, cap: f64) -> Vec<(usize, f64)> {
    let mut set = vec![
        (at("quality"), quality),
        (at("grain_cap"), cap),
        (at("voices"), 16.0),
        (at("kernel_width"), 100.0),
        (at("erosion"), 40.0),
        (at("fold"), 50.0),
        (at("fold_count"), 3.0),
        (at("crack"), 1.0),
        (at("sharpness"), 30.0),
    ];
    for layer in 1..=8 {
        set.push((at(&format!("layer{layer}_density")), 400.0));
        set.push((at(&format!("layer{layer}_size")), 500.0));
        set.push((at(&format!("layer{layer}_jitter")), 60.0));
        set.push((at(&format!("layer{layer}_spray")), 50.0));
        set.push((at(&format!("layer{layer}_reverse")), 25.0));
    }
    for slot in 1..=16 {
        set.push((
            at(&format!("mod{slot}_source")),
            ((slot - 1) % 12 + 1) as f64,
        ));
        set.push((at(&format!("mod{slot}_target")), ((slot - 1) % 15) as f64));
        set.push((at(&format!("mod{slot}_amount")), 20.0));
    }
    set
}

/// The device at `set`, every layer holding a file.
fn built(set: &[(usize, f64)]) -> Box<dyn StockDevice> {
    let mut device = registry::build_with("grain_layers", set, RATE, FRAMES).expect("it builds");
    for slot in 0..8 {
        device.load_sample(slot, Some(file(slot)));
    }
    device
}

/// The notes of block `block`: sixteen strikes in the first block (a fifth above the root, and
/// up), each with its slide and pressure from the lanes; every 50th block a wheel, a per-note
/// bend and a timbre; at block 400 every note let go and struck again.
fn notes_for(block: usize, out: &mut Vec<TimedNote>) {
    out.clear();
    if block == 0 || block == 400 {
        if block == 400 {
            out.push(TimedNote {
                frame: 0,
                message: NoteMessage::AllOff,
            });
        }
        for voice in 0..16_u8 {
            let frame = u32::from(voice) * 6;
            out.push(TimedNote {
                frame,
                message: NoteMessage::Channel(Expression::Modulation {
                    amount: f32::from(voice) / 16.0,
                }),
            });
            out.push(TimedNote {
                frame,
                message: NoteMessage::Channel(Expression::Pressure { amount: 0.5 }),
            });
            out.push(TimedNote {
                frame,
                message: NoteMessage::on(67 + voice % 12, 0.8),
            });
            // ⛔ TASK-437T: the roll's own Mod X, just after its strike.
            out.push(TimedNote {
                frame,
                message: NoteMessage::Timbre {
                    note: 67 + voice % 12,
                    amount: f32::from(voice) / 16.0,
                },
            });
        }
    } else if block == 300 {
        // ⛔ TASK-437T: eight keys let go, each at its own speed — a stretched release each.
        for voice in 0..8_u8 {
            out.push(TimedNote {
                frame: u32::from(voice) * 4,
                message: NoteMessage::off_with(67 + voice, f32::from(voice) / 8.0),
            });
        }
    } else if block.is_multiple_of(50) {
        out.push(TimedNote {
            frame: 3,
            message: NoteMessage::Channel(Expression::Bend {
                semitones: 0.5,
                position: 0.25,
            }),
        });
        out.push(TimedNote {
            frame: 5,
            message: NoteMessage::Bend {
                note: 67,
                semitones: 1.0,
            },
        });
        out.push(TimedNote {
            frame: 9,
            message: NoteMessage::Timbre {
                note: 68,
                amount: -0.4,
            },
        });
        out.push(TimedNote {
            frame: 11,
            message: NoteMessage::Pressure {
                note: 69,
                amount: 0.9,
            },
        });
    }
}

fn context(block: usize) -> Context<'static> {
    Context {
        sample_rate: RATE,
        tempo_bpm: 120.0,
        ppq: 960,
        rolling: true,
        playhead_ticks: u64::try_from(block * FRAMES / 25).unwrap_or(0),
        seed: 11,
        ..Context::default()
    }
}

/// One block through `device`.
fn run(device: &mut dyn StockDevice, lanes: &mut [f64], notes: &[TimedNote], block: usize) -> f64 {
    let (head, rest) = lanes.split_at_mut(FRAMES);
    let mut frame = Block {
        lanes: [head, rest],
        notes,
        context: context(block),
    };
    device.process(&mut frame);
    lanes.iter().map(|x| x.abs()).fold(0.0, f64::max)
}

/// Mean and slowest per block, each its least over [`PASSES`] fresh runs, warmed 32 blocks.
fn timed(set: &[(usize, f64)]) -> (Duration, Duration, f64) {
    let mut least = vec![Duration::MAX; BLOCKS];
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut notes = Vec::with_capacity(64);
    let mut loudest = 0.0_f64;
    for _ in 0..PASSES {
        let mut device = built(set);
        for block in 0..32 {
            notes_for(block, &mut notes);
            run(device.as_mut(), &mut lanes, &notes, block);
        }
        for (slot, block) in least.iter_mut().zip(32..32 + BLOCKS) {
            notes_for(block - 32 + 1, &mut notes);
            let started = Instant::now();
            loudest = loudest.max(run(device.as_mut(), &mut lanes, &notes, block));
            *slot = (*slot).min(started.elapsed());
        }
    }
    let total: Duration = least.iter().sum();
    let slowest = least.iter().copied().max().unwrap_or_default();
    (total / u32::try_from(BLOCKS).unwrap_or(1), slowest, loudest)
}

#[test]
fn grain_layers_runs_within_its_budget_at_its_heaviest() {
    let period = Duration::from_secs_f64(FRAMES as f64 / RATE);
    let mut report = Vec::new();
    let mut heaviest_figures = None;
    // ⛔ **The heaviest is the Grain Cap at its own ceiling**, read from the spec, so a ceiling
    // moved moves the measurement with it; the rest are figures for the closeout.
    let ceiling = registry::find("grain_layers")
        .map(|spec| spec.params[at("grain_cap")].max)
        .expect("on the roster");
    let ladder = [
        (
            format!("High, {ceiling} grains (the heaviest)"),
            2.0,
            ceiling,
        ),
        ("High, 48 grains (the default cap)".to_owned(), 2.0, 48.0),
        ("High, 32 grains".to_owned(), 2.0, 32.0),
        (format!("Normal, {ceiling} grains"), 1.0, ceiling),
        (format!("Draft, {ceiling} grains"), 0.0, ceiling),
    ];
    for (name, quality, cap) in ladder {
        let (mean, slowest, loudest) = timed(&heaviest(quality, cap));
        let share = mean.as_secs_f64() / period.as_secs_f64() * 100.0;
        report.push(format!(
            "Wavelyne Grain Layers — {name}: mean {:.1} µs ({share:.2} % of a 128-frame block), \
             slowest {:.1} µs, peak {loudest:.3}",
            mean.as_secs_f64() * 1e6,
            slowest.as_secs_f64() * 1e6
        ));
        assert!(
            loudest > 1e-3 && loudest.is_finite(),
            "{name} made no sound: {loudest}"
        );
        if heaviest_figures.is_none() {
            heaviest_figures = Some((mean, slowest));
        }
    }
    println!("{}", report.join("\n"));
    let (mean, slowest) = heaviest_figures.expect("measured");
    assert!(
        mean < testing::budget_line(period / 4, period),
        "⛔ the heaviest setting took over {} on average:\n{}",
        testing::budget_words("a quarter of a block"),
        report.join("\n")
    );
    assert!(
        slowest < period || !testing::a_slow_block_fails(),
        "⛔ the heaviest setting had a block over its period:\n{}",
        report.join("\n")
    );
}

#[test]
fn grain_layers_allocates_nothing_on_its_paths_at_the_grain_cap() {
    // ⛔ TASK-464's Verify. ⚠ Sixteen voices on eight layers at 400 grains a second of 500 ms
    // want some 25,600 grains sounding — two hundred times what the pool holds at its ceiling —
    // so every block here is played with the pool full and shedding.
    for quality in [0.0, 1.0, 2.0] {
        let set = heaviest(quality, 512.0);
        let mut device = built(&set);
        let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
        let mut notes = Vec::with_capacity(64);
        // ⚠ Warmed outside the window: the first blocks are the build's, not the audio thread's.
        for block in 0..8 {
            notes_for(block, &mut notes);
            run(device.as_mut(), &mut lanes, &notes, block);
        }
        let mut scripts: Vec<Vec<TimedNote>> = Vec::with_capacity(600);
        for block in 0..600 {
            let mut these = Vec::with_capacity(64);
            notes_for(block, &mut these);
            scripts.push(these);
        }
        let quality_index = at("quality");
        let drill = at("drill");
        let (allocated, freed) = counted(|| {
            for (block, script) in scripts.iter().enumerate() {
                // ⚠ A knob turned mid-stream, as the swap does: the drill swept, the tier moved.
                if block % 37 == 0 {
                    device.set_param(drill, (block % 100) as f64);
                }
                if block == 300 {
                    device.set_param(quality_index, (quality + 1.0) % 3.0);
                }
                run(device.as_mut(), &mut lanes, script, block + 8);
            }
        });
        assert_eq!(
            (allocated, freed),
            (0, 0),
            "⛔ quality {quality}: the audio thread allocated {allocated} and freed {freed} times"
        );
    }
    // ⚠ And the counter counts: an allocation inside the window is seen.
    let (seen, _) = counted(|| {
        let held: Vec<u8> = Vec::with_capacity(16);
        std::hint::black_box(&held);
    });
    assert_eq!(seen, 1);
}

#[test]
fn grain_layers_reports_its_latency() {
    // ⛔ None: a grain is read the frame its note is struck, and nothing reads ahead.
    for (quality, cap) in [(0.0, 32.0), (1.0, 256.0), (2.0, 512.0)] {
        let device = built(&heaviest(quality, cap));
        assert_eq!(device.latency_samples(), 0, "quality {quality}");
        assert_eq!(device.reads_ahead_frames(), 0);
    }
}
