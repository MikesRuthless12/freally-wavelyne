//! ⛔⛔ **A CLIP CONVERTS, END TO END, THROUGH A REAL FILE** — TASK-099A.
//!
//! ▶ **The pieces are not the claim.** `freally-extract` hears; `convert` plans;
//! `clipconvert` reads and renders; a Tauri command joins them. Every one of
//! those has gates of its own and all of them were green while the feature did
//! not exist, because nothing walked the whole path.
//!
//! ⛔ **So this walks it:**
//!
//! ```text
//!   a real .wav on the disk
//!     → clipconvert::reading: where the project says the samples are
//!       → wavelyne_explorer::stream::Source: the same decoder the browser uses
//!         → clipconvert::hear: onsets and pitch
//!           → convert::audio_to_midi: ONE gesture
//!             → Project::commit: a pattern the arrangement can draw
//! ```
//!
//! and then back the other way, through a real instrument and a real
//! `TakeWriter`.
//!
//! ⚠ **The fixture is RENDERED, never committed** — TASK-099A's own rule: a
//! known phrase through a known instrument, so the expected answer is known by
//! construction and no binary enters a repository that has already had 46 MB
//! rewritten out of its history.

// ⚠ Workspace dependencies this test does not use.
use freally_extract as _;
use wavelyne_host as _;
use png as _;
use serde as _;
use serde_json as _;
use thiserror as _;
use ts_rs as _;

use wavelyne_project::convert::Beside;
use wavelyne_project::project::Project;
use wavelyne_project::source::MidiSource;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AudioSource, AudioSourceId, AuthorId, ClipId, NoteId, TrackId};

const RATE: u32 = 48_000;
const PPQ: u64 = 960;

/// ⛔ **A phrase, rendered rather than committed.** Three notes a semitone
/// apart, each a beat long with a gap, through a stock instrument.
fn render_a_phrase() -> Vec<f32> {
    let mut device = match wavelyne_dsp::registry::build("crucible", f64::from(RATE), 512) {
        Some(device) => device,
        None => panic!("crucible is in this build"),
    };
    let beat = RATE as usize / 2;
    let notes: Vec<wavelyne_dsp::audition::SequencedNote> = [60_u8, 64, 67]
        .iter()
        .enumerate()
        .map(|(index, note)| wavelyne_dsp::audition::SequencedNote {
            frame: index * beat,
            // ⚠ **Short of the next onset**, so each note has silence after it.
            // A legato phrase is a harder transcription problem and not the one
            // this gate is about.
            frames: beat * 2 / 3,
            note: *note,
            velocity: 100,
        })
        .collect();

    wavelyne_dsp::audition::render_sequence(
        device.as_mut(),
        &notes,
        beat * 3,
        RATE as usize / 2,
        f64::from(RATE),
    )
    .samples
}

/// Writes interleaved stereo where the project can find it, and answers the path.
fn write(dir: &std::path::Path, samples: &[f32]) -> std::path::PathBuf {
    let path = dir.join("Phrase.wav");
    let mut writer = match wavelyne_audio::wav::TakeWriter::create(&path, 2, RATE) {
        Ok(writer) => writer,
        Err(error) => panic!("a take is writable: {error}"),
    };
    match writer.write(samples) {
        Ok(()) => {}
        Err(error) => panic!("the samples are writable: {error}"),
    }
    match writer.finish() {
        Ok(take) => take.path,
        Err(error) => panic!("the header is patchable: {error}"),
    }
}

/// A project with an audio track and a MIDI track.
fn a_project() -> (Project, TrackId, TrackId) {
    let mut project = Project::new(AuthorId::new(), "Convert", 0);
    let audio = Track::new(TrackKind::Audio, "Take");
    let midi = Track::new(TrackKind::Midi, "Keys");
    let (audio_id, midi_id) = (audio.id, midi.id);
    for track in [audio, midi] {
        match project.commit(ops::add_track(track), 0) {
            Ok(_) => {}
            Err(error) => panic!("a track is addable: {error}"),
        }
    }
    (project, audio_id, midi_id)
}

