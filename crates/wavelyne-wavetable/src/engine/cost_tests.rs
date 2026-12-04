//! ⛔ **What the engine costs, measured** (TASK-675) — ignored tests that read the clock, run
//! alone: `cargo test -p wavelyne-wavetable --lib cost_ -- --ignored --nocapture`.
//!
//! ▶ The engine alone, below the device (no effects rack: that is the device's, and its bench is
//! `wavelyne-dsp`'s `the_wavetable_within_its_budget`). Each figure is a mean per 128-frame block
//! at 48 kHz over 750 blocks, each block its least time over five fresh runs, so a busy machine's
//! stalls fall away; printed as a share of the block's period. A measurement, not a gate: the gate
//! is the device's bench.

use std::time::{Duration, Instant};

use super::tests::{on, tables};
use super::Engine;
use crate::event::{TimedEvent, Transport};
use crate::params::PARAMS;

const RATE: f64 = 48_000.0;
const FRAMES: usize = 128;
const BLOCKS: usize = 750;
const PASSES: usize = 5;

fn index_of(id: &str) -> usize {
    PARAMS
        .iter()
        .position(|param| param.id == id)
        .unwrap_or_else(|| panic!("no control {id}"))
}

/// TASK-675's shape, as the device's bench sets it.
pub(super) fn heaviest() -> Vec<(&'static str, f64)> {
    let mut set = vec![
        ("voices", 8.0),
        ("filter1_on", 1.0),
        ("filter2_on", 1.0),
        ("filter_routing", 0.0),
        ("filter1_resonance", 60.0),
        ("filter2_resonance", 40.0),
        ("env1_release", 2_000.0),
    ];
    for n in 1..=3 {
        for (field, value) in [
            ("on", 1.0),
            ("unison", 16.0),
            ("detune", 40.0),
            ("table", 5.0),
        ] {
            set.push((leak(format!("osc{n}_{field}")), value));
        }
    }
    set.extend([
        ("osc1_position_spread", 50.0),
        ("osc2_position", 40.0),
        ("osc3_position", 80.0),
    ]);
    set
}

fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn engine(set: &[(&str, f64)]) -> Engine {
    let mut engine = Engine::new();
    let (factory, sub) = tables();
    engine.set_factory_tables(factory.clone(), std::sync::Arc::clone(sub));
    engine.prepare(RATE, FRAMES);
    for (id, value) in set {
        engine.set_param(index_of(id), *value);
    }
    engine.settle();
    engine
}

/// Mean and slowest per block, the chord struck at block 0 and — past one voice — a note
/// stealing every fifty.
pub(super) fn timed(set: &[(&str, f64)], voices: u8) -> (Duration, Duration) {
    let chord: Vec<TimedEvent> = (0..voices)
        .map(|n| on(u32::from(n) * 5, 40 + n * 5))
        .collect();
    let steal = [on(64, 90)];
    let transport = Transport {
        sample_rate: RATE,
        tempo_bpm: 120.0,
        rolling: true,
        seed: 41,
        ..Transport::default()
    };
    let mut least = vec![Duration::MAX; BLOCKS];
    let (mut left, mut right) = (vec![0.0; FRAMES], vec![0.0; FRAMES]);
    for _ in 0..PASSES {
        let mut engine = engine(set);
        let mut run = |engine: &mut Engine, block: usize| {
            let events: &[TimedEvent] = if block == 0 {
                &chord
            } else if voices > 1 && block.is_multiple_of(50) {
                &steal
            } else {
                &[]
            };
            engine.render(events, &transport, &mut left, &mut right);
        };
        for block in 0..32 {
            run(&mut engine, block);
        }
        for (slot, block) in least.iter_mut().zip(32..32 + BLOCKS) {
            let started = Instant::now();
            run(&mut engine, block);
            *slot = (*slot).min(started.elapsed());
        }
    }
    let total: Duration = least.iter().sum();
    let slowest = least.iter().copied().max().unwrap_or_default();
    (total / u32::try_from(BLOCKS).unwrap_or(1), slowest)
}

pub(super) fn share(time: Duration) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let period = FRAMES as f64 / RATE;
    time.as_secs_f64() / period * 100.0
}

#[test]
#[ignore = "reads the clock: run alone, `-- --ignored cost_ --nocapture`"]
fn cost_of_the_engine_at_task_675s_shape() {
    let shape = heaviest();
    let mut rows = Vec::new();
    let mut with = |name: &str, extra: &[(&str, f64)], voices: u8| {
        let mut set = shape.clone();
        set.extend_from_slice(extra);
        let (mean, slowest) = timed(&set, voices);
        rows.push(format!(
            "{name}: mean {:.1} µs ({:.2} %), slowest {:.1} µs ({:.1} %)",
            mean.as_secs_f64() * 1e6,
            share(mean),
            slowest.as_secs_f64() * 1e6,
            share(slowest)
        ));
    };
    with("TASK-675's shape (engine only), 8 voices", &[], 8);
    with("the same, one voice", &[], 1);
    with(
        "8 voices, filters off",
        &[("filter1_on", 0.0), ("filter2_on", 0.0)],
        8,
    );
    with(
        "8 voices, one copy each",
        &[
            ("osc1_unison", 1.0),
            ("osc2_unison", 1.0),
            ("osc3_unison", 1.0),
        ],
        8,
    );
    with(
        "8 voices, every oscillator off (the voice's own work)",
        &[("osc1_on", 0.0), ("osc2_on", 0.0), ("osc3_on", 0.0)],
        8,
    );
    eprintln!("{}", rows.join("\n"));
}
