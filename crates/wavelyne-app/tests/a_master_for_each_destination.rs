//! ⛔⛔ **A MASTER FOR EACH DESTINATION, AND AN EXPORT PAST TEN MINUTES** —
//! Phase M6, TASK-417 (FR-125) and TASK-422 (FR-129).
//!
//! - TASK-417's Verify: *"a test that each master meets its row (integrated
//!   loudness, true peak)"* — one mix, four destinations ticked (a streaming
//!   service, a CD, a club and a broadcaster), exported together; every file
//!   read back from the disk and measured there, against its row: loudness
//!   within the tolerance, true peak under the ceiling, and the rate and depth
//!   the row names.
//! - TASK-422's Verify: *"a 20-minute export's length and checksum, and memory
//!   not growing with length"* — the writer's own twenty-minute test is in
//!   `wavelyne-audio`'s `export.rs`; here, the render that feeds it: a song
//!   past ten minutes, which a held render still refuses, exported whole by the
//!   companion export, its length exact, every block handed on bounded, and the
//!   streamed render the held one sample for sample.

use std::path::{Path, PathBuf};

use wavelyne_app::bounce::{self, Reading};
use wavelyne_app::finalcheck::{masters, specgate};
use wavelyne_app::mixer::Projection;
use wavelyne_app::playback::Playback;
use wavelyne_audio::mixer::{Mixer, NoVoices};
use wavelyne_project::project::Project;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId};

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

fn commit(
    project: &mut Project,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
) {
    match project.commit(gesture, 1) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("the gesture changed nothing"),
        Err(error) => panic!("the project refused the gesture: {error}"),
    }
}

/// A float WAV of `frames` stereo frames from `sample(n) -> (left, right)`.
fn wav(name: &str, frames: u32, sample: impl Fn(u32) -> (f32, f32)) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "wavelyne-masters-{name}-{}.wav",
        std::process::id()
    ));
    let data = frames * 8;
    let mut bytes = Vec::with_capacity(44 + data as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&3_u16.to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes());
    bytes.extend_from_slice(&RATE.to_le_bytes());
    bytes.extend_from_slice(&(RATE * 8).to_le_bytes());
    bytes.extend_from_slice(&8_u16.to_le_bytes());
    bytes.extend_from_slice(&32_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for n in 0..frames {
        let (left, right) = sample(n);
        bytes.extend_from_slice(&left.to_le_bytes());
        bytes.extend_from_slice(&right.to_le_bytes());
    }
    if let Err(error) = std::fs::write(&path, bytes) {
        panic!("the fixture could not be written: {error}");
    }
    path
}

