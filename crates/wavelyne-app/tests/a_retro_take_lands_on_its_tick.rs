//! ⛔⛔ **A RETRO RECORD TAKE LANDS ON THE TICK IT WAS PLAYED** — TASK-481 (PRD FR-144's
//! acceptance: *"a capture saved as a clip at the right tick"*; the plan's FR-006, FR-007, FR-017).
//!
//! The whole road, through the engine's own callback body and the real readers:
//!
//! ```text
//!   the input and the keyboard, played while the song rolls from bar 3
//!     → render_block → the tap → the worker → the store       (the riff nobody pressed record for)
//!     → RetroRecord::take                                       (all of it, the last N, a selection)
//!     → retro::write_wav                                        (a broadcast wave, read back exactly)
//!     → retro::land, under one session                         (an audio clip and a MIDI clip, at bar 3)
//! ```

use std::sync::Arc;

use wavelyne_app::retro::{
    self, InputHost, RetroFormat, RetroRecord, RetroSaveAsk, RetroSettings, RetroTake,
};
use wavelyne_app::session::Session;
use wavelyne_audio::engine::{render_block, Block, Controls};
use wavelyne_audio::transport::{Transport, SUBTICKS_PER_TICK};
use wavelyne_project::template::Template;
use wavelyne_project::{AuthorId, ClipContent, TrackKind};

// ⚠ Workspace dependencies this test binary does not use directly.
use engine as _;
use freally_extract as _;
use freally_library as _;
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
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

const RATE: u32 = 48_000;
const FRAMES: usize = 480;
/// Bar 3 at 960 PPQ in 4/4.
const BAR_THREE: u64 = 2 * 4 * 960;

/// An engine's callback with no device.
struct Callback {
    audio: wavelyne_audio::schedule::AudioSide<wavelyne_audio::graph::RenderPlan>,
    timing: wavelyne_audio::schedule::AudioSide<wavelyne_audio::transport::Timing>,
    _keep: (
        wavelyne_audio::schedule::Scheduler<wavelyne_audio::graph::RenderPlan>,
        wavelyne_audio::schedule::Scheduler<wavelyne_audio::transport::Timing>,
    ),
    transport: Transport,
    meters: wavelyne_audio::meter::Meters,
    click: wavelyne_audio::click::Metronome,
}

impl Callback {
    fn new() -> Self {
        let (plans, audio) = wavelyne_audio::schedule::channel();
        let (timings, timing) = wavelyne_audio::schedule::channel();
        Self {
            audio,
            timing,
            _keep: (plans, timings),
            transport: Transport::new(RATE),
            meters: wavelyne_audio::meter::Meters::new(2),
            click: wavelyne_audio::click::Metronome::new(),
        }
    }

    fn block(&mut self, controls: &Controls, input: &[f32]) {
        let mut output = [0.0_f32; FRAMES * 2];
        render_block(
            &mut self.audio,
            &mut self.timing,
            &mut self.transport,
            controls,
            &self.meters,
            &wavelyne_audio::taps::Taps::none(),
            Block {
                input,
                input_channels: 2,
                output: &mut output,
                output_channels: 2,
            },
            None,
            &mut self.click,
        );
    }
}

/// A riff: frame `n` of block `b` is a sine the test can read back, the right at half the left.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn riff(block: u64) -> Vec<f32> {
    (0..FRAMES as u64)
        .flat_map(|n| {
            let at = (block * FRAMES as u64 + n) as f64 / f64::from(RATE);
            let v = (0.5 * (std::f64::consts::TAU * 330.0 * at).sin()) as f32;
            [v, v * 0.5]
        })
        .collect()
}

/// Retro Record on its own engine, consented, in `format`, capturing.
fn capturing(format: RetroFormat) -> (Arc<Controls>, Arc<RetroRecord>) {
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
    let set = retro.set(RetroSettings {
        consented: true,
        seconds: 30,
        format,
        ..RetroSettings::default()
    });
    if let Err(problem) = set.and_then(|_| retro.capture(true)) {
        panic!("capture did not start: {problem}");
    }
    (controls, retro)
}

