//! ⛔⛔ **WAVELYNE WAVETABLE WITHIN ITS BUDGET — THE FIRST BENCH** (Phase M14, TASK-661; TASK-675
//! holds the whole synth to it once the filters, the modulation and the rack are in).
//!
//! **The shape TASK-675 names:** eight voices of three 16-copy unison oscillators, both filters on
//! — 384 oscillator copies a sample — run in 128-frame blocks for two seconds at 48 kHz, its time
//! per block measured and printed. Then, for the record, the same at 2× with a warp in every
//! oscillator (the sync among them, which D9 runs oversampled), and at 4×.
//!
//! ⛔ **The line this first bench states: the mean under HALF the block's period and no block
//! over the whole of it, for TASK-675's shape.** ▶ Measured 2026-11-12 on the owner's shared
//! machine (the E-cores, below-normal priority, seven other builds beside it): mean 38 %, slowest
//! 43 % — the four-point read of each copy each sample, about 20 ns. ⚠ Not yet the devices' quarter
//! (PRD § 7, *The devices (M8–M10)*): TASK-675 holds the whole synth — filters, modulation and
//! rack in — to the PRD's line, and the read across copies is where that speed is (four copies at
//! once). The heavier settings are printed for the record, held to nothing yet. ⚠ Each device runs
//! [`PASSES`] times, fresh, and each block keeps its least time over the passes: the work is the
//! same every pass, so what the extra passes take away is the scheduler's. The machine is the
//! owner's, shared, at below-normal priority beside other builds; the figures, not the line, are
//! what the closeout records.
//!
//! ⚠ **The no-allocation half is `wavelyne-audio`'s `audio_thread.rs`**
//! (`wavelyne_wavetable_allocates_nothing_at_full_polyphony`).

#![allow(clippy::expect_used)]

// ⚠ The crate's own dependencies are not this test binary's — named rather than the lint
// weakened, as `the_gate_suite.rs` does.
use freally_library as _;
use wavelyne_amp as _;
use wavelyne_drumsynth as _;
use wavelyne_studio as _;
use wavelyne_wavetable as _;
use png as _;
use serde as _;
use serde_json as _;
use synth as _;
use thiserror as _;
use toml as _;
use ts_rs as _;

use std::time::{Duration, Instant};

use wavelyne_dsp::device::{Block, Context, NoteMessage, StockDevice, TimedNote, CHANNELS};
use wavelyne_dsp::registry;

const FRAMES: usize = 128;
const BLOCKS: usize = 750;
/// Fresh runs per setting; each block keeps its least time.
const PASSES: usize = 5;

/// The synth built with `set` (by id) over its defaults.
fn synth(set: &[(&str, f64)]) -> Box<dyn StockDevice> {
    let spec = registry::find("wavetable").expect("on the roster");
    let saved: Vec<(usize, f64)> = set
        .iter()
        .map(|(id, value)| (spec.index_of(id).expect("a control"), *value))
        .collect();
    registry::build_with("wavetable", &saved, 48_000.0, FRAMES).expect("it builds")
}

/// Every oscillator on, at sixteen copies, both filters on.
fn heaviest_shape() -> Vec<(&'static str, f64)> {
    let mut set = vec![
        ("voices", 8.0),
        ("filter1_on", 1.0),
        ("filter2_on", 1.0),
        ("filter_routing", 0.0),
        ("filter1_resonance", 60.0),
        ("filter2_resonance", 40.0),
        ("env1_release", 2_000.0),
    ];
    for (on, unison, detune, table) in [
        ("osc1_on", "osc1_unison", "osc1_detune", "osc1_table"),
        ("osc2_on", "osc2_unison", "osc2_detune", "osc2_table"),
        ("osc3_on", "osc3_unison", "osc3_detune", "osc3_table"),
    ] {
        set.extend([(on, 1.0), (unison, 16.0), (detune, 40.0), (table, 5.0)]);
    }
    set.extend([
        ("osc1_position_spread", 50.0),
        ("osc2_position", 40.0),
        ("osc3_position", 80.0),
    ]);
    set
}

