//! ⛔⛔ **WAVELYNE DOUBLER PRINTS THE SAME BYTES TWICE; WAVELYNE DUCKER IS KEYED
//! BY ANOTHER TRACK, IN THE EXPORT** — TASK-415 (FR-123) and TASK-416 (FR-124).
//!
//! ▶ The devices' own gates prove the DSP (`wavelyne_dsp`'s `devices::doubler`
//! and `devices::ducker`) and the engine's prove the key arrives in time
//! (`wavelyne_audio`'s `a_ducker_hears_its_key_in_time.rs`). These prove the
//! whole path a producer takes — a project, projected and exported:
//!
//! 1. ⛔ **Two prints of a doubled part are byte-identical**, and a doubler set
//!    to another `Seed` prints otherwise.
//! 2. ⛔ **The key ducks the bass in the export** — a muted kick, taken before
//!    its fader, turns the bass down under every hit.
//! 3. ⛔ **The key survives**: a save and a reopen, a rename of the key track,
//!    and a peer in a room applying the same operation — each exports the same
//!    ducked mix. **The key track deleted**, the bass exports unducked; undone,
//!    ducked again.

use wavelyne_app::bounce::{self, BounceError};
use wavelyne_app::mixer::Projection;
use wavelyne_app::playback::Playback;
use wavelyne_audio::mixer::Mixer;
use wavelyne_project::project::Project;
use wavelyne_project::source::{MidiSource, Note};
use wavelyne_project::track::{Device, DeviceKind, Domain, Track, TrackKind};
use wavelyne_project::{ops, AuthorId, NoteId, Operation, TrackId};

// ⚠ An integration test binary links the whole crate's dependency list.
use engine as _;
use freally_extract as _;
use freally_library as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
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

/// A stock device of `type_id`, its controls `params` (empty: the defaults).
fn stock(type_id: &str, domain: Domain, params: Vec<f64>) -> Device {
    Device {
        id: wavelyne_project::id::DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: type_id.to_owned(),
        },
        domain,
        enabled: true,
        params,
        group: None,
        preset_name: None,
        state: Vec::new(),
        latency_samples: 0,
        samples: Vec::new(),
    }
}

/// ⛔ A MIDI track called `name` playing `notes` (start beat, beats long, pitch,
/// velocity) for one bar through a grand piano and then `effects`, `muted` or
/// not. Answers its id.
fn a_part(
    project: &mut Project,
    name: &str,
    notes: &[(u64, u64, u8, u8)],
    effects: Vec<Device>,
    muted: bool,
) -> TrackId {
    let ppq = u64::from(project.ppq());
    let length = ppq * 4;
    let mut track = Track::new(TrackKind::Midi, name);
    track.muted = muted;
    let id = track.id;
    commit(project, ops::add_track(track), 1);
    let mut source = MidiSource::empty(name, length);
    for &(beat, beats, pitch, velocity) in notes {
        let one = note(beat * ppq, beats * ppq, pitch, velocity);
        source.notes.insert(one.id, one);
    }
    let source_id = source.id;
    commit(project, ops::add_midi_source(source), 2);
    commit(
        project,
        ops::place_pattern(id, source_id, 0, length, name),
        3,
    );
    let chain =
        std::iter::once(stock("factory.grandpiano", Domain::Instrument, Vec::new())).chain(effects);
    for (at, device) in chain.enumerate() {
        let Some(held) = project.track(id) else {
            panic!("the track vanished");
        };
        match wavelyne_project::chain::add_device(held, device, at) {
            Ok(gesture) => {
                commit(project, gesture, 4);
            }
            Err(refusal) => panic!("the chain refused a device: {refusal:?}"),
        }
    }
    id
}

/// The project, wired the way the application wires it, and exported: the
/// mix, a quarter of a second of tail.
fn export(project: &Project) -> Result<Vec<f32>, BounceError> {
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
        12_000,
        wavelyne_app::exporting::silent(),
    )
}

fn exported(project: &Project) -> Vec<f32> {
    match export(project) {
        Ok(mix) => mix,
        Err(error) => panic!("the export failed: {error}"),
    }
}

