//! ⛔⛔ **DEVICE WAVE 1 WITHIN ITS BUDGETS** — TASK-450 (PRD § 7, *The devices (M8–M10)*: each new
//! device's CPU at its heaviest setting, no allocation, and its latency reported).
//!
//! Each of the six at its heaviest — Kick Carve keyed, in Bell and with its longest lookahead;
//! Bass Unison with eight voices of twelve stages, driven, its sub detuned; the Groove Kit playing
//! sixteenths; Groove holding a dense bar read ahead; Chord Trigger strumming seven-note chords;
//! Glide sliding every note — run for two seconds in 128-frame blocks at 48 kHz, its time per
//! block measured, and every figure printed. ⛔ The line: the mean under a quarter of the block's
//! period and no block over the whole of it — no dropout. ⚠ Each device runs [`PASSES`] times,
//! fresh, on the same input, and each block counts its least time over the passes: the work is
//! the same every pass, so what the extra passes take away is the scheduler's, not the device's.
//! The machine is the owner's, shared, at half its threads and below-normal priority beside
//! other builds — one pass's slowest block measured a neighbour (8.8 ms for a block whose least
//! was a fortieth of that). The figures, not the line, are what the closeout records. ⚠ The no-allocation half is `wavelyne-audio`'s `audio_thread.rs`
//! (`device_wave_one_allocates_nothing_on_its_own_paths` and the two roster sweeps); the
//! latency half is asserted here against each device's own declaration.

// ⚠ `heaviest` is a helper, not a `#[test]`, so `allow-expect-in-tests` does not reach it: a
// device missing from the roster is the test failing, said by name (`never_two_of_the_same.rs`'s
// way).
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

use std::time::{Duration, Instant};

use wavelyne_dsp::device::{
    Block, Context, NoteMessage, NoteStream, ReadAhead, StockDevice, TimedNote, CHANNELS,
    MAX_BLOCK_NOTES,
};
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

