//! ⛔⛔ **A PART NAMING ANY FACTORY PRESET LANDS ON THAT PRESET, AND KEEPS IT**
//! — TASK-361I.
//!
//! ▶ Owner, 2026-10-29: *"Yes, every variant, in M2"*. A part dragged from
//! Freally MIDI Master's Song Mode names its preset by MIDI Master's
//! `format_id`, `instrument.genre.variation.articulation.tone`; the factory
//! used to build only `<instrument>.0.0.0.0`, so any other variant landed on
//! the instrument's signature sound and the drop named it.
//!
//! ⚠ **Through the file, the way the seam does it** — a `.mid` this test writes
//! itself, read by `drop::landing_for` and planned by `drop::plan_landed` —
//! and then through everything a project is put through afterwards: a save and
//! a load, an undo and a redo, and a peer in a room receiving the drop. Each
//! time the device is built the way the render graph builds one (its type id,
//! then its saved controls, settled) and played, and it must be the variant's
//! sound: not the signature's, and not the bowed engine's default sound a
//! Pizzicato cello becomes when its Engine selector is seeded off its patch.
//!
//! ⚠ That a variant's device sounds as `freally-library` makes it is
//! `wavelyne-dsp`'s `a_variant_sounds_as_the_library_makes_it.rs`.

use wavelyne_app::drop::{self, Landing, Onto};
use wavelyne_app::smf_import::{carrier, LIBRARY_TAG};
use wavelyne_dsp::device::{Block, Context, NoteMessage, StockDevice, TimedNote, CHANNELS};
use wavelyne_project::op::Operation;
use wavelyne_project::track::{Device, DeviceKind, Track};
use wavelyne_project::{AuthorId, History, Project};

// ⚠ Workspace dependencies this test does not use directly.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_audio as _;
use wavelyne_explorer as _;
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

// ── A Standard MIDI File, written by hand ──────────────────────────────────

fn varint(mut value: u32) -> Vec<u8> {
    let mut out = vec![u8::try_from(value & 0x7F).unwrap_or(0)];
    value >>= 7;
    while value > 0 {
        out.insert(0, u8::try_from((value & 0x7F) | 0x80).unwrap_or(0));
        value >>= 7;
    }
    out
}

/// One track's events at absolute ticks.
#[derive(Default)]
struct Events(Vec<(u64, Vec<u8>)>);

impl Events {
    fn at(mut self, tick: u64, bytes: &[u8]) -> Self {
        self.0.push((tick, bytes.to_vec()));
        self
    }

    fn meta(self, tick: u64, kind: u8, data: &[u8]) -> Self {
        let mut bytes = vec![0xFF, kind];
        bytes.extend(varint(u32::try_from(data.len()).unwrap_or(0)));
        bytes.extend_from_slice(data);
        self.at(tick, &bytes)
    }

    fn note(self, tick: u64, length: u64, key: u8) -> Self {
        self.at(tick, &[0x90, key, 100])
            .at(tick + length, &[0x80, key, 0])
    }

    fn preset(self, preset: &str) -> Self {
        self.meta(0, 0x7F, &carrier::encode(LIBRARY_TAG, preset))
    }

    fn chunk(mut self, end: u64) -> Vec<u8> {
        self.0.sort_by_key(|(tick, _)| *tick);
        let mut body = Vec::new();
        let mut last = 0_u64;
        for (tick, bytes) in self.0 {
            body.extend(varint(u32::try_from(tick - last).unwrap_or(0)));
            body.extend(bytes);
            last = tick;
        }
        body.extend(varint(u32::try_from(end.saturating_sub(last)).unwrap_or(0)));
        body.extend([0xFF, 0x2F, 0x00]);
        let mut out = b"MTrk".to_vec();
        out.extend(u32::try_from(body.len()).unwrap_or(0).to_be_bytes());
        out.extend(body);
        out
    }
}

fn smf(tracks: Vec<Vec<u8>>) -> Vec<u8> {
    let mut out = b"MThd".to_vec();
    out.extend(6_u32.to_be_bytes());
    out.extend(1_u16.to_be_bytes());
    out.extend(u16::try_from(tracks.len()).unwrap_or(0).to_be_bytes());
    out.extend(480_u16.to_be_bytes());
    for track in tracks {
        out.extend(track);
    }
    out
}

/// Where an instrument sits in MIDI Master's `Instrument::ALL` — which is the
/// factory catalogue's own order.
fn index_of(type_id: &str) -> usize {
    match wavelyne_dsp::secretarium::catalogue()
        .iter()
        .position(|row| row.id == type_id)
    {
        Some(index) => index,
        None => panic!("the factory has no {type_id}"),
    }
}