fn energy(samples: &[f32]) -> f64 {
    samples.iter().map(|s| f64::from(*s) * f64::from(*s)).sum()
}

fn bits(samples: &[f32]) -> Vec<u32> {
    samples.iter().map(|sample| sample.to_bits()).collect()
}

/// ⛔ The doubler at four voices, 20 cents, wide and all in, at `seed`.
fn doubler(seed: f64) -> Device {
    stock(
        "doubler",
        Domain::Audio,
        vec![3.0, 20.0, 18.0, 100.0, 100.0, seed],
    )
}

/// A chord, held a bar, doubled.
fn a_doubled_part(seed: f64) -> Project {
    let mut project = Project::new(AuthorId::nil(), "Doubled", 0);
    a_part(
        &mut project,
        "Keys",
        &[(0, 4, 60, 96), (0, 4, 64, 96), (0, 4, 67, 96)],
        vec![doubler(seed)],
        false,
    );
    project
}

/// ⛔⛔ **FR-123's gate, through an export: two prints, byte-identical.**
#[test]
fn two_prints_of_a_doubled_part_are_byte_identical() {
    let project = a_doubled_part(0.0);
    let first = exported(&project);
    let second = exported(&project);
    assert!(energy(&first) > 1e-3, "the doubled part printed silence");
    assert_eq!(
        bits(&first),
        bits(&second),
        "⛔ two prints of one project differ"
    );
    // ⚠ A fresh project from the same gestures prints the same bytes too.
    assert_eq!(
        bits(&first),
        bits(&exported(&a_doubled_part(0.0))),
        "⛔ the same part, built again, printed otherwise"
    );

    // ⚠ The presence half: the doubler is in the print, and its Seed is its
    // drift — another one prints otherwise.
    let mut dry = Project::new(AuthorId::nil(), "Dry", 0);
    a_part(
        &mut dry,
        "Keys",
        &[(0, 4, 60, 96), (0, 4, 64, 96), (0, 4, 67, 96)],
        Vec::new(),
        false,
    );
    let undoubled = exported(&dry);
    assert_eq!(undoubled.len(), first.len());
    assert_ne!(
        bits(&undoubled),
        bits(&first),
        "the doubler printed nothing"
    );
    assert_ne!(
        bits(&exported(&a_doubled_part(7.0))),
        bits(&first),
        "⛔ another Seed drifted the same way"
    );
}

/// ⛔ **The key rig**: a muted kick on every beat (the ghost kick, heard only
/// as a key) and a bass holding a bar through `Wavelyne Ducker` — 18 dB deep,
/// from −45 dBFS — keyed from the kick when `keyed`. Answers the project and
/// the two tracks.
fn a_keyed_bass(keyed: bool) -> (Project, TrackId, TrackId) {
    let mut project = Project::new(AuthorId::nil(), "Keyed", 0);
    let kick = a_part(
        &mut project,
        "Kick",
        &[
            (0, 1, 36, 127),
            (1, 1, 36, 127),
            (2, 1, 36, 127),
            (3, 1, 36, 127),
        ],
        Vec::new(),
        true,
    );
    let bass = a_part(
        &mut project,
        "Bass",
        &[(0, 4, 40, 100), (0, 4, 47, 100)],
        vec![stock("ducker", Domain::Audio, vec![18.0, -45.0])],
        false,
    );
    if keyed {
        key(&mut project, bass, Some(kick), 10);
    }
    (project, kick, bass)
}

/// ⛔ **The gesture `mixer_set_key_from` commits**: one whole-track replace
/// naming the key by the track's id.
fn key(project: &mut Project, bass: TrackId, from: Option<TrackId>, at: i64) -> Operation {
    let Some(held) = project.track(bass) else {
        panic!("the bass is not there");
    };
    let mut keyed = held.clone();
    keyed.input.key_from = from;
    commit(project, ops::replace_track(keyed), at)
}

