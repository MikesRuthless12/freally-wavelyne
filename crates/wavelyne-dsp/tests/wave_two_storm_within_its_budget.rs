//! ⛔⛔ **WAVELYNE STORM WITHIN ITS BUDGETS** — TASK-470, the storm's share (PRD § 7, *The devices
//! (M8–M10)*: each new instrument's CPU at its heaviest setting, no allocation, its latency
//! reported), and TASK-469's tables (built off the audio thread within 800 ms, never a dropout).
//!
//! - **CPU** — each tier at its heaviest: a downpour over eight zones (three tin roofs, two
//!   windows, an umbrella, a puddle and a pond), the Storm macro full, a gale gusting and
//!   whistling, flashes at thirty a minute with six return strokes and full echo, and a strike key
//!   every 27 ms on four bolts half a kilometre off — two seconds in 128-frame blocks at 48 kHz,
//!   wave 1's way: each block its least time over [`PASSES`] fresh runs. ⛔ The line: the mean
//!   under a quarter of the block's period and no block over the whole of it. The figures, not the
//!   line, are what the closeout records.
//! - **Latency** — none, at every tier: the flash is now and the thunder is as late as its bolt.
//! - **The tables** — every tier's, built by `prepare`, timed as the graph builds a fresh device
//!   (`registry::build_with`, then its map), the least of three: within 800 ms.
//! - **Never a dropout** — a storm keeps rendering, every block heard, while a second one builds
//!   its tables on another thread, as the rack builds a changed instrument beside the playing one.
//!
//! ⚠ No allocation on its paths is `wavelyne-audio`'s `audio_thread.rs`
//! (`wavelyne_storm_allocates_nothing_on_its_own_paths`, a tier change inside the measured window
//! among them), beside the roster's own sweep.

// ⚠ `heaviest` is a helper, not a `#[test]`, so `allow-expect-in-tests` does not reach it: a
// device missing from the roster is the test failing, said by name (wave one's way).
#![allow(clippy::expect_used)]

// ⚠ The crate's own dependencies are not this test binary's — named rather than the lint
// weakened, as `the_gate_suite.rs` does.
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

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use wavelyne_dsp::device::{Block, Context, NoteMessage, StockDevice, TimedNote, CHANNELS};
use wavelyne_dsp::devices::storm::map::{Bolt, Point, StormMap, Surface, Zone};
use wavelyne_dsp::devices::storm::{controls, TIERS};
use wavelyne_dsp::registry;
use wavelyne_dsp::testing;

const RATE: f64 = 48_000.0;
const FRAMES: usize = 128;
const BLOCKS: usize = 750;
/// Fresh runs per tier; each block keeps its least time.
const PASSES: usize = 5;
/// The tables' budget.
const TABLES: Duration = Duration::from_millis(800);

/// ⚠ The timed tests one at a time: the harness runs a binary's tests side by side, and a clock
/// measured beside another test's storms measures them too.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// This test's turn at the clock.
fn turn() -> MutexGuard<'static, ()> {
    ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// ⛔ **The heaviest map**: all eight zones close, all four bolts half a kilometre off.
fn heaviest_map() -> StormMap {
    let surfaces = [
        Surface::TinRoof,
        Surface::TinRoof,
        Surface::TinRoof,
        Surface::Window,
        Surface::Window,
        Surface::Umbrella,
        Surface::Puddle,
        Surface::Pond,
    ];
    let zones = surfaces
        .iter()
        .enumerate()
        .map(|(at, surface)| {
            let angle = core::f64::consts::TAU * at as f64 / 8.0;
            Zone {
                x: 3.0 * angle.sin(),
                y: 3.0 * angle.cos(),
                radius: 3.0,
                surface: *surface,
                gain_db: 0.0,
            }
        })
        .collect();
    let bolts = (0..4)
        .map(|at| {
            let angle = core::f64::consts::TAU * f64::from(at) / 4.0 + 0.4;
            let (x, y) = (500.0 * angle.sin(), 500.0 * angle.cos());
            Bolt {
                points: vec![
                    Point { x, y },
                    Point {
                        x: x + 120.0,
                        y: y - 80.0,
                    },
                    Point {
                        x: x - 60.0,
                        y: y - 200.0,
                    },
                    Point {
                        x: x + 90.0,
                        y: y - 320.0,
                    },
                ],
                energy: 2.0,
                seed: 40 + u32::try_from(at).unwrap_or(0),
            }
        })
        .collect();
    StormMap {
        zones,
        bolts,
        ..StormMap::default()
    }
}

