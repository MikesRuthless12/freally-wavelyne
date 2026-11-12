//! ⛔⛔ **THE PER-TRACK TIMING WITHIN ITS BUDGET** — TASK-638, the titlebar's
//! performance meter (the owner's answer to TASK-620: *"timed only while the
//! detail is open … held by `no_alloc` and a budget bench"*).
//!
//! The ▾ popover lists the five heaviest tracks and devices, and the engine
//! times every device itself while it is open: a read of the clock and a
//! relaxed add per device, and one more read where a strip's chain starts, per
//! block (`wavelyne_audio::profile`). This holds what that costs the audio
//! thread to a stated line:
//!
//! - ⛔ **[`SHARE`] of the block's own length** — 1 % of a 128-frame block at
//!   48 kHz, the smallest block anybody records at — with the timing on over a
//!   session of [`TRACKS`] tracks, two devices each, every device timed, all of
//!   it on the audio thread (each track hears the input, so none renders apart).
//!
//! ⚠ **Measured as the busiest project learnt to** (`the_busiest_project.rs`):
//! a wall-clock figure is the machine's as much as the code's, so the two ways
//! are compared at the same moment — on ONE plan, the timing on for one block
//! and off for the next, all the way through — and each block keeps its least
//! time over [`PASSES`] fresh passes, so what the passes take away is the
//! scheduler's. The difference of the two means is what the timing costs.
//!
//! ⚠ **And the step itself, on its own**: the reads and the adds of a strip's
//! chain around nothing, timed many times over, times the timed steps of the
//! session — a figure a neighbour on the machine can hardly move, held to the
//! same line.
//!
//! ⚠ The no-allocation half is `audio_thread.rs`
//! (`timing_the_devices_through_the_callback_allocates_nothing` and
//! `timing_the_devices_on_the_pool_allocates_nothing_on_a_worker_either`).
//! ⛔ **It reads a clock, so `scripts/cargo-test-parallel.mjs` runs it alone**,
//! after the lanes (ALONE).

use std::hint::black_box;
use std::time::Instant;

// ⚠ An integration test binary links the whole crate's dependency list — see
// the note in `audio_thread.rs`.
use cpal as _;
use crossbeam_channel as _;
use flacenc as _;
use midir as _;
use wavelyne_dsp as _;
use wavelyne_studio as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
#[cfg(target_os = "windows")]
use windows as _;

use wavelyne_audio::graph::{NodeId, RenderPlan};
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{ChainSlot, ChannelKind, Mixer, NoVoices, StockSlot};
use wavelyne_audio::profile::StepTimes;

/// The rate everything here runs at.
const RATE: f64 = 48_000.0;
/// ⛔ The block the line is held at: 2,667 µs of audio — the smallest block a
/// producer records at, where a fixed cost per device is the largest share.
const FRAMES: usize = 128;
/// The session: this many tracks, two devices each.
const TRACKS: usize = 48;
/// The devices on every track's strip.
const CHAIN: [&str; 2] = ["bus_compressor", "de_esser"];
/// Blocks warmed before the timing, and blocks timed each way, per pass.
const WARM: usize = 32;
const BLOCKS: usize = 400;
/// ⚠ Fresh passes; each block keeps its least time over them.
const PASSES: usize = 5;
/// ⛔⛔ **THE LINE: what the timing costs, at most, as a share of the block.**
const SHARE: f64 = 0.01;

/// The session, every track hearing the input through its two devices.
fn the_session() -> Mixer {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    for at in 0..TRACKS {
        let id = mixer.add(ChannelKind::Track, format!("Track {}", at + 1));
        if let Some(strip) = mixer.get_mut(id) {
            strip.input = Some(0);
            strip.monitor = true;
            strip.chain = CHAIN
                .iter()
                .map(|type_id| -> ChainSlot {
                    StockSlot {
                        type_id: (*type_id).to_owned(),
                        params: Vec::new(),
                        state: Vec::new(),
                        samples: Vec::new(),
                        key: None,
                    }
                    .into()
                })
                .collect();
        }
    }
    mixer
}

/// One block of a moving tone, interleaved for one input channel.
fn tone(block: usize, input: &mut [f32]) {
    for (n, sample) in input.iter_mut().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let t = (block * FRAMES + n) as f64 / RATE;
        #[allow(clippy::cast_possible_truncation)]
        {
            *sample = (0.4 * (core::f64::consts::TAU * 220.0 * t).sin()) as f32;
        }
    }
}