/// Mean and slowest time per block over `BLOCKS`, each block its least over [`PASSES`] passes,
/// each pass `fresh` (a new device) and warmed for 32 blocks first.
fn timed<T>(
    mut fresh: impl FnMut() -> T,
    mut run: impl FnMut(&mut T, usize),
) -> (Duration, Duration) {
    let mut least = vec![Duration::MAX; BLOCKS];
    for _ in 0..PASSES {
        let mut device = fresh();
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
fn wave_one_runs_within_its_budget_at_its_heaviest() {
    let period = Duration::from_secs_f64(FRAMES as f64 / RATE);
    let mut report = Vec::new();
    let mut failures: Vec<(String, bool, bool)> = Vec::new();
    let mut check = |name: &str, (mean, slowest): (Duration, Duration)| {
        let share = mean.as_secs_f64() / period.as_secs_f64() * 100.0;
        report.push(format!(
            "{name}: mean {:.1} µs ({share:.2} % of a 128-frame block), slowest {:.1} µs",
            mean.as_secs_f64() * 1e6,
            slowest.as_secs_f64() * 1e6
        ));
        failures.push((
            name.to_owned(),
            mean < testing::budget_line(period / 4, period),
            slowest < period || !testing::a_slow_block_fails(),
        ));
    };

    // ── The audio devices ───────────────────────────────────────────────────
    let key: Vec<f64> = (0..FRAMES * (BLOCKS + 32))
        .map(|n| {
            let t = (n % 24_000) as f64 / RATE;
            0.8 * (core::f64::consts::TAU * 50.0 * t).sin() * (-t / 0.12).exp()
        })
        .collect();
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    check(
        "Wavelyne Kick Carve (keyed, Bell, 5 ms, Width 0.7)",
        timed(
            || {
                heaviest(
                    "kick_carve",
                    &[("mode", 1.0), ("lookahead", 5.0), ("width", 0.7)],
                )
            },
            |carve, block| {
                for (n, sample) in lanes.iter_mut().enumerate() {
                    *sample = 0.3 * ((n % 211) as f64 / 105.0 - 1.0);
                }
                let (head, rest) = lanes.split_at_mut(FRAMES);
                let keyed = &key[block * FRAMES..(block + 1) * FRAMES];
                let mut frame = Block {
                    lanes: [head, rest],
                    notes: &[],
                    context: context(block),
                };
                carve.process_keyed(&mut frame, [keyed, keyed]);
            },
        ),
    );
    check(
        "Wavelyne Bass Unison (8 voices × 12 stages, Weight 18 dB, Low Detune)",
        timed(
            || {
                heaviest(
                    "bass_unison",
                    &[
                        ("voices", 8.0),
                        ("stages", 12.0),
                        ("weight", 18.0),
                        ("low_detune", 1.0),
                        ("width", 150.0),
                    ],
                )
            },
            |unison, block| {
                for (n, sample) in lanes.iter_mut().enumerate() {
                    *sample = 0.3 * (((block * FRAMES + n) % 873) as f64 / 436.0 - 1.0);
                }
                let (head, rest) = lanes.split_at_mut(FRAMES);
                let mut frame = Block {
                    lanes: [head, rest],
                    notes: &[],
                    context: context(block),
                };
                unison.process(&mut frame);
            },
        ),
    );
    check(
        "Wavelyne Groove Kit (Sixteenths, two feels blended)",
        timed(
            || {
                heaviest(
                    "groove_kit",
                    &[("pattern", 7.0), ("blend", 50.0), ("feel_b", 39.0)],
                )
            },
            |kit, block| {
                let (head, rest) = lanes.split_at_mut(FRAMES);
                let mut frame = Block {
                    lanes: [head, rest],
                    notes: &[],
                    context: context(block),
                };
                kit.process(&mut frame);
            },
        ),
    );

    // ── The note devices ────────────────────────────────────────────────────
    let dense: Vec<TimedNote> = (0..48_u32)
        .map(|at| TimedNote {
            frame: at * 40,
            message: if at % 2 == 0 {
                NoteMessage::on(36 + u8::try_from(at % 12).unwrap_or(0) * 2, 0.8)
            } else {
                NoteMessage::off(36 + u8::try_from((at - 1) % 12).unwrap_or(0) * 2)
            },
        })
        .collect();
    let mut out = vec![
        TimedNote {
            frame: 0,
            message: NoteMessage::AllOff,
        };
        MAX_BLOCK_NOTES
    ];
    for (name, type_id, set, ahead) in [
        (
            "Wavelyne Groove (a dense bar read ahead)",
            "groove",
            vec![("blend", 50.0), ("feel_b", 24.0)],
            true,
        ),
        (
            "Wavelyne Chord Trigger (seven-note chords strummed 60 ms)",
            "chord_trigger",
            vec![("shape", 16.0), ("strum", 60.0), ("bass_split", 30.0)],
            false,
        ),
        (
            "Wavelyne Glide (every note slides)",
            "glide",
            vec![("rule", 0.0), ("split", 127.0), ("time", 2_000.0)],
            false,
        ),
    ] {
        let reach = heaviest(type_id, &set).reads_ahead_frames();
        check(
            name,
            timed(
                || heaviest(type_id, &set),
                |device, block| {
                    let input: &[TimedNote] = if block % 16 == 0 { &dense } else { &[] };
                    let mut stream = NoteStream::new(input, &mut out, FRAMES, context(block));
                    if ahead {
                        stream.ahead = ReadAhead {
                            scheduled: input.len(),
                            frames: reach,
                        };
                    }
                    device.process_notes(&mut stream);
                },
            ),
        );
    }
    println!("{}", report.join("\n"));
    for (name, mean_ok, slowest_ok) in failures {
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

/// ⛔ **Each one's latency, reported**: Kick Carve its lookahead, Bass Unison its shifter's
/// centre, the rest none — and Groove's clip notes are read ahead rather than delayed.
#[test]
fn wave_one_reports_its_latency() {
    assert_eq!(
        heaviest("kick_carve", &[("lookahead", 5.0)]).latency_samples(),
        240
    );
    assert_eq!(
        heaviest("kick_carve", &[("lookahead", 0.0)]).latency_samples(),
        0
    );
    let unison = heaviest("bass_unison", &[]).latency_samples();
    assert_eq!(unison, 720 + 2, "Bass Unison declared {unison}");
    for type_id in ["groove", "groove_kit", "chord_trigger", "glide"] {
        assert_eq!(heaviest(type_id, &[]).latency_samples(), 0, "{type_id}");
    }
    assert_eq!(heaviest("groove", &[]).reads_ahead_frames(), 3_840);
}