/// The chunks of a RIFF file, by tag.
fn chunks(bytes: &[u8]) -> Vec<([u8; 4], &[u8])> {
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(&bytes[8..12], b"WAVE");
    let mut out = Vec::new();
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let word = |from: usize| {
            [
                bytes[from],
                bytes[from + 1],
                bytes[from + 2],
                bytes[from + 3],
            ]
        };
        let tag = word(at);
        let size = u32::from_le_bytes(word(at + 4)) as usize;
        out.push((tag, &bytes[at + 8..at + 8 + size]));
        at += 8 + size + size % 2;
    }
    out
}

#[test]
fn a_riff_played_from_bar_three_lands_at_bar_three_as_audio_and_midi() {
    let dir = std::env::temp_dir().join(format!("wavelyne-retro-lands-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (controls, retro) = capturing(RetroFormat::F32);
    let mut callback = Callback::new();
    let mut scratch = vec![0.0_f32; wavelyne_audio::retro::TRANSFER_SAMPLES];

    // ── Stopped for a second: noodling nobody wants. Then the song from bar 3. ──
    let mut block = 0;
    for _ in 0..100 {
        callback.block(&controls, &[0.0; FRAMES * 2]);
        retro.pass(&mut scratch);
    }
    controls.locate(BAR_THREE * SUBTICKS_PER_TICK);
    controls.play();
    for _ in 0..400 {
        callback.block(&controls, &riff(block));
        retro.pass(&mut scratch);
        // ⛔ A key struck half a second in and let go a second in — the keyboard's own thread.
        if block == 50 {
            retro.hear_midi(&[0x90, 64, 100]);
        }
        if block == 100 {
            retro.hear_midi(&[0x80, 64, 0]);
        }
        block += 1;
    }

    // ── The last four seconds: exactly the riff (400 blocks of 10 ms). ──
    let take = retro
        .take(&RetroSaveAsk {
            range: "last".to_owned(),
            seconds: Some(4.0),
            ..RetroSaveAsk::default()
        })
        .unwrap();
    assert_eq!(take.channels, 2);
    assert_eq!(
        take.audio.len(),
        4 * RATE as usize * 2,
        "the length asked for, to the sample"
    );
    let start = take.start_tick.expect("played with the song rolling");
    // ⚠ The first block after Play is where the song began: bar 3, exactly.
    assert!(
        (start - BAR_THREE as f64).abs() < 1.0,
        "the take starts at {start}, not bar 3"
    );
    let riffed: Vec<f32> = (0..400).flat_map(riff).collect();
    assert_eq!(take.audio, riffed, "⛔ the take is not what was played");
    assert_eq!(take.notes.len(), 1, "the key struck is a note");
    let note = take.notes[0];
    assert_eq!((note.key, note.velocity), (64, 100));
    // ⚠ On the frame it was played on, to within a block.
    assert!(
        (note.start - 0.5).abs() < 0.02,
        "the note starts at {}",
        note.start
    );
    assert!(
        (note.duration - 0.5).abs() < 0.02,
        "the note lasts {}",
        note.duration
    );

    // ── A broadcast wave, read back exactly. ──
    let path = dir.join(format!("{}.wav", take.name));
    retro::write_wav(&take, RetroFormat::F32, &path).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let chunks = chunks(&bytes);
    let fmt = chunks.iter().find(|(tag, _)| tag == b"fmt ").unwrap().1;
    assert_eq!(u16::from_le_bytes([fmt[0], fmt[1]]), 3, "IEEE float");
    assert_eq!(u16::from_le_bytes([fmt[2], fmt[3]]), 2);
    assert_eq!(u32::from_le_bytes(fmt[4..8].try_into().unwrap()), RATE);
    let bext = chunks
        .iter()
        .find(|(tag, _)| tag == b"bext")
        .expect("⛔ no bext chunk")
        .1;
    // ⚠ The name's own length: the slice was 22, the old name's, and since the rename it took the
    // padding byte after "Wavelyne Retro Record" (21) with it.
    assert_eq!(&bext[..retro::NAME.len()], retro::NAME.as_bytes());
    assert_eq!(
        bext[retro::NAME.len()],
        0,
        "the description ends where the name does"
    );
    assert_eq!(bext[324], b'-', "an origination date");
    let data = chunks.iter().find(|(tag, _)| tag == b"data").unwrap().1;
    let back: Vec<f32> = data
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect();
    assert_eq!(back, take.audio, "⛔ the file is not the take");

    // ── Landed in a session: an audio clip and a MIDI clip, both at bar 3. ──
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let landed = retro::land(&mut session, &take, Some(&path), 0, 10).unwrap();
    assert_eq!(landed.at_tick, BAR_THREE);
    let project = session.project();
    let audio_track = landed.audio_track.expect("an audio clip");
    assert_eq!(project.track(audio_track).unwrap().kind, TrackKind::Audio);
    let clips = project.clips_on(audio_track);
    let clip = clips.last().expect("the audio landed");
    assert_eq!(
        clip.start_tick, BAR_THREE,
        "⛔ the audio clip is not where it was played"
    );
    assert!(matches!(clip.content, ClipContent::Audio { .. }));
    let midi_track = landed.midi_track.expect("a MIDI clip");
    assert_eq!(project.track(midi_track).unwrap().kind, TrackKind::Midi);
    let clip = project
        .clips_on(midi_track)
        .last()
        .copied()
        .expect("the MIDI landed");
    assert_eq!(
        clip.start_tick, BAR_THREE,
        "⛔ the MIDI clip is not where it was played"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn played_with_the_song_stopped_it_lands_at_the_playhead() {
    let dir = std::env::temp_dir().join(format!("wavelyne-retro-stopped-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (controls, retro) = capturing(RetroFormat::I24);
    let mut callback = Callback::new();
    let mut scratch = vec![0.0_f32; wavelyne_audio::retro::TRANSFER_SAMPLES];
    for block in 0..100 {
        callback.block(&controls, &riff(block));
        retro.pass(&mut scratch);
    }
    let take = retro
        .take(&RetroSaveAsk {
            range: "all".to_owned(),
            ..RetroSaveAsk::default()
        })
        .unwrap();
    assert_eq!(take.start_tick, None, "the song was not playing");
    // ⚠ i24: back to its quantisation.
    let riffed: Vec<f32> = (0..100).flat_map(riff).collect();
    for (held, played) in take.audio.iter().zip(&riffed) {
        assert!(
            (held - played).abs() <= 1.0 / 8_388_607.0,
            "{held} against {played}"
        );
    }
    let path = dir.join("stopped.wav");
    retro::write_wav(&take, RetroFormat::I24, &path).unwrap();
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let landed = retro::land(&mut session, &take, Some(&path), 1_234, 10).unwrap();
    assert_eq!(
        landed.at_tick, 1_234,
        "⛔ a stopped take lands at the playhead"
    );
    let track = landed.audio_track.unwrap();
    assert_eq!(
        session.project().clips_on(track).last().unwrap().start_tick,
        1_234
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_selection_is_exactly_what_was_chosen_and_a_wipe_leaves_nothing_to_save() {
    let (controls, retro) = capturing(RetroFormat::F32);
    let mut callback = Callback::new();
    let mut scratch = vec![0.0_f32; wavelyne_audio::retro::TRANSFER_SAMPLES];
    for block in 0..50 {
        callback.block(&controls, &riff(block));
        retro.pass(&mut scratch);
    }
    let take: RetroTake = retro
        .take(&RetroSaveAsk {
            range: "selection".to_owned(),
            from: Some(4_800.0),
            to: Some(9_600.0),
            ..RetroSaveAsk::default()
        })
        .unwrap();
    let riffed: Vec<f32> = (0..50).flat_map(riff).collect();
    assert_eq!(take.audio, riffed[4_800 * 2..9_600 * 2]);
    // ⛔ The panic wipe: nothing held, nothing to save, no memory kept.
    let status = retro.wipe();
    assert_eq!(status.ram_bytes, 0.0);
    assert_eq!(
        retro.take(&RetroSaveAsk {
            range: "all".to_owned(),
            ..RetroSaveAsk::default()
        }),
        Err("retro.nothingHeld".to_owned())
    );
}
