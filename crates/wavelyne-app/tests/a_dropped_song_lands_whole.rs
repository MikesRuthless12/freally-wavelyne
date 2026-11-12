//! ⛔⛔ **A WHOLE SONG DROPPED ON THE ARRANGEMENT LANDS WHOLE** — TASK-361C, and
//! **EACH PART KEEPS ITS SOUND** — TASK-361D's receiving half.
//!
//! ▶ Owner, 2026-10-28/29: Freally MIDI Master's Song Mode song is dragged onto
//! Wavelyne's arrangement as tracks and sections, each part on Wavelyne Modelled Synth with
//! MIDI Master's preset for it.
//!
//! ⚠ **Through the file, the way the seam does it**: a type-1 `.mid` this test
//! writes itself (never a downloaded one) goes to disk, `drop::landing_for`
//! reads it as the seam's `arrangement_drop` does, and `drop::plan_landed`
//! plans the one operation that is committed. Nothing here is handed a song
//! already in pieces.
//!
//! ⛔ **The preset carrier is MIDI Master's** (`smf_import::carrier`, answered
//! by its session on 2026-11-02, TASK-398A): an `FF 7F` at tick 0 of each part
//! tagged `7D 'F' 'M' 'M' 'P'`, version 1, and JSON naming the preset and the
//! library. These tests write it with `carrier::encode`, which is that form.

use wavelyne_app::drop::{self, DropLanded, Landing, Onto};
use wavelyne_app::session::Session;
use wavelyne_app::smf_import::{carrier, LIBRARY_TAG, SECTION_COLOR};
use wavelyne_project::project::{
    Marker, TempoCurve, TempoMark, TimeSigMark, MAX_CC_POINTS, MAX_TEMPO_MARKS,
};
use wavelyne_project::template::Template;
use wavelyne_project::track::{DeviceKind, Track, TrackKind};
use wavelyne_project::{ops, AuthorId, ClipContent, History, Project, TrackId};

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
use serde_json as _;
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

