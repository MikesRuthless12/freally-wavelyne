//! ⛔⛔ **WAVELYNE LIMITER WITHIN ITS BUDGET** — TASK-624 (PRD § 7, *The flagship devices
//! (M11–M18)*: each device's CPU at its heaviest setting, no allocation, its latency reported).
//!
//! At its two heaviest: **wideband** — Dense (its oversampled pre-clip), the true peak read at
//! 32×, the longest look-ahead, both links part-way (no shortcut), an Attack, unity gain, the DC
//! filter and 16-bit dither through the ear-weighted shaping — and **multiband** — five bands,
//! each with its own 32× detector, half separation, every priority set, the guard, the same
//! requantiser. Each runs two seconds in 128-frame blocks at 48 kHz on loud programme, its time
//! per block measured and printed. ⛔ The line is the devices' (wave one's): the mean under a
//! quarter of the block's period and no block over the whole of it. ⚠ Each runs [`PASSES`]
//! times, fresh, and each block keeps its least time over the passes — the machine is shared,
//! and what the extra passes take away is the scheduler's.
//!
//! ⚠ The no-allocation half is `wavelyne-audio`'s `audio_thread.rs`
//! (`the_limiter_allocates_nothing_on_its_own_paths` and the roster sweeps).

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
/// Fresh runs per setting; each block keeps its least time.
const PASSES: usize = 5;

/// The limiter built with `set` (by id) over its defaults.
fn built(set: &[(&str, f64)]) -> Box<dyn StockDevice> {
    let spec = registry::find("limiter").expect("on the roster");
    let saved: Vec<(usize, f64)> = set
        .iter()
        .map(|(id, value)| (spec.index_of(id).expect("a control"), *value))
        .collect();
    registry::build_with("limiter", &saved, RATE, FRAMES).expect("it builds")
}

/// Every stage the wideband path has, at its dearest.
const WIDEBAND_HEAVIEST: &[(&str, f64)] = &[
    ("character", 5.0),
    ("oversample", 5.0),
    ("lookahead", 10.0),
    ("gain", 12.0),
    ("attack", 50.0),
    ("transient_link", 50.0),
    ("release_link", 50.0),
    ("unity_gain", 1.0),
    ("dc_filter", 1.0),
    ("bit_depth", 5.0),
    ("dither", 1.0),
    ("noise_shaping", 3.0),
];

/// The multiband mode at its dearest.
const MULTIBAND_HEAVIEST: &[(&str, f64)] = &[
    ("multiband", 1.0),
    ("character", 6.0),
    ("oversample", 5.0),
    ("lookahead", 10.0),
    ("gain", 12.0),
    ("separation", 50.0),
    ("band1_priority", 3.0),
    ("band2_priority", -3.0),
    ("band3_gain", 2.0),
    ("band4_priority", 6.0),
    ("priority_link", 1.0),
    ("transient_link", 50.0),
    ("release_link", 50.0),
    ("dc_filter", 1.0),
    ("bit_depth", 5.0),
    ("dither", 1.0),
    ("noise_shaping", 3.0),
];

/// ⛔ The multiband mode with its split in **linear phase** (the follow-ups' Crossover Phase,
/// TASK-636): the same as [`MULTIBAND_HEAVIEST`], each frame analysed once and every band
/// resynthesised from it.
const MULTIBAND_LINEAR_HEAVIEST: &[(&str, f64)] = &[
    ("multiband", 1.0),
    ("crossover_phase", 1.0),
    ("character", 6.0),
    ("oversample", 5.0),
    ("lookahead", 10.0),
    ("gain", 12.0),
    ("separation", 50.0),
    ("band1_priority", 3.0),
    ("band2_priority", -3.0),
    ("band3_gain", 2.0),
    ("band4_priority", 6.0),
    ("priority_link", 1.0),
    ("transient_link", 50.0),
    ("release_link", 50.0),
    ("dc_filter", 1.0),
    ("bit_depth", 5.0),
    ("dither", 1.0),
    ("noise_shaping", 3.0),
];

/// Mean and slowest time per block over `BLOCKS`, each block its least over [`PASSES`] passes,
/// each pass a fresh device warmed for 32 blocks first.
fn timed(set: &[(&str, f64)]) -> (Duration, Duration) {
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut least = vec![Duration::MAX; BLOCKS];
    for _ in 0..PASSES {
        let mut device = built(set);
        for block in 0..32 + BLOCKS {
            // Loud programme: a kick-like thump every half second, a bass line and a hat.
            for n in 0..FRAMES {
                let at = block * FRAMES + n;
                #[allow(clippy::cast_precision_loss)]
                let t = at as f64 / RATE;
                #[allow(clippy::cast_precision_loss)]
                let since_hit = (at % 24_000) as f64 / RATE;
                let thump = (-since_hit * 30.0).exp() * (core::f64::consts::TAU * 55.0 * t).sin();
                let bass = 0.4 * (core::f64::consts::TAU * 82.0 * t).sin();
                let hat = 0.1 * (core::f64::consts::TAU * 9_000.0 * t).sin();
                let x = thump + bass + hat;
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

/// ⛔⛔ **TASK-624: the limiter's CPU at its heaviest, measured and held to the line.**
#[test]
fn the_limiter_runs_within_its_budget_at_its_heaviest() {
    #[allow(clippy::cast_precision_loss)]
    let period = Duration::from_secs_f64(FRAMES as f64 / RATE);
    let mut report = Vec::new();
    let mut failures = Vec::new();
    for (name, set) in [
        (
            "Wavelyne Limiter wideband (Dense, 32×, 10 ms, links apart, unity, DC, 16-bit ear-weighted dither)",
            WIDEBAND_HEAVIEST,
        ),
        (
            "Wavelyne Limiter multiband (five 32× bands, half separation, priorities, guard, dither)",
            MULTIBAND_HEAVIEST,
        ),
        (
            "Wavelyne Limiter multiband, linear phase (five 32× bands, a 4,096 frame, guard, dither)",
            MULTIBAND_LINEAR_HEAVIEST,
        ),
    ] {
        let (mean, slowest) = timed(set);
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

/// ⛔ **Its latency per mode, reported**: the look-ahead, and the static clipper's 4× round trip
/// (48 samples) where one runs — Dense's pre-clip, the multiband mode's guard.
#[test]
fn the_limiter_reports_its_latency_per_mode() {
    let wide = built(&[("lookahead", 10.0)]).latency_samples();
    let dense = built(&[("lookahead", 10.0), ("character", 5.0)]).latency_samples();
    let multiband = built(&[("lookahead", 10.0), ("multiband", 1.0)]).latency_samples();
    assert_eq!(wide, 480);
    assert_eq!(dense, 480 + 48);
    assert_eq!(multiband, 480 + 48);
    assert_eq!(built(WIDEBAND_HEAVIEST).latency_samples(), 480 + 48);
    assert_eq!(built(MULTIBAND_HEAVIEST).latency_samples(), 480 + 48);
    assert_eq!(
        built(MULTIBAND_LINEAR_HEAVIEST).latency_samples(),
        480 + 48 + 4_096
    );
}
