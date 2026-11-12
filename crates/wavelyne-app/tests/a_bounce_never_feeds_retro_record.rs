//! ⛔⛔ **A BOUNCE NEVER FEEDS RETRO RECORD** — TASK-482's Verify (PRD FR-145: *"a bounce while
//! capturing carries nothing of it"*; the plan's FR-029: *"no capture, no save, no UI side effects
//! during a bounce"*).
//!
//! Retro Record capturing the live input while the song is exported, the way a producer works:
//! the engine's callback keeps running on one thread with the input playing into it, and an
//! export renders the song offline on another — many times faster than real time. ⛔ Afterwards
//! the buffer holds exactly the input the callback heard, frame for frame, and nothing of the
//! song; the export is bit-identical to one rendered with Retro Record wiped and off. The shape
//! half (the tap fed from `render_block` alone) is
//! `crates/wavelyne-audio/tests/retro_record_is_never_printed.rs`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use wavelyne_app::bounce;
use wavelyne_app::mixer::Projection;
use wavelyne_app::playback::Playback;
use wavelyne_app::retro::{InputHost, RetroFormat, RetroRecord, RetroSaveAsk, RetroSettings};
use wavelyne_audio::engine::{render_block, Block, Controls};
use wavelyne_audio::mixer::Mixer;
use wavelyne_project::project::Project;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AudioSource, AudioSourceId, AuthorId};

// ⚠ Workspace dependencies this test binary does not use directly.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

const RATE: u32 = 48_000;
const FRAMES: usize = 480;

/// A song with one audio clip: a loud tone, two seconds — nothing like the input.
fn song(dir: &std::path::Path) -> Project {
    let path = dir.join("song.wav");
    let _ = std::fs::remove_file(&path);
    let Ok(mut writer) = wavelyne_audio::wav::TakeWriter::create(&path, 2, RATE) else {
        panic!("the song's file could not be made");
    };
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let samples: Vec<f32> = (0..2 * RATE as usize)
        .flat_map(|i| {
            let v =
                (0.8 * (std::f64::consts::TAU * 220.0 * i as f64 / f64::from(RATE)).sin()) as f32;
            [v, v]
        })
        .collect();
    if writer
        .write(&samples)
        .and_then(|()| writer.finish())
        .is_err()
    {
        panic!("the song's file could not be written");
    }
    let mut project = Project::new(AuthorId::nil(), "Song", 0);
    let track = Track::new(TrackKind::Audio, "Song");
    let track_id = track.id;
    if project.commit(ops::add_track(track), 1).is_err() {
        panic!("the track was refused");
    }
    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "song".to_owned(),
        path: Some(path.to_string_lossy().into_owned()),
        embedded: false,
        channels: 2,
        sample_rate: RATE,
        frames: 2 * u64::from(RATE),
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: true,
    };
    if project
        .commit(ops::import_audio(source, track_id, 0, 3_840, "song"), 2)
        .is_err()
    {
        panic!("the clip was refused");
    }
    project
}

/// The song, exported.
fn exported(project: &Project) -> Vec<f32> {
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(project, &mut mixer);
    let mut playback = Playback::new(RATE);
    playback.reproject(project);
    projection.wire_streams(project, &mut mixer, &playback);
    match bounce::render(
        project,
        &mixer,
        &projection,
        RATE,
        None,
        bounce::Reading::Everything,
        0,
        wavelyne_app::exporting::silent(),
    ) {
        Ok(samples) => samples,
        Err(error) => panic!("the song did not export: {error:?}"),
    }
}

/// The live input: a quiet ramp a test can recognise, frame `n` at `n / 2^20`.
#[allow(clippy::cast_precision_loss)]
fn input(first: u64) -> Vec<f32> {
    (0..FRAMES as u64)
        .flat_map(|n| {
            let v = (first + n) as f32 / 1_048_576.0;
            [v, -v]
        })
        .collect()
}

#[test]
fn a_bounce_while_capturing_carries_nothing_of_it_and_feeds_it_nothing() {
    let dir = std::env::temp_dir().join(format!("wavelyne-retro-bounce-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let project = song(&dir);
    let alone = exported(&project);

    // ── Retro Record on an engine, capturing in f32. ──
    let controls = Arc::new(Controls::default());
    let retro = RetroRecord::new(
        Arc::clone(&controls),
        || InputHost {
            device: Some("Test Interface".to_owned()),
            channels: 2,
            rate: RATE,
        },
        || false,
        None,
    );
    retro
        .set(RetroSettings {
            consented: true,
            seconds: 60,
            format: RetroFormat::F32,
            ..RetroSettings::default()
        })
        .unwrap();
    retro.capture(true).unwrap();

    // ── The callback, live, while the export runs on this thread. ──
    let live = Arc::new(AtomicBool::new(true));
    let callback = {
        let (controls, live) = (Arc::clone(&controls), Arc::clone(&live));
        std::thread::spawn(move || {
            let (plans, mut audio) =
                wavelyne_audio::schedule::channel::<wavelyne_audio::graph::RenderPlan>();
            let (timings, mut timing) = wavelyne_audio::schedule::channel();
            let _keep = (plans, timings);
            let mut transport = wavelyne_audio::transport::Transport::new(RATE);
            let meters = wavelyne_audio::meter::Meters::new(2);
            let mut click = wavelyne_audio::click::Metronome::new();
            let mut blocks = 0_u64;
            while live.load(Ordering::Acquire) || blocks < 200 {
                let mut output = [0.0_f32; FRAMES * 2];
                render_block(
                    &mut audio,
                    &mut timing,
                    &mut transport,
                    &controls,
                    &meters,
                    &wavelyne_audio::taps::Taps::none(),
                    Block {
                        input: &input(blocks * FRAMES as u64),
                        input_channels: 2,
                        output: &mut output,
                        output_channels: 2,
                    },
                    None,
                    &mut click,
                );
                blocks += 1;
                std::thread::sleep(std::time::Duration::from_micros(500));
            }
            blocks
        })
    };
    let mut scratch = vec![0.0_f32; wavelyne_audio::retro::TRANSFER_SAMPLES];
    let mut during = Vec::new();
    for _ in 0..3 {
        retro.pass(&mut scratch);
        during = exported(&project);
        retro.pass(&mut scratch);
    }
    live.store(false, Ordering::Release);
    let blocks = callback.join().unwrap();
    retro.pass(&mut scratch);

    // ⛔ The export is the song's, whatever was being captured meanwhile.
    assert_eq!(during.len(), alone.len());
    assert!(
        during
            .iter()
            .zip(&alone)
            .all(|(a, b)| a.to_bits() == b.to_bits()),
        "⛔ an export made while capturing differs from one made without"
    );

    // ⛔ And the buffer holds the input, frame for frame — nothing of the song.
    let status = retro.status();
    assert_eq!(status.dropped, 0.0, "the capture lost nothing");
    #[allow(clippy::cast_precision_loss)]
    let fed = (blocks * FRAMES as u64) as f64;
    assert!(
        (status.newest - fed).abs() < 0.5,
        "it held {} of {fed} frames",
        status.newest
    );
    let take = retro
        .take(&RetroSaveAsk {
            range: "all".to_owned(),
            ..RetroSaveAsk::default()
        })
        .unwrap();
    #[allow(clippy::cast_precision_loss)]
    for (frame, pair) in take.audio.chunks_exact(2).enumerate() {
        let v = frame as f32 / 1_048_576.0;
        assert_eq!(
            pair,
            [v, -v],
            "⛔ frame {frame} of the buffer is not the input"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
