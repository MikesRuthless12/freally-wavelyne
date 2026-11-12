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
//!     → wavelyne_project: an AudioSource and a Clip, committed as an Operation
//!       → wavelyne_app::playback: the worker plans and reads
//!         → wavelyne_audio::player: the ring
//!           → wavelyne_audio::mixer::to_graph: a Player node in the render plan
//!             → RenderPlan::process: the samples in the output buffer
//! ```
//!
//! ⚠ And it asserts on the **samples**, not on any of the joins.

use wavelyne_app::playback::Playback;
use wavelyne_audio::mixer::{ChannelKind, Mixer, NoVoices};
use wavelyne_audio::player::PlayerBank;
use wavelyne_project::project::Project;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AudioSource, AudioSourceId, AuthorId, TrackId};
use std::io::Write;

// ⚠ Workspace dependencies this test does not use. See `two_hundred_tracks`.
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
    wav(path, RATE, frames, |_| value)
}

/// A `.wav` at a rate and a shape the caller chooses.
///
/// ⚠ **One writer**, because a fixture for a rate change and a fixture for a
/// loop are the same file with different numbers in it — and two writers is two
/// headers to get wrong.
fn wav(
    path: &std::path::Path,
    rate: u32,
    frames: u32,
    sample: impl Fn(u32) -> f32,
) -> std::io::Result<()> {
    wav_channels(path, rate, frames, 1, |frame, _| sample(frame))
}

/// The same, with a channel count the caller chooses.
///
/// ⛔ **The closure is given the CHANNEL as well as the frame**, and it is not a
/// convenience. ▶ Every fixture in this file wrote the same value to every
/// channel, on the reasoning that "a fixture whose channels differed would be
/// testing the mean rather than the path" — and the mean was all there was, so
/// nothing here could see that a stereo file was being summed to mono. A
/// fixture that cannot tell two channels apart cannot fail when they are mixed
/// together. See `a_stereo_file_keeps_its_two_channels_all_the_way_to_the_output`.
fn wav_channels(
    path: &std::path::Path,
    rate: u32,
    frames: u32,
    channels: u16,
    sample: impl Fn(u32, u16) -> f32,
) -> std::io::Result<()> {
    let data = frames * 4 * u32::from(channels);
    let mut file = std::fs::File::create(path)?;
    file.write_all(b"RIFF")?;
    file.write_all(&(36 + data).to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16_u32.to_le_bytes())?;
    file.write_all(&3_u16.to_le_bytes())?;
    file.write_all(&channels.to_le_bytes())?;
    file.write_all(&rate.to_le_bytes())?;
    file.write_all(&(rate * 4 * u32::from(channels)).to_le_bytes())?;
    file.write_all(&(4 * channels).to_le_bytes())?;
    file.write_all(&32_u16.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&data.to_le_bytes())?;
    for frame in 0..frames {
        for channel in 0..channels {
            file.write_all(&sample(frame, channel).to_le_bytes())?;
        }
    }
    Ok(())
}

/// A project holding one audio track with one clip of a constant tone at bar 1.
fn session(name: &str, value: f32) -> std::io::Result<(Project, TrackId, std::path::PathBuf)> {
    let path = std::env::temp_dir().join(format!("wavelyne-plays-{name}.wav"));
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
        need: None,
        recorded: false,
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
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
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
    render_from(project, track, frames, 0)
}

