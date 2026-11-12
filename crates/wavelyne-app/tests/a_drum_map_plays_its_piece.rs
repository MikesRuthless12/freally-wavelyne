//! ⛔⛔ **A MAPPED ROW PLAYS ITS PIECE — IN PLAYBACK, THE EXPORT AND THE STAGE
//! ALIKE** — TASK-380B (Freally Handscore's FR-152).
//!
//! An imported drum part keeps its notes as they came; the track's Drum Map
//! says what each row plays, and `clipwindow::placed_notes` — the one
//! placement rule — sounds every note through it. ⚠ So this walks the three
//! readers a producer meets, each through its own shipped door:
//!
//! - **playback**: `Playback::plan_notes` into the note ring, drained by a
//!   rendered block;
//! - **the export**: `dragout::midi`, the `.mid` a drag carries and the
//!   companion export writes, read back by the product's own reader;
//! - **the stage**: `stage_get` through the shipped bridge, the drummer's hits.
//!
//! The part is Toontrack's: 22 is the hi-hat's closed edge, which General MIDI
//! has no note for. Under the map it is the closed hat (42) everywhere; with
//! the map taken away it is 22 again, exactly as it came.

use wavelyne_app::editor::{self, EditorEdit};
use wavelyne_app::playback::Playback;
use wavelyne_app::score::Bridge;
use wavelyne_app::session::Session;
use wavelyne_audio::engine::Observed;
use wavelyne_audio::mixer::{ChannelKind, Mixer, NoVoices};
use wavelyne_audio::notes::NoteBank;
use wavelyne_audio::player::PlayerBank;
use wavelyne_audio::transport::SUBTICKS_PER_TICK;
use wavelyne_project::project::Project;
use wavelyne_project::source::MidiSource;
use wavelyne_project::template::Template;
use wavelyne_project::track::{DrumMap, DrumMapPreset, Track, TrackKind};
use wavelyne_project::{ops, AuthorId, TrackId};
use serde_json::{json, Value};

// ⚠ Workspace dependencies this test does not use.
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
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

const BAR: u64 = 3840;
const RATE: u32 = 48_000;

fn commit(session: &mut Session, gesture: ops::Gesture) {
    if let Err(error) = session.commit(gesture, 1) {
        panic!("the fixture's gesture did not commit: {error}");
    }
}

/// A drum kit track with Toontrack's closed-hat edge (22) and a snare (38),
/// the map set — or not — through the editor's own door.
fn kit(mapped: bool) -> (Session, TrackId) {
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let mut track = Track::new(TrackKind::Midi, "Drums");
    track.drum_kit = true;
    let id = track.id;
    commit(&mut session, ops::add_track(track));
    let mut pattern = MidiSource::empty("Groove", BAR);
    let source = pattern.id;
    for (start, pitch) in [(0_u64, 22_u8), (960, 38)] {
        let note = ops::note(AuthorId::nil(), start, 240, pitch, 100);
        pattern.notes.insert(note.id, note);
    }
    commit(&mut session, ops::add_midi_source(pattern));
    commit(
        &mut session,
        ops::place_pattern(id, source, 0, BAR, "Groove"),
    );
    if mapped {
        let edit = EditorEdit::SetDrumMap {
            track: id.to_string(),
            map: Some(DrumMap {
                preset: DrumMapPreset::Toontrack,
                rows: Vec::new(),
            }),
        };
        let gesture = editor::gesture(session.project(), AuthorId::nil(), &edit)
            .unwrap_or_else(|error| panic!("the editor refused the map: {error}"));
        commit(&mut session, gesture);
    }
    (session, id)
}

