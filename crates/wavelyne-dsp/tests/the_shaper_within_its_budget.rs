//! ⛔ **Wavelyne Shaper within its budget at its heaviest** (TASK-649; TASK-655 holds every M13
//! device to its budget).
//!
//! Every one of its eleven shapers on, each in three bands with its follower moving it, the side
//! chain restarting the time shaper through its click guard, the pitch shaper on its longest grain,
//! the filter warm at 24 dB/oct, the crusher with its dither, jitter and darkening, the drive
//! pushed and tilted, a noise per band, the volume gliding, the followers
//! held and pushing the free rates, the hosted comb and reverb running — a mean per
//! 128-frame block, each block its least over five passes, against a quarter of the block's
//! period. And the one spike a curve can cause: the reverb shaper's Clear emptying its hosted
//! reverb in the block its return closes, held to a quarter of the block on its own.
//!
//! ⛔ **At its default quality** (TASK-655, the owner’s rule: a cheaper default, the best kept).
//! The costlier quality it offers — the time shaper’s sinc head, the crusher anti-aliased — is
//! timed on the same setting and printed as what the best costs, never asserted.
//!
//! It prints what each shaper costs on its own as well, for the budget task — never asserted.
//!
//! ⚠ A clock-reading bench: it runs alone (`scripts/cargo-test-parallel.mjs`'s `ALONE`).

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
use wavelyne_dsp::devices::shaper::controls::KIND_IDS;
use wavelyne_dsp::registry;
use wavelyne_dsp::testing;

const RATE: f64 = 48_000.0;
const FRAMES: usize = 128;
const BLOCKS: usize = 750;
const PASSES: usize = 5;

/// The shaper at its heaviest — every shaper on, or only `only` — at its default quality, or
/// (`best`) with the costlier quality it offers: the time shaper on its sinc head, the crusher
/// anti-aliased.
fn heaviest(only: Option<&str>, best: bool) -> Box<dyn StockDevice> {
    let spec = registry::find("shaper").expect("on the roster");
    let id = |name: &str| spec.index_of(name).expect("a control");
    let mut values: Vec<(usize, f64)> = Vec::new();
    for kind in KIND_IDS {
        let on = only.is_none_or(|only| only == kind);
        values.push((id(&format!("{kind}_on")), if on { 1.0 } else { 0.0 }));
        values.push((id(&format!("{kind}_bands")), 1.0));
        values.push((id(&format!("{kind}_follow")), 50.0));
        values.push((id(&format!("{kind}_smoothing")), 2.0));
    }
    values.extend([
        (id("time_trigger"), 2.0),
        (id("time_quality"), if best { 1.0 } else { 0.0 }),
        (id("detector_source"), 1.0),
        (id("pitch_grain"), 2.0),
        (id("filter_character"), 1.0),
        (id("filter_slope"), 2.0),
        (id("crush_anti_alias"), if best { 1.0 } else { 0.0 }),
        (id("crush_dither"), 50.0),
        (id("crush_jitter"), 50.0),
        (id("crush_darken"), 50.0),
        (id("drive_bias"), 20.0),
        (id("drive_tone"), 40.0),
        (id("drive_expand"), 30.0),
        (id("pan_delay_mix"), 50.0),
        (id("pan_random"), 50.0),
        (id("swing"), 30.0),
        // Each noise band its own recipe noise, the volume gliding, the followers held and
        // pushing the free rates.
        (id("noise_mid_type"), 46.0),
        (id("noise_high_type"), 51.0),
        (id("volume_attack"), 20.0),
        (id("volume_release"), 50.0),
        (id("follow_rate"), 1.0),
        (id("follow_hold"), 20.0),
        (id("comb_spread"), 12.0),
    ]);
    registry::build_with("shaper", &values, RATE, FRAMES).expect("it builds")
}