/// The clip id inside a gesture.
fn clip_in(gesture: &(wavelyne_project::OpKind, Vec<wavelyne_project::Edit>)) -> ClipId {
    match gesture.1.iter().find_map(|edit| match edit.target {
        wavelyne_project::op::Target::Clip { id } => Some(id),
        _ => None,
    }) {
        Some(id) => id,
        None => panic!("the gesture makes a clip"),
    }
}

/// ⛔⛔ **AUDIO ON THE DISK BECOMES NOTES IN THE ARRANGEMENT.**
#[test]
fn an_audio_clip_on_the_disk_becomes_a_pattern_beside_it() {
    let dir = std::env::temp_dir().join(format!("wavelyne-convert-{}", std::process::id()));
    match std::fs::create_dir_all(&dir) {
        Ok(()) => {}
        Err(error) => panic!("a temp folder is makeable: {error}"),
    }
    let path = write(&dir, &render_a_phrase());

    // ⚠ **The source is described by the SCANNER**, exactly as a dropped file
    // is — one reader of a `.wav` header in the product, not two.
    let peaks = match wavelyne_explorer::peaks::scan(&path) {
        Ok(peaks) => peaks,
        Err(_) => panic!("the file Wavelyne just wrote is readable"),
    };
    let (mut project, audio_track, midi_track) = a_project();
    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "Phrase".to_owned(),
        path: Some(path.to_string_lossy().into_owned()),
        embedded: false,
        channels: peaks.channels,
        sample_rate: peaks.sample_rate,
        frames: peaks.frames,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    let gesture = ops::import_audio(source, audio_track, 0, PPQ * 4, "Phrase");
    let clip = clip_in(&gesture);
    match project.commit(gesture, 0) {
        Ok(_) => {}
        Err(error) => panic!("the take lands: {error}"),
    }

    // ── The command's own steps, in its own order ────────────────────────────
    let plan = match wavelyne_app::clipconvert::reading(&project, clip) {
        Ok(plan) => plan,
        Err(refusal) => panic!("the clip is readable: {}", refusal.message()),
    };
    assert_eq!(plan.path, path.to_string_lossy());
    assert!(plan.frames > 0, "the clip covers no frames");

    let mut decoder = match wavelyne_explorer::stream::Source::open(&plan.path) {
        Ok(decoder) => decoder,
        Err(_) => panic!("the decoder opens the file"),
    };
    let channels = usize::from(decoder.channels().max(1));
    let mut samples = vec![0.0_f32; plan.frames as usize * channels];
    let got = match decoder.read_at(plan.source_start_frame, &mut samples) {
        Ok(got) => got,
        Err(_) => panic!("the decoder reads"),
    };
    assert!(got > 0, "nothing was decoded");
    samples.truncate(got * channels);

    let (heard, unpitched) = wavelyne_app::clipconvert::hear(
        &samples,
        decoder.channels(),
        f64::from(RATE),
        wavelyne_app::clipconvert::HearAt {
            bpm: 120.0,
            numerator: 4,
            denominator: 4,
        },
    );
    assert!(
        !heard.is_empty(),
        "a rendered phrase transcribed to nothing — {unpitched} onsets went unpitched"
    );

    let before = project.log().len();
    let gesture = match wavelyne_project::convert::audio_to_midi(
        &project,
        clip,
        &heard,
        Beside::Track(midi_track),
    ) {
        Ok(gesture) => gesture,
        Err(refusal) => panic!("it converts: {}", refusal.message()),
    };
    match project.commit(gesture, 0) {
        Ok(_) => {}
        Err(error) => panic!("the pattern lands: {error}"),
    }

    // ⛔ **One undo press for the whole thing** — TASK-099A.
    assert_eq!(project.log().len(), before + 1);

    let landed = project.clips_on(midi_track);
    assert_eq!(landed.len(), 1, "the pattern is not on the MIDI track");
    // ⛔ **And the audio clip is untouched.** The conversion replaces nothing.
    assert_eq!(project.clips_on(audio_track).len(), 1);

    let _ = std::fs::remove_file(&path);
}