/// The same, a warp in every oscillator and the sync among them, at `tier` (1 is 2×, 2 is 4×).
fn warped(tier: f64) -> Vec<(&'static str, f64)> {
    let mut set = heaviest_shape();
    set.extend([
        ("oversampling", tier),
        ("osc1_warp1", 1.0),
        ("osc1_warp1_amount", 40.0),
        ("osc2_warp1", 3.0),
        ("osc2_warp1_amount", 60.0),
        ("osc3_warp1", 19.0),
        ("osc3_warp1_amount", 30.0),
        ("osc3_warp1_source", 1.0),
    ]);
    set
}

fn context(block: usize) -> Context<'static> {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let ticks = ((block * FRAMES) as f64 * 120.0 / 60.0 / 48_000.0 * 960.0) as u64;
    Context {
        sample_rate: 48_000.0,
        tempo_bpm: 120.0,
        ppq: 960,
        rolling: true,
        playhead_ticks: ticks,
        seed: 41,
        ..Context::default()
    }
}

/// Mean and slowest time per block over [`BLOCKS`], each block its least over [`PASSES`] passes,
/// each pass a fresh synth, eight notes held from the first block and one more struck every
/// fifty blocks (a voice stolen each time).
fn timed(set: &[(&str, f64)]) -> (Duration, Duration) {
    let chord: Vec<TimedNote> = (0..8_u8)
        .map(|n| TimedNote {
            frame: u32::from(n) * 5,
            message: NoteMessage::on(40 + n * 5, 0.9),
        })
        .collect();
    let steal = [TimedNote {
        frame: 64,
        message: NoteMessage::on(90, 0.8),
    }];
    let mut least = vec![Duration::MAX; BLOCKS];
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    for _ in 0..PASSES {
        let mut device = synth(set);
        let mut run = |device: &mut Box<dyn StockDevice>, block: usize| {
            let notes: &[TimedNote] = if block == 0 {
                &chord
            } else if block.is_multiple_of(50) {
                &steal
            } else {
                &[]
            };
            let (head, rest) = lanes.split_at_mut(FRAMES);
            let mut frame = Block {
                lanes: [head, rest],
                notes,
                context: context(block),
            };
            device.process(&mut frame);
        };
        for block in 0..32 {
            run(&mut device, block);
        }
        for (slot, block) in least.iter_mut().zip(32..32 + BLOCKS) {
            let started = Instant::now();
            run(&mut device, block);
            *slot = (*slot).min(started.elapsed());
        }
    }
    let total: Duration = least.iter().sum();
    let slowest = least.iter().copied().max().unwrap_or_default();
    (total / u32::try_from(BLOCKS).unwrap_or(1), slowest)
}

#[test]
fn eight_voices_of_three_sixteen_copy_oscillators_run_within_half_the_block() {
    #[allow(clippy::cast_precision_loss)]
    let period = Duration::from_secs_f64(FRAMES as f64 / 48_000.0);
    let share = |time: Duration| time.as_secs_f64() / period.as_secs_f64() * 100.0;
    let mut report = Vec::new();
    let mut failures = Vec::new();
    for (name, set, held) in [
        (
            "TASK-675's shape: 8 voices × 3 oscillators × 16 copies, both filters, 1×",
            heaviest_shape(),
            true,
        ),
        (
            "the same, a warp in each (sync, bend, FM), 2×",
            warped(1.0),
            false,
        ),
        ("the same at 4×", warped(2.0), false),
    ] {
        let (mean, slowest) = timed(&set);
        report.push(format!(
            "{name}: mean {:.1} µs ({:.2} % of a 128-frame block at 48 kHz), slowest {:.1} µs ({:.1} %)",
            mean.as_secs_f64() * 1e6,
            share(mean),
            slowest.as_secs_f64() * 1e6,
            share(slowest)
        ));
        if held && (mean >= period / 2 || slowest >= period) {
            failures.push(name);
        }
    }
    eprintln!("{}", report.join("\n"));
    assert!(
        failures.is_empty(),
        "over budget: {failures:?}\n{}",
        report.join("\n")
    );
}
