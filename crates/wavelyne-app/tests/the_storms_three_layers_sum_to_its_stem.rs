//! ⛔⛔ **WAVELYNE STORM'S THREE LAYERS, RENDERED AS A PRODUCER RENDERS THEM** — TASK-468 (the
//! render option, TASK-460's answer) and TASK-467/469's face doors.
//!
//! 1. ⛔ **The track's storm, rendered as its rain, its thunder and its wind**, through the export's
//!    own renderer: each layer sounds, and the three sum to the track's own stem.
//! 2. ⛔ **A map is one undo step**, checked by the device's own reader: a ninth zone is refused.
//! 3. ⛔ **A preset is one undo step** — its controls and its map together, and one undo puts both
//!    back.

// ⚠ The policy is already "expect is fine in a test" (`clippy.toml`); the lint cannot see it in
// the helpers outside a `#[test]`, so this says so where it can read it.
#![allow(clippy::expect_used)]

use wavelyne_app::bounce::{self, Reading};
use wavelyne_app::mixer::Projection;
use wavelyne_app::playback::Playback;
use wavelyne_audio::mixer::{Mixer, NoVoices};
use wavelyne_dsp::devices::storm::controls;
use wavelyne_dsp::devices::storm::map::StormMap;
use wavelyne_project::history::History;
use wavelyne_project::id::DeviceId;
use wavelyne_project::project::Project;
use wavelyne_project::source::{MidiSource, Note};
use wavelyne_project::track::{Device, DeviceKind, Domain, Track, TrackKind};
use wavelyne_project::{ops, AuthorId, NoteId, Operation, TrackId};

// ⚠ An integration test binary links the whole crate's dependency list.
use engine as _;
use freally_extract as _;
use freally_library as _;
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
    at: i64,
) -> Operation {
    match project.commit(gesture, at) {
        Ok(Some(operation)) => operation,
        Ok(None) => panic!("the gesture changed nothing"),
        Err(error) => panic!("the project refused the gesture: {error}"),
    }
}

fn note(start_tick: u64, length_ticks: u64, pitch: u8, velocity: u8) -> Note {
    Note {
        id: NoteId::new(),
        start_tick,
        length_ticks,
        pitch,
        velocity,
        release_velocity: 64,
        chance: 100,
        velocity_deviation: 0,
        pan: 0,
        fine: 0,
        channel: 0,
        expression: Default::default(),
        group: 0,
        author: AuthorId::nil(),
    }
}

/// ⛔ A storm track: the weather held two bars, a bolt struck on the first beat, the wind up and
/// the storm half built, over a map whose bolt is close enough to be heard in the song.
fn a_storm() -> (Project, TrackId, DeviceId) {
    let mut project = Project::new(AuthorId::nil(), "Weather", 0);
    let ppq = u64::from(project.ppq());
    let length = ppq * 8;
    let track = Track::new(TrackKind::Midi, "Storm");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);
    let mut source = MidiSource::empty("Storm", length);
    for one in [
        note(0, ppq * 7, 64, 100),
        note(0, ppq / 2, 36, 127),
        note(ppq * 2, ppq / 2, 37, 110),
    ] {
        source.notes.insert(one.id, one);
    }
    let source_id = source.id;
    commit(&mut project, ops::add_midi_source(source), 2);
    commit(
        &mut project,
        ops::place_pattern(id, source_id, 0, length, "Storm"),
        3,
    );
    let spec = wavelyne_dsp::registry::find("storm").expect("on the roster");
    let mut params = spec.defaults();
    params[controls::WIND] = 60.0;
    params[controls::STORM] = 40.0;
    let mut map = StormMap::default();
    for point in &mut map.bolts[0].points {
        point.x /= 8.0;
        point.y /= 8.0;
    }
    let device = Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: "storm".to_owned(),
        },
        domain: Domain::Instrument,
        enabled: true,
        params,
        group: None,
        preset_name: None,
        state: map.encode(),
        latency_samples: 0,
        samples: Vec::new(),
    };
    let device_id = device.id;
    let Some(held) = project.track(id) else {
        panic!("the track vanished");
    };
    match wavelyne_project::chain::add_device(held, device, 0) {
        Ok(gesture) => {
            commit(&mut project, gesture, 4);
        }
        Err(refusal) => panic!("the chain refused the storm: {refusal:?}"),
    }
    (project, id, device_id)
}

/// The project wired as the application wires it.
fn wired(project: &Project) -> (Mixer, Projection) {
    let mut mixer = Mixer::new();
    let mut projection = Projection::new();
    projection.apply(project, &mut mixer);
    let mut playback = Playback::new(RATE);
    playback.reproject(project);
    projection.wire_streams(project, &mut mixer, &playback);
    (mixer, projection)
}

