//! ⛔⛔ **AN EMBEDDED GRAIN LAYER REOPENS ON ANOTHER PROFILE** — TASK-466's Verify: *"a project
//! with an embedded layer reopens on another profile"*.
//!
//! A producer's own file goes on Wavelyne Grain Layers' first layer and is marked to travel
//! inside the project; the project is saved; then the file is deleted and every decoded copy of
//! it forgotten — what another machine, or a fresh profile on this one, has. The project opens
//! there, and the layer's audio is back, sample for sample, without a disk read: it came out of
//! the `.wavelyne` file's own chunk. ⚠ Saved again on that profile (where the file never was),
//! the chunk is kept; and a layer no longer marked is left out of the next save.

// ⚠ The policy is already "expect is fine in a test" (`clippy.toml`); the lint cannot see it in
// the helpers outside a `#[test]`, so this says so where it can read it.
#![allow(clippy::expect_used)]

use std::io::Write;
use std::sync::Arc;

use wavelyne_app::grain_layers;
use wavelyne_app::samples;
use wavelyne_app::session::Session;
use wavelyne_project::file::ChunkKind;
use wavelyne_project::id::{AuthorId, DeviceId, TrackId};
use wavelyne_project::ops;
use wavelyne_project::template::Template;
use wavelyne_project::track::TrackKind;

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
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

/// A scratch folder of this test's own.
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "wavelyne-grain-layers-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    dir
}

/// A half-second stereo 16-bit WAV of two tones, one a lane.
fn wav(path: &std::path::Path) {
    const RATE: u32 = 48_000;
    const FRAMES: u32 = 24_000;
    let data = FRAMES * 4;
    let mut file = std::fs::File::create(path).expect("a file");
    file.write_all(b"RIFF").expect("written");
    file.write_all(&(36 + data).to_le_bytes()).expect("written");
    file.write_all(b"WAVEfmt ").expect("written");
    file.write_all(&16_u32.to_le_bytes()).expect("written");
    file.write_all(&1_u16.to_le_bytes()).expect("written");
    file.write_all(&2_u16.to_le_bytes()).expect("written");
    file.write_all(&RATE.to_le_bytes()).expect("written");
    file.write_all(&(RATE * 4).to_le_bytes()).expect("written");
    file.write_all(&4_u16.to_le_bytes()).expect("written");
    file.write_all(&16_u16.to_le_bytes()).expect("written");
    file.write_all(b"data").expect("written");
    file.write_all(&data.to_le_bytes()).expect("written");
    for n in 0..FRAMES {
        let t = f64::from(n) / f64::from(RATE);
        #[allow(clippy::cast_possible_truncation)]
        let left = (12_000.0 * (core::f64::consts::TAU * 220.0 * t).sin()) as i16;
        #[allow(clippy::cast_possible_truncation)]
        let right = (9_000.0 * (core::f64::consts::TAU * 330.0 * t).sin()) as i16;
        file.write_all(&left.to_le_bytes()).expect("written");
        file.write_all(&right.to_le_bytes()).expect("written");
    }
}

/// A session with a MIDI track holding Wavelyne Grain Layers: the track and the device.
fn with_grain_layers(session: &mut Session) -> (TrackId, DeviceId) {
    session
        .commit(ops::add_new_track(TrackKind::Midi, "Grains"), 1)
        .unwrap_or_else(|error| panic!("a track: {error}"));
    let track = session
        .project()
        .tracks()
        .into_iter()
        .find(|track| track.name == "Grains")
        .map(|track| track.id)
        .expect("the track is there");
    let device =
        wavelyne_app::plugins::stock_device(grain_layers::TYPE_ID).expect("it is a stock device");
    let id = device.id;
    let held = session.project().track(track).expect("the track").clone();
    let gesture =
        wavelyne_project::chain::add_device(&held, device, 0).expect("it goes on a MIDI track");
    session
        .commit(gesture, 2)
        .unwrap_or_else(|error| panic!("the device: {error}"));
    (track, id)
}

/// Forgets every decoded file — what a fresh profile, or another machine, starts with.
fn forget_everything() {
    let nothing = Template::factory().open(AuthorId::new(), 0);
    let _ = samples::shared().keep_only(&nothing);
}