/// A project of one audio track playing `path` (`frames` long) from `start`
/// ticks for `length` ticks.
fn song(path: &Path, frames: u32, start: u64, length: u64) -> Project {
    let mut project = Project::new(AuthorId::nil(), "Masters", 0);
    let track = Track::new(TrackKind::Audio, "Mix");
    let id = track.id;
    commit(&mut project, ops::add_track(track));
    let source = wavelyne_project::AudioSource {
        id: wavelyne_project::AudioSourceId::new(),
        name: "mix".to_owned(),
        path: Some(path.to_string_lossy().into_owned()),
        embedded: false,
        channels: 2,
        sample_rate: RATE,
        frames: u64::from(frames),
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    commit(
        &mut project,
        ops::import_audio(source, id, start, length, "mix"),
    );
    project
}

/// The session's mixer for `project`, wired as the product wires it.
fn wired(project: &Project) -> (Mixer, Projection) {
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(project, &mut mixer);
    let mut playback = Playback::new(RATE);
    playback.reproject(project);
    projection.wire_streams(project, &mut mixer, &playback);
    (mixer, projection)
}

/// A dense, dynamic mix: a 110 Hz line, a 2 kHz line pulsing four times a
/// second, and seeded noise — a few dB of crest above a sine, so every target
/// in the table has to be reached with the limiter working.
fn mix_frame(n: u32) -> (f32, f32) {
    #[allow(clippy::cast_precision_loss)]
    let t = n as f32 / RATE as f32;
    let tau = std::f32::consts::TAU;
    let pulse = if (t * 4.0).fract() < 0.25 { 1.0 } else { 0.35 };
    let mut seed = n.wrapping_mul(2_654_435_761).wrapping_add(12_345);
    seed ^= seed >> 13;
    #[allow(clippy::cast_precision_loss)]
    let noise = (seed % 2_000) as f32 / 1_000.0 - 1.0;
    let low = 0.12 * (tau * 110.0 * t).sin();
    let high = 0.08 * pulse * (tau * 2_000.0 * t).sin();
    (low + high + 0.02 * noise, low + 0.9 * high - 0.02 * noise)
}

fn temp_folder(name: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("wavelyne-masters-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

/// ⛔⛔ **TASK-417's Verify: each master meets its row** — measured from the
/// files on disk, never from what the export said it wrote.
#[test]
fn each_master_meets_its_row() {
    let frames = 12 * RATE;
    let source = wav("dense", frames, mix_frame);
    // 120 BPM, 960 ticks a beat: 12 seconds is 24 beats.
    let project = song(&source, frames, 0, 24 * 960);
    let (mixer, projection) = wired(&project);
    let table = wavelyne_app::loudness::targets().expect("the table parses");
    let ticked: Vec<_> = ["spotify", "cd", "club", "broadcast-ebu"]
        .iter()
        .map(|id| {
            table
                .iter()
                .find(|row| row.id == *id)
                .cloned()
                .expect("a row of the table")
        })
        .collect();
    let folder = temp_folder("each");
    let made = masters::export(
        &project,
        &mixer,
        &projection,
        &folder,
        &ticked,
        0.0,
        &mut |_| Box::new(NoVoices),
        &|_| {},
    )
    .expect("the masters are made");
    assert_eq!(made.masters.len(), 4, "one master per ticked destination");

    for (row, master) in ticked.iter().zip(&made.masters) {
        assert_eq!(master.id, row.id, "in the table's order");
        let file = Path::new(&master.file);
        assert!(
            file.starts_with(&folder),
            "{} outside its folder",
            master.file
        );
        let measured = specgate::measure_file(file).expect("the master reads back");
        let tolerance = row.tolerance.expect("every row has one");
        let ceiling = row.true_peak.expect("every row has one");
        let integrated = measured.integrated_lufs.expect("loud enough to measure");
        assert!(
            (integrated - row.lufs).abs() <= tolerance,
            "⛔ {}: {integrated:.2} LUFS on disk against {} ± {tolerance}",
            row.name,
            row.lufs
        );
        let peak = measured.true_peak_dbtp.expect("measured");
        assert!(
            peak <= ceiling,
            "⛔ {}: a true peak of {peak:.3} dBTP over its ceiling of {ceiling}",
            row.name
        );
        let format = row.master.as_ref().expect("a destination");
        assert_eq!(
            measured.facts.sample_rate, format.sample_rate,
            "{}",
            row.name
        );
        assert_eq!(measured.facts.bits, Some(format.depth), "{}", row.name);
        assert_eq!(measured.facts.channels, 2);
        assert!(
            (measured.facts.seconds - 12.0).abs() < 0.01,
            "{}: {} s — the master is the mix's length",
            row.name,
            measured.facts.seconds
        );
        assert!(master.meets, "{} says it missed", row.name);
        assert!(
            (master.integrated_lufs - integrated).abs() < 0.05,
            "{}: the report says {} and the file reads {integrated}",
            row.name,
            master.integrated_lufs
        );
        // ⛔ TASK-418: every master checked as a phone and a car play it.
        assert_eq!(master.phone.readings.len(), 4, "{}", row.name);
        assert_eq!(master.car.readings.len(), 2, "{}", row.name);
    }
    let names: Vec<String> = std::fs::read_dir(&folder)
        .expect("the folder")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names.len(),
        4,
        "⛔ a spool or a part file was left behind: {names:?}"
    );
    let _ = std::fs::remove_dir_all(&folder);
    let _ = std::fs::remove_file(&source);
}

#[test]
fn a_silent_mix_has_nothing_to_master_and_nothing_ticked_is_refused() {
    let frames = 4 * RATE;
    let source = wav("silent", frames, |_| (0.0, 0.0));
    let project = song(&source, frames, 0, 8 * 960);
    let (mixer, projection) = wired(&project);
    let table = wavelyne_app::loudness::targets().expect("the table parses");
    let folder = temp_folder("silent");
    let spotify: Vec<_> = table
        .into_iter()
        .filter(|row| row.id == "spotify")
        .collect();
    let refused = masters::export(
        &project,
        &mixer,
        &projection,
        &folder,
        &spotify,
        0.0,
        &mut |_| Box::new(NoVoices),
        &|_| {},
    );
    assert!(
        matches!(refused, Err(masters::MasterError::Silent)),
        "{refused:?}"
    );
    let nothing = masters::export(
        &project,
        &mixer,
        &projection,
        &folder,
        &[],
        0.0,
        &mut |_| Box::new(NoVoices),
        &|_| {},
    );
    assert!(matches!(nothing, Err(masters::MasterError::NothingTicked)));
    let _ = std::fs::remove_dir_all(&folder);
    let _ = std::fs::remove_file(&source);
}

/// ⛔ TASK-422: the streamed render is the held render, sample for sample, and
/// hands its samples on in blocks — never the song.
#[test]
fn a_streamed_render_is_the_held_render_in_blocks() {
    let frames = 6 * RATE;
    let source = wav("same", frames, mix_frame);
    let project = song(&source, frames, 0, 12 * 960);
    let (mixer, projection) = wired(&project);
    let held = bounce::render(
        &project,
        &mixer,
        &projection,
        RATE,
        None,
        Reading::Audible,
        4_800,
        wavelyne_app::exporting::silent(),
    )
    .expect("renders");
    let mut streamed = Vec::new();
    let mut largest = 0;
    let handed = bounce::render_streaming(
        &project,
        &mixer,
        &projection,
        RATE,
        None,
        Reading::Audible,
        4_800,
        &mut NoVoices,
        wavelyne_app::exporting::silent(),
        &mut |block| {
            largest = largest.max(block.len());
            streamed.extend_from_slice(block);
            Ok(())
        },
    )
    .expect("streams");
    assert_eq!(handed * 2, held.len());
    assert!(
        streamed == held,
        "⛔ the streamed render is not the held one"
    );
    assert!(largest <= 2 * 2_048, "a block of {largest} samples");
    let _ = std::fs::remove_file(&source);
}

/// ⛔⛔ **TASK-422: A SONG PAST TEN MINUTES, EXPORTED WHOLE.** The held render
/// still refuses it — the phone's mix and a drag hold their song — and the
/// companion export, written as it renders, writes every frame of it.
#[test]
fn a_song_past_ten_minutes_exports_whole() {
    let frames = 4 * RATE;
    let source = wav("late", frames, mix_frame);
    // Ten and a half minutes at 120 BPM is 1 260 beats; the clip's last 2 s
    // end the song there.
    let length = 4 * 960;
    let project = song(&source, frames, 1_260 * 960 - length, length);
    let (mixer, projection) = wired(&project);
    let song_frames = bounce::song_frames(&project, RATE);
    assert_eq!(song_frames, 630 * RATE as usize);

    let held = bounce::render(
        &project,
        &mixer,
        &projection,
        RATE,
        None,
        Reading::Audible,
        0,
        wavelyne_app::exporting::silent(),
    );
    assert!(
        matches!(held, Err(bounce::BounceError::TooLong { .. })),
        "a held render past ten minutes is still refused"
    );

    let folder = temp_folder("long");
    let settings = wavelyne_app::exporting::ExportSettings {
        depth: 16,
        tail_seconds: 0.0,
        writes: wavelyne_app::exporting::Writes {
            master: true,
            stems: false,
            midi: false,
        },
        ..wavelyne_app::exporting::ExportSettings::default()
    };
    let report = wavelyne_app::companion::export(
        &project,
        &mixer,
        &projection,
        &folder,
        &settings,
        &|_| {},
    )
    .expect("⛔ a song past ten minutes was refused by the export");
    assert!(report.master);
    let mix = std::fs::read_dir(&folder)
        .expect("the folder")
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "wav"))
        .expect("the mix was written");
    let bytes = std::fs::metadata(&mix).expect("the mix").len();
    assert_eq!(
        bytes,
        44 + song_frames as u64 * 4,
        "the mix's length, to the frame"
    );
    let measured = specgate::measure_file(&mix).expect("reads back");
    assert!((measured.facts.seconds - 630.0).abs() < 1e-6);
    assert!(
        measured.leading_silence > 620.0,
        "the clip sounds only at the end: {}",
        measured.leading_silence
    );
    let _ = std::fs::remove_dir_all(&folder);
    let _ = std::fs::remove_file(&source);
}