/// ⛔ **A Pizzicato cello** — `Articulation::ALL[6]`, the one articulation that
/// moves an instrument onto another engine — and **a Grand played Staccato in
/// a Dark tone, in another genre and variation**.
const PIZZICATO: &str = "factory.cello@0.0.6.0";
const STACCATO: &str = "factory.grandpiano@7.2.2.1";

/// Song Mode's shape: a conductor and two parts, each naming a variant by
/// MIDI Master's own `format_id`.
fn song() -> Vec<u8> {
    let conductor = Events::default()
        .meta(0, 0x51, &[0x07, 0xA1, 0x20])
        .chunk(1_920);
    let pizz = Events::default()
        .meta(0, 0x03, b"Pizz")
        .preset(&format!("{}.0.0.6.0", index_of("factory.cello")))
        .note(0, 480, 48)
        .chunk(1_920);
    let keys = Events::default()
        .meta(0, 0x03, b"Keys")
        .preset(&format!("{}.7.2.2.1", index_of("factory.grandpiano")))
        .note(0, 480, 60)
        .chunk(1_920);
    smf(vec![conductor, pizz, keys])
}

/// ⚠ **A folder per call**: the tests run in parallel, and a shared one let
/// one test's cleanup delete the other's file before it was read.
fn landing() -> Landing {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "wavelyne-dropped-variant-{}-{call}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("Variants.mid");
    if let Err(error) = std::fs::write(&path, song()) {
        panic!("the fixture did not write: {error}");
    }
    let read = drop::landing_for(&path);
    let _ = std::fs::remove_dir_all(&dir);
    match read {
        Ok(landing) => landing,
        Err(error) => panic!("⛔ the dropped song did not read: {error}"),
    }
}

/// The song dropped onto an empty project and committed: the project as it was
/// before, after, what the drop said, and the operation a peer is sent.
fn dropped() -> (Project, Project, drop::DropLanded, Operation) {
    let before = Project::new(AuthorId::nil(), "Variants", 0);
    let mut project = before.clone();
    let planned = match drop::plan_landed(&project, &[landing()], Onto::NewTrack, 0) {
        Ok(planned) => planned,
        Err(refusal) => panic!("⛔ the drop was refused: {}", refusal.message()),
    };
    let operation = match project.commit(planned.gesture, 1) {
        Ok(Some(operation)) => operation,
        other => panic!("⛔ the drop did not commit: {other:?}"),
    };
    (before, project, planned.landed, operation)
}

fn named<'a>(project: &'a Project, name: &str) -> &'a Track {
    match project
        .tracks()
        .into_iter()
        .find(|track| track.name == name)
    {
        Some(track) => track,
        None => panic!("⛔ no track is called {name}"),
    }
}

/// The instrument on a track.
fn instrument<'a>(project: &'a Project, name: &str) -> &'a Device {
    match named(project, name).chain.devices.first() {
        Some(device) => device,
        None => panic!("⛔ {name} has no instrument"),
    }
}

fn type_id(device: &Device) -> &str {
    match &device.kind {
        DeviceKind::Stock { type_id } => type_id,
        other => panic!("⛔ the instrument is not a stock device: {other:?}"),
    }
}

const RATE: f64 = 48_000.0;
const BLOCK: usize = 256;

/// Half a second of one note on its instrument's audition key, both lanes.
fn play(device: &mut dyn StockDevice, key: u8) -> Vec<f64> {
    let mut scratch = vec![0.0_f64; BLOCK * CHANNELS];
    let mut out = Vec::new();
    let on = [TimedNote {
        frame: 0,
        message: NoteMessage::on(key, 0.8),
    }];
    for index in 0..94 {
        scratch.fill(0.0);
        let context = Context {
            sample_rate: RATE,
            rolling: false,
            ..Context::default()
        };
        let notes: &[TimedNote] = if index == 0 { &on } else { &[] };
        let mut block = Block::split_with_notes(&mut scratch, notes, context);
        device.process(&mut block);
        out.extend_from_slice(&scratch);
    }
    out
}

fn key_of(type_id: &str) -> u8 {
    wavelyne_dsp::secretarium::find(type_id).map_or(60, |row| row.note)
}

/// ⛔ **What a track plays**: the device built the way the render graph builds
/// one — its type id, then every saved control, settled — and played.
fn heard(device: &Device) -> Vec<f64> {
    let type_id = type_id(device);
    let saved: Vec<(usize, f64)> = device.params.iter().copied().enumerate().collect();
    let Some(mut built) = wavelyne_dsp::registry::build_with(type_id, &saved, RATE, BLOCK) else {
        panic!("⛔ {type_id} could not be built");
    };
    play(built.as_mut(), key_of(type_id))
}