#[test]
fn an_embedded_layer_reopens_with_its_file_gone_on_another_profile() {
    let dir = scratch("embed");
    let file = dir.join("my-own-tone.wav");
    wav(&file);

    // ── This machine: the file on layer 1, marked to travel, saved. ────────────────────────
    let mut maker = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let (track, device) = with_grain_layers(&mut maker);
    let prepared =
        samples::prepare(&file).unwrap_or_else(|error| panic!("the file reads: {error}"));
    let (source, decoded) = prepared.kept();
    let gesture = samples::assign_gesture(maker.project(), track, device, 0, vec![prepared])
        .unwrap_or_else(|error| panic!("the file goes on: {error}"));
    maker.commit(gesture, 3).expect("committed");
    samples::remember(source, Arc::clone(&decoded));
    grain_layers::fits(maker.project(), track, device, 0, 24_000).expect("it fits the budget");
    let marked = grain_layers::embed_gesture(maker.project(), track, device, 0, true)
        .expect("it can be marked");
    maker.commit(marked, 4).expect("committed");
    let view = grain_layers::view(maker.project(), track, device, |id| {
        samples::shared().holds(id)
    })
    .expect("a view");
    assert!(
        view.layers[0].embedded && !view.layers[0].missing,
        "{:?}",
        view.layers[0]
    );
    let saved = dir.join("grains.wavelyne");
    maker.save_as(&saved, 5).expect("saved");
    let bytes = std::fs::read(&saved).expect("the file is there");
    let directory = wavelyne_project::file::Directory::parse(&bytes).expect("a project file");
    assert!(
        directory
            .entries
            .iter()
            .any(|entry| entry.kind == ChunkKind::Audio),
        "⛔ the saved project holds no audio chunk"
    );

    // ── Another profile: the file deleted, nothing decoded. ────────────────────────────────
    std::fs::remove_file(&file).expect("the file is deleted");
    forget_everything();
    assert!(
        !samples::shared().holds(source),
        "the cache still held the layer"
    );

    let mut elsewhere = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    elsewhere.open(&saved, 6).expect("the project opens");
    assert!(
        samples::shared().holds(source),
        "⛔ the embedded layer was not put back"
    );
    let reopened = elsewhere.project();
    let held = reopened.track(track).expect("the track");
    let on = held
        .chain
        .devices
        .iter()
        .find(|each| each.id == device)
        .expect("the device");
    let back = samples::decoded_slots(reopened, on)[0]
        .clone()
        .expect("the layer's audio");
    assert_eq!(
        back.lane(0),
        decoded.lane(0),
        "⛔ the left lane came back different"
    );
    assert_eq!(
        back.lane(1),
        decoded.lane(1),
        "⛔ the right lane came back different"
    );
    let view = grain_layers::view(reopened, track, device, |id| samples::shared().holds(id))
        .expect("a view");
    assert!(view.layers[0].embedded, "{:?}", view.layers[0]);
    assert!(
        !view.layers[0].missing,
        "⛔ a layer the project carries read as missing"
    );

    // ── Saved again there — where the file never was — and opened on a third. ──────────────
    let again = dir.join("grains-again.wavelyne");
    forget_everything();
    elsewhere.save_as(&again, 7).expect("saved again");
    let mut third = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    third.open(&again, 8).expect("it opens");
    assert!(
        samples::shared().holds(source),
        "⛔ a second save lost the embedded layer"
    );

    // ── No longer marked: the next save leaves its chunk out. ─────────────────────────────
    let unmarked =
        grain_layers::embed_gesture(third.project(), track, device, 0, false).expect("unmarked");
    third.commit(unmarked, 9).expect("committed");
    let plain = dir.join("grains-plain.wavelyne");
    third.save_as(&plain, 10).expect("saved");
    let bytes = std::fs::read(&plain).expect("there");
    let directory = wavelyne_project::file::Directory::parse(&bytes).expect("a project file");
    assert!(
        !directory
            .entries
            .iter()
            .any(|entry| entry.kind == ChunkKind::Audio),
        "a layer no longer marked was still written"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_factory_preset_goes_on_as_one_undo_step_and_reopens_by_its_name() {
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let (track, device) = with_grain_layers(&mut session);
    let gesture = grain_layers::preset_gesture(session.project(), track, device, "ochre-voices")
        .expect("a preset");
    session.commit(gesture, 3).expect("committed");
    let view = grain_layers::view(session.project(), track, device, |_| false).expect("a view");
    assert_eq!(view.preset.as_deref(), Some("ochre-voices"));
    assert_eq!(view.layers.iter().filter(|layer| layer.factory).count(), 5);
    assert_eq!(view.presets.len(), 12);
    assert!(view.used > 0 && view.used < view.limit);
    let held = session.project().track(track).expect("the track");
    let on = held
        .chain
        .devices
        .iter()
        .find(|each| each.id == device)
        .expect("the device");
    let preset =
        wavelyne_dsp::devices::grain_layers::presets::find("ochre-voices").expect("it exists");
    assert_eq!(on.params, preset.values());
    assert_eq!(
        grain_layers::Kept::read(&on.state).factory.as_deref(),
        Some("ochre-voices")
    );
    // ⚠ One undo step takes all of it back.
    session.undo(4).expect("undone");
    let held = session.project().track(track).expect("the track");
    let on = held
        .chain
        .devices
        .iter()
        .find(|each| each.id == device)
        .expect("the device");
    assert!(grain_layers::Kept::read(&on.state).factory.is_none());
}

#[test]
fn a_file_past_the_budget_is_refused_before_it_is_taken() {
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let (track, device) = with_grain_layers(&mut session);
    // ⚠ Six hours at 48 kHz: more than the 1 GiB the layers may hold.
    let refused = grain_layers::fits(session.project(), track, device, 2, 6 * 3_600 * 48_000);
    assert_eq!(
        refused,
        Err("that file would take the layers past their 1 GiB budget".to_owned())
    );
    assert!(grain_layers::fits(session.project(), track, device, 2, 48_000).is_ok());
}
