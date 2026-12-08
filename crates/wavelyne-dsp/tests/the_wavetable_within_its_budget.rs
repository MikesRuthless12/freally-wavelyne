//! ⛔⛔ **WAVELYNE WAVETABLE WITHIN ITS BUDGET** (Phase M14: TASK-661's first bench; TASK-675).
//!
//! **The shape TASK-675 names, in full:** eight voices of three 16-copy unison oscillators, both
//! filters on — 384 oscillator copies a sample — **and the rack**: the master rack the factory
//! library reaches for ([`THE_RACK`]: a drive, a chorus, a delay, a reverb and the limiter its
//! presets end on, each Wavelyne's own device hosted inside, at its defaults). 128-frame blocks
//! at 48 kHz for two seconds, each block's time measured. Printed beside it: the engine alone
//! (no rack), and — for the record, held to nothing — the same with a warp in every oscillator
//! (the sync among them, which D9 runs oversampled) at 2× and at 4×.
//!
//! ⛔ **The line held: TASK-675's shape with its rack, the mean under HALF the block's period
//! and no block over the whole of it.** ▶ TASK-675, 2026-11-15: the first bench held the engine
//! alone to this line; it now holds the shape the task names, the rack in. Before → after (the
//! four-copy single-precision read, `wavelyne_wavetable::table`; base and after binaries
//! alternated on one core): on a P-core 41–44 % → 26–30 %; on an E-core, the machine loaded with
//! builds, 63 % → 53 %. The engine alone: 29–31 % → 15–18 % (P-core), 48–67 % → 29–37 % (E-core,
//! loaded). ⚠ **Still not the devices' quarter** (PRD § 7): the rack's five devices alone take
//! 11–13 % (P-core) / 21 % (E-core) at their defaults — each held to its own quarter by its own
//! bench — and the 384 four-point reads, four copies an SSE instruction on this workspace's
//! baseline x86-64, the rest; the next step is the target's (`Live-To-Do.md`'s question on
//! building for FMA/AVX, or a run-time choice). ⚠ Each device runs [`PASSES`] times, fresh, and
//! each block keeps its least time over the passes: the work is the same every pass, so what the
//! extra passes take away is the scheduler's. The machine is the owner's, shared, at below-normal
//! priority beside other builds; the closeout re-runs this alone on a quiet machine.
//!
//! ⚠ **The no-allocation half is `wavelyne-audio`'s `audio_thread.rs`**
//! (`wavelyne_wavetable_allocates_nothing_at_full_polyphony` and the kinds' own).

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

use std::sync::Arc;
use std::time::{Duration, Instant};

use wavelyne_dsp::device::{Block, Context, NoteMessage, StockDevice, TimedNote, CHANNELS};
use wavelyne_dsp::devices::wavetable::SAMPLE_SLOTS;
use wavelyne_dsp::registry;
use wavelyne_dsp::sample::SampleData;
use wavelyne_dsp::testing;
use wavelyne_wavetable::state::rack::{Chain, Module, Rack};
use wavelyne_wavetable::state::sample::SampleZones;
use wavelyne_wavetable::state::PatchState;

const FRAMES: usize = 128;
const BLOCKS: usize = 750;
/// Fresh runs per setting; each block keeps its least time.
const PASSES: usize = 5;
/// Blocks each pass plays before the timed ones.
const WARM: usize = 32;
const RATE: f64 = 48_000.0;

/// What a device is handed before it plays: its patch data and its files.
#[derive(Clone, Default)]
struct Patch {
    /// The controls (by id) over the defaults.
    set: Vec<(String, f64)>,
    /// ⛔ The modules of the master rack (TASK-675's: [`THE_RACK`]).
    rack: &'static [&'static str],
    /// A sample in every oscillator's sample and spectral slots.
    samples: bool,
    /// A library instrument as every oscillator's multisample.
    multisample: Option<String>,
    /// ⚠ Every oscillator's position moved a little each block (automation), so each tick's
    /// position glides — the read that follows a moving position, not a still one.
    sweep: bool,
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
        self.rack = THE_RACK;
        self
    }
}

/// ⛔ **The rack TASK-675 names**: the master rack Wavelyne Wavetable's factory library reaches
/// for (its recipes' `fxkit`) — a drive, a chorus, a delay and a reverb, and the limiter its
/// presets end on — each Wavelyne's own device hosted inside, at its defaults.
const THE_RACK: &[&str] = &["drive", "chorus", "delay", "reverb", "limiter"];

