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
use png as _;
use serde as _;
use serde_json as _;
use synth as _;
use thiserror as _;
use toml as _;
use ts_rs as _;

use std::sync::Arc;
use std::time::{Duration, Instant};

use wavelyne_dsp::device::{Block, Context, NoteMessage, StockDevice, TimedNote, CHANNELS};
use wavelyne_dsp::devices::wavetable::SAMPLE_SLOTS;
use wavelyne_dsp::registry;
use wavelyne_dsp::sample::SampleData;
use wavelyne_wavetable::state::rack::{Chain, Module, Rack};
use wavelyne_wavetable::state::sample::SampleZones;
use wavelyne_wavetable::state::PatchState;

const FRAMES: usize = 128;
const BLOCKS: usize = 750;
/// Fresh runs per setting; each block keeps its least time.
const PASSES: usize = 5;
const RATE: f64 = 48_000.0;

/// What a device is handed before it plays: its patch data and its files.
#[derive(Clone, Default)]
struct Patch {
    /// The controls (by id) over the defaults.
    set: Vec<(String, f64)>,
    /// ⛔ TASK-675's rack on the master.
    rack: bool,
    /// A sample in every oscillator's sample and spectral slots.
    samples: bool,
    /// A library instrument as every oscillator's multisample.
    multisample: Option<String>,
}

impl Patch {
    fn of(set: &[(&str, f64)]) -> Self {
        Self {
            set: set.iter().map(|(id, v)| ((*id).to_owned(), *v)).collect(),
            ..Self::default()
        }
    }

    fn with(mut self, more: &[(&str, f64)]) -> Self {
        self.set
            .extend(more.iter().map(|(id, v)| ((*id).to_owned(), *v)));
        self
    }

    fn racked(mut self) -> Self {
        self.rack = true;
        self
    }
}

/// ⛔ **The rack TASK-675 names**: the master rack Wavelyne Wavetable's factory library reaches
/// for (its recipes' `fxkit`) — a drive, a chorus, a delay and a reverb, and the limiter its
/// presets end on — each Wavelyne's own device hosted inside, at its defaults.
fn the_rack() -> Rack {
    let modules = ["drive", "chorus", "delay", "reverb", "limiter"]
        .into_iter()
        .map(Module::new)
        .collect();
    Rack {
        chains: [Chain { modules }, Chain::default(), Chain::default()],
    }
}

/// A harmonic tone, three seconds at 220 Hz: what the sample kinds play.
fn tone() -> Arc<SampleData> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let lane: Vec<f32> = (0..3 * 48_000)
        .map(|n| {
            let t = n as f64 / RATE;
            (1..=12)
                .map(|h| (core::f64::consts::TAU * 220.0 * f64::from(h) * t).sin() / f64::from(h))
                .sum::<f64>() as f32
                * 0.5
        })
        .collect();
    Arc::new(SampleData::from_lanes(lane.clone(), lane, RATE))
}

/// The synth built with `patch` over its defaults.
fn synth(patch: &Patch) -> Box<dyn StockDevice> {
    let spec = registry::find("wavetable").expect("on the roster");
    let saved: Vec<(usize, f64)> = patch
        .set
        .iter()
        .map(|(id, value)| (spec.index_of(id).expect("a control"), *value))
        .collect();
    let mut device = registry::build_with("wavetable", &saved, RATE, FRAMES).expect("it builds");
    if patch.samples {
        let file = tone();
        for (slot, _) in SAMPLE_SLOTS
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.id.ends_with("_sample") || slot.id.ends_with("_spectral"))
        {
            device.load_sample(slot, Some(Arc::clone(&file)));
        }
    }
    let mut state = PatchState::default();
    if patch.rack {
        state.rack = the_rack();
    }
    if let Some(instrument) = &patch.multisample {
        let mut zones = SampleZones::default();
        for oscillator in &mut zones.oscillators {
            oscillator.instrument.clone_from(instrument);
        }
        state.samples = zones;
    }
    if state != PatchState::default() {
        assert!(device.load_state(&state.encode()), "the patch was refused");
    }
    device.settle();
    device
}

