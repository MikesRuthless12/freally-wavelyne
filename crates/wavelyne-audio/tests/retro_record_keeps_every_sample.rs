//! ⛔⛔ **RETRO RECORD KEEPS EVERY SAMPLE IT HEARS** — TASK-481 (PRD FR-144; the
//! plan's FR-003, FR-006, FR-028; its data flow: *"the callback keeps writing"*).
//!
//! Through the engine's own callback body (`render_block`): the input's chosen
//! lanes reach the store exactly, the modes hold capture to the transport and
//! the arm, and — the one the roadmap's Verify names — **a save while capturing
//! loses no sample**: a callback thread, the worker draining, and saves copying
//! out of the same store at once, every snapshot a run of the input with no hole
//! and nothing dropped.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use wavelyne_audio::click::Metronome;
use wavelyne_audio::engine::{render_block, Block, Controls};
use wavelyne_audio::meter::Meters;
use wavelyne_audio::retro::{copy_out_holding, Format, Mode, Store};
use wavelyne_audio::schedule;
use wavelyne_audio::taps::Taps;
use wavelyne_audio::transport::Transport;

// ⚠ An integration test binary links the whole crate's dependency list.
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

const FRAMES: usize = 480;

/// An engine's callback, as `Engine::start` runs it, with no device.
struct Callback {
    audio: schedule::AudioSide<wavelyne_audio::graph::RenderPlan>,
    timing: schedule::AudioSide<wavelyne_audio::transport::Timing>,
    _keep: (
        schedule::Scheduler<wavelyne_audio::graph::RenderPlan>,
        schedule::Scheduler<wavelyne_audio::transport::Timing>,
    ),
    transport: Transport,
    meters: Meters,
    click: Metronome,
}

impl Callback {
    fn new() -> Self {
        let (plans, audio) = schedule::channel();
        let (timings, timing) = schedule::channel();
        Self {
            audio,
            timing,
            _keep: (plans, timings),
            transport: Transport::new(48_000),
            meters: Meters::new(2),
            click: Metronome::new(),
        }
    }

    /// One block with `input` (interleaved, `channels` wide).
    fn block(&mut self, controls: &Controls, input: &[f32], channels: u16) {
        let mut output = [0.0_f32; FRAMES * 2];
        render_block(
            &mut self.audio,
            &mut self.timing,
            &mut self.transport,
            controls,
            &self.meters,
            &Taps::none(),
            Block {
                input,
                input_channels: channels,
                output: &mut output,
                output_channels: 2,
            },
            None,
            &mut self.click,
        );
    }
}

/// The worker's pass: every waiting span into the store.
fn drain(controls: &Controls, store: &Mutex<Store>, scratch: &mut [f32]) -> usize {
    let mut store = store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let lanes = usize::from(store.channels());
    let mut frames = 0;
    while let Some(span) = controls.retro.next_span() {
        let wanted = span.taken as usize * lanes;
        let got = controls.retro.read(&mut scratch[..wanted]);
        assert_eq!(
            got, wanted,
            "a span's samples are all there once its header is"
        );
        store.take(&span, &scratch[..wanted]);
        frames += span.taken as usize;
    }
    frames
}

/// A four-lane input whose lane `l` of frame `n` is `n + l / 4`, exactly in f32.
#[allow(clippy::cast_precision_loss)]
fn ramp(first: u64) -> Vec<f32> {
    (0..FRAMES as u64)
        .flat_map(|n| (0..4).map(move |lane| (first + n) as f32 + lane as f32 / 4.0))
        .collect()
}

#[test]
fn the_chosen_lanes_reach_the_store_exactly() {
    let controls = Controls::default();
    let mut callback = Callback::new();
    let store = Mutex::new(Store::new(30, 48_000, 2, Format::F32).unwrap());
    let mut scratch = vec![0.0_f32; 1 << 16];
    // ⚠ Lanes 3 and 4 of a four-lane interface.
    controls.retro.open(2, 2, Mode::Always);
    for block in 0..20_u64 {
        callback.block(&controls, &ramp(block * FRAMES as u64), 4);
    }
    assert_eq!(drain(&controls, &store, &mut scratch), 20 * FRAMES);
    let held = store.lock().unwrap();
    let mut out = Vec::new();
    held.copy(held.oldest(), held.written(), &mut out).unwrap();
    #[allow(clippy::cast_precision_loss)]
    for (frame, pair) in out.chunks_exact(2).enumerate() {
        assert_eq!(
            pair,
            [frame as f32 + 0.5, frame as f32 + 0.75],
            "frame {frame}"
        );
    }
    assert_eq!(controls.retro.dropped(), 0);
}

#[test]
fn closed_or_held_by_its_mode_the_tap_takes_nothing() {
    let controls = Controls::default();
    let mut callback = Callback::new();
    let store = Mutex::new(Store::new(30, 48_000, 2, Format::F32).unwrap());
    let mut scratch = vec![0.0_f32; 1 << 16];
    // Closed.
    callback.block(&controls, &ramp(0), 4);
    assert_eq!(drain(&controls, &store, &mut scratch), 0);
    assert!(!controls.retro.capturing());
    // ⛔ While Playing, with the transport stopped: nothing.
    controls.retro.open(0, 2, Mode::Playing);
    callback.block(&controls, &ramp(0), 4);
    assert_eq!(drain(&controls, &store, &mut scratch), 0);
    assert!(!controls.retro.capturing());
    // …and once it plays, the block is kept.
    controls.play();
    callback.block(&controls, &ramp(0), 4);
    assert_eq!(drain(&controls, &store, &mut scratch), FRAMES);
    assert!(controls.retro.capturing());
    // ⛔ While Armed: nothing until a track is.
    controls.retro.set_mode(Mode::Armed);
    callback.block(&controls, &ramp(0), 4);
    assert_eq!(drain(&controls, &store, &mut scratch), 0);
    controls.retro.set_armed(true);
    callback.block(&controls, &ramp(0), 4);
    assert_eq!(drain(&controls, &store, &mut scratch), FRAMES);
    // And closed again: nothing.
    controls.retro.close();
    callback.block(&controls, &ramp(0), 4);
    assert_eq!(drain(&controls, &store, &mut scratch), 0);
}

