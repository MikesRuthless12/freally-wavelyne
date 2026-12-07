//! ⛔⛔ **A MOVED CLIP IS HEARD MOVED AND EXPORTS MOVED; A STRETCHED ONE KEEPS ITS
//! PITCH AT ITS NEW LENGTH** — TASK-412 (PRD FR-120) and TASK-413 (FR-121).
//!
//! The whole road, on real files and through the real readers:
//!
//! ```text
//!   a stereo take on disk
//!     → editor::pitch_move_gesture   (a span of ticks → the source's frames, one Operation)
//!     → rendition::plan / ensure     (TD-PSOLA, WSOLA, off the audio thread, kept on disk)
//!     → playback::Playback           (live: the rendition read in place of the file)
//!     → bounce::render               (an export: every rendition made before its first block)
//! ```
//!
//! ⚠ **It asserts on the samples**: the pitch YIN reads where the move is and
//! where it is not, the length a stretch comes out, and that undo is heard.

use std::f64::consts::TAU;
use std::path::{Path, PathBuf};

use wavelyne_app::mixer::Projection;
use wavelyne_app::playback::Playback;
use wavelyne_app::{bounce, editor, rendition};
use wavelyne_audio::mixer::Mixer;
use wavelyne_audio::player::PlayerBank;
use wavelyne_project::clip::{StretchMode, WarpMarker};
use wavelyne_project::history::History;
use wavelyne_project::project::Project;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AudioSource, AudioSourceId, AuthorId, ClipId, TrackId};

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

const RATE: u32 = 48_000;
/// One second at 120 BPM, 960 PPQ.
const SECOND: u64 = 1_920;

/// ⛔ **This binary's renditions, in a scratch folder** — never the producer's
/// own data folder. The first test to ask sets it; every test asks.
fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavelyne-moved-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let _ = rendition::shared_in(dir.join("Renditions"));
    dir
}

/// A stereo float take of a sine at `hz`, `seconds` long, the right at half the
/// left — written the way Wavelyne writes a take.
fn take(path: &Path, hz: f64, seconds: u64) -> u64 {
    let _ = std::fs::remove_file(path);
    let Ok(mut writer) = wavelyne_audio::wav::TakeWriter::create(path, 2, RATE) else {
        panic!("the take could not be created");
    };
    let frames = seconds * u64::from(RATE);
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let samples: Vec<f32> = (0..frames)
        .flat_map(|i| {
            let v = (0.4 * (TAU * hz * i as f64 / f64::from(RATE)).sin()) as f32;
            [v, v * 0.5]
        })
        .collect();
    if writer.write(&samples).is_err() || writer.finish().is_err() {
        panic!("the take could not be written");
    }
    frames
}

/// A project with one audio track whose one clip plays `path` from bar one,
/// `ticks` long, its history fed the way `Session::commit` feeds it.
fn session(path: &Path, frames: u64, ticks: u64) -> (Project, History, TrackId, ClipId) {
    let mut project = Project::new(AuthorId::nil(), "Moved", 0);
    let mut history = History::new();
    let track = Track::new(TrackKind::Audio, "Vocal");
    let track_id = track.id;
    match project.commit(ops::add_track(track), 1) {
        Ok(Some(operation)) => history.observe(&operation),
        other => panic!("the track did not land: {other:?}"),
    }
    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "take".to_owned(),
        path: Some(path.to_string_lossy().into_owned()),
        embedded: false,
        channels: 2,
        sample_rate: RATE,
        frames,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: true,
    };
    let operation = match project.commit(ops::import_audio(source, track_id, 0, ticks, "take"), 2) {
        Ok(Some(operation)) => operation,
        other => panic!("the take did not land: {other:?}"),
    };
    history.observe(&operation);
    let clip = project.clips_on(track_id)[0].id;
    (project, history, track_id, clip)
}

/// The project rendered as an export renders it, the left channel.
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
        Ok(samples) => samples.iter().step_by(2).copied().collect(),
        Err(error) => panic!("the project did not export: {error}"),
    }
}

/// The pitch YIN reads in the 2048 frames of `x` from `at`.
fn pitch_at(x: &[f32], at: usize) -> f32 {
    match wavelyne_studio::yin::Yin::new(48_000.0, 2048).detect(&x[at..at + 2048]) {
        Some((hz, _)) => hz,
        None => panic!("no pitch at {at}"),
    }
}

fn assert_pitch(x: &[f32], at: usize, want: f32, what: &str) {
    let hz = pitch_at(x, at);
    assert!(
        (hz - want).abs() <= want * 0.01,
        "⛔ {what}: {hz} Hz at frame {at}, {want} Hz wanted"
    );
}

fn commit(project: &mut Project, history: &mut History, gesture: ops::Gesture) {
    match project.commit(gesture, 10) {
        Ok(Some(operation)) => history.observe(&operation),
        other => panic!("the gesture did not land: {other:?}"),
    }
}

