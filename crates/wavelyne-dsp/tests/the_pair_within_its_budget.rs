//! ⛔⛔ **THE LOW-END PAIR WITHIN ITS BUDGETS** — TASK-613 (PRD § 7, *The flagship devices
//! (M11–M18)*: each device's CPU at its heaviest setting, no allocation, its latency reported).
//!
//! **Wavelyne Sub** at its heaviest — Sub 2 at **Best** (the phase vocoder), in stereo, Tone's
//! Rectifier at 100 % oversampled 4×, Steady at 100 %, Low Mute on, Sub 1 tracking — and
//! **Wavelyne Width** at its heaviest — every band at 200 %, Strength 10, linked (the floor's
//! high-pass running), level match on — each run for two seconds in 128-frame blocks at 48 kHz on
//! a bass with a moving pitch, its time per block measured and printed. ⛔ The line is the devices'
//! (wave one's, `wave_one_within_its_budget.rs`): the mean under a quarter of the block's period
//! and no block over the whole of it. ⚠ Each device runs [`PASSES`] times, fresh, and each block
//! counts its least time over the passes — the machine is shared, at half its threads (the
//! owner's rule), and what the extra passes take away is the scheduler's.
//!
//! ⚠ The no-allocation half is `wavelyne-audio`'s `audio_thread.rs`
//! (`the_low_end_pair_allocates_nothing_on_its_own_paths` and the roster sweeps); the PDC half
//! is `the_low_end_pair_keeps_time.rs` there; the latency each declares is asserted here.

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

use std::time::{Duration, Instant};

use wavelyne_dsp::device::{Block, Context, StockDevice, CHANNELS};
use wavelyne_dsp::registry;
use wavelyne_dsp::testing;

const RATE: f64 = 48_000.0;
const FRAMES: usize = 128;
const BLOCKS: usize = 750;
/// Fresh runs per device; each block keeps its least time.
const PASSES: usize = 5;

/// The device built with `set` (by id) over its defaults.
fn heaviest(type_id: &str, set: &[(&str, f64)]) -> Box<dyn StockDevice> {
    let spec = registry::find(type_id).expect("on the roster");
    let saved: Vec<(usize, f64)> = set
        .iter()
        .map(|(id, value)| (spec.index_of(id).expect("a control"), *value))
        .collect();
    registry::build_with(type_id, &saved, RATE, FRAMES).expect("it builds")
}

/// Wavelyne Sub at its heaviest.
const SUB_HEAVIEST: &[(&str, f64)] = &[
    ("quality", 0.0),
    ("sub2_on", 1.0),
    ("stereo", 1.0),
    ("sub2_gain", 0.0),
    ("smooth", 50.0),
    ("tone", 100.0),
    ("character", 3.0),
    ("oversample", 1.0),
    ("steady", 100.0),
    ("low_mute", 1.0),
    ("sub1_gain", 0.0),
];

/// Wavelyne Width at its heaviest.
const WIDTH_HEAVIEST: &[(&str, f64)] = &[
    ("low_width", 200.0),
    ("mid_width", 200.0),
    ("high_width", 200.0),
    ("strength", 10.0),
    ("link", 1.0),
    ("crossover1", 120.0),
    ("level_match", 1.0),
];

