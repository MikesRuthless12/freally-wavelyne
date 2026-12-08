//! ⛔⛔ **THE TWO COMPRESSORS WITHIN THEIR BUDGETS** — TASK-622 and TASK-623 (PRD § 7, *The
//! flagship devices (M11–M18)*: each device's CPU at its heaviest setting, no allocation, its
//! latency reported).
//!
//! **Wavelyne Compressor** at its heaviest — the optical circuit (its two-stage cell solved every
//! sample), mid and side apart with a filtered link, all six side-chain bands on, the programme
//! release and the auto threshold, a hold, the expander and the upward expansion, the gain stage
//! oversampled 16× with the Sheen colour inside it, the guard, the hum, the make-up balanced and a
//! 20 ms lookahead — and **Wavelyne Bus Compressor** at its heaviest — the mastering mode with
//! both paths, the ratio leaning on the loudness curve, depth timing, the 3 dB/oct key high-pass,
//! the analogue switch and both colours. Each runs for two seconds in 128-frame blocks at 48 kHz;
//! its time per block is measured and printed. ⛔ The line is the devices' (wave one's): the mean
//! under a quarter of the block's period and no block over the whole of it. ⚠ Each runs
//! [`PASSES`] times, fresh, and each block counts its least time over the passes — the machine is
//! shared, at half its threads (the owner's rule), and what the extra passes take away is the
//! scheduler's.
//!
//! ⚠ The no-allocation half is `wavelyne-audio`'s `audio_thread.rs`
//! (`the_flagship_compressors_allocate_nothing_on_any_path`); the latency each declares is
//! asserted here.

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

/// Wavelyne Compressor at its heaviest.
const COMPRESSOR_HEAVIEST: &[(&str, f64)] = &[
    ("cell", 1.0),
    ("threshold", -30.0),
    ("ratio", 6.0),
    ("channel_mode", 1.0),
    ("stereo_link", 50.0),
    ("link_filter", 3.0),
    ("key_shape1", 1.0),
    ("key_shape2", 2.0),
    ("key_shape3", 3.0),
    ("key_shape4", 8.0),
    ("key_shape5", 6.0),
    ("key_shape6", 7.0),
    ("key_place3", 1.0),
    ("key_place4", 2.0),
    ("auto_release", 1.0),
    ("auto_threshold", 1.0),
    ("hold", 50.0),
    ("expander_threshold", -60.0),
    ("upward_expansion", 20.0),
    ("oversampling", 4.0),
    ("character", 5.0),
    ("drive", 9.0),
    ("clip_guard", 1.0),
    ("circuit_noise", 3.0),
    ("makeup", 6.0),
    ("makeup_balance", 40.0),
    ("lookahead_max", 20.0),
    ("lookahead", 10.0),
];

/// ⛔ Wavelyne Compressor's **Three-Band** style at its heaviest (TASK-636, after the follow-ups
/// appended it): three bands compressed up and down on Wavelyne Multiband's engine, its top
/// oversampling (16×, which the engine runs at 4×), the longest lookahead, mid and side apart with
/// a filtered link, all six side-chain bands on, the upward depth, the output stage.
const THREE_BAND_HEAVIEST: &[(&str, f64)] = &[
    ("style", 10.0),
    ("threshold", -30.0),
    ("ratio", 6.0),
    ("channel_mode", 1.0),
    ("stereo_link", 50.0),
    ("link_filter", 3.0),
    ("key_shape1", 1.0),
    ("key_shape2", 2.0),
    ("key_shape3", 3.0),
    ("key_shape4", 8.0),
    ("key_shape5", 6.0),
    ("key_shape6", 7.0),
    ("key_place3", 1.0),
    ("key_place4", 2.0),
    ("exaggerate", 100.0),
    ("range", 30.0),
    ("oversampling", 4.0),
    ("makeup", 6.0),
    ("makeup_balance", 40.0),
    ("lookahead_max", 20.0),
    ("lookahead", 10.0),
];

/// Wavelyne Bus Compressor at its heaviest.
const BUS_HEAVIEST: &[(&str, f64)] = &[
    ("mode", 1.0),
    ("threshold", -30.0),
    ("peak_offset", 6.0),
    ("ratio_shape", 4.0),
    ("ratio_shape_amount", 80.0),
    ("depth_timing", 50.0),
    ("sidechain_slope", 2.0),
    ("analogue", 1.0),
    ("low_colour", 1.0),
    ("high_colour", 1.0),
    ("topology", 1.0),
];

/// Mean and slowest time per block over `BLOCKS`, each block its least over [`PASSES`] passes,
/// each pass a fresh device warmed for 32 blocks first.
fn timed(type_id: &str, set: &[(&str, f64)]) -> (Duration, Duration) {
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut least = vec![Duration::MAX; BLOCKS];
    for _ in 0..PASSES {
        let mut device = heaviest(type_id, set);
        for block in 0..32 + BLOCKS {
            // A drum-ish programme: a decaying low thump every quarter second over a steady
            // chord, a little apart per side.
            for n in 0..FRAMES {
                #[allow(clippy::cast_precision_loss)]
                let t = (block * FRAMES + n) as f64 / RATE;
                let hit = (t % 0.25) / 0.06;
                let x = 0.6 * (core::f64::consts::TAU * 60.0 * t).sin() * (-hit).exp()
                    + 0.15 * (core::f64::consts::TAU * 330.0 * t).sin()
                    + 0.08 * (core::f64::consts::TAU * 2_750.0 * t).sin();
                lanes[n] = x;
                lanes[FRAMES + n] = 0.85 * x;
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

/// ⛔⛔ **Each device's CPU at its heaviest, measured and held to the line.**
#[test]
fn the_compressors_run_within_their_budget_at_their_heaviest() {
    #[allow(clippy::cast_precision_loss)]
    let period = Duration::from_secs_f64(FRAMES as f64 / RATE);
    let mut report = Vec::new();
    let mut failures = Vec::new();
    for (name, type_id, set) in [
        (
            "Wavelyne Compressor (opto, mid/side, six key bands, 16x with Sheen, every auto)",
            "compressor",
            COMPRESSOR_HEAVIEST,
        ),
        (
            "Wavelyne Compressor Three-Band (16x run at 4x, mid/side, six key bands, 20 ms)",
            "compressor",
            THREE_BAND_HEAVIEST,
        ),
        (
            "Wavelyne Bus Compressor (mastering, loudness lean, 3 dB/oct key, colours, feed-back)",
            "bus_compressor",
            BUS_HEAVIEST,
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

/// ⛔ **Each one's latency at its heaviest, reported**: the compressor's Lookahead Max (20 ms,
/// 960 samples) plus the 16× oversampler's round trip (60 samples); the bus compressor none.
#[test]
fn the_compressors_report_their_latency() {
    let compressor = heaviest("compressor", COMPRESSOR_HEAVIEST).latency_samples();
    assert_eq!(compressor, 960 + 60);
    let bus = heaviest("bus_compressor", BUS_HEAVIEST).latency_samples();
    assert_eq!(bus, 0);
    let three_band = heaviest("compressor", THREE_BAND_HEAVIEST).latency_samples();
    println!(
        "Wavelyne Compressor at its heaviest: {compressor} samples; its Three-Band style: \
         {three_band}; Wavelyne Bus Compressor: {bus}"
    );
}
