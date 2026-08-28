//! ⛔ **TASK-053A, proven end to end: a clip on a track comes out of the
//! device buffer.**
//!
//! The roadmap is explicit that this task may not be proven by a unit test of
//! the player alone — *"that is the Phase Gate 2 lesson exactly"*. Every piece
//! of Phase 2's recording path was built and unit-tested while the shipped
//! application passed `None` for the tap and recorded nothing; every piece of
//! Phase 4's mixer was built and tested while nothing in the interface could
//! commit an operation. **The pieces are not the claim.**
//!
//! So this walks the whole chain in one test:
//!
//! ```text
//!   a real .wav on disk
//!     → ronin_project: an AudioSource and a Clip, committed as an Operation
//!       → ronin_app::playback: the worker plans and reads
//!         → ronin_audio::player: the ring
//!           → ronin_audio::mixer::to_graph: a Player node in the render plan
//!             → RenderPlan::process: the samples in the output buffer
//! ```
//!
//! ⚠ And it asserts on the **samples**, not on any of the joins.

use ronin_app::playback::Playback;
use ronin_audio::mixer::{ChannelKind, Mixer};
use ronin_audio::player::PlayerBank;
use ronin_project::project::Project;
use ronin_project::track::{Track, TrackKind};
use ronin_project::{ops, AudioSource, AudioSourceId, AuthorId, TrackId};
use std::io::Write;

// ⚠ Workspace dependencies this test does not use. See `two_hundred_tracks`.
use ronin_explorer as _;
use serde as _;
use serde_json as _;
use thiserror as _;
use ts_rs as _;

const RATE: u32 = 48_000;

/// A float32 `.wav` of a constant value, so a rendered block can be checked
/// against a number rather than against a shape.
///
/// ⚠ **It propagates rather than unwrapping.** `unwrap_used` and
/// `expect_used` are workspace warnings and CI runs `-D warnings`;
/// `clippy.toml`'s `allow-unwrap-in-tests` covers a `#[test]` function and not a
/// helper beside one. Propagating is what the lint is asking for anyway — a
/// fixture that cannot be written should say so, not panic inside a helper
/// whose caller has no idea what failed.
fn tone(path: &std::path::Path, frames: u32, value: f32) -> std::io::Result<()> {
    let data = frames * 4;
    let mut file = std::fs::File::create(path)?;
    file.write_all(b"RIFF")?;
    file.write_all(&(36 + data).to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16_u32.to_le_bytes())?;
    file.write_all(&3_u16.to_le_bytes())?;
    file.write_all(&1_u16.to_le_bytes())?;
    file.write_all(&RATE.to_le_bytes())?;
    file.write_all(&(RATE * 4).to_le_bytes())?;
    file.write_all(&4_u16.to_le_bytes())?;
    file.write_all(&32_u16.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&data.to_le_bytes())?;
    for _ in 0..frames {
        file.write_all(&value.to_le_bytes())?;
    }
    Ok(())
}

/// A project holding one audio track with one clip of a constant tone at bar 1.
fn session(name: &str, value: f32) -> std::io::Result<(Project, TrackId, std::path::PathBuf)> {
    let path = std::env::temp_dir().join(format!("ronin-plays-{name}.wav"));
    let _ = std::fs::remove_file(&path);
    tone(&path, RATE, value)?;

    let mut project = Project::new(AuthorId::nil(), "Plays", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "tone".to_owned(),
        path: Some(path.to_string_lossy().into_owned()),
        embedded: false,
        channels: 1,
        sample_rate: RATE,
        frames: u64::from(RATE),
        peaks_chunk: None,
        sha256: [0; 32],
    };
    // ⚠ One second at 120 BPM is two beats — 1 920 ticks at 960 PPQ.
    commit(
        &mut project,
        ops::import_audio(source, id, 0, 1_920, "tone"),
        2,
    );
    Ok((project, id, path))
}

/// Applies a gesture, or says which half of it refused.
///
/// ⚠ A gesture that changed nothing answers `Ok(None)` and is not a failure —
/// a fixture that expected an operation and got none is, so it says so. Written
/// once here so the tests read as what they are asserting rather than as error
/// handling.
fn commit(
    project: &mut Project,
    gesture: (ronin_project::OpKind, Vec<ronin_project::Edit>),
    at: i64,
) {
    match project.commit(gesture, at) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("the gesture changed nothing"),
        Err(error) => panic!("the project refused the gesture: {error}"),
    }
}

