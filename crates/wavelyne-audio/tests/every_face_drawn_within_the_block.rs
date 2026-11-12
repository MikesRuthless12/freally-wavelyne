//! ⛔⛔ **EVERY CARD SHOWN ON THE BUSIEST PROJECT, WITHIN THE BLOCK** —
//! TASK-414 (FR-122).
//!
//! The busiest project (`the_busiest_project.rs`'s twenty-four instruments,
//! each striking chords) with a card on sixteen of its strips — an EQ, a
//! compressor, a saturator, the doubler, a delay and a reverb in turn — rendered
//! with all sixteen faces shown (the bank's whole capacity) and with none,
//! **interleaved round by round on the one plan** (the lesson TASK-343
//! recorded: a baseline taken at another moment of a shared machine is not a
//! comparison), on one thread and on the default render pool. It prints each
//! mode's mean, 95th percentile and longest block against the 2,667 µs block,
//! and what the shown faces add; then what a window's poll of all sixteen costs
//! off the audio thread (`FaceDesk::serve`, every spectrum and stereo field
//! asked for).
//!
//! ⛔ **Its lines — the faces' own cost, which is TASK-414's**: the sixteen
//! shown faces add under [`FACES_SHARE`] of the block to the mean, on one thread
//! and on the pool; a poll costs under [`POLL_PER_FACE_US`] a face. ⚠ Whether
//! the project itself fits the block is TASK-424's line (*the busiest studio
//! within its budget*), and is printed here, not asserted: the first run of
//! this, with six effects on every strip, read 254 % of the block on the pool
//! with and without the faces alike.
//!
//! ⚠ A wall-clock measurement: run alone on a quiet machine,
//! `cargo test -p wavelyne-audio --test every_face_drawn_within_the_block -- --ignored --nocapture`
//! (the test profile is optimised).

use std::sync::Arc;
use std::time::Instant;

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

use wavelyne_audio::faces::{FaceBank, MAX_SHOWN};
use wavelyne_audio::faceview::{FaceDesk, NEED_SPECTRUM, NEED_STEREO};
use wavelyne_audio::graph::MAX_BLOCK_FRAMES;
use wavelyne_audio::meter::Meters;
use wavelyne_audio::mixer::{ChainSlot, ChannelKind, Mixer, NoVoices, StockSlot};
use wavelyne_audio::notes::{NoteBank, NoteEvent};
use wavelyne_audio::pool::RenderPool;
use wavelyne_audio::taps::Taps;

const RATE: f64 = 48_000.0;
const FRAMES: usize = 128;
const SPAN: u64 = 240;
const INSTRUMENTS: [&str; 3] = ["modelled_synth", "section_player", "multisampler"];
const TRACKS_EACH: usize = 8;
/// The cards, one on each of the first sixteen strips, in turn.
const CHAIN: [&str; 6] = [
    "eq",
    "compressor",
    "tube_saturator",
    "doubler",
    "delay",
    "reverb",
];
const WARM: usize = 64;
const TIMED: usize = 2_000;
const ROUNDS: usize = 10;
const STRIKE_EVERY: u64 = 48;
const HOLD: u64 = 40;
/// ⛔ The most the sixteen shown faces may add to the mean block.
const FACES_SHARE: f64 = 0.05;
/// ⛔ The most a poll may take a face, off the audio thread: a sixteenth of a
/// 60 Hz frame — sixteen faces in one window would fit in one.
const POLL_PER_FACE_US: f64 = 1_000.0;

/// A chain device's key: track, place.
fn key(track: usize, at: usize) -> [u8; 16] {
    let mut bytes = [0x77_u8; 16];
    bytes[0] = u8::try_from(track).unwrap_or(u8::MAX);
    bytes[1] = u8::try_from(at).unwrap_or(u8::MAX);
    bytes
}