/// The mean and the slowest of `blocks` blocks, each block its least over `passes` — every
/// shaper on, or only `only`.
fn timed(only: Option<&str>, best: bool, passes: usize, blocks: usize) -> (Duration, Duration) {
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let mut key = vec![0.0_f64; FRAMES];
    let mut least = vec![Duration::MAX; blocks];
    for _ in 0..passes {
        let mut device = heaviest(only, best);
        for block in 0..32 + blocks {
            for n in 0..FRAMES {
                #[allow(clippy::cast_precision_loss)]
                let t = (block * FRAMES + n) as f64 / RATE;
                let x = 0.4 * (core::f64::consts::TAU * 110.0 * t).sin()
                    + 0.1 * (core::f64::consts::TAU * 2_300.0 * t).sin();
                lanes[n] = x;
                lanes[FRAMES + n] = 0.9 * x;
                key[n] = if (block * FRAMES + n) % 12_000 < 60 {
                    0.9
                } else {
                    0.0
                };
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
            device.process_keyed(&mut frame, [key.as_slice(), key.as_slice()]);
            let took = started.elapsed();
            if block >= 32 {
                least[block - 32] = least[block - 32].min(took);
            }
        }
    }
    let total: Duration = least.iter().sum();
    let slowest = least.iter().copied().max().unwrap_or_default();
    (total / u32::try_from(blocks).unwrap_or(1), slowest)
}

/// ⛔ **What the reverb shaper's Clear costs the block it lands in**: the hosted `Wavelyne
/// Reverb` emptied after it has run, its least over [`PASSES`].
fn clear_took() -> Duration {
    let mut least = Duration::MAX;
    for _ in 0..PASSES {
        let mut reverb = registry::build("reverb", RATE, FRAMES).expect("it builds");
        let mut lanes = vec![0.25_f64; FRAMES * CHANNELS];
        let (head, rest) = lanes.split_at_mut(FRAMES);
        let mut frame = Block {
            lanes: [head, rest],
            notes: &[],
            context: Context {
                sample_rate: RATE,
                ..Context::default()
            },
        };
        reverb.process(&mut frame);
        let started = Instant::now();
        reverb.reset();
        least = least.min(started.elapsed());
    }
    least
}

#[test]
fn the_shaper_runs_within_its_budget_at_its_heaviest() {
    #[allow(clippy::cast_precision_loss)]
    let period = Duration::from_secs_f64(FRAMES as f64 / RATE);
    // ⚠ What each shaper costs on its own at its heaviest — printed for the budget task (TASK-655),
    // one pass each, never asserted.
    for kind in KIND_IDS {
        let (alone, _) = timed(Some(kind), false, 1, 250);
        println!(
            "  {kind}: {:.1} µs ({:.1} % of a 128-frame block)",
            alone.as_secs_f64() * 1e6,
            alone.as_secs_f64() / period.as_secs_f64() * 100.0
        );
    }
    let (mean, slowest) = timed(None, false, PASSES, BLOCKS);
    let (best, best_slowest) = timed(None, true, PASSES, BLOCKS);
    let share = mean.as_secs_f64() / period.as_secs_f64() * 100.0;
    let clear = clear_took();
    println!(
        "Wavelyne Shaper (every shaper on, three bands each): mean {:.1} µs ({share:.2} % of a \
         128-frame block), slowest {:.1} µs; a reverb Clear adds {:.1} µs to its block",
        mean.as_secs_f64() * 1e6,
        slowest.as_secs_f64() * 1e6,
        clear.as_secs_f64() * 1e6
    );
    // ⛔ The owner's rule (TASK-620's table: a cheaper default, the best kept): the best quality
    // is printed, for the closeout's record, never asserted — a producer who asks for it has
    // chosen to spend it.
    println!(
        "Wavelyne Shaper, the same with the time shaper's sinc head and the crusher anti-aliased \
         [the best, printed]: mean {:.1} µs ({:.2} % of a 128-frame block), slowest {:.1} µs",
        best.as_secs_f64() * 1e6,
        best.as_secs_f64() / period.as_secs_f64() * 100.0,
        best_slowest.as_secs_f64() * 1e6
    );
    assert!(
        mean < testing::budget_line(period / 4, period),
        "Wavelyne Shaper at its heaviest takes {share:.1} % of a 128-frame block, over {}",
        testing::budget_words("a quarter")
    );
    assert!(
        clear < testing::budget_line(period / 4, period),
        "a reverb Clear takes {:.1} µs, over {}",
        clear.as_secs_f64() * 1e6,
        testing::budget_words("a quarter of a 128-frame block")
    );
}