/// A master rack of `modules`, each at its defaults.
fn rack_of(modules: &[&str]) -> Rack {
    let modules = modules.iter().map(|kind| Module::new(kind)).collect();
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
    if !patch.rack.is_empty() {
        state.rack = rack_of(patch.rack);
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
        for (field, value) in [
            ("on", 1.0),
            ("unison", 16.0),
            ("detune", 40.0),
            ("table", 5.0),
        ] {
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

/// Each block's least time over [`PASSES`] fresh devices, [`BLOCKS`] blocks after [`WARM`] to
/// settle, `script` saying each block's notes (the block's index counted from the first
/// rendered: the timed blocks are `WARM ..`).
fn per_block(patch: &Patch, script: &dyn Fn(usize) -> Vec<TimedNote>) -> Vec<Duration> {
    let mut least = vec![Duration::MAX; BLOCKS];
    let mut lanes = vec![0.0_f64; FRAMES * CHANNELS];
    let spec = registry::find("wavetable").expect("on the roster");
    let positions = ["osc1_position", "osc2_position", "osc3_position"]
        .map(|id| spec.index_of(id).expect("a control"));
    for _ in 0..PASSES {
        let mut device = synth(patch);
        let mut run = |device: &mut Box<dyn StockDevice>, block: usize| {
            if patch.sweep {
                for (n, index) in positions.iter().enumerate() {
                    #[allow(clippy::cast_precision_loss)]
                    let at = ((block + 13 * n) % 200) as f64 / 2.0;
                    device.set_param(*index, at.min(100.0 - at) * 2.0);
                }
            }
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
        for block in 0..WARM {
            run(&mut device, block);
        }
        for (slot, block) in least.iter_mut().zip(WARM..WARM + BLOCKS) {
            *slot = (*slot).min(run(&mut device, block));
        }
    }
    least
}

/// Mean and slowest per block over [`BLOCKS`], each block its least over [`PASSES`] passes,
/// each pass a fresh synth, `voices` notes held from the first block and — past one voice — one
/// more struck every fifty blocks (a voice stolen each time).
fn timed(patch: &Patch, voices: u8) -> (Duration, Duration) {
    let held = chord(voices, 40);
    let least = per_block(patch, &|block| {
        if block == 0 {
            held.clone()
        } else if voices > 1 && block.is_multiple_of(50) {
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

/// ⛔ **The line** (the file's note): TASK-675's shape with its rack under half the block, no
/// block over it — red on the engine before TASK-675's read (63 % on a loaded E-core).
#[test]
fn task_675s_shape_with_its_rack_runs_within_half_the_block() {
    let period = period();
    let shape = heaviest_shape();
    let held = timed(&shape.clone().racked(), 8);
    let report = [
        line(
            "TASK-675's shape: 8 voices × 3 oscillators × 16 copies, both filters, the rack, 1×",
            held,
        ),
        line("its engine alone (no rack)", timed(&shape, 8)),
        line(
            "the engine, a warp in each oscillator (sync, bend, FM), 2× — the record",
            timed(&warped(1.0), 8),
        ),
        line("the same at 4× — the record", timed(&warped(2.0), 8)),
    ]
    .join("\n");
    eprintln!("{report}");
    let (mean, slowest) = held;
    assert!(
        mean < testing::budget_line(period / 2, period)
            && (slowest < period || !testing::a_slow_block_fails()),
        "over budget: TASK-675's shape with its rack\n{report}"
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
            "TASK-675's shape, no rack, every position moving",
            timed(
                &Patch {
                    sweep: true,
                    ..shape.clone()
                },
                8,
            ),
        ),
        line(
            "the rack alone, over one copy of one oscillator",
            timed(&Patch::of(&[("voices", 8.0)]).racked(), 1),
        ),
    ];
    for module in THE_RACK {
        let modules: &'static [&'static str] = std::slice::from_ref(module);
        report.push(line(
            &format!("  {module} alone in the rack, over one copy of one oscillator"),
            timed(
                &Patch {
                    rack: modules,
                    ..Patch::of(&[("voices", 8.0)])
                },
                1,
            ),
        ));
    }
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
        // ⚠ The chords on the timed blocks (`least[0]`, `least[100]`, …), the warm-up silent.
        let least = per_block(&patch, &|block| {
            let Some(block) = block.checked_sub(WARM) else {
                return Vec::new();
            };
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
        // Where the slowest block falls after its chord, and the blocks just after a chord.
        let slowest_at = least
            .iter()
            .enumerate()
            .max_by_key(|(_, time)| **time)
            .map_or(0, |(at, _)| at % 100);
        let after: Vec<String> = (0..8)
            .map(|k| {
                let times: Vec<Duration> = least.iter().skip(k).step_by(100).copied().collect();
                format!("{:.0}", share(mean(&times)))
            })
            .collect();
        report.push(format!(
            "{name}, 8 × 3 × 16: mean {:.2} %, a chord's block {:.1} % (slowest {:.1} %), \
             the slowest other block {:.1} % ({slowest_at} blocks after its chord); \
             the eight blocks from a chord, % each: {}",
            share(mean(&least)),
            share(mean(&chords)),
            share(max(&chords)),
            share(max(&others)),
            after.join(" "),
        ));
    }
    eprintln!("{}", report.join("\n"));
}
