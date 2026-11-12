//! ⛔⛔ **THE BUSIEST PROJECT, NO SLOWER ON THE SHARED SYNTH — TASK-343 (FR-073).**
//!
//! ▶ Phase M1 swaps the vendored synth and instrument library for Freally MIDI
//! Master's shared crates, pinned by tag (TASK-312). The instruments are where
//! the audio thread's time goes, and `audio_thread.rs`'s per-block budget sums
//! thirty-two tracks of *input*, not thirty-two instruments playing. So this is
//! the measurement that says whether the swap made the engine slower: run before
//! TASK-312 and after it, the two compared in the Done block, and a regression
//! over 10 % fixed before the closeout (FR-073).
//!
//! The project: **twenty-four tracks, each its own stock instrument** (eight
//! each of Wavelyne Modelled Synth, Wavelyne Section Player and Wavelyne Multisampler, the three the factory library feeds),
//! each holding a four-note chord and re-striking it, rendered at 48 kHz in
//! blocks of 128 frames.
//!
//! ⚠ **It prints the mean, the 95th percentile and the longest block on every
//! run, and holds FR-073's rule, nothing invented:** given the run before the
//! swap in `WAVELYNE_BUSIEST_BASELINE_P95_US`, a 95th percentile more than 10 %
//! over it fails. With no baseline it only measures. A wall-clock number is the
//! machine's as much as the code's, so the baseline is this machine's, taken
//! quiet, and never a constant in the file.
//!
//! ⛔⛔ **A baseline taken at another hour is not a comparison** (2026-10-28).
//! On the shared 16 GB machine the same build's numbers swung three to five
//! times between runs, so a sequential before/after read the synth swap as
//! +335 % at p95 when it was not. ▶ **The comparison that holds is the two
//! builds side by side, at the same moment**: each is one thread of 32, so both
//! see the same load. Done for TASK-343 with the vendored synth (`HEAD` in a
//! worktree) against `shared-v25`, launched in both orders: p95 10,535 vs
//! 10,721 µs (+1.8 %), then 12,957 vs 12,951 µs (−0.05 %). Within FR-073's
//! 10 %. Use the baseline variable only for two runs taken back to back.
//!
//! ⛔ **The first quiet run (2026-10-28, before TASK-312) read 137 % of the block
//! on average and 148 % at the 95th percentile** (3,646 / 3,952 / 4,995 µs mean,
//! p95, longest), so this project does not play in real time on the engine as it
//! stands, swap or no swap. That is reported to the owner as a finding of its
//! own; FR-073 asks only that the swap not make it worse.
//!
//! ⛔⛔ **AND ACROSS CORES — TASK-384A.** The same plan is rendered on this
//! thread alone and through `RenderPool`s of 1, 3, 7, 15 and every core but
//! one, **interleaved round by round on the one plan**, so every mode sees the
//! same moment of the machine (the lesson above) and the same voices. It prints
//! each mode's mean, 95th percentile and longest block against the 2,667 µs
//! block, and holds the roadmap's line: **the pool at its default size under
//! 50 % of the block at the 95th percentile**. ⚠ On a busy machine that can
//! miss, and a miss is reported, not hidden — the Done block names the run.

use std::sync::Arc;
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

use wavelyne_audio::graph::MAX_BLOCK_FRAMES;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{ChannelKind, Mixer, NoVoices, StockSlot};
use wavelyne_audio::notes::{NoteBank, NoteEvent};
use wavelyne_audio::pool::RenderPool;

/// The rate everything here runs at.
const RATE: f64 = 48_000.0;
/// The block the budget is held at: 2.67 ms of audio.
const FRAMES: usize = 128;
/// Subticks per block, so the span advances by something realistic.
const SPAN: u64 = 240;
/// The three instruments, eight tracks each.
const INSTRUMENTS: [&str; 3] = ["modelled_synth", "section_player", "multisampler"];
const TRACKS_EACH: usize = 8;
/// Blocks warmed up before the timing, and blocks timed — per mode.
const WARM: usize = 64;
const TIMED: usize = 3_000;
/// ⛔ TASK-384A: the timed blocks are taken in this many rounds, every mode
/// once a round, so a burst of load on the machine lands on all of them.
const ROUNDS: usize = 10;
/// The pool sizes measured beside one thread; every core but one and the
/// default size are added.
const WORKERS: [usize; 4] = [1, 3, 7, 15];
/// ⛔ TASK-384A's line: the default pool's 95th percentile under half a block.
const POOLED_SHARE: f64 = 0.50;
/// A chord is struck every this many blocks and held for most of them.
const STRIKE_EVERY: u64 = 48;
const HOLD: u64 = 40;

/// ⛔ FR-073: a 95th percentile more than this share over the run before fails.
const REGRESSION: f64 = 0.10;

