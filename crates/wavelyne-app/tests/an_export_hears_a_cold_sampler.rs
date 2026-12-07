//! ⛔⛔ **AN EXPORT HEARS EVERY SAMPLER, HOWEVER COLD THE SESSION'S CACHE** —
//! R4-1's second round, M3's closeout (2026-10-31).
//!
//! ▶ R4-1 took a sampler's file decode out from under the session's lock: the
//! projection reads `samples::shared()` alone, and a file it finds cold is
//! decoded by the `wavelyne-samples` worker, which plans again when it has.
//! ⚠ Until then the session's mixer holds that sampler with NOTHING on its
//! slot — a few seconds after a project opens, after an undo brings a file
//! back, after a peer's snapshot. ⛔ And every offline render starts from a
//! copy of that mixer (`mixer_snapshot`): an export, or an audio drag, made in
//! that window wrote the sampler's part as silence, with nothing to say so.
//!
//! So this renders through the product's own doors — `companion::export` (the
//! export a producer has; `export_hosted` with no plugin host) and
//! `dragout::audio` — from a mixer projected while the file was cold, exactly
//! as `main.rs` would snapshot it, and reads the files back off the disk.
//!
//! ⚠ **Cold as a project opened from disk is**: the file is put on Wavelyne Sampler
//! through the app's own door (`prepare`, `assign_gesture`, one commit), and
//! the cache is never told — the app restarted, and the project names a file
//! nothing has decoded. ⚠ Each test its own file and its own source, and
//! nothing here empties the cache, so two tests running at once cannot warm or
//! chill each other.

use wavelyne_app::companion;
use wavelyne_app::dragout::{self, Subject};
use wavelyne_app::exporting::ExportSettings;
use wavelyne_app::mixer::Projection;
use wavelyne_audio::mixer::{ChainSlot, Mixer, NoVoices};
use wavelyne_project::id::{AudioSourceId, DeviceId, TrackId};
use wavelyne_project::project::Project;
use wavelyne_project::source::MidiSource;
use wavelyne_project::track::{Device, DeviceChain, DeviceKind, Domain, Track, TrackKind};
use wavelyne_project::{ops, AuthorId};

// ⚠ Workspace dependencies this test does not use.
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

fn commit(project: &mut Project, gesture: ops::Gesture, at: i64) {
    match project.commit(gesture, at) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("the gesture changed nothing"),
        Err(error) => panic!("refused: {error}"),
    }
}

/// A mono float `.wav` of a 440 Hz tone at half scale, half a second long.
fn tone(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "wavelyne-cold-export-{name}-{}.wav",
        std::process::id()
    ));
    let frames: u32 = 24_000;
    let data = frames * 4;
    let mut bytes = Vec::with_capacity(44 + data as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&3_u16.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&RATE.to_le_bytes());
    bytes.extend_from_slice(&(RATE * 4).to_le_bytes());
    bytes.extend_from_slice(&4_u16.to_le_bytes());
    bytes.extend_from_slice(&32_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for frame in 0..frames {
        #[allow(clippy::cast_possible_truncation)]
        let sample = (0.5
            * (std::f64::consts::TAU * 440.0 * f64::from(frame) / f64::from(RATE)).sin())
            as f32;
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    if let Err(error) = std::fs::write(&path, bytes) {
        panic!("the fixture did not write: {error}");
    }
    path
}

/// A project with one MIDI track playing Wavelyne Sampler, a bar of middle C on every
/// beat, and the file at `path` on Wavelyne Sampler's slot — put there through the app's
/// own door, one undo step, and NEVER handed to the cache: the project as it
/// opens from disk. Answers the track and the file's source.
fn cold_sampler(path: &std::path::Path) -> (Project, TrackId, AudioSourceId) {
    let mut project = Project::new(AuthorId::nil(), "Cold", 0);
    let mut track = Track::new(TrackKind::Midi, "Flint");
    let device = Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: "sampler".to_owned(),
        },
        domain: Domain::Instrument,
        enabled: true,
        params: wavelyne_app::panel::defaults_of("sampler"),
        group: None,
        preset_name: None,
        state: Vec::new(),
        latency_samples: 0,
        samples: Vec::new(),
    };
    let device_id = device.id;
    track.chain = DeviceChain {
        devices: vec![device],
    };
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);
    let ppq = u64::from(project.ppq());
    let mut source = MidiSource::empty("Hits", ppq * 4);
    for beat in 0..4 {
        let one = ops::note(AuthorId::nil(), beat * ppq, ppq / 2, 60, 110);
        source.notes.insert(one.id, one);
    }
    let source_id = source.id;
    commit(&mut project, ops::add_midi_source(source), 2);
    commit(
        &mut project,
        ops::place_pattern(id, source_id, 0, ppq * 4, "Hits"),
        3,
    );
    let file = wavelyne_app::samples::prepare(path).unwrap_or_else(|error| panic!("{error}"));
    let file_id = file.source.id;
    let gesture = wavelyne_app::samples::assign_gesture(&project, id, device_id, 0, vec![file])
        .unwrap_or_else(|error| panic!("{error}"));
    commit(&mut project, gesture, 4);
    (project, id, file_id)
}