/// The project, and every chain device's key.
fn the_project() -> (Mixer, Arc<NoteBank>, Vec<[u8; 16]>) {
    let mut mixer = Mixer::new();
    mixer.set_sample_rate(RATE);
    let tracks = INSTRUMENTS.len() * TRACKS_EACH;
    let bank = NoteBank::new(tracks);
    let mut keys = Vec::new();
    for track in 0..tracks {
        let instrument = INSTRUMENTS[track % INSTRUMENTS.len()];
        let channel = mixer.add(ChannelKind::Track, format!("{instrument} {track}"));
        let chain: Vec<ChainSlot> = if track < MAX_SHOWN {
            keys.push(key(track, 0));
            vec![StockSlot {
                type_id: CHAIN[track % CHAIN.len()].to_owned(),
                params: Vec::new(),
                state: Vec::new(),
                samples: Vec::new(),
                key: Some(key(track, 0)),
            }
            .into()]
        } else {
            Vec::new()
        };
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
                strip.chain = chain;
            }
            None => panic!("the channel that was just added is not there"),
        }
        let root = 40 + u8::try_from(track % 24).unwrap_or(0);
        let chord = [root, root + 4, root + 7, root + 11];
        let mut events = Vec::new();
        let total = (WARM + (TIMED + 4 * ROUNDS) * 4) as u64;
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
    (mixer, Arc::new(bank), keys)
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

fn mean(costs: &[f64]) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let count = costs.len().max(1) as f64;
    costs.iter().sum::<f64>() / count
}

/// One way of rendering: a pool or none, faces shown or not.
struct Mode {
    name: &'static str,
    pool: Option<Arc<RenderPool>>,
    shown: bool,
    costs: Vec<f64>,
}