/// Mean and slowest time per block over `BLOCKS`, each block its least over [`PASSES`] passes,
/// each pass a fresh device warmed for 32 blocks first.
fn timed(type_id: &str, set: &[(&str, f64)]) -> (Duration, Duration) {
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut phase = 0.0_f64;
    let mut least = vec![Duration::MAX; BLOCKS];
    for _ in 0..PASSES {
        let mut device = heaviest(type_id, set);
        for block in 0..32 + BLOCKS {
            // A bass whose pitch glides between 41 and 65 Hz every second, a little apart per side.
            for n in 0..FRAMES {
                #[allow(clippy::cast_precision_loss)]
                let t = (block * FRAMES + n) as f64 / RATE;
                let hz = 53.0 + 12.0 * (core::f64::consts::TAU * 0.5 * t).sin();
                phase += hz / RATE;
                let x = 0.4 * (core::f64::consts::TAU * phase).sin()
                    + 0.1 * (core::f64::consts::TAU * phase * 3.0).sin();
                lanes[n] = x;
                lanes[FRAMES + n] = 0.9 * x;
            }
            let (head, rest) = lanes.split_at_mut(FRAMES);
            let mut frame = Block {
                lanes: [head, rest],
                notes: &[],
                context: Context {
                    sample_rate: RATE,
                    rolling: true,
                    ..Context::default()
                },
            };
            let started = Instant::now();
            device.process(&mut frame);
            let took = started.elapsed();
            if block >= 32 {
                least[block - 32] = least[block - 32].min(took);
            }
        }
    }
    let total: Duration = least.iter().sum();
    let slowest = least.iter().copied().max().unwrap_or_default();
    (total / u32::try_from(BLOCKS).unwrap_or(1), slowest)
}

/// ⛔⛔ **TASK-613's Verify: each device's CPU at its heaviest, measured and held to the line.**
#[test]
fn the_pair_runs_within_its_budget_at_its_heaviest() {
    #[allow(clippy::cast_precision_loss)]
    let period = Duration::from_secs_f64(FRAMES as f64 / RATE);
    let mut report = Vec::new();
    let mut failures = Vec::new();
    for (name, type_id, set) in [
        (
            "Wavelyne Sub (Best, stereo, Rectifier 100 % at 4×, Steady 100 %, Low Mute)",
            "sub",
            SUB_HEAVIEST,
        ),
        (
            "Wavelyne Width (every band 200 %, Strength 10, linked, level match)",
            "width",
            WIDTH_HEAVIEST,
        ),
    ] {
        let (mean, slowest) = timed(type_id, set);
        let share = mean.as_secs_f64() / period.as_secs_f64() * 100.0;
        report.push(format!(
            "{name}: mean {:.1} µs ({share:.2} % of a 128-frame block), slowest {:.1} µs",
            mean.as_secs_f64() * 1e6,
            slowest.as_secs_f64() * 1e6
        ));
        failures.push((
            name,
            mean < testing::budget_line(period / 4, period),
            slowest < period || !testing::a_slow_block_fails(),
        ));
    }
    println!("{}", report.join("\n"));
    for (name, mean_ok, slowest_ok) in failures {
        assert!(
            mean_ok,
            "⛔ {name} is over {}:\n{}",
            testing::budget_words("a quarter of the block"),
            report.join("\n")
        );
        assert!(
            slowest_ok,
            "⛔ {name} had a block over its period:\n{}",
            report.join("\n")
        );
    }
}

/// ⛔ **Each one's latency, reported**: Sub its band sub's method's (Best a frame, Balanced half
/// a grain; Light, which had none, is retired and opens on Balanced) plus Tone's oversampler
/// while it is on; Width none.
#[test]
fn the_pair_reports_its_latency() {
    let best = heaviest("sub", &[("quality", 0.0)]).latency_samples();
    let balanced = heaviest("sub", &[("quality", 1.0)]).latency_samples();
    let saved_on_light = heaviest("sub", &[("quality", 2.0)]).latency_samples();
    let oversampled =
        heaviest("sub", &[("quality", 1.0), ("oversample", 1.0)]).latency_samples() - balanced;
    assert_eq!(best, 2_048, "Best declared {best}");
    assert_eq!(balanced, 1_442, "Balanced declared {balanced}");
    assert_eq!(
        saved_on_light, balanced,
        "a project saved on Light opens on Balanced"
    );
    assert!(oversampled > 0, "Tone's oversampler declared nothing");
    assert_eq!(
        heaviest("sub", &[("quality", 0.0), ("oversample", 1.0)]).latency_samples(),
        best + oversampled
    );
    assert_eq!(heaviest("width", WIDTH_HEAVIEST).latency_samples(), 0);
}