/// Every oscillator on, at sixteen copies, both filters on.
fn heaviest_shape() -> Patch {
    let mut set = vec![
        ("voices".to_owned(), 8.0),
        ("filter1_on".to_owned(), 1.0),
        ("filter2_on".to_owned(), 1.0),
        ("filter_routing".to_owned(), 0.0),
        ("filter1_resonance".to_owned(), 60.0),
        ("filter2_resonance".to_owned(), 40.0),
        ("env1_release".to_owned(), 2_000.0),
    ];
    for n in 1..=3 {
        for (field, value) in [("on", 1.0), ("unison", 16.0), ("detune", 40.0), ("table", 5.0)] {
            set.push((format!("osc{n}_{field}"), value));
        }
    }
    set.extend([
        ("osc1_position_spread".to_owned(), 50.0),
        ("osc2_position".to_owned(), 40.0),
        ("osc3_position".to_owned(), 80.0),
    ]);
    Patch {
        set,
        ..Patch::default()
    }
}

/// The same, a warp in every oscillator and the sync among them, at `tier` (1 is 2×, 2 is 4×).
fn warped(tier: f64) -> Patch {
    heaviest_shape().with(&[
        ("oversampling", tier),
        ("osc1_warp1", 1.0),
        ("osc1_warp1_amount", 40.0),
        ("osc2_warp1", 3.0),
        ("osc2_warp1_amount", 60.0),
        ("osc3_warp1", 19.0),
        ("osc3_warp1_amount", 30.0),
        ("osc3_warp1_source", 1.0),
    ])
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

/// A chord of `voices` notes from `root`, a note every five frames.
fn chord(voices: u8, root: u8) -> Vec<TimedNote> {
    (0..voices)
        .map(|n| TimedNote {
            frame: u32::from(n) * 5,
            message: NoteMessage::on(root + n * 5, 0.9),
        })
        .collect()
}

/// Each block's least time over [`PASSES`] fresh devices, [`BLOCKS`] blocks after 32 to settle,
/// `script` saying each block's notes (the block's index counted from the first rendered).
fn per_block(patch: &Patch, script: &dyn Fn(usize) -> Vec<TimedNote>) -> Vec<Duration> {
    let mut least = vec![Duration::MAX; BLOCKS];
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    for _ in 0..PASSES {
        let mut device = synth(patch);
        let mut run = |device: &mut Box<dyn StockDevice>, block: usize| {
            let notes = script(block);
            let (head, rest) = lanes.split_at_mut(FRAMES);
            let mut frame = Block {
                lanes: [head, rest],
                notes: &notes,
                context: context(block),
            };
            let started = Instant::now();
            device.process(&mut frame);
            started.elapsed()
        };
        for block in 0..32 {
            run(&mut device, block);
        }
        for (slot, block) in least.iter_mut().zip(32..32 + BLOCKS) {
            *slot = (*slot).min(run(&mut device, block));
        }
    }
    least
}

/// Mean and slowest per block over [`BLOCKS`], each block its least over [`PASSES`] passes,
/// each pass a fresh synth, `voices` notes held from the first block and one more struck every
/// fifty blocks (a voice stolen each time).
fn timed(patch: &Patch, voices: u8) -> (Duration, Duration) {
    let held = chord(voices, 40);
    let least = per_block(patch, &|block| {
        if block == 0 {
            held.clone()
        } else if block.is_multiple_of(50) {
            vec![TimedNote {
                frame: 64,
                message: NoteMessage::on(90, 0.8),
            }]
        } else {
            Vec::new()
        }
    });
    let total: Duration = least.iter().sum();
    let slowest = least.iter().copied().max().unwrap_or_default();
    (total / u32::try_from(BLOCKS).unwrap_or(1), slowest)
}

fn period() -> Duration {
    #[allow(clippy::cast_precision_loss)]
    Duration::from_secs_f64(FRAMES as f64 / RATE)
}

fn share(time: Duration) -> f64 {
    time.as_secs_f64() / period().as_secs_f64() * 100.0
}

fn line(name: &str, (mean, slowest): (Duration, Duration)) -> String {
    format!(
        "{name}: mean {:.1} µs ({:.2} % of a 128-frame block at 48 kHz), slowest {:.1} µs ({:.1} %)",
        mean.as_secs_f64() * 1e6,
        share(mean),
        slowest.as_secs_f64() * 1e6,
        share(slowest)
    )
}

#[test]
fn eight_voices_of_three_sixteen_copy_oscillators_run_within_half_the_block() {
    let period = period();
    let mut report = Vec::new();
    let mut failures = Vec::new();
    for (name, patch, held) in [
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
        let (mean, slowest) = timed(&patch, 8);
        report.push(line(name, (mean, slowest)));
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

/// ⛔ **TASK-675's measurements, for the record** (run alone, by hand:
/// `-- --ignored what_task_675_costs --nocapture`): the shape with and without the rack, one
/// voice of it (the cost of a voice), the rack alone over one quiet voice, and each oscillator
/// kind's note-on — eight voices of three 16-copy oscillators struck in one block, a chord
/// changed every hundred blocks, its blocks' mean and the slowest — since a chord's note-ons
/// land in one block, a note-on's spike counts against the budget as a steady cost does.
#[test]
#[ignore = "a clock-reading measurement, run alone and by hand: what TASK-675's shapes cost"]
fn what_task_675_costs() {
    let shape = heaviest_shape();
    let mut report = vec![
        line(
            "TASK-675's shape with the rack (drive, chorus, delay, reverb, limiter)",
            timed(&shape.clone().racked(), 8),
        ),
        line("TASK-675's shape, no rack", timed(&shape, 8)),
        line("one voice of it, no rack", timed(&shape, 1)),
        line(
            "the rack alone, over one copy of one oscillator",
            timed(&Patch::of(&[("voices", 8.0)]).racked(), 1),
        ),
    ];
    let library = wavelyne_dsp::secretarium::catalogue()
        .iter()
        .find(|row| row.pitched && row.name.contains("Piano"))
        .map(|row| row.id.clone());
    for (name, kind) in [
        ("Classic (wavetable)", 0_u8),
        ("Sample", 1),
        ("Multisample", 2),
        ("Granular", 3),
        ("Spectral", 4),
    ] {
        let mut patch = shape.clone().with(&[
            ("osc1_kind", f64::from(kind)),
            ("osc2_kind", f64::from(kind)),
            ("osc3_kind", f64::from(kind)),
        ]);
        patch.samples = true;
        if kind == 2 {
            patch.multisample.clone_from(&library);
        }
        let (low, high) = (chord(8, 40), chord(8, 42));
        let offs = |notes: &[TimedNote]| -> Vec<TimedNote> {
            notes
                .iter()
                .filter_map(|note| match note.message {
                    NoteMessage::On { note: key, .. } => Some(TimedNote {
                        frame: 0,
                        message: NoteMessage::off(key),
                    }),
                    _ => None,
                })
                .collect()
        };
        let least = per_block(&patch, &|block| {
            if !block.is_multiple_of(100) {
                return Vec::new();
            }
            let (now, before) = if (block / 100).is_multiple_of(2) {
                (&low, &high)
            } else {
                (&high, &low)
            };
            let mut notes = if block == 0 { Vec::new() } else { offs(before) };
            notes.extend(now.iter().copied());
            notes
        });
        let chords: Vec<Duration> = least.iter().step_by(100).copied().collect();
        let others: Vec<Duration> = least
            .iter()
            .enumerate()
            .filter(|(at, _)| !at.is_multiple_of(100))
            .map(|(_, time)| *time)
            .collect();
        let mean = |times: &[Duration]| {
            times.iter().sum::<Duration>() / u32::try_from(times.len().max(1)).unwrap_or(1)
        };
        let max = |times: &[Duration]| times.iter().copied().max().unwrap_or_default();
        report.push(format!(
            "{name}, 8 × 3 × 16: mean {:.2} %, a chord's block {:.1} % (slowest {:.1} %), \
             the slowest other block {:.1} %",
            share(mean(&least)),
            share(mean(&chords)),
            share(max(&chords)),
            share(max(&others)),
        ));
    }
    eprintln!("{}", report.join("\n"));
}
