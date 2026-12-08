//! ⛔⛔ **WAVELYNE VOICE CHANGER WITHIN ITS BUDGET** — TASK-650 (PRD § 7, *The flagship devices
//! (M11–M18)*: each device's CPU at its heaviest setting, no allocation, its latency reported).
//!
//! At its heaviest — two octaves up (the most grains laid over one another), the formants a
//! full octave down and linked (every grain read between samples and laid two periods long), the
//! drive full and the mix half, in each latency mode — run for two seconds in 128-frame blocks
//! at 48 kHz on a sung vowel gliding through an octave, with a pass of noise (no pitch: YIN reads
//! every lag, its slowest frame), its time per block measured and printed. ⛔ The line is the
//! devices' (wave one's, `wave_one_within_its_budget.rs`): the mean under a quarter of the
//! block's period and no block over the whole of it. ⚠ Each setting runs [`PASSES`] times, fresh,
//! and each block counts its least time over the passes — the machine is shared, and what the
//! extra passes take away is the scheduler's.
//!
//! ⚠ The no-allocation half is `wavelyne-audio`'s `audio_thread.rs`
//! (`wavelyne_voice_changer_allocates_nothing_on_its_own_paths`); the latency each mode declares
//! is asserted here and measured in `devices::voice_changer`'s tests and the gate suite.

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

/// The device built with `set` (by id) over its defaults.
fn built(set: &[(&str, f64)]) -> Box<dyn StockDevice> {
    let spec = registry::find("voice_changer").expect("on the roster");
    let saved: Vec<(usize, f64)> = set
        .iter()
        .map(|(id, value)| (spec.index_of(id).expect("a control"), *value))
        .collect();
    registry::build_with("voice_changer", &saved, RATE, FRAMES).expect("it builds")
}

/// Its heaviest: two octaves up, the formants an octave down and linked, drive full, mix half.
const HEAVIEST: &[(&str, f64)] = &[
    ("pitch", 24.0),
    ("formant", -12.0),
    ("formant_link", 1.0),
    ("drive", 100.0),
    ("mix", 50.0),
];

/// Mean and slowest time per block over `BLOCKS`, each block its least over [`PASSES`] passes,
/// each pass a fresh device warmed for 32 blocks first. The first half sings, the second is noise.
fn timed(set: &[(&str, f64)]) -> (Duration, Duration) {
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut least = vec![Duration::MAX; BLOCKS];
    for _ in 0..PASSES {
        let mut device = built(set);
        let mut phase = 0.0_f64;
        let mut noise = 0x2545_f491_4f6c_dd1d_u64;
        for block in 0..32 + BLOCKS {
            for n in 0..FRAMES {
                #[allow(clippy::cast_precision_loss)]
                let t = (block * FRAMES + n) as f64 / RATE;
                let x = if block < 32 + BLOCKS / 2 {
                    // A voice gliding between 110 and 220 Hz every two seconds.
                    let hz = 110.0 * (1.0 + 0.5 * (1.0 - (core::f64::consts::PI * t).cos()));
                    phase = (phase + hz / RATE).fract();
                    (1..=16)
                        .map(|k| {
                            let k = f64::from(k);
                            (core::f64::consts::TAU * k * phase).sin() / k
                        })
                        .sum::<f64>()
                        * 0.15
                } else {
                    noise ^= noise << 13;
                    noise ^= noise >> 7;
                    noise ^= noise << 17;
                    #[allow(clippy::cast_precision_loss)]
                    let unit = (noise >> 11) as f64 / (1_u64 << 53) as f64;
                    0.3 * (unit * 2.0 - 1.0)
                };
                lanes[n] = x;
                lanes[FRAMES + n] = x;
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

/// ⛔⛔ **Its CPU at its heaviest, measured and held to the line**, in both latency modes.
#[test]
fn the_voice_changer_runs_within_its_budget_at_its_heaviest() {
    #[allow(clippy::cast_precision_loss)]
    let period = Duration::from_secs_f64(FRAMES as f64 / RATE);
    let low: Vec<(&str, f64)> = HEAVIEST
        .iter()
        .copied()
        .chain([("low_latency", 1.0)])
        .collect();
    let monotone: Vec<(&str, f64)> = HEAVIEST
        .iter()
        .copied()
        .chain([("mode", 2.0), ("pitch", -24.0)])
        .collect();
    let mut report = Vec::new();
    let mut failures = Vec::new();
    for (name, set) in [
        ("Shift +24, formant −12 linked, drive 100, mix 50", HEAVIEST),
        ("the same, low latency", &low[..]),
        (
            "Monotone two octaves down, formant −12 linked",
            &monotone[..],
        ),
    ] {
        let (mean, slowest) = timed(set);
        let share = mean.as_secs_f64() / period.as_secs_f64() * 100.0;
        report.push(format!(
            "Wavelyne Voice Changer, {name}: mean {:.1} µs ({share:.2} % of a 128-frame block), slowest {:.1} µs",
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

/// ⛔ **Its latency, reported**: half a YIN frame, the longest period tracked and its reach in
/// the normal mode (60 Hz); the longest period and its reach twice in the low (100 Hz).
#[test]
fn the_voice_changer_reports_its_latency() {
    assert_eq!(built(&[]).latency_samples(), 1_959);
    assert_eq!(built(&[("low_latency", 1.0)]).latency_samples(), 642);
    assert_eq!(built(HEAVIEST).latency_samples(), 1_959);
}