/// ⛔ **The session's mixer as `main.rs` snapshots it before the sample
/// worker has run**: projected by the product's own `Projection::apply` while
/// the file is cold — and checked to BE cold, or this gate proves nothing.
fn cold_session(project: &Project, track: TrackId, file: AudioSourceId) -> (Mixer, Projection) {
    assert!(
        !wavelyne_app::samples::shared().holds(file),
        "the cache already holds the file — this is not a cold open"
    );
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(project, &mut mixer);
    let sampler = projection
        .channel_of(track)
        .and_then(|channel| mixer.get(channel))
        .and_then(|strip| strip.instrument.clone());
    match sampler {
        Some(ChainSlot::Stock(slot)) => assert!(
            slot.samples.iter().all(Option::is_none),
            "the projection decoded the file under the session's lock (R4-1)"
        ),
        other => panic!("Wavelyne Sampler is not on its strip: {other:?}"),
    }
    (mixer, projection)
}

/// The loudest sample of an audio file the export or the drag wrote.
fn peak_of(path: &std::path::Path) -> f32 {
    wavelyne_app::samples::sample_from_path(path)
        .unwrap_or_else(|error| panic!("{} did not read back: {error}", path.display()))
        .peak()
}

/// ⛔⛔ **THE COMPANION EXPORT, STARTED WHILE THE FILE IS COLD, WRITES THE
/// SAMPLER'S SOUND** — in the mix and in its stem.
#[test]
fn an_export_started_before_the_sample_worker_hears_the_sampler() {
    let path = tone("export");
    let (project, track, file) = cold_sampler(&path);
    let (mixer, projection) = cold_session(&project, track, file);
    let into = std::env::temp_dir().join(format!("wavelyne-cold-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&into);
    let settings = ExportSettings::default();
    let report = companion::export(&project, &mixer, &projection, &into, &settings, &|_| {})
        .unwrap_or_else(|error| panic!("the export refused: {error}"));
    assert!(report.master && report.stems == 1, "{report:?}");

    let wavs = |folder: &std::path::Path| -> Vec<std::path::PathBuf> {
        std::fs::read_dir(folder)
            .unwrap_or_else(|error| panic!("{} did not list: {error}", folder.display()))
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().is_some_and(|ext| ext == "wav"))
            .collect()
    };
    let mixes = wavs(&into);
    let stems = wavs(&into.join("stems"));
    assert_eq!(mixes.len(), 1, "one mix in the folder: {mixes:?}");
    assert_eq!(stems.len(), 1, "one stem: {stems:?}");
    for (what, path) in [
        ("the mix", &mixes[0]),
        ("Wavelyne Sampler's stem", &stems[0]),
    ] {
        let peak = peak_of(path);
        assert!(
            peak > 0.01,
            "⛔ {what} is silent (peak {peak}): an export started before the sample worker \
             had decoded Wavelyne Sampler's file rendered the sampler from the session's cold mixer"
        );
    }
    let _ = std::fs::remove_dir_all(&into);
}

/// ⛔⛔ **AN AUDIO DRAG, PICKED UP WHILE THE FILE IS COLD, CARRIES THE
/// SAMPLER'S SOUND** — `dragout::audio`, the drag's own render (TASK-367).
#[test]
fn an_audio_drag_picked_up_before_the_sample_worker_hears_the_sampler() {
    let path = tone("drag");
    let (project, track, file) = cold_sampler(&path);
    let (mixer, projection) = cold_session(&project, track, file);
    let files = dragout::audio(
        dragout::Session {
            project: &project,
            mixer: &mixer,
            projection: &projection,
        },
        &Subject::Tracks(vec![track]),
        &ExportSettings::default(),
        &mut NoVoices,
        &|_, _| true,
    )
    .unwrap_or_else(|error| panic!("the drag refused: {error}"));
    assert_eq!(files.files.len(), 1, "one track, one file");
    let written =
        std::env::temp_dir().join(format!("wavelyne-cold-drag-{}.wav", std::process::id()));
    if let Err(error) = std::fs::write(&written, &files.files[0].1) {
        panic!("the dragged file did not write: {error}");
    }
    let peak = peak_of(&written);
    let _ = std::fs::remove_file(&written);
    assert!(
        peak > 0.01,
        "⛔ the dragged file is silent (peak {peak}): a drag picked up before the sample \
         worker had decoded Wavelyne Sampler's file rendered the sampler from the session's cold mixer"
    );
}