#[test]
fn a_save_while_capturing_loses_no_sample() {
    let controls = Arc::new(Controls::default());
    // ⛔ R6-1 (488.2): **a buffer that fills and rolls over** — 30 s at 8 kHz is 500 of the 1,500
    // blocks — so a save of everything held starts at an oldest frame every drain moves on.
    let store = Arc::new(Mutex::new(Store::new(30, 8_000, 2, Format::F32).unwrap()));
    controls.retro.open(0, 2, Mode::Always);
    let running = Arc::new(AtomicBool::new(true));
    let fed = Arc::new(AtomicU64::new(0));
    const BLOCKS: u64 = 1_500;

    // ── The audio thread: the callback at ten times real time. ──
    let audio = {
        let (controls, fed) = (Arc::clone(&controls), Arc::clone(&fed));
        std::thread::spawn(move || {
            let mut callback = Callback::new();
            for block in 0..BLOCKS {
                callback.block(&controls, &ramp(block * FRAMES as u64), 4);
                fed.store((block + 1) * FRAMES as u64, Ordering::Release);
                std::thread::sleep(Duration::from_millis(1));
            }
        })
    };
    // ── The worker: draining every millisecond. ──
    let worker = {
        let (controls, store, running) = (
            Arc::clone(&controls),
            Arc::clone(&store),
            Arc::clone(&running),
        );
        std::thread::spawn(move || {
            let mut scratch = vec![0.0_f32; 1 << 18];
            while running.load(Ordering::Acquire) {
                drain(&controls, &store, &mut scratch);
                std::thread::sleep(Duration::from_millis(1));
            }
            drain(&controls, &store, &mut scratch);
        })
    };
    // ── The saves: everything held, again and again, while it plays. ──
    let mut saves = 0;
    #[allow(clippy::cast_precision_loss)]
    let mut rolled = false;
    while fed.load(Ordering::Acquire) < BLOCKS * FRAMES as u64 {
        // ⚠ The range decided under the hold the copy begins under (`copy_out_holding`).
        let held = store.lock().unwrap();
        let (from, to) = (held.oldest(), held.written());
        if to == from {
            continue;
        }
        rolled |= from > 0;
        let saved = copy_out_holding(&store, held, from, to)
            .expect("a save while capturing is never refused");
        assert_eq!(
            saved.len() as u64,
            (to - from) * 2,
            "the length asked for, exactly"
        );
        for (index, pair) in saved.chunks_exact(2).enumerate() {
            let frame = (from + index as u64) as f32;
            assert_eq!(
                pair,
                [frame, frame + 0.25],
                "a hole in a save at frame {frame}"
            );
        }
        saves += 1;
    }
    audio.join().unwrap();
    std::thread::sleep(Duration::from_millis(20));
    running.store(false, Ordering::Release);
    worker.join().unwrap();

    assert!(saves >= 20, "only {saves} saves ran while capturing");
    assert!(rolled, "the buffer never rolled over under the saves");
    assert_eq!(
        controls.retro.dropped(),
        0,
        "⛔ the tap dropped samples during the saves"
    );
    let held = store.lock().unwrap();
    assert_eq!(
        held.written(),
        BLOCKS * FRAMES as u64,
        "every frame fed was kept"
    );
    let mut out = Vec::new();
    held.copy(held.oldest(), held.written(), &mut out).unwrap();
    #[allow(clippy::cast_precision_loss)]
    for (index, pair) in out.chunks_exact(2).enumerate() {
        let frame = (held.oldest() + index as u64) as f32;
        assert_eq!(pair, [frame, frame + 0.25]);
    }
}

#[test]
fn the_song_is_where_the_capture_says_it_was() {
    let controls = Controls::default();
    let mut callback = Callback::new();
    let store = Mutex::new(Store::new(30, 48_000, 2, Format::I24).unwrap());
    let mut scratch = vec![0.0_f32; 1 << 16];
    controls.retro.open(0, 2, Mode::Always);
    // Stopped for ten blocks, then playing from bar 1 for ten.
    for _ in 0..10 {
        callback.block(&controls, &[0.0; FRAMES * 2], 2);
    }
    controls.play();
    for _ in 0..10 {
        callback.block(&controls, &[0.0; FRAMES * 2], 2);
    }
    drain(&controls, &store, &mut scratch);
    let held = store.lock().unwrap();
    assert_eq!(held.tick_at(5 * FRAMES as u64), None, "stopped: no tick");
    // ⚠ The first block after Play is taken where the song began.
    let first = held.tick_at(10 * FRAMES as u64).expect("playing");
    let later = held.tick_at(15 * FRAMES as u64).expect("playing");
    assert!(
        first.abs() < 1e-6,
        "the take began at the song's start: {first}"
    );
    // 120 BPM at 960 ppq: 2.4 s of 48 kHz is 4,608 ticks… 5 blocks are 0.05 s.
    let expected = 5.0 * FRAMES as f64 / 48_000.0 * 2.0 * 960.0;
    assert!(
        (later - expected).abs() < 1.0,
        "{later} ticks, not {expected}"
    );
}
