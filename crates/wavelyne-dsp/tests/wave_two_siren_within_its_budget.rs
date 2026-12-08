//! ⛔⛔ **DEVICE WAVE 2 WITHIN ITS BUDGETS: THE SIREN AND THE DISPERSION DELAY** — TASK-470, their
//! share (PRD § 7, *The devices (M8–M10)*: each new device's CPU at its heaviest setting, no
//! allocation, and its latency reported).
//!
//! Each at its heaviest, run in 128-frame blocks for two seconds at 48 kHz, its time per block
//! measured and every figure printed: **Wavelyne Siren** with eight voices held and a ninth
//! stealing, at 4×, a saw on the Turbine rotor (lag and ripple), every matrix slot routed, the
//! 32-step pattern at 1/32T, all three LFOs at 40 Hz; **Wavelyne Dispersion Delay** at 512 stages,
//! the right channel an octave off, feedback 98 %, the tape at 100 % repeats with full wow,
//! flutter and drive — at 48 kHz and at 96 kHz (TASK-462's Verify) — and once more with its
//! controls turned every block, so every block redesigns, re-matches and glides its stages.
//!
//! ⛔ The line, wave 1's: the mean under a quarter of the block's period and no block over the
//! whole of it — no dropout. ⚠ Each device runs [`PASSES`] times, fresh, on the same input, and each
//! block counts its least time over the passes: the work is the same every pass, so what the extra
//! passes take away is the scheduler's, not the device's. The machine is the owner's, shared, at
//! half its threads and below-normal priority beside other builds. The figures, not the line, are
//! what the closeout records.
//!
//! ⚠ **The no-allocation half is `wavelyne-audio`'s `audio_thread.rs`**
//! (`device_wave_two_siren_allocates_nothing_on_its_own_paths` and the two roster sweeps): a
//! counting allocator is an `unsafe impl GlobalAlloc`, and a new `unsafe` site is the owner's to
//! approve, so this file installs none. The latency half is asserted here.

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

use std::time::{Duration, Instant};

use wavelyne_dsp::device::{Block, Context, NoteMessage, StockDevice, TimedNote, CHANNELS};
use wavelyne_dsp::devices::siren::state::{
    SirenSlot, SirenState, SirenStep, DESTINATIONS, SOURCES,
};
use wavelyne_dsp::registry;
use wavelyne_dsp::testing;

const FRAMES: usize = 128;
const BLOCKS: usize = 750;
/// Fresh runs per device; each block keeps its least time.
const PASSES: usize = 5;

/// The device built with `set` (by id) over its defaults, at `rate`.
fn heaviest(type_id: &str, set: &[(&str, f64)], rate: f64) -> Box<dyn StockDevice> {
    let spec = registry::find(type_id).expect("on the roster");
    let saved: Vec<(usize, f64)> = set
        .iter()
        .map(|(id, value)| (spec.index_of(id).expect("a control"), *value))
        .collect();
    registry::build_with(type_id, &saved, rate, FRAMES).expect("it builds")
}