/// ⛔ Each block's least time over the passes, the timing off and on by turns,
/// in microseconds — and how many steps were timed, and the frames the timing
/// saw.
fn timed() -> (Vec<f64>, Vec<f64>, usize, u64) {
    let mut off = vec![f64::MAX; BLOCKS];
    let mut on = vec![f64::MAX; BLOCKS];
    let mut steps = 0;
    let mut frames = 0;
    let meters = Meters::new(TRACKS + 4);
    let mut input = vec![0.0_f32; FRAMES];
    let mut output = vec![0.0_f32; FRAMES * 2];
    for _ in 0..PASSES {
        let mut plan: RenderPlan = match the_session().to_graph(FRAMES, &mut NoVoices) {
            Ok(plan) => plan,
            Err(error) => panic!("the session did not build: {error:?}"),
        };
        let profile = plan.profile();
        steps = profile.timed().len();
        let mut render = |plan: &mut RenderPlan, block: usize, input: &mut [f32]| {
            tone(block, input);
            let from = u64::try_from(block).unwrap_or(0) * 240;
            plan.set_span(from, from + 240);
            let started = Instant::now();
            plan.process(
                input,
                1,
                &mut output,
                2,
                FRAMES,
                &meters,
                &wavelyne_audio::taps::Taps::none(),
            );
            started.elapsed().as_secs_f64() * 1e6
        };
        plan.set_rolling(true);
        for block in 0..WARM {
            plan.set_profiling(block % 2 == 1);
            let _ = render(&mut plan, block, &mut input);
        }
        for at in 0..BLOCKS {
            // ⛔ Off, then on, block after block: the two ways at one moment.
            plan.set_profiling(false);
            let took = render(&mut plan, WARM + 2 * at, &mut input);
            off[at] = off[at].min(took);
            plan.set_profiling(true);
            let took = render(&mut plan, WARM + 2 * at + 1, &mut input);
            on[at] = on[at].min(took);
        }
        frames = profile.take(5).frames;
    }
    (off, on, steps, frames)
}

/// ⛔ **The timed step on its own**, in nanoseconds a device: as the engine
/// times a strip's chain (`Stage::step`) — one read of the clock where the
/// chain starts, then one read and one add per device — over a word per node of
/// a plan this size.
///
/// ⚠ **The least of its rounds**, as each block keeps its least over the
/// passes: a round the scheduler took a slice of is the machine's, not the step's.
fn the_step_alone(steps: usize) -> f64 {
    const CHAINS: usize = 10_000;
    const ROUNDS: usize = 20;
    let words = StepTimes::new(steps.max(1));
    let mut least = f64::MAX;
    for _ in 0..ROUNDS {
        let started = Instant::now();
        for at in 0..CHAINS {
            let mut was = Instant::now();
            for place in 0..CHAIN.len() {
                black_box((at, place));
                let now = Instant::now();
                words.add(
                    NodeId(u32::try_from((at * CHAIN.len() + place) % steps.max(1)).unwrap_or(0)),
                    now.saturating_duration_since(was),
                );
                was = now;
            }
        }
        let elapsed = started.elapsed().as_secs_f64();
        #[allow(clippy::cast_precision_loss)]
        let timed = (CHAINS * CHAIN.len()) as f64;
        least = least.min(elapsed * 1e9 / timed);
    }
    least
}

/// ⛔⛔ **TASK-638's Verify: the timing on, within its stated share of the
/// block.**
#[test]
fn timing_every_device_costs_under_a_hundredth_of_the_block() {
    #[allow(clippy::cast_precision_loss)]
    let block_us = FRAMES as f64 / RATE * 1e6;
    let (off, on, steps, frames) = timed();
    assert!(
        steps >= TRACKS * CHAIN.len(),
        "⛔ the session timed {steps} steps, fewer than its {} devices",
        TRACKS * CHAIN.len()
    );
    // ⛔ The presence half: a bench over a timing that never ran is a bench of
    // nothing.
    assert!(frames > 0, "⛔ the timing never ran");
    #[allow(clippy::cast_precision_loss)]
    let mean = |costs: &[f64]| costs.iter().sum::<f64>() / costs.len() as f64;
    let (mean_off, mean_on) = (mean(&off), mean(&on));
    let costs = mean_on - mean_off;
    #[allow(clippy::cast_precision_loss)]
    let alone = the_step_alone(steps) * steps as f64 / 1_000.0;
    let report = format!(
        "  the timing: {TRACKS} tracks, {steps} timed steps, {FRAMES} frames at 48 kHz \
         ({block_us:.1} µs a block), {BLOCKS} blocks each way, least of {PASSES} passes\n  \
         off {mean_off:.1} µs, on {mean_on:.1} µs: the timing costs {costs:.2} µs a block, \
         {:.3} % of it\n  the step alone: {:.1} ns, {alone:.2} µs a block for {steps} steps, \
         {:.3} % of it\n  the line: {:.1} %",
        costs / block_us * 100.0,
        alone / steps.max(1) as f64 * 1_000.0,
        alone / block_us * 100.0,
        SHARE * 100.0,
    );
    println!("\n{report}\n");
    assert!(
        costs <= block_us * SHARE,
        "⛔ the timing costs over {:.1} % of the block:\n{report}",
        SHARE * 100.0
    );
    assert!(
        alone <= block_us * SHARE,
        "⛔ the timed step alone costs over {:.1} % of the block:\n{report}",
        SHARE * 100.0
    );
    // ⚠ The session itself fits its block, or the comparison times a thread
    // that is already late.
    assert!(
        mean_off < block_us,
        "⛔ the session takes {mean_off:.1} µs of a {block_us:.1} µs block with the timing off"
    );
}