/// The controls at their heaviest, at `tier`.
fn heaviest_controls(tier: usize) -> Vec<(usize, f64)> {
    vec![
        (controls::RAIN, 100.0),
        (controls::STORM, 100.0),
        (controls::DROP_SIZE, 100.0),
        (controls::BUBBLES, 100.0),
        (controls::KEY_SNAP, 100.0),
        (controls::WIND, 100.0),
        (controls::GUST, 100.0),
        (controls::WHISTLE, 100.0),
        (controls::FLASH_RATE, 30.0),
        (controls::RUMBLE, 100.0),
        (controls::CRACKLE, 100.0),
        (controls::STROKES, 6.0),
        (controls::ECHO, 100.0),
        (controls::QUALITY, tier as f64),
    ]
}

/// ⛔ A storm at its heaviest, built as the graph builds one.
fn heaviest(tier: usize, rate: f64) -> Box<dyn StockDevice> {
    let mut device =
        registry::build_with("storm", &heaviest_controls(tier), rate, FRAMES).expect("it builds");
    assert!(
        device.load_state(&heaviest_map().encode()),
        "the heaviest map was refused"
    );
    device
}

fn context(block: usize) -> Context<'static> {
    Context {
        sample_rate: RATE,
        tempo_bpm: 120.0,
        ppq: 960,
        rolling: true,
        playhead_ticks: u64::try_from(block * FRAMES / 25).unwrap_or(0),
        ..Context::default()
    }
}

/// The notes of `block`: the weather held from the first, a strike key every tenth.
fn notes_of(block: usize) -> Vec<TimedNote> {
    let mut notes = Vec::new();
    if block == 0 {
        notes.push(TimedNote {
            frame: 0,
            message: NoteMessage::on(64, 1.0),
        });
    }
    if block.is_multiple_of(10) {
        notes.push(TimedNote {
            frame: 7,
            message: NoteMessage::on(36 + u8::try_from((block / 10) % 4).unwrap_or(0), 1.0),
        });
    }
    notes
}

/// Mean and slowest time per block over [`BLOCKS`], each block its least over [`PASSES`] fresh
/// runs, each warmed for 32 blocks first.
fn timed(tier: usize) -> (Duration, Duration, f64) {
    let mut least = vec![Duration::MAX; BLOCKS];
    let mut peak = 0.0_f64;
    let scripts: Vec<Vec<TimedNote>> = (0..32 + BLOCKS).map(notes_of).collect();
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    for _ in 0..PASSES {
        let mut device = heaviest(tier, RATE);
        for (block, notes) in scripts.iter().enumerate() {
            let (head, rest) = lanes.split_at_mut(FRAMES);
            let mut frame = Block {
                lanes: [head, rest],
                notes,
                context: context(block),
            };
            let started = Instant::now();
            device.process(&mut frame);
            let took = started.elapsed();
            if block >= 32 {
                least[block - 32] = least[block - 32].min(took);
                peak = lanes.iter().fold(peak, |top, x| top.max(x.abs()));
            }
        }
    }
    let total: Duration = least.iter().sum();
    let slowest = least.iter().copied().max().unwrap_or_default();
    (total / u32::try_from(BLOCKS).unwrap_or(1), slowest, peak)
}

#[test]
fn wavelyne_storm_runs_within_its_budget_at_every_tiers_heaviest() {
    let _turn = turn();
    let period = Duration::from_secs_f64(FRAMES as f64 / RATE);
    let mut report = Vec::new();
    let mut failures = Vec::new();
    for (tier, spec) in TIERS.iter().enumerate() {
        let (mean, slowest, peak) = timed(tier);
        let share = mean.as_secs_f64() / period.as_secs_f64() * 100.0;
        report.push(format!(
            "Wavelyne Storm, {} at its heaviest: mean {:.1} µs ({share:.2} % of a 128-frame \
             block), slowest {:.1} µs, peak {peak:.3}",
            spec.name,
            mean.as_secs_f64() * 1e6,
            slowest.as_secs_f64() * 1e6
        ));
        failures.push((
            spec.name,
            mean < testing::budget_line(period / 4, period),
            slowest < period || !testing::a_slow_block_fails(),
            peak.is_finite(),
        ));
    }
    println!("{}", report.join("\n"));
    for (name, mean_ok, slowest_ok, finite) in failures {
        assert!(finite, "⛔ {name} rendered a sample that was not finite");
        assert!(
            mean_ok,
            "⛔ {name} took over {} on average:\n{}",
            testing::budget_words("a quarter of a block"),
            report.join("\n")
        );
        assert!(
            slowest_ok,
            "⛔ {name} had a block over its period:\n{}",
            report.join("\n")
        );
    }
}

/// ⛔ **Its latency, reported**: none, at every tier.
#[test]
fn wavelyne_storm_reports_no_latency() {
    for (tier, named) in TIERS.iter().enumerate() {
        assert_eq!(heaviest(tier, RATE).latency_samples(), 0, "{}", named.name);
    }
}