/// The pitches struck in the first beat, as the callback drained them.
fn heard(project: &Project, track: TrackId) -> Vec<u8> {
    let mut worker = Playback::new(RATE);
    worker.reproject(project);
    let slots = worker.slots_needed().max(1);
    let players = PlayerBank::new(slots);
    let notes = std::sync::Arc::new(NoteBank::new(slots));
    let Some(slot) = worker.slot_of(track) else {
        panic!("the track was given no stream slot");
    };
    let mut mixer = Mixer::new();
    let channel = mixer.add(ChannelKind::Track, "Drums");
    if let Some(strip) = mixer.get_mut(channel) {
        strip.player = Some(slot);
        strip.notes = Some(slot);
    }
    let span = 120 * SUBTICKS_PER_TICK;
    worker.seek_notes(&notes, 0);
    worker.plan_notes(project, &notes, 0, span * 4);
    let _ = players.starved();
    let Ok(mut plan) = mixer.to_graph(256, &mut NoVoices) else {
        panic!("the render plan does not build");
    };
    plan.set_players(std::sync::Arc::new(players));
    plan.set_notes(std::sync::Arc::clone(&notes));
    plan.set_rolling(true);
    plan.set_span(0, span);
    let input = vec![0.0_f32; 256];
    let mut output = vec![0.0_f32; 512];
    plan.process(
        &input,
        1,
        &mut output,
        2,
        256,
        &wavelyne_audio::meter::Meters::new(4),
        &wavelyne_audio::taps::Taps::none(),
    );
    let Some(ring) = usize::try_from(slot).ok().and_then(|slot| notes.ring(slot)) else {
        panic!("the track has no note ring");
    };
    (0..=127_u8).filter(|pitch| ring.is_down(*pitch)).collect()
}

/// The `.mid` a drag of the track carries, read back: its pitches, in time.
fn exported(project: &Project, track: TrackId) -> Vec<u8> {
    let files = wavelyne_app::dragout::midi(
        project,
        &wavelyne_app::dragout::Subject::Tracks(vec![track]),
    )
    .unwrap_or_else(|error| panic!("no MIDI for the track: {error:?}"));
    let Some(file) = files.files.first() else {
        panic!("the drag carried no file");
    };
    let midi = wavelyne_explorer::smf::read(&file.1)
        .unwrap_or_else(|error| panic!("the export does not read back: {error:?}"));
    // ⚠ The reader hands the notes back sorted by their start.
    midi.notes.iter().map(|note| note.key).collect()
}

/// The drummer's hits on the stage: `(tick, pitch)`.
fn staged(session: &mut Session, track: TrackId) -> Vec<(u64, u64)> {
    let body = json!({ "id": 7, "command": "stage_get", "args": { "trackId": track.to_string() } });
    let answer = Bridge::shipped().handle(
        body.to_string().as_bytes(),
        session,
        &Observed::default(),
        1,
    );
    let reply: Value = serde_json::to_value(answer.response)
        .unwrap_or_else(|error| panic!("a response is JSON: {error}"));
    reply["ok"]["song"]["arrangement"]["drums"]["notes"]
        .as_array()
        .unwrap_or_else(|| panic!("no drums on the stage: {reply}"))
        .iter()
        .map(|note| {
            (
                note["startTick"].as_u64().unwrap_or(u64::MAX),
                note["pitch"].as_u64().unwrap_or(u64::MAX),
            )
        })
        .collect()
}

#[test]
fn a_mapped_row_plays_its_piece_in_playback_the_export_and_the_stage() {
    let (mut session, track) = kit(true);
    assert_eq!(
        heard(session.project(), track),
        vec![42],
        "playback struck the raw 22, not the closed hat it maps to"
    );
    assert_eq!(
        exported(session.project(), track),
        vec![42, 38],
        "the export wrote the row as it came"
    );
    assert_eq!(
        staged(&mut session, track),
        vec![(0, 42), (960, 38)],
        "the drummer did not play the closed hat"
    );
}

/// ⚠ **The negative control, and the non-destructive half**: with no map the
/// part plays exactly as it came, so the pattern was never rewritten.
#[test]
fn with_no_map_the_part_plays_as_it_came() {
    let (mut session, track) = kit(false);
    assert_eq!(heard(session.project(), track), vec![22]);
    assert_eq!(exported(session.project(), track), vec![22, 38]);
    assert_eq!(staged(&mut session, track), vec![(0, 22), (960, 38)]);
}