#[test]
#[ignore = "a benchmark, run alone on a quiet machine (TASK-414); see the module note"]
fn every_card_shown_on_the_busiest_project_stays_within_the_block() {
    let (mixer, notes, keys) = the_project();
    let mut plan = match mixer.to_graph(MAX_BLOCK_FRAMES, &mut NoVoices) {
        Ok(plan) => plan,
        Err(error) => panic!("the plan did not build: {error:?}"),
    };
    plan.set_notes(Arc::clone(&notes));
    plan.set_rolling(true);
    let bank: &'static FaceBank = Box::leak(Box::new(FaceBank::new()));
    let desk = FaceDesk::new(bank);
    let taps = Taps::none().with_faces(bank);
    let meters = Meters::new(INSTRUMENTS.len() * TRACKS_EACH + 4);
    let input = vec![0.0_f32; FRAMES];
    let mut output = vec![0.0_f32; FRAMES * 2];
    // ⛔ The sixteen faces: every kind a chain draws, across the strips.
    let shown: Vec<String> = keys
        .iter()
        .take(MAX_SHOWN)
        .map(|bytes| {
            let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
            format!("{hex}.0.{}", NEED_SPECTRUM | NEED_STEREO)
        })
        .collect();
    let query = format!("d={}", shown.join(","));

    let pool = Arc::new(RenderPool::new(RenderPool::default_workers()));
    let mut modes = vec![
        Mode {
            name: "one thread, no face shown",
            pool: None,
            shown: false,
            costs: Vec::with_capacity(TIMED),
        },
        Mode {
            name: "one thread, 16 faces shown",
            pool: None,
            shown: true,
            costs: Vec::with_capacity(TIMED),
        },
        Mode {
            name: "default pool, no face shown",
            pool: Some(Arc::clone(&pool)),
            shown: false,
            costs: Vec::with_capacity(TIMED),
        },
        Mode {
            name: "default pool, 16 faces shown",
            pool: Some(Arc::clone(&pool)),
            shown: true,
            costs: Vec::with_capacity(TIMED),
        },
    ];
    let mut block = 0_u64;
    let mut peak = 0.0_f32;
    let mut run = |plan: &mut wavelyne_audio::graph::RenderPlan, costs: Option<&mut Vec<f64>>| {
        let from = block * SPAN;
        plan.set_span(from, from + SPAN);
        let started = Instant::now();
        plan.process(&input, 1, &mut output, 2, FRAMES, &meters, &taps);
        let elapsed = started.elapsed();
        if let Some(costs) = costs {
            costs.push(elapsed.as_secs_f64() * 1_000_000.0);
        }
        peak = output
            .iter()
            .fold(peak, |acc, sample| acc.max(sample.abs()));
        block += 1;
    };
    for _ in 0..WARM {
        run(&mut plan, None);
    }
    let mut polls = Vec::new();
    for _ in 0..ROUNDS {
        for mode in &mut modes {
            plan.set_pool(mode.pool.clone());
            let asked = desk.serve(
                "main",
                if mode.shown { &query } else { "d=" },
                Instant::now(),
            );
            assert!(!asked.is_empty());
            assert_eq!(bank.shown(), if mode.shown { MAX_SHOWN } else { 0 });
            for _ in 0..4 {
                run(&mut plan, None);
            }
            for _ in 0..TIMED / ROUNDS {
                run(&mut plan, Some(&mut mode.costs));
            }
            if mode.shown {
                // ⛔ A window's poll of all sixteen, timed.
                let started = Instant::now();
                let bytes = desk.serve("main", &query, Instant::now());
                polls.push(started.elapsed().as_secs_f64() * 1_000_000.0);
                assert!(
                    bytes.len() > 16 * 1_000,
                    "the poll carried {} bytes",
                    bytes.len()
                );
            }
        }
    }
    plan.set_pool(None);
    assert!(peak > 0.001, "the busiest project rendered silence: {peak}");

    #[allow(clippy::cast_precision_loss)]
    let block_us = FRAMES as f64 / RATE * 1e6;
    println!(
        "\n  every card shown: {} tracks, each an instrument, {} of them a card ({} in turn), \
         {FRAMES} frames at 48 kHz, {TIMED} blocks a mode in {ROUNDS} interleaved rounds",
        INSTRUMENTS.len() * TRACKS_EACH,
        MAX_SHOWN,
        CHAIN.join(", "),
    );
    let mut rows = Vec::new();
    for mode in &mut modes {
        mode.costs.sort_by(f64::total_cmp);
        let average = mean(&mode.costs);
        let p95 = percentile(&mode.costs, 0.95);
        let longest = mode.costs.last().copied().unwrap_or(0.0);
        println!(
            "  {:<30} mean {average:>8.1} µs ({:>5.1}%)  p95 {p95:>8.1} µs ({:>5.1}%)  max {longest:>8.1} µs",
            mode.name,
            average / block_us * 100.0,
            p95 / block_us * 100.0,
        );
        rows.push((average, p95));
    }
    polls.sort_by(f64::total_cmp);
    let poll_mean = mean(&polls);
    let poll_worst = polls.last().copied().unwrap_or(0.0);
    #[allow(clippy::cast_precision_loss)]
    let per_face = poll_mean / MAX_SHOWN as f64;
    let one_added = rows[1].0 - rows[0].0;
    let pool_added = rows[3].0 - rows[2].0;
    println!(
        "  the faces add {one_added:+.1} µs a block on one thread ({:+.2}% of the block), \
         {pool_added:+.1} µs on the pool ({:+.2}%)",
        one_added / block_us * 100.0,
        pool_added / block_us * 100.0,
    );
    println!(
        "  a window's poll of all sixteen (spectra and stereo fields), off the audio thread: \
         mean {poll_mean:.1} µs ({per_face:.1} µs a face), worst {poll_worst:.1} µs\n"
    );
    assert!(
        one_added < FACES_SHARE * block_us && pool_added < FACES_SHARE * block_us,
        "⛔ sixteen shown faces added {one_added:.1} µs (one thread) and {pool_added:.1} µs \
         (pool) to a {block_us:.0} µs block, over {:.0}%",
        FACES_SHARE * 100.0
    );
    assert!(
        per_face < POLL_PER_FACE_US,
        "⛔ a poll took {per_face:.1} µs a face on average"
    );
}