/// ⛔⛔ **A WAV PAST 4 GiB IS REFUSED BEFORE THE RENDER, NOT AFTER IT** —
/// TASK-097's rule, review 425.2. A WAV's lengths are 32-bit; since TASK-422
/// lifted the ten-minute cap, the companion export and every master asked only
/// when the file was finished — after rendering the whole song and writing
/// 4 GB. ⚠ Asked before a frame is rendered or the folder made, naming FLAC.
#[test]
fn a_wav_past_four_gigabytes_is_refused_before_the_render() {
    let frames = 4 * RATE;
    let source = wav("an-hour", frames, mix_frame);
    // An hour at 120 BPM is 7 200 beats (a project runs to two hours); the
    // clip's last 2 s end the song there.
    let length = 4 * 960;
    let project = song(&source, frames, 7_200 * 960 - length, length);
    let (mixer, projection) = wired(&project);
    let folder = temp_folder("too-long");

    // The companion export at 192 kHz in float WAV: 4 GiB is 46 minutes.
    let settings = wavelyne_app::exporting::ExportSettings {
        sample_rate: 192_000,
        depth: 32,
        tail_seconds: 0.0,
        writes: wavelyne_app::exporting::Writes {
            master: true,
            stems: true,
            midi: false,
        },
        ..wavelyne_app::exporting::ExportSettings::default()
    };
    match wavelyne_app::companion::export(
        &project,
        &mixer,
        &projection,
        &folder,
        &settings,
        &|_| {},
    ) {
        Err(error) => assert!(error.to_string().contains("FLAC"), "{error}"),
        Ok(report) => panic!("⛔ a WAV its header cannot measure was written: {report:?}"),
    }
    assert!(!folder.exists(), "⛔ refused after the folder was made");

    // Every master. ⚠ No shipped row reaches 4 GiB inside a project's two
    // hours — 24-bit at 44.1 or 48 kHz holds four and a half — so the row is
    // asked for float at 192 kHz, as an edited table could.
    let spotify: Vec<_> = wavelyne_app::loudness::targets()
        .expect("the table parses")
        .into_iter()
        .filter(|row| row.id == "spotify")
        .map(|mut row| {
            row.master = Some(wavelyne_app::loudness::MasterFormat {
                format: "wav".to_owned(),
                sample_rate: 192_000,
                depth: 32,
                dither: false,
            });
            row
        })
        .collect();
    match masters::export(
        &project,
        &mixer,
        &projection,
        &folder,
        &spotify,
        0.0,
        &mut |_| Box::new(NoVoices),
        &|_| {},
    ) {
        Err(error) => assert!(error.to_string().contains("FLAC"), "{error}"),
        Ok(made) => panic!("⛔ a master its header cannot measure was written: {made:?}"),
    }
    assert!(!folder.exists(), "⛔ refused after the folder was made");
    let _ = std::fs::remove_file(&source);
}