/// The project: every track its own instrument, each with its own note stream.
fn the_project() -> (Mixer, Arc<NoteBank>) {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let tracks = INSTRUMENTS.len() * TRACKS_EACH;
    let bank = NoteBank::new(tracks);
    for track in 0..tracks {
        let instrument = INSTRUMENTS[track % INSTRUMENTS.len()];
        let channel = mixer.add(ChannelKind::Track, format!("{instrument} {track}"));
        match mixer.get_mut(channel) {
            Some(strip) => {
                strip.notes = Some(u32::try_from(track).unwrap_or(u32::MAX));
                strip.instrument = Some(
                    StockSlot {
                        type_id: instrument.to_owned(),
                        params: Vec::new(),
                        state: Vec::new(),
                        samples: Vec::new(),
                        key: None,
                    }
                    .into(),
                );
            }
            None => panic!("the channel that was just added is not there"),
        }
        // ⚠ A different root per track, so no two tracks render the same voices.
        let root = 40 + u8::try_from(track % 24).unwrap_or(0);
        let chord = [root, root + 4, root + 7, root + 11];
        let mut events = Vec::new();
        // ⚠ Every mode's blocks, and the untimed ones between them.
        let total = (WARM + (TIMED + 4 * ROUNDS) * MODES_MAX) as u64;
        let mut at = 0;
        while at < total {
            for note in chord {
                events.push(NoteEvent::on(at * SPAN, note, 96));
            }
            for note in chord {
                events.push(NoteEvent::off((at + HOLD) * SPAN, note));
            }
            at += STRIKE_EVERY;
        }
        if let Some(ring) = bank.ring(track) {
            let pushed = ring.push(&events);
            assert_eq!(pushed, events.len(), "the ring could not hold the part");
        }
    }
    (mixer, Arc::new(bank))
}

/// ⚠ The most modes one run measures — one thread, `WORKERS`, the default.
const MODES_MAX: usize = WORKERS.len() + 3;

/// One way of rendering the plan, and what it cost.
struct Mode {
    name: String,
    pool: Option<Arc<RenderPool>>,
    costs: Vec<f64>,
}

/// ⛔ Every mode's block costs in microseconds, the peak of the mix and how
/// many lanes the plan has.
fn render_timed() -> (Vec<Mode>, f32, usize) {
    let (mixer, bank) = the_project();
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_notes(Arc::clone(&bank));
    plan.set_rolling(true);
    let lanes = plan.lane_count();
    let meters = Meters::new(INSTRUMENTS.len() * TRACKS_EACH + 4);
    let input = vec![0.0_f32; FRAMES];
    let mut output = vec![0.0_f32; FRAMES * 2];
    let mut peak = 0.0_f32;

    let default = RenderPool::default_workers();
    let mut modes = vec![Mode {
        name: "one thread".to_owned(),
        pool: None,
        costs: Vec::with_capacity(TIMED),
    }];
    let every = std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1));
    let mut sizes: Vec<usize> = WORKERS.to_vec();
    sizes.extend([every, default]);
    sizes.sort_unstable();
    sizes.dedup();
    for workers in sizes {
        modes.push(Mode {
            name: if workers == default {
                format!("pool of {workers} (default)")
            } else {
                format!("pool of {workers}")
            },
            pool: Some(Arc::new(RenderPool::new(workers))),
            costs: Vec::with_capacity(TIMED),
        });
    }
    let mut block = 0_u64;
    let mut run = |plan: &mut wavelyne_audio::graph::RenderPlan,
                   costs: Option<&mut Vec<f64>>,
                   peak: &mut f32| {
        let from = block * SPAN;
        plan.set_span(from, from + SPAN);
        let started = Instant::now();
        plan.process(
            &input,
            1,
            &mut output,
            2,
            FRAMES,
            &meters,
            &wavelyne_audio::taps::Taps::none(),
        );
        let elapsed = started.elapsed();
        if let Some(costs) = costs {
            costs.push(elapsed.as_secs_f64() * 1_000_000.0);
        }
        *peak = output
            .iter()
            .fold(*peak, |acc, sample| acc.max(sample.abs()));
        block += 1;
    };
    for _ in 0..WARM {
        run(&mut plan, None, &mut peak);
    }
    for _ in 0..ROUNDS {
        for mode in &mut modes {
            plan.set_pool(mode.pool.clone());
            // ⚠ A few blocks untimed after each switch, so a pool's first
            // wake of the round is not charged to it.
            for _ in 0..4 {
                run(&mut plan, None, &mut peak);
            }
            for _ in 0..TIMED / ROUNDS {
                run(&mut plan, Some(&mut mode.costs), &mut peak);
            }
        }
    }
    plan.set_pool(None);
    (modes, peak, lanes)
}

fn percentile(sorted: &[f64], share: f64) -> f64 {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let at = ((sorted.len() as f64 - 1.0) * share).round() as usize;
    sorted[at.min(sorted.len() - 1)]
}