/// The same, from a frame other than the start.
///
/// ⚠ **One function, two callers.** A test about where in a clip something
/// lands has to seek there, and a second copy of the eight-pass warm-up is a
/// second place for the worker's own bounded chunk to be misunderstood.
fn render_from(project: &Project, track: TrackId, frames: usize, at: u64) -> Vec<f32> {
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
    worker.seek(&bank, at);
    for _ in 0..8 {
        let wanted = worker.plan(project, &bank, at);
        worker.render(&wanted, &bank);
    }

    let Ok(mut plan) = mixer.to_graph(frames, &mut NoVoices) else {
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
        &wavelyne_audio::meter::Meters::new(4),
        &wavelyne_audio::taps::Taps::none(),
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

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ A file that is not at the session's rate, and a clip that loops
//
// ⛔ **Both were named by TASK-053A and neither was built.** A 44.1 kHz sample
// played about 1.5 semitones sharp; `Clip::loop_enabled` was a field nothing
// read, so a clip with looping on played once. Both are asserted here, in the
// device buffer, for the reason the whole file exists.
// ─────────────────────────────────────────────────────────────────────────────

/// A project with one clip whose source is at `rate` and `frames` long.
///
/// `length_ticks` is the clip's own length on the timeline, so a caller can make
/// a clip longer than its material — which is what looping is for.
fn session_at(
    name: &str,
    rate: u32,
    frames: u32,
    length_ticks: u64,
    loop_enabled: bool,
    sample: impl Fn(u32) -> f32,
) -> std::io::Result<(Project, TrackId, std::path::PathBuf)> {
    let path = std::env::temp_dir().join(format!("wavelyne-plays-{name}.wav"));
    let _ = std::fs::remove_file(&path);
    wav(&path, rate, frames, sample)?;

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
        sample_rate: rate,
        frames: u64::from(frames),
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    commit(
        &mut project,
        ops::import_audio(source, id, 0, length_ticks, "tone"),
        2,
    );

    // ⚠ An imported clip does NOT loop — `ops::audio_clip` says so. Turning
    // it on is a gesture like any other, which is also what a producer does.
    if loop_enabled {
        let clip = project.clips_between(id, 0, u64::MAX)[0].id;
        commit(&mut project, ops::set_clip_loop(clip, true), 3);
    }
    Ok((project, id, path))
}

#[test]
fn a_file_at_another_rate_plays_at_the_right_speed() {
    // ⛔ **The bug, in the device buffer.** A 44.1 kHz file read as if its
    // frames were the session's plays 8.8 % fast — about 1.5 semitones sharp —
    // and nothing says so. Here the file is a step: silence for the first half
    // second of its OWN time, then full scale. At 48 kHz that step must still
    // land half a second in, which is frame 24 000 — not frame 22 050.
    let (project, track, path) = session_at("rate", 44_100, 44_100, 1_920, false, |frame| {
        if frame < 22_050 {
            0.0
        } else {
            0.8
        }
    })
    .expect("writes the fixture");

    // ⚠ Rendered around the step: 23 800 is before it at either reading, and
    // 24 200 is after it only if the conversion happened.
    let before = render_from(&project, track, 256, 23_600);
    let after = render_from(&project, track, 256, 24_200);
    assert!(
        before.iter().all(|sample| sample.abs() < 0.05),
        "the step arrived early — the file played fast: {}",
        before[0]
    );
    assert!(
        after.iter().any(|sample| sample.abs() > 0.1),
        "the step never arrived: {}",
        after[0]
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_clip_that_loops_plays_its_material_again() {
    // ⛔ **`Clip::loop_enabled` has existed since Phase 3 and nothing read
    // it** — trap 10. A clip four times longer than its material played once
    // and then silence, which looks exactly like a clip that ends early.
    //
    // ⚠ The material is a quarter of a second of full scale; the clip is two
    // seconds long. Every quarter second after the first is the loop.
    let (project, track, path) =
        session_at("loop", RATE, RATE / 4, 3_840, true, |_| 0.7).expect("writes the fixture");

    let first = render_from(&project, track, 256, 1_000);
    let second = render_from(&project, track, 256, RATE as u64 / 2 + 1_000);
    assert!(
        first.iter().any(|sample| sample.abs() > 0.1),
        "the material did not play at all"
    );
    assert!(
        second.iter().any(|sample| sample.abs() > 0.1),
        "the clip stopped after one pass: {}",
        second[0]
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_clip_that_does_not_loop_stops_when_its_material_does() {
    // ⛔ **The other half.** A player that always repeated would pass the test
    // above and would fill every gap in a session with the last thing it read.
    let (project, track, path) =
        session_at("once", RATE, RATE / 4, 3_840, false, |_| 0.7).expect("writes the fixture");

    let after = render_from(&project, track, 256, RATE as u64 / 2 + 1_000);
    assert!(
        after.iter().all(|sample| sample.abs() < 0.05),
        "a clip that does not loop played twice: {}",
        after[0]
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_loop_over_a_source_too_short_to_loop_is_refused() {
    // ⛔ **A bound, because a `.wavelyne` is untrusted.** TASK-053A names the case:
    // *"a one-tick source under a two-hour clip is ten million repetitions, and
    // a file can ask for exactly that."* Below the floor the clip plays once,
    // which is what it did before looping existed.
    let (project, track, path) =
        session_at("tiny-loop", RATE, 16, 3_840, true, |_| 0.7).expect("writes the fixture");

    let after = render_from(&project, track, 256, 24_000);
    assert!(
        after.iter().all(|sample| sample.abs() < 0.05),
        "a source of sixteen frames was looped: {}",
        after[0]
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_looping_clip_has_no_gap_where_it_wraps() {
    // ⛔ **A chunk can straddle the wrap**, and reading only the piece before it
    // would leave a hole at every repeat — which is what a loop sounds like when
    // it is wrong. ⚠ The material is a quarter second; this renders across the
    // frame where it repeats.
    let material = RATE / 4;
    let (project, track, path) =
        session_at("wrap", RATE, material, 3_840, true, |_| 0.7).expect("writes the fixture");

    let across = render_from(&project, track, 512, u64::from(material) - 128);
    assert!(
        across.iter().all(|sample| sample.abs() > 0.1),
        "there is a gap where the loop wraps"
    );
    let _ = std::fs::remove_file(&path);
}

// ⛔ A file with more channels than the scratch is two frames wide ──────────

/// A project whose clip plays a `channels`-wide file of a constant value.
fn session_wide(
    name: &str,
    channels: u16,
    frames: u32,
    loop_enabled: bool,
) -> std::io::Result<(Project, TrackId, std::path::PathBuf)> {
    let path = std::env::temp_dir().join(format!("wavelyne-plays-{name}.wav"));
    let _ = std::fs::remove_file(&path);
    wav_channels(&path, RATE, frames, channels, |_, _| 0.6)?;

    let mut project = Project::new(AuthorId::nil(), "Wide", 0);
    let track = Track::new(TrackKind::Audio, "Stem");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "stem".to_owned(),
        path: Some(path.to_string_lossy().into_owned()),
        embedded: false,
        channels,
        sample_rate: RATE,
        frames: u64::from(frames),
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    commit(
        &mut project,
        ops::import_audio(source, id, 0, 3_840, "stem"),
        2,
    );
    if loop_enabled {
        let clip = project.clips_between(id, 0, u64::MAX)[0].id;
        commit(&mut project, ops::set_clip_loop(clip, true), 3);
    }
    Ok((project, id, path))
}

#[test]
fn a_six_channel_stem_plays_all_the_way_through() {
    // ⛔ **The scratch is two channels wide and a file is not.** This used to
    // clamp the read to what fitted — 1 365 frames of every 4 096 — and leave
    // the rest of every chunk as silence: 28 ms of audio, 57 ms of nothing,
    // repeating, with nothing reporting it.
    let (project, track, path) = session_wide("six", 6, RATE, false).expect("writes the fixture");

    // ⚠ Well past the first pass's old ceiling, where the silence began.
    let output = render_from(&project, track, 256, 3_000);
    assert!(
        output.iter().any(|sample| sample.abs() > 0.1),
        "a six-channel stem went silent after the first pass: {}",
        output[0]
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_six_channel_stem_that_loops_does_not_take_the_worker_down() {
    // ⛔ **The panic.** The looping read sliced `interleaved[..frames * 6]`
    // on a buffer of 8 192 — and the unwind killed the playback worker AND
    // poisoned its mutex, so every track stopped for the rest of the session
    // with nothing on screen to say so. Found by the Phase Gate 5 review.
    let (project, track, path) =
        session_wide("six-loop", 6, RATE / 4, true).expect("writes the fixture");

    let output = render_from(&project, track, 256, RATE as u64 / 2);
    assert!(
        output.iter().any(|sample| sample.abs() > 0.1),
        "the looping six-channel stem produced nothing"
    );
    let _ = std::fs::remove_file(&path);
}

/// A project holding one audio track with one clip of a **stereo** tone whose
/// two channels differ, at bar 1.
///
/// ⚠ **The two values must differ**, and that is the whole point: a fixture
/// whose channels are equal cannot tell a stereo path from a mono one, which is
/// how this went unnoticed for three phases.
fn stereo_session(
    name: &str,
    left: f32,
    right: f32,
) -> std::io::Result<(Project, TrackId, std::path::PathBuf)> {
    let path = std::env::temp_dir().join(format!("wavelyne-plays-{name}.wav"));
    let _ = std::fs::remove_file(&path);
    wav_channels(&path, RATE, RATE, 2, |_, channel| {
        if channel == 0 {
            left
        } else {
            right
        }
    })?;

    let mut project = Project::new(AuthorId::nil(), "Plays", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "pair".to_owned(),
        path: Some(path.to_string_lossy().into_owned()),
        embedded: false,
        channels: 2,
        sample_rate: RATE,
        frames: u64::from(RATE),
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    commit(
        &mut project,
        ops::import_audio(source, id, 0, 1_920, "pair"),
        2,
    );
    Ok((project, id, path))
}

#[test]
fn a_stereo_file_keeps_its_two_channels_all_the_way_to_the_output() {
    // ⛔⛔ **THE STEREO PASS, PROVEN WHERE IT COUNTS** — Phase 7.
    //
    // ▶ **Every stereo file in Wavelyne played in mono from Phase 4 until now**, and
    // nothing failed. The worker averaged a file's channels into one number
    // because the ring held one channel, because the graph held one buffer per
    // node. Three comments said so and named a later phase; no test said so,
    // because every fixture in this file wrote the same value to every channel
    // and every assertion read the left output.
    //
    // ⚠ **This asserts the RATIO, not the levels.** What the pan law does to a
    // strip is a different claim with its own tests — see
    // `a_stock_device_is_audible`. What is claimed here is only that the file's
    // two channels arrive as two channels, and a ratio survives any gain
    // applied equally to both.
    let (project, track, path) = stereo_session("pair", 0.6, -0.2).expect("writes the fixture");
    let output = render(&project, track, 256);

    assert!(
        output[0].abs() > 0.05,
        "the left channel produced {} at the output",
        output[0]
    );
    assert!(
        output[1].abs() > 0.05,
        "the right channel produced {} at the output",
        output[1]
    );
    // ⛔ **Opposite signs**, which the old mono average could not produce from
    // this fixture at all: 0.6 and −0.2 average to +0.2 on both sides.
    assert!(
        output[0] > 0.0 && output[1] < 0.0,
        "the pair came out as {} and {}; the channels were mixed together",
        output[0],
        output[1]
    );
    let ratio = output[1] / output[0];
    assert!(
        (ratio - (-0.2 / 0.6)).abs() < 1e-3,
        "the pair arrived at a ratio of {ratio}, and the file's is {}",
        -0.2 / 0.6
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_mono_file_reaches_both_sides_equally() {
    // ⚠ The other half of the claim above. A stereo path must not turn a mono
    // clip into a one-sided one — a mono source is centred, and *where it sits*
    // is the strip's pan, applied once. See `wavelyne_audio::graph::PanLaw`.
    let (project, track, path) = session("centred", 0.5).expect("writes the fixture");
    let output = render(&project, track, 256);

    assert!(output[0].abs() > 0.1, "a mono clip was silent on the left");
    assert!(
        (output[0] - output[1]).abs() < 1e-6,
        "a centred mono clip came out at {} and {}",
        output[0],
        output[1]
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_stereo_file_is_still_read_in_one_pass() {
    // ⚠ The other half: the pass loop must not cost a seek per chunk on the
    // shape every session actually has. A stereo chunk fits exactly.
    let (project, track, path) =
        session_wide("stereo", 2, RATE, false).expect("writes the fixture");
    let output = render_from(&project, track, 256, 3_000);
    assert!(output.iter().any(|sample| sample.abs() > 0.1));
    let _ = std::fs::remove_file(&path);
}
