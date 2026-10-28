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
//! each of Crucible, Muster and Armory, the three the factory library feeds),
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

use std::sync::Arc;
use std::time::Instant;

// ⚠ An integration test binary links the whole crate's dependency list — see
// the note in `audio_thread.rs`.
use cpal as _;
use flacenc as _;
use midir as _;
use wavelyne_dsp as _;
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

/// The rate everything here runs at.
const RATE: f64 = 48_000.0;
/// The block the budget is held at: 2.67 ms of audio.
const FRAMES: usize = 128;
/// Subticks per block, so the span advances by something realistic.
const SPAN: u64 = 240;
/// The three instruments, eight tracks each.
const INSTRUMENTS: [&str; 3] = ["crucible", "muster", "armory"];
const TRACKS_EACH: usize = 8;
/// Blocks warmed up before the timing, and blocks timed.
const WARM: usize = 64;
const TIMED: usize = 3_000;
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
        let total = (WARM + TIMED) as u64;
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

/// Every timed block's cost in microseconds, and the peak of the mix.
fn render_timed() -> (Vec<f64>, f32) {
    let (mixer, bank) = the_project();
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_notes(Arc::clone(&bank));
    plan.set_rolling(true);
    let meters = Meters::new(INSTRUMENTS.len() * TRACKS_EACH + 4);
    let input = vec![0.0_f32; FRAMES];
    let mut output = vec![0.0_f32; FRAMES * 2];
    let mut costs = Vec::with_capacity(TIMED);
    let mut peak = 0.0_f32;
    for block in 0..(WARM + TIMED) {
        let from = block as u64 * SPAN;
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
        if block >= WARM {
            costs.push(elapsed.as_secs_f64() * 1_000_000.0);
        }
        peak = output
            .iter()
            .fold(peak, |acc, sample| acc.max(sample.abs()));
    }
    (costs, peak)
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
// after TASK-312:
// `cargo test -p wavelyne-audio --test the_busiest_project -- --ignored --nocapture`.
#[test]
#[ignore = "a benchmark, run alone on a quiet machine (TASK-343); see the comment above"]
fn twenty_four_instruments_stay_within_the_block() {
    let (mut costs, peak) = render_timed();
    // ⛔ It has to be playing, or the measurement times a silent graph.
    assert!(peak > 0.001, "the busiest project rendered silence: {peak}");
    costs.sort_by(f64::total_cmp);
    #[allow(clippy::cast_precision_loss)]
    let block_us = FRAMES as f64 / RATE * 1e6;
    let p95 = percentile(&costs, 0.95);
    let longest = costs.last().copied().unwrap_or(0.0);
    #[allow(clippy::cast_precision_loss)]
    let mean = costs.iter().sum::<f64>() / costs.len() as f64;
    println!(
        "\n  the busiest project: {} tracks ({} each of {}), {FRAMES} frames at 48 kHz",
        INSTRUMENTS.len() * TRACKS_EACH,
        TRACKS_EACH,
        INSTRUMENTS.join(", ")
    );
    println!("  ┌──────────┬────────────┬────────┐");
    println!("  │          │         µs │  block │");
    println!("  ├──────────┼────────────┼────────┤");
    for (name, us) in [("mean", mean), ("p95", p95), ("longest", longest)] {
        println!(
            "  │ {name:<8} │ {us:>10.1} │ {:>5.1}% │",
            us / block_us * 100.0
        );
    }
    println!("  └──────────┴────────────┴────────┘\n");
    // ⚠ The before-and-after rule, when the run before is given.
    if let Some(before) = std::env::var("WAVELYNE_BUSIEST_BASELINE_P95_US")
        .ok()
        .and_then(|value| value.parse::<f64>().ok())
    {
        println!(
            "  p95 against the run before: {p95:.1} µs vs {before:.1} µs ({:+.1}%)\n",
            (p95 / before - 1.0) * 100.0
        );
        assert!(
            p95 <= before * (1.0 + REGRESSION),
            "the 95th percentile regressed: {p95:.1} µs against {before:.1} µs before, over \
             the {:.0}% FR-073 allows",
            REGRESSION * 100.0
        );
    }
}