/// ⛔⛔ **NOTES BECOME AUDIO ON THE DISK, THROUGH THE TRACK'S OWN VOICE.**
#[test]
fn a_pattern_becomes_a_take_beside_it() {
    let (mut project, audio_track, midi_track) = a_project();

    let mut source = MidiSource::empty("Riff", PPQ * 2);
    for (index, pitch) in [60_u8, 67].iter().enumerate() {
        let id = NoteId::new();
        source.notes.insert(
            id,
            wavelyne_project::source::Note {
                id,
                start_tick: index as u64 * PPQ,
                length_ticks: PPQ / 2,
                pitch: *pitch,
                velocity: 100,
                release_velocity: 64,
                // ⚠ B5-2/B5-3: a fixture note plays every time, at the
                // velocity it was written at — see `ops::note`.
                chance: 100,
                velocity_deviation: 0,
                channel: 0,
                author: project.author(),
            },
        );
    }
    let source_id = source.id;
    match project.commit(ops::add_midi_source(source), 0) {
        Ok(_) => {}
        Err(error) => panic!("a source is addable: {error}"),
    }
    let gesture = ops::place_pattern(midi_track, source_id, 0, PPQ * 2, "Riff");
    let clip = clip_in(&gesture);
    match project.commit(gesture, 0) {
        Ok(_) => {}
        Err(error) => panic!("the pattern lands: {error}"),
    }

    let made = match wavelyne_app::clipconvert::render(&project, clip, midi_track, f64::from(RATE))
    {
        Ok(made) => made,
        Err(refusal) => panic!("it renders: {}", refusal.message()),
    };
    // ⚠ **The track has no instrument**, so the fallback was used AND said so.
    assert!(
        matches!(made.voice, wavelyne_app::clipconvert::Voice::Default(_)),
        "an empty slot must fall back and say it did"
    );
    let peak = made
        .samples
        .iter()
        .fold(0.0_f32, |top, sample| top.max(sample.abs()));
    assert!(peak > 0.0, "the render was silent");

    let dir = std::env::temp_dir().join(format!("wavelyne-render-{}", std::process::id()));
    match std::fs::create_dir_all(&dir) {
        Ok(()) => {}
        Err(error) => panic!("a temp folder is makeable: {error}"),
    }
    let path = write(&dir, &made.samples);
    let peaks = match wavelyne_explorer::peaks::scan(&path) {
        Ok(peaks) => peaks,
        Err(_) => panic!("the file Wavelyne just wrote is readable"),
    };

    let rendered = AudioSource {
        id: AudioSourceId::new(),
        name: "Riff".to_owned(),
        path: Some(path.to_string_lossy().into_owned()),
        embedded: false,
        channels: peaks.channels,
        sample_rate: peaks.sample_rate,
        frames: peaks.frames,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    let gesture = match wavelyne_project::convert::midi_to_audio(
        &project,
        clip,
        rendered,
        Beside::Track(audio_track),
    ) {
        Ok(gesture) => gesture,
        Err(refusal) => panic!("it converts: {}", refusal.message()),
    };
    match project.commit(gesture, 0) {
        Ok(_) => {}
        Err(error) => panic!("the take lands: {error}"),
    }

    let landed = project.clips_on(audio_track);
    assert_eq!(landed.len(), 1);
    // ⛔ **The clip keeps its OWN length**, not the render's — the render is
    // longer by its release tail, and a clip covering the tail leaves a gap of
    // silence a producer has to trim off every time.
    assert_eq!(landed[0].length_ticks, PPQ * 2);
    assert!(
        peaks.frames > u64::from(RATE) * 2 / 2,
        "the rendered file is shorter than the music it holds"
    );

    let _ = std::fs::remove_file(&path);
}