/// One track's events at ABSOLUTE ticks, written out with their deltas.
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

    fn tempo(self, tick: u64, micros: u32) -> Self {
        let b = micros.to_be_bytes();
        self.meta(tick, 0x51, &[b[1], b[2], b[3]])
    }

    fn note(self, tick: u64, length: u64, key: u8, velocity: u8) -> Self {
        self.at(tick, &[0x90, key, velocity])
            .at(tick + length, &[0x80, key, 0])
    }

    fn preset(self, preset: &str) -> Self {
        self.meta(0, 0x7F, &carrier::encode(LIBRARY_TAG, preset))
    }

    /// The chunk's bytes, ending at `end`.
    fn chunk(mut self, end: u64) -> Vec<u8> {
        // ⚠ Stable, so two events on one tick keep the order written.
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

fn smf(format: u16, division: u16, tracks: Vec<Vec<u8>>) -> Vec<u8> {
    let mut out = b"MThd".to_vec();
    out.extend(6_u32.to_be_bytes());
    out.extend(format.to_be_bytes());
    out.extend(u16::try_from(tracks.len()).unwrap_or(0).to_be_bytes());
    out.extend(division.to_be_bytes());
    for track in tracks {
        out.extend(track);
    }
    out
}

/// The file's division: half the project's, so every tick is rescaled — and
/// still lands exactly, because 480 divides 960.
const DIVISION: u16 = 480;
/// Four bars of 4/4 at the file's division.
const SONG_END: u64 = 4 * 4 * 480;

fn index_of(type_id: &str) -> usize {
    match wavelyne_dsp::secretarium::catalogue()
        .iter()
        .position(|row| row.id == type_id)
    {
        Some(index) => index,
        None => panic!("the factory has no {type_id}"),
    }
}

/// ⛔ **The fixture: Song Mode's shape.** A conductor track with a tempo ramp
/// (four consecutive tempo events), two metres and four section markers, and
/// three parts — Drums with no preset, Bass on its exact factory preset, Keys
/// on another genre and variation of the Cello (TASK-361I).
fn song_bytes() -> Vec<u8> {
    let conductor = Events::default()
        .meta(0, 0x03, b"Song")
        .tempo(0, 500_000) // 120
        .tempo(480, 480_000) // 125
        .tempo(960, 461_538) // 130
        .tempo(1_440, 444_444) // 135
        .meta(0, 0x58, &[4, 2, 24, 8]) // 4/4
        .meta(5_760, 0x58, &[3, 2, 24, 8]) // 3/4
        .meta(0, 0x06, b"INTRO")
        .meta(1_920, 0x06, b"VERSE")
        .meta(3_840, 0x06, b"HOOK")
        .meta(5_760, 0x06, b"OUTRO")
        .chunk(SONG_END);
    let drums = Events::default()
        .meta(0, 0x03, b"FMM Drums")
        .note(0, 240, 36, 110)
        .note(960, 240, 38, 100)
        .chunk(1_200);
    let bass = Events::default()
        .meta(0, 0x03, b"FMM Bass")
        .preset(&format!("{}.0.0.0.0", index_of("factory.subbass")))
        .note(0, 1_920, 36, 96)
        .note(1_920, 960, 43, 90)
        .chunk(2_880);
    let keys = Events::default()
        .meta(0, 0x03, b"FMM Chords")
        .preset(&format!("{}.3.5.0.0", index_of("factory.cello")))
        .at(0, &[0xB0, 1, 0])
        .note(0, 1_920, 60, 80)
        .note(0, 1_920, 64, 80)
        .note(0, 1_920, 67, 80)
        .at(960, &[0xB0, 1, 64])
        .at(1_920, &[0xB0, 1, 127])
        .chunk(1_920);
    smf(1, DIVISION, vec![conductor, drums, bass, keys])
}

/// Writes `bytes` to a scratch `.mid` and reads it the way the seam does.
///
/// ⚠ **A folder per call**, not per name: the tests run in parallel and ten of
/// them land `Song`, so one test's cleanup deleted another's file before it
/// was read — four of them failed together on 2026-10-30.
fn landing(name: &str, bytes: &[u8]) -> Landing {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "wavelyne-dropped-song-{name}-{}-{call}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(format!("{name}.mid"));
    if let Err(error) = std::fs::write(&path, bytes) {
        panic!("the fixture did not write: {error}");
    }
    let read = drop::landing_for(&path);
    let _ = std::fs::remove_dir_all(&dir);
    match read {
        Ok(landing) => landing,
        Err(error) => panic!("⛔ the dropped song did not read: {error}"),
    }
}

fn a_project() -> Project {
    Project::new(AuthorId::nil(), "Drop", 0)
}

fn planned(project: &Project, landing: Landing, onto: Onto, at: u64) -> drop::Planned {
    match drop::plan_landed(project, &[landing], onto, at) {
        Ok(planned) => planned,
        Err(refusal) => panic!("⛔ the drop was refused: {}", refusal.message()),
    }
}

fn commit(
    project: &mut Project,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
) {
    match project.commit(gesture, 1) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("⛔ the drop changed nothing"),
        Err(error) => panic!("⛔ the drop did not commit: {error}"),
    }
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

/// One note as `(start, length, pitch, velocity)`.
type NoteAt = (u64, u64, u8, u8);

/// The one clip on a track: where it starts, how long, and its notes in tick
/// order.
fn clip_on(project: &Project, track: TrackId) -> (u64, u64, Vec<NoteAt>) {
    let clips = project.clips_on(track);
    assert_eq!(clips.len(), 1, "⛔ a part is not one clip");
    let clip = clips[0];
    let ClipContent::Midi { source_id, .. } = clip.content else {
        panic!("⛔ a part's clip is not MIDI");
    };
    let Some(source) = project.midi_source(source_id) else {
        panic!("⛔ a part's clip names no pattern");
    };
    let notes = source
        .notes_in_time_order()
        .into_iter()
        .map(|note| {
            (
                note.start_tick,
                note.length_ticks,
                note.pitch,
                note.velocity,
            )
        })
        .collect();
    (clip.start_tick, clip.length_ticks, notes)
}

/// The instrument on a track, by its stock id.
fn instrument_on(track: &Track) -> Option<String> {
    track
        .chain
        .devices
        .iter()
        .find_map(|device| match &device.kind {
            DeviceKind::Stock { type_id } => Some(type_id.clone()),
            _ => None,
        })
}

fn instant(tick: u64, bpm: f64) -> TempoMark {
    TempoMark {
        tick,
        bpm,
        curve: TempoCurve::Instant,
    }
}

fn metre(tick: u64, numerator: u8, denominator: u8) -> TimeSigMark {
    TimeSigMark {
        tick,
        numerator,
        denominator,
    }
}

fn section(tick: u64, name: &str) -> Marker {
    Marker {
        tick,
        name: name.to_owned(),
        color: SECTION_COLOR,
        action: wavelyne_project::project::MarkerAction::None,
    }
}

// ── TASK-361C ───────────────────────────────────────────────────────────────

#[test]
fn a_type_one_song_lands_as_a_track_per_part_with_its_tempo_ramp_and_sections_to_the_tick() {
    let mut project = a_project();
    let before = project.track_count();
    let planned = planned(&project, landing("Song", &song_bytes()), Onto::NewTrack, 0);
    commit(&mut project, planned.gesture);

    // ⛔ A track per part, named by its own Track Name, in file order.
    assert_eq!(project.track_count(), before + 3, "⛔ not a track per part");
    let names: Vec<&str> = project
        .tracks()
        .into_iter()
        .skip(before)
        .map(|track| track.name.as_str())
        .collect();
    assert_eq!(names, vec!["FMM Drums", "FMM Bass", "FMM Chords"]);

    // ⛔ Every note on its tick — the file's 480 is the project's 960, so
    // every tick doubles and none rounds.
    let song_length = SONG_END * 2;
    let drums = clip_on(&project, named(&project, "FMM Drums").id);
    assert_eq!(
        drums,
        (
            0,
            song_length,
            vec![(0, 480, 36, 110), (1_920, 480, 38, 100)]
        )
    );
    let bass = clip_on(&project, named(&project, "FMM Bass").id);
    assert_eq!(
        bass,
        (
            0,
            song_length,
            vec![(0, 3_840, 36, 96), (3_840, 1_920, 43, 90)]
        )
    );
    let chords = clip_on(&project, named(&project, "FMM Chords").id);
    assert_eq!(chords.2.len(), 3, "⛔ the chord lost a note");
    assert!(chords.2.iter().all(|note| note.0 == 0 && note.1 == 3_840));

    // ⛔⛔ **The tempo ramp, every step on its tick.** MIDI writes a ramp as
    // consecutive tempo events, and each one is a mark where the file put it.
    assert_eq!(
        project.tempo_map(),
        &[
            instant(0, 120.0),
            instant(960, 125.0),
            instant(1_920, 130.0),
            instant(2_880, 135.0),
        ],
        "⛔ the tempo ramp did not land as the file wrote it"
    );
    assert_eq!(
        project.time_sig_map(),
        &[metre(0, 4, 4), metre(11_520, 3, 4)]
    );

    // ⛔ Four sections, four markers, each on its downbeat.
    assert_eq!(
        project.markers(),
        &[
            section(0, "INTRO"),
            section(3_840, "VERSE"),
            section(7_680, "HOOK"),
            section(11_520, "OUTRO"),
        ]
    );

    assert_eq!(planned.landed.tracks, 3);
    assert_eq!(planned.landed.sections, 4);
}

#[test]
fn the_controllers_come_with_their_part() {
    let mut project = a_project();
    let planned = planned(&project, landing("Song", &song_bytes()), Onto::NewTrack, 0);
    commit(&mut project, planned.gesture);

    let chords = named(&project, "FMM Chords").id;
    let clips = project.clips_on(chords);
    let ClipContent::Midi { source_id, .. } = clips[0].content else {
        panic!("not MIDI");
    };
    let Some(source) = project.midi_source(source_id) else {
        panic!("no pattern");
    };
    let lane: Vec<(u8, Vec<(u64, u8)>)> = source
        .cc_lanes
        .iter()
        .map(|lane| {
            (
                lane.controller,
                lane.points
                    .iter()
                    .map(|point| (point.tick, point.value))
                    .collect(),
            )
        })
        .collect();
    assert_eq!(lane, vec![(1, vec![(0, 0), (1_920, 64), (3_840, 127)])]);
}

#[test]
fn one_song_is_one_operation_and_undo_puts_the_project_back_exactly() {
    let mut project = a_project();
    let author = project.author();
    let ops_before = project.log().len();
    let tracks: Vec<Track> = project.tracks().into_iter().cloned().collect();
    let tempo = project.tempo_map().to_vec();
    let metres = project.time_sig_map().to_vec();
    let markers = project.markers().to_vec();
    let clips = project.clip_count();
    let sources = project.midi_sources().count();

    let planned = planned(&project, landing("Song", &song_bytes()), Onto::NewTrack, 0);
    commit(&mut project, planned.gesture);
    assert_eq!(
        project.log().len(),
        ops_before + 1,
        "⛔ one song was more than one undo step"
    );

    let mut history = History::from_log(project.log().operations());
    if !matches!(history.undo(&mut project, author, 2), Ok(Some(_))) {
        panic!("⛔ the song drop could not be undone");
    }

    let after: Vec<Track> = project.tracks().into_iter().cloned().collect();
    assert_eq!(after, tracks, "⛔ undo left a track behind");
    assert_eq!(project.tempo_map(), tempo.as_slice());
    assert_eq!(project.time_sig_map(), metres.as_slice());
    assert_eq!(project.markers(), markers.as_slice());
    assert_eq!(project.clip_count(), clips);
    assert_eq!(project.midi_sources().count(), sources);
}

#[test]
fn a_song_landing_later_keeps_the_projects_own_tempo_either_side_of_it() {
    // ⚠ A project at 100 BPM that slows to 90 at bar 17. The song lands at
    // bar 3: before it, the project's 100; over it, the song's ramp; after it,
    // the project's own map again, so bar 17 still slows where it did.
    let mut project = a_project();
    commit(
        &mut project,
        ops::set_tempo_map(vec![instant(0, 100.0), instant(61_440, 90.0)]),
    );
    let at = 7_680;
    let planned = planned(&project, landing("Song", &song_bytes()), Onto::NewTrack, at);
    commit(&mut project, planned.gesture);

    let end = at + SONG_END * 2;
    assert_eq!(
        project.tempo_map(),
        &[
            instant(0, 100.0),
            instant(at, 120.0),
            instant(at + 960, 125.0),
            instant(at + 1_920, 130.0),
            instant(at + 2_880, 135.0),
            instant(end, 100.0),
            instant(61_440, 90.0),
        ],
        "⛔ the song's tempo spilled past it, or the project's was lost"
    );
    let bass = clip_on(&project, named(&project, "FMM Bass").id);
    assert_eq!(bass.0, at, "⛔ the song did not land where it was dropped");
    assert_eq!(project.markers()[0], section(at, "INTRO"));
}

#[test]
fn a_type_zero_file_still_lands_as_one_clip() {
    let one = Events::default()
        .tempo(0, 500_000)
        .note(0, 480, 60, 100)
        .note(480, 480, 62, 100)
        .chunk(960);
    let mut project = a_project();
    let tempo = project.tempo_map().to_vec();
    let before = project.track_count();
    let planned = planned(
        &project,
        landing("Riff", &smf(0, DIVISION, vec![one])),
        Onto::NewTrack,
        0,
    );
    commit(&mut project, planned.gesture);

    assert_eq!(project.track_count(), before + 1);
    let riff = named(&project, "Riff");
    assert_eq!(project.clips_on(riff.id).len(), 1);
    assert_eq!(
        project.tempo_map(),
        tempo.as_slice(),
        "⛔ a clip moved the tempo"
    );
    assert_eq!(
        instrument_on(riff),
        None,
        "⛔ a clip with no preset was given one"
    );
    assert_eq!(
        planned.landed,
        DropLanded {
            tracks: 1,
            ..DropLanded::default()
        }
    );
}

#[test]
fn a_type_one_file_with_one_part_still_lands_as_one_clip() {
    // ⚠ A conductor and one part — what most DAWs write for a single clip.
    let conductor = Events::default().tempo(0, 400_000).chunk(960);
    let part = Events::default()
        .meta(0, 0x03, b"Lead")
        .note(0, 960, 72, 100)
        .chunk(960);
    let mut project = a_project();
    let tempo = project.tempo_map().to_vec();
    let before = project.track_count();
    let bytes = smf(1, DIVISION, vec![conductor, part]);
    let planned = planned(&project, landing("Hook", &bytes), Onto::NewTrack, 0);
    commit(&mut project, planned.gesture);

    assert_eq!(
        project.track_count(),
        before + 1,
        "⛔ one part became more than a clip"
    );
    assert_eq!(project.clips_on(named(&project, "Hook").id).len(), 1);
    assert_eq!(project.tempo_map(), tempo.as_slice());
}

#[test]
fn a_song_dropped_on_a_midi_track_is_one_clip_there() {
    // ⚠ Empty ground is the one place a drop adds tracks. Aimed at a lane, the
    // song is that lane's — every part merged, as before.
    let mut project = a_project();
    let track = Track::new(TrackKind::Midi, "Mine");
    let lane = track.id;
    commit(&mut project, ops::add_track(track));
    let before = project.track_count();
    let tempo = project.tempo_map().to_vec();

    let planned = planned(
        &project,
        landing("Song", &song_bytes()),
        Onto::Track(lane),
        0,
    );
    commit(&mut project, planned.gesture);

    assert_eq!(
        project.track_count(),
        before,
        "⛔ a drop on a lane made tracks"
    );
    let (_, _, notes) = clip_on(&project, lane);
    assert_eq!(notes.len(), 7, "⛔ the parts were not merged into the clip");
    assert_eq!(project.tempo_map(), tempo.as_slice());
    assert_eq!(
        instrument_on(named(&project, "Mine")),
        None,
        "⛔ the lane's sound was replaced"
    );
}

// ── TASK-361D / TASK-398A, the receiving half (MIDI Master's carrier) ──────────

#[test]
fn a_part_carrying_its_preset_lands_on_modelled_synth_with_that_preset() {
    let mut project = a_project();
    let planned = planned(&project, landing("Song", &song_bytes()), Onto::NewTrack, 0);
    commit(&mut project, planned.gesture);

    assert_eq!(
        instrument_on(named(&project, "FMM Bass")).as_deref(),
        Some("factory.subbass"),
        "⛔ the Bass did not land on its preset"
    );
    assert!(!planned
        .landed
        .default_sound
        .contains(&"FMM Bass".to_owned()));
    assert!(!planned
        .landed
        .signature_sound
        .contains(&"FMM Bass".to_owned()));
}

#[test]
fn a_part_with_no_preset_lands_on_the_default_sound_and_is_named() {
    let mut project = a_project();
    let planned = planned(&project, landing("Song", &song_bytes()), Onto::NewTrack, 0);
    commit(&mut project, planned.gesture);

    assert_eq!(
        instrument_on(named(&project, "FMM Drums")).as_deref(),
        Some(wavelyne_app::preview::MIDI_DEFAULT_INSTRUMENT)
    );
    assert_eq!(planned.landed.default_sound, vec!["FMM Drums".to_owned()]);
}

#[test]
fn a_variation_lands_on_that_exact_preset_and_is_not_named() {
    // ⛔ TASK-361I: every factory preset, not only each instrument's
    // signature. Genre 3, variation 5 of the Cello is a device of its own —
    // `factory.cello@3.5.0.0` — and nothing about it is a fallback to say.
    let mut project = a_project();
    let planned = planned(&project, landing("Song", &song_bytes()), Onto::NewTrack, 0);
    commit(&mut project, planned.gesture);

    assert_eq!(
        instrument_on(named(&project, "FMM Chords")).as_deref(),
        Some("factory.cello@3.5.0.0"),
        "⛔ the variation did not land on its own preset"
    );
    assert!(
        planned.landed.signature_sound.is_empty(),
        "⛔ a part on its exact preset was named: {:?}",
        planned.landed.signature_sound
    );
}

#[test]
fn a_part_naming_a_preset_wavelyne_does_not_have_falls_back_and_is_named() {
    let conductor = Events::default().tempo(0, 500_000).chunk(1_920);
    let known = Events::default()
        .meta(0, 0x03, b"Known")
        .preset("factory.cello")
        .note(0, 480, 48, 100)
        .chunk(1_920);
    let unknown = Events::default()
        .meta(0, 0x03, b"Unknown")
        .preset("999999.0.0.0.0")
        .note(0, 480, 60, 100)
        .chunk(1_920);
    let bytes = smf(1, DIVISION, vec![conductor, known, unknown]);
    let mut project = a_project();
    let planned = planned(&project, landing("Two", &bytes), Onto::NewTrack, 0);
    commit(&mut project, planned.gesture);

    assert_eq!(
        instrument_on(named(&project, "Unknown")).as_deref(),
        Some(wavelyne_app::preview::MIDI_DEFAULT_INSTRUMENT),
        "⛔ a preset Wavelyne does not have failed the part rather than falling back"
    );
    assert_eq!(planned.landed.default_sound, vec!["Unknown".to_owned()]);
    assert_eq!(
        instrument_on(named(&project, "Known")).as_deref(),
        Some("factory.cello")
    );
}

#[test]
fn a_single_part_carrying_its_preset_takes_it_onto_the_track_it_makes() {
    let one = Events::default()
        .preset("factory.cello")
        .note(0, 480, 48, 100)
        .chunk(480);
    let mut project = a_project();
    let planned = planned(
        &project,
        landing("Line", &smf(0, DIVISION, vec![one])),
        Onto::NewTrack,
        0,
    );
    commit(&mut project, planned.gesture);
    assert_eq!(
        instrument_on(named(&project, "Line")).as_deref(),
        Some("factory.cello")
    );
}

#[test]
fn a_song_of_more_parts_than_a_drop_lands_is_refused_by_name() {
    // ⛔ **A bound against a hostile file, not a product limit.** Every part
    // is a track with an instrument built for it, and a `.mid` claiming ten
    // thousand parts is ten thousand of those before anything plays. ⚠ The
    // same number as the files one drop may carry — a song lands no more
    // tracks than a drag of loops could.
    let parts = wavelyne_app::smf_import::MAX_TRACKS_PER_DROP + 1;
    let mut tracks = vec![Events::default().tempo(0, 500_000).chunk(480)];
    for part in 0..parts {
        let key = u8::try_from(part % 100).unwrap_or(0) + 20;
        tracks.push(Events::default().note(0, 480, key, 100).chunk(480));
    }
    let crowd = landing("Crowd", &smf(1, DIVISION, tracks));
    let project = a_project();

    match drop::plan_landed(&project, std::slice::from_ref(&crowd), Onto::NewTrack, 0) {
        Ok(_) => panic!("⛔ a song of {parts} parts was taken"),
        Err(refusal) => assert!(
            refusal.message().contains(&parts.to_string()),
            "the refusal does not say how many tracks: {}",
            refusal.message()
        ),
    }

    // ⚠ Aimed at a lane it is one clip there — nothing is built per part, so
    // nothing is refused.
    let mut project = project;
    let track = Track::new(TrackKind::Midi, "Mine");
    let lane = track.id;
    commit(&mut project, ops::add_track(track));
    assert!(
        drop::plan_landed(&project, &[crowd], Onto::Track(lane), 0).is_ok(),
        "⛔ a file a lane can hold as one clip was refused"
    );
}

// ── Closeout 369.2: what a hostile or an unusual song does to a drop ────────

/// Two short parts, named, for a song whose conductor is the question.
fn two_parts() -> Vec<Vec<u8>> {
    vec![
        Events::default()
            .meta(0, 0x03, b"One")
            .note(0, 480, 60, 100)
            .chunk(480),
        Events::default()
            .meta(0, 0x03, b"Two")
            .note(0, 480, 64, 100)
            .chunk(480),
    ]
}

/// The refusal a drop of `landing` on empty ground answers — or a panic naming
/// what it landed instead.
fn refused(project: &Project, landing: Landing, what: &str) -> String {
    match drop::plan_landed(project, &[landing], Onto::NewTrack, 0) {
        Ok(planned) => panic!(
            "⛔ {what} was taken: {} tracks, {} sections",
            planned.landed.tracks, planned.landed.sections
        ),
        Err(refusal) => refusal.message(),
    }
}

/// ⛔⛔ **A1-1 — A SONG OF A HUNDRED THOUSAND SECTIONS IS REFUSED BY NAME.**
/// Every `FF 06` became a project marker: a million of them were a million
/// markers in every seam state, and the next drop's merge was markers times
/// sections under the session's lock.
#[test]
fn a_song_of_more_sections_than_a_drop_places_is_refused_by_name() {
    let mut conductor = Events::default().tempo(0, 500_000);
    for n in 0..100_000_u64 {
        conductor = conductor.meta(n * 4, 0x06, b"S");
    }
    let mut tracks = vec![conductor.chunk(400_000)];
    tracks.extend(two_parts());
    let bytes = smf(1, DIVISION, tracks);
    let message = refused(
        &a_project(),
        landing("Sections", &bytes),
        "a song of 100000 sections",
    );
    assert!(
        message.contains("100000"),
        "the refusal does not say how many sections: {message}"
    );
}

/// ⛔⛔ **A1-2 — A DROPPED `.mid` PAST THE INTAKE'S CAP IS REFUSED BEFORE IT
/// IS READ.** It was read whole, with no cap at all.
#[test]
fn a_dropped_mid_bigger_than_the_cap_is_refused_by_name() {
    let cap = usize::try_from(wavelyne_app::intake::MAX_MIDI_BYTES).unwrap_or(usize::MAX);
    // ⚠ A real song, padded with a chunk no reader knows, to one byte past.
    let mut bytes = song_bytes();
    let pad = cap + 1 - bytes.len() - 8;
    bytes.extend(b"XPAD");
    bytes.extend(u32::try_from(pad).unwrap_or(u32::MAX).to_be_bytes());
    bytes.extend(vec![0_u8; pad]);
    assert_eq!(bytes.len(), cap + 1);

    let dir = std::env::temp_dir().join(format!("wavelyne-dropped-big-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("Big.mid");
    if let Err(error) = std::fs::write(&path, &bytes) {
        panic!("the fixture did not write: {error}");
    }
    let read = drop::landing_for(&path);
    let _ = std::fs::remove_dir_all(&dir);
    match read {
        Ok(_) => panic!("⛔ a .mid of {} bytes was read", cap + 1),
        Err(message) => assert!(
            message.contains("Big.mid") && message.contains("4 MB"),
            "the refusal does not name the file and the cap: {message}"
        ),
    }
}

/// ⛔⛔ **A1-3 — A SLOW SONG IS MEASURED AGAINST THE TEMPO IT BRINGS.** A song
/// at 5 BPM ending at tick 13,000,000 fitted the two hours of the 120 BPM map
/// it replaced, landed, and then every marker edit after it was refused: at 5
/// BPM those ticks are forty-five hours.
#[test]
fn a_slow_song_past_two_hours_is_refused_and_the_project_stays_editable() {
    // ⚠ 960 to a quarter, so the file's ticks are the project's.
    let conductor = Events::default()
        .tempo(0, 12_000_000) // 5 BPM
        .meta(0, 0x06, b"INTRO")
        .meta(1_920_000, 0x06, b"OUTRO")
        .chunk(13_000_000);
    let mut tracks = vec![conductor];
    tracks.extend(two_parts());
    let bytes = smf(1, 960, tracks);
    let mut project = a_project();
    let planned = drop::plan_landed(&project, &[landing("Slow", &bytes)], Onto::NewTrack, 0);
    let was_refused = planned.is_err();
    if let Ok(planned) = planned {
        commit(&mut project, planned.gesture);
    }

    // ⛔ Whatever the drop did, the producer can still place a marker.
    let mut markers = project.markers().to_vec();
    markers.push(Marker {
        tick: 960,
        name: "Mine".to_owned(),
        color: SECTION_COLOR,
        action: wavelyne_project::project::MarkerAction::None,
    });
    if let Err(error) = project.commit(ops::set_markers(markers), 2) {
        panic!("⛔ after the drop, a marker can no longer be placed: {error}");
    }
    assert!(was_refused, "⛔ a song running past two hours landed");
}

/// ⛔⛔ **A1-4 — A SONG DROPPED MID-BAR STARTS ON THE NEXT BAR LINE.** The page
/// starts a metre mark that falls mid-bar from the next bar line, so a song
/// landed on beat three put every section half a bar off the ruler's bars.
#[test]
fn a_song_dropped_mid_bar_starts_on_the_next_bar_line() {
    let mut project = a_project();
    let planned = planned(
        &project,
        landing("Song", &song_bytes()),
        Onto::NewTrack,
        1_920,
    );
    commit(&mut project, planned.gesture);
    let bar = 3_840;
    assert_eq!(
        project.markers().first(),
        Some(&section(bar, "INTRO")),
        "⛔ the song's first section is not on a bar line"
    );
    assert_eq!(clip_on(&project, named(&project, "FMM Bass").id).0, bar);
    // ⚠ The song opens in the project's own 4/4, so no mark repeats it; and
    // none falls where it was let go, mid-bar.
    assert!(
        !project.time_sig_map().iter().any(|mark| mark.tick == 1_920),
        "⛔ a metre mark fell mid-bar: {:?}",
        project.time_sig_map()
    );
    assert_eq!(
        project.time_sig_map().first(),
        Some(&metre(0, 4, 4)),
        "⛔ the song's first bar is not in its own metre"
    );
}

/// Two short parts under a conductor carrying `metre`, and no sections.
fn a_loop_in(metre: [u8; 4]) -> Vec<u8> {
    let conductor = Events::default()
        .tempo(0, 500_000)
        .meta(0, 0x58, &metre)
        .chunk(1_920);
    let mut tracks = vec![conductor];
    tracks.extend(two_parts());
    smf(1, DIVISION, tracks)
}

/// ⛔⛔ **A1-4, THE FOLLOW-UP — A LOOP OF TWO PARTS LANDS WHERE IT WAS LET
/// GO.** Every multi-part file is a song, and every song moved to the next
/// bar line: a one-bar chords-and-bass loop let go of on beat three landed a
/// beat and a half later than its ghost was drawn — and wrote a 4/4 mark that
/// only repeated the project's.
#[test]
fn a_loop_of_two_parts_with_no_sections_lands_where_it_was_let_go() {
    let mut project = a_project();
    let metres = project.time_sig_map().to_vec();
    let planned = planned(
        &project,
        landing("Loop", &a_loop_in([4, 2, 24, 8])),
        Onto::NewTrack,
        1_920,
    );
    commit(&mut project, planned.gesture);
    assert_eq!(
        clip_on(&project, named(&project, "One").id).0,
        1_920,
        "⛔ a loop with no sections was moved off where it was let go"
    );
    assert_eq!(
        project.time_sig_map(),
        metres.as_slice(),
        "⛔ the loop wrote a metre mark that only repeats the project's"
    );
}

/// ⛔ **A1-4, the follow-up — a song in another metre still moves to the bar
/// line**, sections or none: a metre change has to start on one.
#[test]
fn a_song_in_another_metre_dropped_mid_bar_moves_to_the_bar_line() {
    let mut project = a_project();
    let planned = planned(
        &project,
        landing("Waltz", &a_loop_in([3, 2, 24, 8])),
        Onto::NewTrack,
        1_920,
    );
    commit(&mut project, planned.gesture);
    let bar = 3_840;
    assert_eq!(
        clip_on(&project, named(&project, "One").id).0,
        bar,
        "⛔ a song in 3/4 started mid-bar in 4/4"
    );
    assert!(
        project.time_sig_map().contains(&metre(bar, 3, 4)),
        "⛔ the song's 3/4 does not start on its bar line: {:?}",
        project.time_sig_map()
    );
    assert!(
        !project.time_sig_map().iter().any(|mark| mark.tick == 1_920),
        "⛔ a metre mark fell mid-bar: {:?}",
        project.time_sig_map()
    );
}

/// ⛔⛔ **A1-5 — ONE DENSE CONTROLLER LANE NO LONGER REFUSES THE WHOLE SONG.**
/// Seventeen thousand mod-wheel moves were one lane past what a lane holds,
/// and the all-or-nothing commit refused every part with it.
#[test]
fn a_dense_controller_lane_is_thinned_and_the_song_lands() {
    let conductor = Events::default().tempo(0, 500_000).chunk(68_000);
    let mut wheel = Events::default()
        .meta(0, 0x03, b"Wheel")
        .note(0, 480, 60, 100);
    for n in 0..17_000_u64 {
        wheel = wheel.at(n * 4, &[0xB0, 1, if n % 2 == 0 { 0 } else { 127 }]);
    }
    let other = Events::default()
        .meta(0, 0x03, b"Other")
        .note(0, 480, 64, 100)
        .chunk(480);
    let bytes = smf(1, DIVISION, vec![conductor, wheel.chunk(68_000), other]);
    let mut project = a_project();
    let planned = planned(&project, landing("Dense", &bytes), Onto::NewTrack, 0);
    commit(&mut project, planned.gesture);

    let clips = project.clips_on(named(&project, "Wheel").id);
    let ClipContent::Midi { source_id, .. } = clips[0].content else {
        panic!("not MIDI");
    };
    let Some(source) = project.midi_source(source_id) else {
        panic!("no pattern");
    };
    let Some(lane) = source.cc_lanes.iter().find(|lane| lane.controller == 1) else {
        panic!("⛔ the mod wheel did not come with its part");
    };
    assert!(lane.points.len() <= MAX_CC_POINTS);
    // ⚠ Its shape kept: where it starts and ends, and both its extremes.
    let ends = (lane.points.first(), lane.points.last());
    let (Some(first), Some(last)) = ends else {
        panic!("an empty lane");
    };
    assert_eq!((first.tick, first.value), (0, 0));
    assert_eq!((last.tick, last.value), (16_999 * 4 * 2, 127));
    assert!(lane.points.iter().any(|point| point.value == 127));
    assert!(lane
        .points
        .windows(2)
        .all(|pair| pair[0].tick <= pair[1].tick));
}

/// ⛔ **A1-5 — a song of more tempo changes than a map holds is refused by
/// name**, rather than planned and then refused by the model in its own words.
#[test]
fn a_song_of_more_tempo_changes_than_a_map_holds_is_refused_by_name() {
    let changes = MAX_TEMPO_MARKS + 1;
    let mut conductor = Events::default();
    for n in 0..changes as u64 {
        conductor = conductor.tempo(n * 4, if n % 2 == 0 { 500_000 } else { 480_000 });
    }
    let mut tracks = vec![conductor.chunk(changes as u64 * 4)];
    tracks.extend(two_parts());
    let bytes = smf(1, DIVISION, tracks);
    let message = refused(
        &a_project(),
        landing("Tempi", &bytes),
        "a song of too many tempo changes",
    );
    assert!(
        message.contains(&changes.to_string()),
        "the refusal does not say how many tempo changes: {message}"
    );
}

/// ⛔⛔ **A1-8 — A DROP IS PLANNED AND COMMITTED OVER ONE PROJECT.** The seam
/// planned under one lock and committed under another, and the plan's tempo
/// map, metres and markers were the OLD project's: an Open or a peer's edit in
/// between was overwritten by them.
#[test]
fn a_drop_planned_over_one_project_never_lands_in_another() {
    let mut session = Session::new(AuthorId::new(), &Template::factory(), 0, None);
    let song = landing("Song", &song_bytes());

    // File ▸ New between the plan and the commit.
    let planned = match drop::plan_in(&session, std::slice::from_ref(&song), Onto::NewTrack, 0) {
        Ok(planned) => planned,
        Err(refusal) => panic!("the drop was refused: {}", refusal.message()),
    };
    session.start_over(&Template::factory(), 2);
    let tracks = session.project().track_count();
    let tempo = session.project().tempo_map().to_vec();
    if drop::commit_in(&mut session, planned, 3).is_ok() {
        panic!("⛔ a drop planned over one project landed in the one that replaced it");
    }
    assert_eq!(session.project().track_count(), tracks);
    assert_eq!(session.project().tempo_map(), tempo.as_slice());

    // A peer's tempo change between the two.
    let planned = match drop::plan_in(&session, std::slice::from_ref(&song), Onto::NewTrack, 0) {
        Ok(planned) => planned,
        Err(refusal) => panic!("the drop was refused: {}", refusal.message()),
    };
    if !matches!(
        session.commit(ops::set_tempo_map(vec![instant(0, 90.0)]), 4),
        Ok(Some(_))
    ) {
        panic!("the peer's edit did not commit");
    }
    if drop::commit_in(&mut session, planned, 5).is_ok() {
        panic!("⛔ a drop overwrote the tempo map a peer had just set");
    }
    assert_eq!(session.project().tempo_map(), &[instant(0, 90.0)]);

    // ⚠ And with nothing between, it lands.
    let planned = match drop::plan_in(&session, &[song], Onto::NewTrack, 0) {
        Ok(planned) => planned,
        Err(refusal) => panic!("the drop was refused: {}", refusal.message()),
    };
    match drop::commit_in(&mut session, planned, 6) {
        Ok(landed) => assert_eq!(landed.tracks, 3),
        Err(error) => panic!("⛔ a drop with nothing between its plan and its commit: {error}"),
    }
}
