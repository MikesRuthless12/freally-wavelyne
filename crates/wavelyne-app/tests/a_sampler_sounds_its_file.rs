//! ⛔⛔ **A FILE ASSIGNED IN THE APP REACHES THE AUDIO THREAD AND SOUNDS** —
//! TASK-380D, end to end.
//!
//! ▶ Found by TASK-380's measurement: nothing set `Device.samples`, nothing
//! outside the tests called `load_sample`, and no UI assigned a file — so
//! Wavelyne Sampler, Wavelyne Multisampler, Wavelyne Drum Sampler, Wavelyne Granular Player and the drum machine's pads had never
//! sounded a file in the app. ⚠ So this walks the whole path a producer's file
//! takes, each step the product's own:
//!
//! ```text
//!   wavelyne_app::samples::prepare + assign_gesture  — the file, decoded once
//!     → the project's op (`Target::DeviceSamples`), one undo step
//!       → the app's projection: `StockSlot::samples` (`samples::decoded_slots`)
//!         → the graph's build door: `StockDevice::load_sample`, off the audio thread
//!           → `bounce::render`: the rendered mix
//! ```
//!
//! ⛔ **What is asserted is the rendered audio**, with each sampler silent
//! before its file and the drum machine's pad its kit's sound before: a path
//! that stopped anywhere renders exactly what it rendered before the file.

use wavelyne_app::bounce;
use wavelyne_app::mixer::Projection;
use wavelyne_app::playback::Playback;
use wavelyne_audio::mixer::Mixer;
use wavelyne_project::id::{DeviceId, TrackId};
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
    let path = std::env::temp_dir().join(format!("wavelyne-380d-e2e-{name}.wav"));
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

/// A project with one MIDI track playing `type_id`, and a bar of one note on
/// every beat at `pitch`.
fn session(type_id: &str, pitch: u8) -> (Project, TrackId, DeviceId) {
    let mut project = Project::new(AuthorId::nil(), "Samplers", 0);
    let mut track = Track::new(TrackKind::Midi, "Sampler");
    let device = Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: type_id.to_owned(),
        },
        domain: Domain::Instrument,
        enabled: true,
        // ⚠ What a freshly built one holds, as the app adds it.
        params: wavelyne_app::panel::defaults_of(type_id),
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
        let one = ops::note(AuthorId::nil(), beat * ppq, ppq / 2, pitch, 110);
        source.notes.insert(one.id, one);
    }
    let source_id = source.id;
    commit(&mut project, ops::add_midi_source(source), 2);
    commit(
        &mut project,
        ops::place_pattern(id, source_id, 0, ppq * 4, "Hits"),
        3,
    );
    (project, id, device_id)
}

/// The file put on slot 0 through the app's own door, one undo step.
fn with_file(project: &mut Project, track: TrackId, device: DeviceId, path: &std::path::Path) {
    let file = wavelyne_app::samples::prepare(path).unwrap_or_else(|error| panic!("{error}"));
    let (id, decoded) = file.kept();
    let gesture = wavelyne_app::samples::assign_gesture(project, track, device, 0, vec![file])
        .unwrap_or_else(|error| panic!("{error}"));
    commit(project, gesture, 4);
    // ⚠ Kept once the gesture has landed, as the app keeps it (S4-3).
    wavelyne_app::samples::remember(id, decoded);
}

/// The mix, rendered offline exactly as the application wires a project.
fn mix(project: &Project) -> Vec<f32> {
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(project, &mut mixer);
    let mut playback = Playback::new(RATE);
    playback.reproject(project);
    projection.wire_streams(project, &mut mixer, &playback);
    bounce::render(
        project,
        &mixer,
        &projection,
        RATE,
        None,
        bounce::Reading::Audible,
        0,
        wavelyne_app::exporting::silent(),
    )
    .unwrap_or_else(|error| panic!("the mix did not render: {error}"))
}

/// The loudest sample.
fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0_f32, |worst, s| worst.max(s.abs()))
}

/// ⛔⛔ **EACH SAMPLER, SILENT WITHOUT A FILE, SOUNDS THE ONE PUT ON IT** — and
/// the rendered mix is where that is heard.
#[test]
fn a_file_assigned_in_the_app_sounds_in_the_mix_for_every_sampler() {
    let path = tone("tone");
    // ⚠ Wavelyne Multisampler's first slot is its lowest zone's first alternate.
    for (type_id, pitch) in [
        ("sampler", 60),
        ("multisampler", 8),
        ("drum_sampler", 60),
        ("granular_player", 60),
    ] {
        let (mut project, track, device) = session(type_id, pitch);
        let before = peak(&mix(&project));
        assert!(before < 1e-4, "{type_id} sounded with no file: {before}");
        with_file(&mut project, track, device, &path);
        let after = peak(&mix(&project));
        assert!(
            after > 0.01,
            "⛔ {type_id}: the file the app put on it never reached the audio thread \
             (peak {after})"
        );
    }
}

/// ⛔ **The drum machine's pad plays the file put on it**, in the mix — not the
/// kit's own kick it played before.
#[test]
fn a_file_on_a_drum_machine_pad_is_what_the_mix_hears() {
    let path = tone("pad");
    let (mut project, track, device) = session("drum_machine", 36);
    let kit = mix(&project);
    with_file(&mut project, track, device, &path);
    let filed = mix(&project);
    let moved = kit
        .iter()
        .zip(&filed)
        .fold(0.0_f32, |most, (a, b)| most.max((a - b).abs()));
    assert!(
        moved > 0.01,
        "⛔ the pad still plays the kit's kick with a file on it (largest change {moved})"
    );
}