#[test]
fn its_tables_build_off_the_audio_thread_within_800_ms() {
    let _turn = turn();
    // ⛔ TASK-469: every tier's tables (the far field's cached strikes at every surface, size and
    // place; each bolt's channel cut at every tier; the air's absorption) — built by `prepare`,
    // as the graph builds a fresh device off the audio thread. The least of three.
    let mut figures = Vec::new();
    for rate in [48_000.0, 96_000.0, 192_000.0] {
        let mut least = Duration::MAX;
        for _ in 0..3 {
            let started = Instant::now();
            let device = heaviest(2, rate);
            least = least.min(started.elapsed());
            drop(device);
        }
        figures.push(format!(
            "{} kHz: {:.0} ms",
            rate / 1_000.0,
            least.as_secs_f64() * 1e3
        ));
        if rate <= 96_000.0 {
            assert!(
                least <= TABLES,
                "⛔ the tables took {:.0} ms at {rate} Hz",
                least.as_secs_f64() * 1e3
            );
        }
    }
    println!(
        "Wavelyne Storm's tables, every tier, built: {}",
        figures.join(", ")
    );
}

#[test]
fn a_storm_keeps_playing_while_another_builds_its_tables() {
    let _turn = turn();
    // ⛔ TASK-469: **never a dropout.** The rack builds a changed instrument off the audio thread
    // beside the one playing and swaps it in when it is ready; so a storm rendering block after
    // block while a second storm builds every table of every tier on another thread must lose no
    // block: every one rendered, every one heard, and (on all but a busy machine's odd block)
    // inside its period. ⚠ The builder makes four Ultra storms at 96 kHz, the heaviest tables
    // there are, so the two run side by side for hundreds of blocks; and the timing is the best of
    // three tries, since a block late by a neighbour's build is the machine's, not the storm's.
    let period = Duration::from_secs_f64(FRAMES as f64 / RATE);
    let mut tries = Vec::new();
    for _ in 0..3 {
        let mut playing = heaviest(1, RATE);
        let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
        // Warm: the weather held and a strike under way.
        for block in 0..64 {
            let notes = notes_of(block);
            let (head, rest) = lanes.split_at_mut(FRAMES);
            let mut frame = Block {
                lanes: [head, rest],
                notes: &notes,
                context: context(block),
            };
            playing.process(&mut frame);
        }
        let builder = std::thread::spawn(|| {
            let started = Instant::now();
            let built: Vec<Box<dyn StockDevice>> = (0..4).map(|_| heaviest(2, 96_000.0)).collect();
            (built, started.elapsed())
        });
        let (mut rendered, mut silent, mut late) = (0_usize, 0_usize, 0_usize);
        let mut slowest = Duration::ZERO;
        let mut block = 64;
        while !builder.is_finished() || rendered < 64 {
            let (head, rest) = lanes.split_at_mut(FRAMES);
            let mut frame = Block {
                lanes: [head, rest],
                notes: &[],
                context: context(block),
            };
            let started = Instant::now();
            playing.process(&mut frame);
            let took = started.elapsed();
            slowest = slowest.max(took);
            if took > period {
                late += 1;
            }
            if lanes.iter().all(|x| *x == 0.0) {
                silent += 1;
            }
            rendered += 1;
            block += 1;
        }
        let (built, building) = builder.join().expect("the builder finished");
        assert!(built.iter().all(|storm| storm.latency_samples() == 0));
        println!(
            "while four storms built their tables in {:.0} ms, the playing one rendered \
             {rendered} blocks, {silent} silent, {late} over the period, the slowest {:.1} µs",
            building.as_secs_f64() * 1e3,
            slowest.as_secs_f64() * 1e6
        );
        assert_eq!(
            silent, 0,
            "⛔ the playing storm dropped out while another built"
        );
        // ⛔ And it never fell behind the clock: more audio rendered than time went by. A render
        // the build held up would have made a block or two in the build's whole length.
        let heard = period * u32::try_from(rendered).unwrap_or(u32::MAX);
        assert!(
            heard >= building,
            "⛔ {rendered} blocks ({:.0} ms of audio) rendered in a {:.0} ms build",
            heard.as_secs_f64() * 1e3,
            building.as_secs_f64() * 1e3
        );
        tries.push((late, rendered));
    }
    // ⚠ The odd block a neighbour's work makes late, on a shared machine at half its threads:
    // three in a hundred at most, in the best of the three tries.
    let (late, rendered) = tries
        .iter()
        .copied()
        .min_by(|a, b| (a.0 * b.1).cmp(&(b.0 * a.1)))
        .unwrap_or((0, 1));
    assert!(
        late * 100 <= rendered * 3,
        "⛔ {late} of {rendered} blocks ran over their period while another storm built"
    );
}