/// Everything the seam does, in the order it does it.
fn render(project: &Project, track: TrackId, frames: usize) -> Vec<f32> {
    let mut worker = Playback::new(RATE);
    worker.reproject(project);
    let bank = PlayerBank::new(worker.slots_needed().max(1));

    let mut mixer = Mixer::new();
    let channel = mixer.add(ChannelKind::Track, "Vocal");
    if let Some(strip) = mixer.get_mut(channel) {
        strip.player = worker.slot_of(track);
    }

    // ⚠ Several passes, because the worker writes one bounded chunk per track
    // per pass — exactly as the thread in `main.rs` does.
    worker.seek(&bank, 0);
    for _ in 0..8 {
        let wanted = worker.plan(project, &bank, 0);
        worker.render(&wanted, &bank);
    }

    let Ok(mut plan) = mixer.to_graph(frames) else {
        panic!("the render plan does not build");
    };
    plan.set_players(std::sync::Arc::new(bank));
    // ⚠ The transport is rolling: a stopped one plays no clips, deliberately.
    plan.set_rolling(true);

    let input = vec![0.0_f32; frames];
    let mut output = vec![0.0_f32; frames * 2];
    plan.process(
        &input,
        1,
        &mut output,
        2,
        frames,
        &ronin_audio::meter::Meters::new(4),
    );
    output
}

#[test]
fn a_clip_on_a_track_comes_out_of_the_device_buffer() {
    // ⛔ **The claim.** Before TASK-053A, `Mixer::to_graph` built the render plan
    // from channels alone — nothing read a clip into the graph, so a clip a
    // producer had recorded, placed, drawn, saved and undone was silent by
    // construction. This is the assertion that could not have passed then.
    let (project, track, path) = session("audible", 0.5).expect("writes the fixture");
    let output = render(&project, track, 256);

    assert!(
        output[0].abs() > 0.1,
        "a clip that is playing produced {} at the output",
        output[0]
    );
    // ⚠ Both device lanes, because the master's pan law feeds each side.
    assert!(output[1].abs() > 0.1, "only one lane carried the clip");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_track_with_no_clip_is_silent() {
    // ⚠ The other half: silence has to be silence, or the assertion above would
    // pass on a bug that filled the buffer with anything at all.
    let mut project = Project::new(AuthorId::nil(), "Empty", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let output = render(&project, id, 256);
    assert!(
        output.iter().all(|sample| sample.abs() < 1e-6),
        "an empty track was audible"
    );
}

#[test]
fn a_muted_clip_is_silent() {
    let (mut project, track, path) = session("muted", 0.9).expect("writes the fixture");
    let clip = project.clips_between(track, 0, 10_000)[0].id;
    commit(&mut project, ops::set_clip_muted(clip, true), 3);

    let output = render(&project, track, 256);
    assert!(
        output.iter().all(|sample| sample.abs() < 1e-6),
        "a muted clip was audible"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn the_clip_gain_is_applied_before_the_fader() {
    // ⚠ A clip at −6 dB is half the amplitude of one at unity, and the two are
    // different controls: this is the clip's own gain, not the track's fader.
    let (mut project, track, path) = session("gain", 0.5).expect("writes the fixture");
    let clip = project.clips_between(track, 0, 10_000)[0].id;
    commit(&mut project, ops::set_clip_gain(clip, -6.0), 3);

    let output = render(&project, track, 256);
    assert!(
        output[0].abs() > 0.05 && output[0].abs() < 0.35,
        "a clip at −6 dB produced {}",
        output[0]
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_source_whose_file_has_moved_plays_silence_without_stopping_anything() {
    // ⛔ `AudioSource`'s own rule: the project still opens and the clip draws as
    // missing. One moved sample must never stop a session — so this must be
    // silence and a completed render, not a panic and not an error.
    let (project, track, path) = session("moved", 0.9).expect("writes the fixture");
    std::fs::remove_file(&path).expect("removes the file");

    let output = render(&project, track, 256);
    assert!(output.iter().all(|sample| sample.abs() < 1e-6));
}