// ⛔ **Run alone, never inside `ci:local`.** Its cargo-test gate runs every test
// binary in parallel, so a heavy wall-clock measurement there times its
// neighbours. The first run, beside two cargo builds (68 % CPU), read three to
// five times the quiet number. TASK-343 runs it on a quiet machine, before and
// after TASK-312, and TASK-384A with the pool:
// `cargo test -p wavelyne-audio --test the_busiest_project -- --ignored --nocapture`.
#[test]
#[ignore = "a benchmark, run alone on a quiet machine (TASK-343, TASK-384A); see the comment above"]
fn twenty_four_instruments_stay_within_the_block() {
    let (mut modes, peak, lanes) = render_timed();
    // ⛔ It has to be playing, or the measurement times a silent graph.
    assert!(peak > 0.001, "the busiest project rendered silence: {peak}");
    #[allow(clippy::cast_precision_loss)]
    let block_us = FRAMES as f64 / RATE * 1e6;
    println!(
        "\n  the busiest project: {} tracks ({} each of {}), {FRAMES} frames at 48 kHz, \
         {lanes} lanes, {TIMED} blocks a mode in {ROUNDS} interleaved rounds",
        INSTRUMENTS.len() * TRACKS_EACH,
        TRACKS_EACH,
        INSTRUMENTS.join(", "),
    );
    println!("  ┌──────────────────────────┬──────────┬──────────┬──────────┬────────┬────────┬────────┬─────────┬──────┐");
    println!("  │ mode                     │  mean µs │   p95 µs │   max µs │ mean % │  p95 % │  max % │ on wkrs │ late │");
    println!("  ├──────────────────────────┼──────────┼──────────┼──────────┼────────┼────────┼────────┼─────────┼──────┤");
    // ⚠ Each mode's name and 95th percentile, in the table's order.
    let mut rows: Vec<(String, f64)> = Vec::new();
    for mode in &mut modes {
        mode.costs.sort_by(f64::total_cmp);
        let p95 = percentile(&mode.costs, 0.95);
        let longest = mode.costs.last().copied().unwrap_or(0.0);
        #[allow(clippy::cast_precision_loss)]
        let mean = mode.costs.iter().sum::<f64>() / mode.costs.len() as f64;
        let (on_workers, late) = mode.pool.as_ref().map_or_else(
            || ("-".to_owned(), "-".to_owned()),
            |pool| {
                (
                    pool.lanes_on_workers().to_string(),
                    pool.late_waits().to_string(),
                )
            },
        );
        println!(
            "  │ {:<24} │ {mean:>8.1} │ {p95:>8.1} │ {longest:>8.1} │ {:>5.1}% │ {:>5.1}% │ {:>5.1}% │ {on_workers:>7} │ {late:>4} │",
            mode.name,
            mean / block_us * 100.0,
            p95 / block_us * 100.0,
            longest / block_us * 100.0,
        );
        rows.push((mode.name.clone(), p95));
    }
    println!("  └──────────────────────────┴──────────┴──────────┴──────────┴────────┴────────┴────────┴─────────┴──────┘\n");
    let one = rows.first().map_or(0.0, |row| row.1);
    // ⚠ The before-and-after rule, when the run before is given — on the one
    // thread, which is what FR-073 compared.
    if let Some(before) = std::env::var("WAVELYNE_BUSIEST_BASELINE_P95_US")
        .ok()
        .and_then(|value| value.parse::<f64>().ok())
    {
        println!(
            "  p95 against the run before: {one:.1} µs vs {before:.1} µs ({:+.1}%)\n",
            (one / before - 1.0) * 100.0
        );
        assert!(
            one <= before * (1.0 + REGRESSION),
            "the 95th percentile regressed: {one:.1} µs against {before:.1} µs before, over \
             the {:.0}% FR-073 allows",
            REGRESSION * 100.0
        );
    }
    // ⛔⛔ TASK-384A: the pool at its default size.
    let Some((name, pooled)) = rows
        .iter()
        .find(|row| row.0.ends_with("(default)"))
        .cloned()
    else {
        panic!("no pooled mode was measured at the default size");
    };
    println!(
        "  TASK-384A: {name}: p95 {pooled:.1} µs, {:.1}% of the block, against one thread's \
         {one:.1} µs ({:.2}× faster); the line is {:.0}%\n",
        pooled / block_us * 100.0,
        one / pooled.max(f64::MIN_POSITIVE),
        POOLED_SHARE * 100.0
    );
    assert!(
        pooled <= block_us * POOLED_SHARE,
        "⛔ TASK-384A: the {name} took {pooled:.1} µs at the 95th percentile, {:.1}% of the \
         {block_us:.1} µs block, over the {:.0}% line — on a quiet machine that is a finding, \
         and on a busy one the Done block says which it was",
        pooled / block_us * 100.0,
        POOLED_SHARE * 100.0
    );
}