/// ⛔⛔ **THE KEY DUCKS THE BASS IN THE EXPORT** — the muted kick, before its
/// fader, turns the bass down under every hit.
#[test]
fn the_key_ducks_the_bass_in_the_export() {
    let (unkeyed, ..) = a_keyed_bass(false);
    let (keyed, ..) = a_keyed_bass(true);
    let (plain, ducked) = (exported(&unkeyed), exported(&keyed));
    assert_eq!(plain.len(), ducked.len());
    assert!(energy(&plain) > 1e-3, "the bass printed silence");
    let ratio = energy(&ducked) / energy(&plain);
    assert!(
        ratio < 0.8,
        "⛔ keyed from the kick, the bass exported at {ratio} of its energy — the ducker never \
         heard its key in the export"
    );
}

/// ⛔⛔ **THE KEY SURVIVES A SAVE AND A REOPEN** — kept on the track by id, and
/// the reopened project exports the same ducked mix.
#[test]
fn the_key_survives_a_save_and_a_reopen() {
    let (project, kick, bass) = a_keyed_bass(true);
    let before = exported(&project);
    let bytes = wavelyne_project::file::to_bytes(&project, &serde_json::Map::new());
    let reopened = match wavelyne_project::file::from_bytes(&bytes) {
        Ok(opened) => opened.project,
        Err(error) => panic!("the saved project did not reopen: {error}"),
    };
    assert_eq!(
        reopened.track(bass).and_then(|track| track.input.key_from),
        Some(kick),
        "⛔ the key did not survive a save"
    );
    assert_eq!(
        exported(&reopened),
        before,
        "⛔ the reopened project exports another mix"
    );
}

/// ⛔ **A rename of the key track keeps the key** — chosen by name, kept by id.
#[test]
fn a_renamed_key_track_still_keys() {
    let (mut project, kick, _) = a_keyed_bass(true);
    let before = exported(&project);
    commit(&mut project, ops::rename_track(kick, "Kick (808)"), 20);
    assert_eq!(
        exported(&project),
        before,
        "⛔ renaming the key track changed what the ducker hears"
    );
}

/// ⛔⛔ **THE KEY TRACK DELETED: THE BASS EXPORTS UNDUCKED — AND UNDO BRINGS IT
/// BACK.**
#[test]
fn a_deleted_key_track_leaves_the_bass_unducked_until_undone() {
    let (unkeyed, ..) = a_keyed_bass(false);
    let plain = exported(&unkeyed);
    let (mut project, kick, bass) = a_keyed_bass(true);
    let ducked = exported(&project);
    let removing = ops::remove_track(&project, kick);
    let removal = commit(&mut project, removing, 30);
    assert_eq!(
        project.track(bass).and_then(|track| track.input.key_from),
        Some(kick),
        "the bass forgot which track keyed it — an undo could not bring the key back"
    );
    let gone = exported(&project);
    assert_eq!(
        gone, plain,
        "⛔ with its key track deleted the bass did not export as the unducked bass"
    );
    let inverse = removal.undoing(AuthorId::nil(), removal.lamport + 1_000, 31);
    if let Err(error) = project.apply(&inverse) {
        panic!("the undo did not apply: {error}");
    }
    assert_eq!(
        exported(&project),
        ducked,
        "⛔ undoing the deletion did not bring the key back"
    );
}

/// ⛔ **A ROOM**: the key gesture travels as an operation, and a peer applying
/// it — decoded from the wire — exports the same ducked mix.
#[test]
fn a_peer_applying_the_key_exports_the_same_mix() {
    let (mut project, kick, bass) = a_keyed_bass(false);
    let mut peer = project.clone();
    let sent = key(&mut project, bass, Some(kick), 40);
    let wire = match serde_json::to_string(&sent) {
        Ok(wire) => wire,
        Err(error) => panic!("the operation did not encode: {error}"),
    };
    let received: Operation = match serde_json::from_str(&wire) {
        Ok(operation) => operation,
        Err(error) => panic!("the operation did not decode: {error}"),
    };
    if let Err(error) = peer.apply(&received) {
        panic!("the peer refused the key: {error}");
    }
    assert_eq!(
        peer.track(bass).and_then(|track| track.input.key_from),
        Some(kick)
    );
    assert_eq!(
        exported(&peer),
        exported(&project),
        "⛔ the peer's ducker hears another key"
    );
}
