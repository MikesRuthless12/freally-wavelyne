//! Tune's CPU budget (PRD § 7 *Performance*; roadmap TASK-052): one instance
//! at 48 kHz in blocks of 256, in Mix and in Tracking, as a share of one core
//! — and a gate: over [`BUDGET`] it exits non-zero (`npm run tune:bench`, a
//! `ci:local` gate).
//!
//! The voice is the corpus's (`wavelyne_tune::corpus`): twenty sung and rapped
//! phrases, so detection, correction, the pitch marks and the grains all run
//! as they do on a vocal. Each mode is timed over the whole corpus five times
//! and the fastest kept: on a shared machine the slow runs are the machine's,
//! not Tune's.
//!
//! `TUNE_BENCH_SLOW=1` runs every block twice — the deliberately slow path the
//! gate is watched failing with.
//!
//! ⚠ **Timed where a DAW runs Tune** ([`as_the_audio_thread_runs`]): a host's
//! audio thread runs at the system's highest quality of service, which keeps
//! it on a hybrid CPU's performance cores; a bench started from a background
//! shell is throttled onto its efficiency cores instead (Windows 11's EcoQoS).
//! On the owner's i9-13900HX (v0.5.0 closeout) the same Tracking measured
//! 0.73 % of a core pinned to a performance core and 1.57 % pinned to an
//! efficiency one, and the gate went red on the scheduler's choice, not
//! Tune's cost.

#![allow(clippy::print_stdout, reason = "a bench reports what it measured")]

use std::time::{Duration, Instant};

use wavelyne_tune::corpus;
use wavelyne_tune::correct::Settings;
use wavelyne_tune::{KeyMode, Mode, Tuner};

// ⚠ The package's other dependencies, which this target does not read (the workspace's
// `unused_crate_dependencies`).
use freally_extract as _;
use serde as _;
use serde_json as _;

mod qos;
use qos::as_the_audio_thread_runs;

const RATE: f32 = 48_000.0;
const BLOCK: usize = 256;
/// One core's share an instance may take (PRD § 7: Tune ≤ 1 % in Mix).
const BUDGET: f64 = 0.01;
const RUNS: usize = 5;

fn main() {
    as_the_audio_thread_runs();
    let voice: Vec<f32> = corpus::phrases()
        .iter()
        .flat_map(|p| corpus::sing(p, RATE).audio)
        .collect();
    let seconds = voice.len() as f64 / f64::from(RATE);
    let slow = std::env::var_os("TUNE_BENCH_SLOW").is_some();
    let mut over = false;
    for mode in [Mode::Mix, Mode::Tracking] {
        let fastest = (0..RUNS)
            .map(|_| run(&voice, mode, slow))
            .min()
            .unwrap_or_default();
        let share = fastest.as_secs_f64() / seconds;
        let verdict = if share <= BUDGET { "within" } else { "OVER" };
        println!(
            "tune {mode:?}: {:.3} % of a core ({:.1} ms for {seconds:.1} s at 48 kHz / {BLOCK}) — {verdict} the {:.1} % budget",
            share * 100.0,
            fastest.as_secs_f64() * 1e3,
            BUDGET * 100.0
        );
        over |= share > BUDGET;
    }
    if over {
        std::process::exit(1);
    }
}

/// The whole voice through a fresh Tune at retune 20 ms, chromatic, in
/// host blocks of [`BLOCK`]; how long it took.
fn run(voice: &[f32], mode: Mode, slow: bool) -> Duration {
    let mut tune = Tuner::new(RATE, mode);
    tune.set_key(KeyMode::Chromatic);
    tune.set_settings(Settings::default());
    let mut block = [0.0f32; BLOCK];
    let start = Instant::now();
    for chunk in voice.chunks(BLOCK) {
        let n = chunk.len();
        block[..n].copy_from_slice(chunk);
        tune.process(&mut [&mut block[..n]]);
        if slow {
            tune.process(&mut [&mut block[..n]]);
        }
        std::hint::black_box(&block);
    }
    start.elapsed()
}