/// What a device of `type_id` plays as it is built, before anything is saved.
fn as_built(type_id: &str) -> Vec<f64> {
    let Some(mut built) = wavelyne_dsp::registry::build(type_id, RATE, BLOCK) else {
        panic!("⛔ {type_id} could not be built");
    };
    play(built.as_mut(), key_of(type_id))
}

#[test]
fn a_part_naming_a_variant_lands_on_it_and_is_not_named() {
    let (_, project, landed, _) = dropped();

    assert_eq!(
        type_id(instrument(&project, "Pizz")),
        PIZZICATO,
        "⛔ the Pizzicato part did not land on its own preset"
    );
    assert_eq!(type_id(instrument(&project, "Keys")), STACCATO);
    assert!(
        landed.signature_sound.is_empty(),
        "⛔ a part on its exact preset was named as landing on its signature sound: {:?}",
        landed.signature_sound
    );
    assert!(landed.default_sound.is_empty());

    // ⛔ **Seeded on the engine its patch plays on.** The Engine selector is
    // the first control, and a cello's own engine — Bowed — would un-pin the
    // Pizzicato's String patch the first time the graph applied it.
    let Some(spec) = wavelyne_dsp::registry::find("modelled_synth") else {
        panic!("crucible is not in the roster");
    };
    let pizz = instrument(&project, "Pizz");
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let engine = pizz
        .params
        .first()
        .and_then(|at| spec.params[0].choices.get(*at as usize))
        .copied();
    assert_eq!(
        engine,
        Some("String"),
        "⛔ the Pizzicato was seeded on {engine:?}"
    );
}

#[test]
fn a_project_holding_a_variant_saves_loads_undoes_and_travels_to_the_same_sound() {
    let (before, mut project, _, operation) = dropped();
    let pizz = instrument(&project, "Pizz").clone();

    // ⛔ **The sound it landed with is the variant's**, through its saved
    // controls — and not its instrument's signature.
    let sound = heard(&pizz);
    assert!(
        sound.iter().any(|sample| sample.abs() > 1e-6),
        "⛔ it is silent"
    );
    assert_eq!(
        sound,
        as_built(PIZZICATO),
        "⛔ its saved controls un-pinned its patch"
    );
    assert_ne!(
        sound,
        as_built("factory.cello"),
        "⛔ the Pizzicato plays the cello's signature sound"
    );

    // ── A save and a load ───────────────────────────────────────────────────
    let bytes = wavelyne_project::file::to_bytes(&project, &serde_json::Map::new());
    let opened = match wavelyne_project::file::from_bytes(&bytes) {
        Ok(opened) => opened,
        Err(error) => panic!("⛔ the project did not reopen: {error}"),
    };
    let loaded = instrument(&opened.project, "Pizz");
    assert_eq!(loaded, &pizz, "⛔ the variant did not survive a save");
    assert_eq!(heard(loaded), sound, "⛔ it sounds different after a load");

    // ── An undo and a redo ──────────────────────────────────────────────────
    let author = project.author();
    let mut history = History::from_log(project.log().operations());
    if !matches!(history.undo(&mut project, author, 2), Ok(Some(_))) {
        panic!("⛔ the drop could not be undone");
    }
    assert!(
        project.tracks().iter().all(|track| track.name != "Pizz"),
        "⛔ undo left the part behind"
    );
    if !matches!(history.redo(&mut project, author, 3), Ok(Some(_))) {
        panic!("⛔ the drop could not be redone");
    }
    let redone = instrument(&project, "Pizz");
    assert_eq!(redone, &pizz, "⛔ redo did not bring the variant back");
    assert_eq!(heard(redone), sound);

    // ── A peer in the room ──────────────────────────────────────────────────
    // ⚠ What a peer receives is the operation as JSON (`Session::admit`).
    let raw = match serde_json::to_string(&operation) {
        Ok(raw) => raw,
        Err(error) => panic!("the operation does not serialise: {error}"),
    };
    let received: Operation = match serde_json::from_str(&raw) {
        Ok(received) => received,
        Err(error) => panic!("⛔ the peer could not read the operation: {error}"),
    };
    let mut peer = before;
    if let Err(error) = peer.accept(&received) {
        panic!("⛔ the peer could not apply the drop: {error}");
    }
    let theirs = instrument(&peer, "Pizz");
    assert_eq!(theirs, &pizz, "⛔ the peer holds another instrument");
    assert_eq!(heard(theirs), sound, "⛔ the peer hears another sound");
}