fn energy(samples: &[f32]) -> f64 {
    samples.iter().map(|s| f64::from(*s) * f64::from(*s)).sum()
}

#[test]
fn the_storms_three_layers_sound_and_sum_to_its_stem() {
    let (project, track, device) = a_storm();
    let (mixer, projection) = wired(&project);
    let stems = wavelyne_app::storm::layer_stems(
        &project,
        &mixer,
        &projection,
        track,
        device,
        RATE,
        0,
        &mut NoVoices,
    )
    .unwrap_or_else(|error| panic!("the layers did not render: {error}"));
    assert_eq!(stems.len(), 3);
    let names: Vec<&str> = stems.iter().map(|stem| stem.name.as_str()).collect();
    assert_eq!(names, ["Storm - Rain", "Storm - Thunder", "Storm - Wind"]);
    let mut unmuted = mixer.clone();
    unmuted.clear_mutes();
    let whole = bounce::render_hosted(
        &project,
        &unmuted,
        &projection,
        RATE,
        Some(track),
        Reading::Audible,
        0,
        &mut NoVoices,
        &|_| {},
    )
    .unwrap_or_else(|error| panic!("the stem did not render: {error}"));
    assert!(energy(&whole) > 0.0, "the storm's own stem was silent");
    for stem in &stems {
        assert_eq!(stem.samples.len(), whole.len(), "{}", stem.name);
        assert!(energy(&stem.samples) > 0.0, "{} was silent", stem.name);
    }
    let worst = whole
        .iter()
        .enumerate()
        .map(|(at, sample)| {
            let sum: f32 = stems.iter().map(|stem| stem.samples[at]).sum();
            (sample - sum).abs()
        })
        .fold(0.0_f32, f32::max);
    assert!(
        worst < 1e-5,
        "⛔ the three layers differed from the stem by {worst:e}"
    );
}

#[test]
fn a_map_is_one_undo_step_and_a_ninth_zone_is_refused() {
    let (mut project, track, device) = a_storm();
    let Some(held) = project.track(track) else {
        panic!("no track");
    };
    let mut map = StormMap::default();
    map.zones.truncate(1);
    let gesture = wavelyne_app::storm::set_map(held, device, map.clone())
        .unwrap_or_else(|error| panic!("{error}"));
    commit(&mut project, gesture, 10);
    let Some(held) = project.track(track) else {
        panic!("no track");
    };
    let view = held
        .chain
        .devices
        .iter()
        .find(|d| d.id == device)
        .and_then(wavelyne_app::storm::view_of)
        .expect("a storm");
    assert_eq!(view.map, map);
    assert_eq!(view.branches.len(), view.map.bolts.len());
    let mut nine = StormMap::default();
    nine.zones = vec![nine.zones[0]; 9];
    assert!(
        wavelyne_app::storm::set_map(held, device, nine).is_err(),
        "nine zones were taken"
    );
}

#[test]
fn a_preset_is_its_controls_and_its_map_in_one_undo_step() {
    let (mut project, track, device) = a_storm();
    let before = project.track(track).cloned().expect("a track");
    let entries = wavelyne_app::storm::presets();
    assert!(entries.len() >= 60);
    let supercell = entries
        .iter()
        .find(|entry| entry.name == "Supercell")
        .expect("the Supercell preset");
    let Some(held) = project.track(track) else {
        panic!("no track");
    };
    let gesture = wavelyne_app::storm::apply_preset(held, device, supercell.index as usize)
        .unwrap_or_else(|error| panic!("{error}"));
    let mut history = History::new();
    history.observe(&commit(&mut project, gesture, 11));
    let after = project.track(track).cloned().expect("a track");
    let storm = |track: &Track| {
        track
            .chain
            .devices
            .iter()
            .find(|d| d.id == device)
            .cloned()
            .expect("the storm")
    };
    let applied = storm(&after);
    assert_eq!(applied.params[controls::RAIN], 100.0);
    assert_eq!(applied.params[controls::STORM], 90.0);
    let map = wavelyne_app::storm::map_of(&applied).expect("a storm");
    assert_eq!(map.bolts.len(), 4, "the preset's map did not land");
    // ⛔ One undo puts both back.
    match history.undo(&mut project, AuthorId::nil(), 12) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("nothing to undo"),
        Err(error) => panic!("the undo was refused: {error}"),
    }
    let undone = storm(project.track(track).expect("a track"));
    assert_eq!(undone.params, storm(&before).params);
    assert_eq!(undone.state, storm(&before).state);
}
