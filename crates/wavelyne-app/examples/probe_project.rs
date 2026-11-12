//! ⛔⛔ **THE PROJECT `scripts/probe-m1.mjs` OPENS IN THE RELEASE WINDOW** —
//! TASK-337, TASK-150C's last check.
//!
//! `cargo run -p wavelyne-app --example probe_project -- <folder>`
//!
//! Writes three files into `<folder>`:
//!
//! - `Melody.wav`: four notes (C4, E4, G4, C5), a beat apart at 120 BPM, each
//!   with silence after it, rendered through the stock Wavelyne Modelled Synth;
//! - `M1 Probe.wavelyne`: one audio track holding one audio clip of it;
//! - `expected.json`: what a *Convert to MIDI* of that clip must find, worked
//!   out here through the same steps `clip_to_midi` takes.
//!
//! ⚠ **Rendered, never downloaded and never a user's file** (TASK-099A's rule):
//! a known phrase through a known instrument, so the answer is known by
//! construction. The same recipe as `tests/a_clip_converts_both_ways.rs`, whose
//! phrase the shared extractor is already proven to hear.
//!
//! ⛔ **It proves its own file before the probe trusts it.** The project is read
//! back through `wavelyne_project::io::open` (the reader a double-click
//! reaches) and must hold exactly one audio track with one audio clip on it;
//! anything else exits 1 with the reason, so a probe never drives a window
//! over a fixture that was wrong from the start.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use wavelyne_project::clip::ClipContent;
use wavelyne_project::convert::Beside;
use wavelyne_project::project::{Project, PPQ};
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AudioSource, AudioSourceId, AuthorId, ClipId};

// ⚠ The workspace denies `unused_crate_dependencies`, and an example links every
// dependency of its package, dev ones included. These are the library's.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

/// The take's rate, and the project's (`Project::new` opens at 48 kHz).
const RATE: u32 = 48_000;

/// ⛔ **The melody, as MIDI keys.** Four notes a third or a fourth apart, so
/// a pitch the extractor got wrong by a semitone is not mistaken for the next.
const MELODY: [u8; 4] = [60, 64, 67, 72];

/// What the files are called inside the folder.
const PROJECT_FILE: &str = "M1 Probe.wavelyne";
const WAV_FILE: &str = "Melody.wav";
const EXPECTED_FILE: &str = "expected.json";

/// ⚠ The size of each read, as `clip_to_midi` reads: in pieces, not at once.
const READ_FRAMES: usize = 65_536;

fn main() -> ExitCode {
    let Some(folder) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: probe_project <folder>");
        return ExitCode::FAILURE;
    };
    match make(&folder) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("⛔ probe_project: {why}");
            ExitCode::FAILURE
        }
    }
}

fn make(folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    // ⛔ **Absolute, and not `canonicalize`d.** A project's audio path must be a
    // local file (`peaks::is_local_file`): a relative one is refused, and so is
    // the `\\?\C:\…` verbatim form `canonicalize` hands back on Windows.
    let folder = std::path::absolute(folder).map_err(|error| error.to_string())?;

    // ⚠ **Its own three files go first, and nothing else in the folder.**
    // `TakeWriter` never writes through a file that is already there (`O_EXCL`,
    // on purpose), so a second run would otherwise be refused at the take.
    for name in [WAV_FILE, PROJECT_FILE, EXPECTED_FILE] {
        let at = folder.join(name);
        match std::fs::remove_file(&at) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("{}: {error}", at.display())),
        }
    }

    let wav = write_melody(&folder.join(WAV_FILE))?;
    let path = folder.join(PROJECT_FILE);
    write_project(&wav, &path)?;

    // ── Read back through the reader a double-click reaches ─────────────────
    let opened = wavelyne_project::io::open(&path).map_err(|error| error.to_string())?;
    let project = opened.project;
    let clip = the_one_audio_clip(&project)?;

    // ── What a Convert to MIDI must find ────────────────────────────────────
    let pitches = converted_pitches(project, clip)?;
    if pitches.is_empty() {
        return Err(format!(
            "the shared extractor heard nothing in {}, so the probe would have nothing to find",
            wav.display()
        ));
    }

    let expected = serde_json::json!({
        "project": path.to_string_lossy(),
        "wav": wav.to_string_lossy(),
        "written": MELODY,
        "pitches": pitches,
    });
    let pretty = serde_json::to_string_pretty(&expected).map_err(|error| error.to_string())?;
    let at = folder.join(EXPECTED_FILE);
    std::fs::write(&at, pretty).map_err(|error| format!("{}: {error}", at.display()))?;

    println!("▶ {}", path.display());
    println!("  one audio track, one audio clip of {}", wav.display());
    println!("  written {MELODY:?}; a conversion here finds {pitches:?}");
    Ok(())
}