fn context(block: usize, rate: f64) -> Context<'static> {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let ticks = ((block * FRAMES) as f64 * 140.0 / 60.0 / rate * 960.0) as u64;
    Context {
        sample_rate: rate,
        tempo_bpm: 140.0,
        ppq: 960,
        rolling: true,
        playhead_ticks: ticks,
        seed: 41,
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

/// ⛔ The siren at its heaviest, its block handed over.
fn siren() -> Box<dyn StockDevice> {
    let mut device = heaviest(
        "siren",
        &[
            ("mode", 2.0),
            ("shape", 3.0),
            ("rotor", 10.0),
            ("oversampling", 2.0),
            ("pattern", 1.0),
            ("steps", 32.0),
            ("pattern_rate", 6.0),
            ("rate", 40.0),
            ("lfo2_rate", 40.0),
            ("lfo2_shape", 5.0),
            ("lfo3_rate", 40.0),
            ("lfo3_shape", 5.0),
            ("swing", 30.0),
            ("release", 10_000.0),
            ("sustain", 100.0),
        ],
        48_000.0,
    );
    let mut state = SirenState::default();
    for (at, slot) in state.matrix.iter_mut().enumerate() {
        *slot = SirenSlot {
            source: SOURCES[1 + at % (SOURCES.len() - 1)],
            destination: DESTINATIONS[1 + at % (DESTINATIONS.len() - 1)],
            depth: 0.25,
        };
    }
    for (at, step) in state.pattern.iter_mut().enumerate() {
        *step = SirenStep {
            gate: true,
            pitch: i8::try_from(at % 12).unwrap_or(0),
            accent: at % 3 == 0,
            tie: at % 4 == 3,
        };
    }
    assert!(device.load_state(&state.encode()));
    device
}

/// ⛔ The dispersion delay at its heaviest.
fn dispersion(rate: f64) -> Box<dyn StockDevice> {
    heaviest(
        "dispersion_delay",
        &[
            ("stages", 512.0),
            ("stereo_offset", 100.0),
            ("feedback", 98.0),
            ("echo_feedback", 100.0),
            ("wow", 100.0),
            ("flutter", 100.0),
            ("saturation", 18.0),
            ("head_bump", 6.0),
            ("spread", 50.0),
            ("time", 2_000.0),
        ],
        rate,
    )
}

#[test]
fn the_siren_and_the_dispersion_delay_run_within_their_budgets_at_their_heaviest() {
    let mut report = Vec::new();
    let mut failures: Vec<(String, bool, bool)> = Vec::new();
    let mut check = |name: &str, rate: f64, (mean, slowest): (Duration, Duration)| {
        #[allow(clippy::cast_precision_loss)]
        let period = Duration::from_secs_f64(FRAMES as f64 / rate);
        let share = mean.as_secs_f64() / period.as_secs_f64() * 100.0;
        report.push(format!(
            "{name}: mean {:.1} µs ({share:.2} % of a 128-frame block at {} kHz), slowest {:.1} µs",
            mean.as_secs_f64() * 1e6,
            rate / 1_000.0,
            slowest.as_secs_f64() * 1e6
        ));
        failures.push((
            name.to_owned(),
            mean < testing::budget_line(period / 4, period),
            slowest < period || !testing::a_slow_block_fails(),
        ));
    };

    // ── The siren: eight held, a ninth stealing every few blocks ────────────────────
    let chord: Vec<TimedNote> = (0..8_u8)
        .map(|n| TimedNote {
            frame: u32::from(n) * 7,
            message: NoteMessage::on(48 + n * 4, 0.9),
        })
        .collect();
    let steal = [TimedNote {
        frame: 64,
        message: NoteMessage::on(91, 0.8),
    }];
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    check(
        "Wavelyne Siren (Poly 8 at 4×, a saw on the Turbine rotor, 12 slots routed, 32 steps at 1/32T, three 40 Hz LFOs)",
        48_000.0,
        timed(siren, |device, block| {
            let notes: &[TimedNote] = match block {
                0 => &chord,
                b if b % 16 == 8 => &steal,
                _ => &[],
            };
            let (head, rest) = lanes.split_at_mut(FRAMES);
            let mut frame = Block {
                lanes: [head, rest],
                notes,
                context: context(block, 48_000.0),
            };
            device.process(&mut frame);
        }),
    );

    // ── The dispersion delay, at 48 and 96 kHz, and with its controls turned ─────────
    for rate in [48_000.0, 96_000.0] {
        let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
        check(
            "Wavelyne Dispersion Delay (512 stages a side, offset an octave, feedback 98 %, tape at 100 % with full wow, flutter and drive)",
            rate,
            timed(
                || dispersion(rate),
                |device, block| {
                    for (n, sample) in lanes.iter_mut().enumerate() {
                        *sample = 0.3 * ((((block * FRAMES + n) % 4_801) as f64) / 2_400.0 - 1.0);
                    }
                    let (head, rest) = lanes.split_at_mut(FRAMES);
                    let mut frame = Block {
                        lanes: [head, rest],
                        notes: &[],
                        context: context(block, rate),
                    };
                    device.process(&mut frame);
                },
            ),
        );
    }
    let spec = registry::find("dispersion_delay").expect("on the roster");
    let (stages, low) = (
        spec.index_of("stages").expect("stages"),
        spec.index_of("low").expect("low"),
    );
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    check(
        "Wavelyne Dispersion Delay turned every block (its band each block, 64 ↔ 512 stages every 40: redesigned, matched and gliding)",
        48_000.0,
        timed(
            || dispersion(48_000.0),
            |device, block| {
                if block % 40 == 0 {
                    device.set_param(stages, if block % 80 == 0 { 64.0 } else { 512.0 });
                }
                #[allow(clippy::cast_precision_loss)]
                device.set_param(low, 60.0 + (block % 50) as f64 * 3.0);
                for (n, sample) in lanes.iter_mut().enumerate() {
                    *sample = 0.3 * ((((block * FRAMES + n) % 4_801) as f64) / 2_400.0 - 1.0);
                }
                let (head, rest) = lanes.split_at_mut(FRAMES);
                let mut frame = Block {
                    lanes: [head, rest],
                    notes: &[],
                    context: context(block, 48_000.0),
                };
                device.process(&mut frame);
            },
        ),
    );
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

/// ⛔ **Each one's latency, reported**: the siren its decimators' way down and its oscillator's two
/// high-rate samples, at each oversampling; the dispersion delay none — an all-pass is causal.
#[test]
fn the_siren_and_the_dispersion_delay_report_their_latency() {
    for (oversampling, samples) in [(0.0, 2), (1.0, 17), (2.0, 25)] {
        let latency =
            heaviest("siren", &[("oversampling", oversampling)], 48_000.0).latency_samples();
        assert_eq!(latency, samples, "the siren at oversampling {oversampling}");
    }
    assert_eq!(dispersion(48_000.0).latency_samples(), 0);
    assert_eq!(dispersion(96_000.0).latency_samples(), 0);
}