/// ⛔⛔ **AN EXPORT CARRIES THE MOVE, ONLY WHERE IT WAS MADE — AND UNDO IS HEARD.**
#[test]
fn an_export_carries_a_pitch_move_and_its_undo() {
    let dir = scratch();
    let path = dir.join("export.wav");
    let frames = take(&path, 220.0, 2);
    let (mut project, mut history, _, clip) = session(&path, frames, 2 * SECOND);

    // Half a second to a second and a half, up five semitones.
    let Ok((gesture, plan)) = editor::pitch_move_gesture(
        &project,
        &clip.to_string(),
        SECOND / 2,
        SECOND * 3 / 2,
        5,
        0,
    ) else {
        panic!("the move was refused");
    };
    assert!(plan.is_some(), "a move on a file here needs a rendition");
    commit(&mut project, &mut history, gesture);

    // ⚠ Nothing made it yet: the export makes it before its first block.
    let heard = exported(&project);
    assert!(heard.len() >= 96_000, "{} frames", heard.len());
    let up = 220.0 * 2f32.powf(5.0 / 12.0);
    assert_pitch(&heard, 40_000, up, "inside the move");
    assert_pitch(&heard, 4_000, 220.0, "before the move");
    assert_pitch(&heard, 84_000, 220.0, "after the move");

    // ⛔ One press of undo, and the export is the take as it was.
    match history.undo(&mut project, AuthorId::nil(), 20) {
        Ok(Some(_)) => {}
        other => panic!("the undo did not happen: {other:?}"),
    }
    let undone = exported(&project);
    assert_pitch(&undone, 40_000, 220.0, "after the undo");
    // ⚠ And redo is the rendition already made, not a second render.
    match history.redo(&mut project, AuthorId::nil(), 21) {
        Ok(Some(_)) => {}
        other => panic!("the redo did not happen: {other:?}"),
    }
    assert_pitch(&exported(&project), 40_000, up, "after the redo");
}

/// ⛔⛔ **LIVE PLAYBACK READS THE RENDITION ONCE IT IS MADE** — and, until it is,
/// plays the clip as it was before the edit (never silence, never a stall).
#[test]
fn live_playback_hears_the_rendition_once_it_is_made() {
    let dir = scratch();
    let path = dir.join("live.wav");
    let frames = take(&path, 220.0, 2);
    let (mut project, mut history, track, clip) = session(&path, frames, 2 * SECOND);
    let Ok((gesture, plan)) =
        editor::pitch_move_gesture(&project, &clip.to_string(), 0, 2 * SECOND, -3, 0)
    else {
        panic!("the move was refused");
    };
    let Some(plan) = plan else {
        panic!("no rendition planned");
    };
    commit(&mut project, &mut history, gesture);

    let listen = |project: &Project| -> Vec<f32> {
        let mut worker = Playback::new(RATE);
        worker.reproject(project);
        let bank = PlayerBank::new(worker.slots_needed());
        worker.seek(&bank, 0);
        worker.fill_ahead(project, &bank, 0, 16_384);
        let Some(slot) = worker.slot_of(track) else {
            panic!("the track has no slot");
        };
        let Some(ring) = bank.ring(slot as usize) else {
            panic!("the slot has no ring");
        };
        let mut out = vec![0.0_f32; 16_384 * 2];
        let read = ring.pop(&mut out);
        out.truncate(read);
        out.iter().step_by(2).copied().collect()
    };

    // Before it is made: the take as it was, 220 Hz.
    if !rendition::shared().is_ready(plan.key) {
        assert_pitch(
            &listen(&project),
            4_000,
            220.0,
            "before the rendition landed",
        );
    }
    // Made (the command does this with the bar), then heard moved: 185 Hz.
    if let Err(why) = rendition::shared().ensure(&plan, &mut |_, _| {}) {
        panic!("the rendition was refused: {why}");
    }
    assert_pitch(
        &listen(&project),
        4_000,
        220.0 * 2f32.powf(-3.0 / 12.0),
        "once the rendition landed",
    );
}

/// ⛔⛔ **TASK-413: A STRETCHED CLIP FOLLOWS THE GRID AT ITS OWN PITCH** — two
/// seconds of a 440 Hz take tied to three seconds of grid plays three seconds
/// at 440 Hz. ⚠ The control: the same marks under *Repitch* play at 293 Hz.
#[test]
fn a_stretched_clip_exports_at_the_new_length_and_the_old_pitch() {
    let dir = scratch();
    let path = dir.join("stretch.wav");
    let frames = take(&path, 440.0, 2);
    let (mut project, mut history, _, clip) = session(&path, frames, 3 * SECOND);
    let marks = vec![
        WarpMarker {
            source_frame: 0,
            tick: 0,
        },
        WarpMarker {
            source_frame: frames,
            tick: 3 * SECOND,
        },
    ];
    for change in [
        ops::AudioClipEdit::WarpMarkers(marks),
        ops::AudioClipEdit::Stretch(StretchMode::Stretch),
    ] {
        let Some(gesture) = ops::edit_audio_clip(&project, clip, change) else {
            panic!("the edit was refused");
        };
        commit(&mut project, &mut history, gesture);
    }
    let Ok(Some(plan)) = editor::rendition_of(&project, &clip.to_string()) else {
        panic!("a stretched clip needs a rendition");
    };
    assert!(plan
        .rate
        .is_some_and(|rate| (rate - 2.0 / 3.0).abs() < 1e-6));

    let heard = exported(&project);
    assert!(heard.len() >= 144_000, "{} frames", heard.len());
    for at in [20_000, 70_000, 130_000] {
        assert_pitch(&heard, at, 440.0, "stretched");
    }
    // ⚠ And it sounds to the end of the three seconds, not two.
    let tail = &heard[136_000..142_000];
    let peak = tail.iter().fold(0.0_f32, |top, v| top.max(v.abs()));
    assert!(
        peak > 0.05,
        "the stretch stopped early: {peak} near its end"
    );

    // ⛔ The control: Repitch at the same marks is tape — a fifth down.
    let Some(gesture) = ops::edit_audio_clip(
        &project,
        clip,
        ops::AudioClipEdit::Stretch(StretchMode::Repitch),
    ) else {
        panic!("the edit was refused");
    };
    commit(&mut project, &mut history, gesture);
    assert_pitch(&exported(&project), 70_000, 440.0 * 2.0 / 3.0, "repitched");
}