/// ⛔ The phrase through the stock Wavelyne Modelled Synth, written as a stereo take.
fn write_melody(path: &Path) -> Result<PathBuf, String> {
    let mut device = wavelyne_dsp::registry::build("modelled_synth", f64::from(RATE), 512)
        .ok_or("crucible is not in this build")?;
    let beat = RATE as usize / 2;
    let notes: Vec<wavelyne_dsp::audition::SequencedNote> = MELODY
        .iter()
        .enumerate()
        .map(|(index, note)| wavelyne_dsp::audition::SequencedNote {
            frame: index * beat,
            // ⚠ **Short of the next onset**, so each note has silence after it:
            // a legato phrase is a harder transcription problem, and not the one
            // this probe is about.
            frames: beat * 2 / 3,
            note: *note,
            velocity: 100,
            pan: 0,
            fine: 0,
        })
        .collect();
    let rendered = wavelyne_dsp::audition::render_sequence(
        device.as_mut(),
        &notes,
        beat * MELODY.len(),
        beat,
        f64::from(RATE),
    );

    let mut writer = wavelyne_audio::wav::TakeWriter::create(path, 2, RATE)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    writer
        .write(&rendered.samples)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    writer
        .finish()
        .map(|take| take.path)
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// One audio track holding one clip of `wav`, saved to `path`.
fn write_project(wav: &Path, path: &Path) -> Result<(), String> {
    // ⚠ **Described by the scanner**, exactly as a dropped file is: one reader
    // of a `.wav` header in the product, not two.
    let peaks = wavelyne_explorer::peaks::scan(wav).map_err(|error| error.to_string())?;
    let mut project = Project::new(AuthorId::new(), "M1 Probe", 0);
    let track = Track::new(TrackKind::Audio, "Melody");
    let track_id = track.id;
    project
        .commit(ops::add_track(track), 0)
        .map_err(|error| error.to_string())?;
    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "Melody".to_owned(),
        path: Some(wav.to_string_lossy().into_owned()),
        embedded: false,
        channels: peaks.channels,
        sample_rate: peaks.sample_rate,
        frames: peaks.frames,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    // ⚠ One bar at 120 BPM is the four beats the melody plays.
    let bar = u64::from(PPQ) * 4;
    project
        .commit(ops::import_audio(source, track_id, 0, bar, "Melody"), 0)
        .map_err(|error| error.to_string())?;
    wavelyne_project::io::save(&project, path, &serde_json::Map::new())
        .map_err(|error| error.to_string())
}

/// ⛔ The read-back project's only clip, or why it is not the fixture.
fn the_one_audio_clip(project: &Project) -> Result<ClipId, String> {
    let tracks = project.tracks();
    let [track] = tracks.as_slice() else {
        return Err(format!(
            "the project read back with {} tracks, not 1",
            tracks.len()
        ));
    };
    if !matches!(track.kind, TrackKind::Audio) {
        return Err("the project's one track is not an audio track".to_owned());
    }
    let clips = project.clips_on(track.id);
    let [clip] = clips.as_slice() else {
        return Err(format!(
            "the audio track read back with {} clips, not 1",
            clips.len()
        ));
    };
    if !matches!(clip.content, ClipContent::Audio { .. }) {
        return Err("the one clip does not hold audio".to_owned());
    }
    Ok(clip.id)
}

/// ⛔⛔ **WHAT `clip_to_midi` WOULD MAKE OF `clip`**, its keys in time order.
///
/// ⚠ **Its steps, in its order** (`src-tauri/src/main.rs`): the plan from the
/// project, the file read in pieces through the browser's decoder, folded to
/// mono, heard at the project's tempo, then put on the grid as one gesture
/// onto a new track. So the release window is held to what this build's
/// extractor hears, not to what the melody was meant to be (`written` says
/// that, beside it).
fn converted_pitches(mut project: Project, clip: ClipId) -> Result<Vec<u8>, String> {
    let plan = wavelyne_app::clipconvert::reading(&project, clip)
        .map_err(|refusal| refusal.message().to_string())?;
    let mut source = wavelyne_explorer::stream::Source::open(&plan.path)
        .map_err(|error| format!("{}: {error}", plan.path))?;
    let channels = usize::from(source.channels().max(1));
    let mut samples: Vec<f32> = Vec::new();
    let mut scratch = vec![0.0_f32; READ_FRAMES * channels];
    let mut at = plan.source_start_frame;
    let end = at.saturating_add(plan.frames);
    while at < end {
        let want = usize::try_from(end - at).map_or(READ_FRAMES, |left| left.min(READ_FRAMES));
        let got = source
            .read_at(at, &mut scratch[..want * channels])
            .map_err(|error| format!("{}: {error}", plan.path))?;
        if got == 0 {
            break;
        }
        samples.extend_from_slice(&scratch[..got * channels]);
        at = at.saturating_add(got as u64);
    }
    let mono = wavelyne_app::clipconvert::fold(&samples, source.channels());
    let (heard, _unpitched) =
        wavelyne_app::clipconvert::hear_mono(&mono, f64::from(source.sample_rate()), plan.at);

    let gesture =
        wavelyne_project::convert::audio_to_midi(&project, clip, &heard, Beside::NewTrack)
            .map_err(|refusal| refusal.message().to_string())?;
    project
        .commit(gesture, 0)
        .map_err(|error| error.to_string())?;

    // ⚠ The pattern the gesture made: on the one track that is not the take's.
    let midi = project
        .tracks()
        .into_iter()
        .find(|track| matches!(track.kind, TrackKind::Midi))
        .ok_or("the conversion made no MIDI track")?
        .id;
    let Some(ClipContent::Midi { source_id, .. }) = project
        .clips_on(midi)
        .first()
        .map(|clip| clip.content.clone())
    else {
        return Err("the conversion's track holds no pattern".to_owned());
    };
    let pattern = project
        .midi_source(source_id)
        .ok_or("the conversion's pattern is not in the project")?;
    let mut notes: Vec<(u64, u8)> = pattern
        .notes
        .values()
        .map(|note| (note.start_tick, note.pitch))
        .collect();
    notes.sort_unstable();
    Ok(notes.into_iter().map(|(_, pitch)| pitch).collect())
}
