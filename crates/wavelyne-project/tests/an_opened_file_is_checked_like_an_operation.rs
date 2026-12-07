//! ⛔⛔ **A FILE AND A PEER'S SNAPSHOT ARE CHECKED LIKE AN OPERATION IS** —
//! CRPA14 and IPA5, RC review of 2026-09-24.
//!
//! ▶ `Project::apply` refuses a fader at +1000 dB, an automation point at 1000,
//! a `NaN` anywhere a number reaches the audio thread. ⚠ **Three doors skipped
//! all of it:**
//!
//! 1. ⛔ **An opened `.wavelyne`** — `manifest::parse` deserialised the project
//!    and handed it straight to the session. Nothing in `Staged::check` ran.
//! 2. ⛔ **A peer's snapshot** — the same reader, so the same hole, and the
//!    bytes are a stranger's.
//! 3. ⛔ **A whole-`Track` write** — the arm checked the name, the gain, the pan,
//!    the chain's shape and the drum lanes, and **nothing inside the track's
//!    automation, comp, sends or device controls**. `check_automation` and
//!    `check_comp` existed and were reachable only through their own targets.
//!
//! ▶ A lane value of 1000 is +60 dB on the audio thread; a send at 1000 dB is
//! an infinity downstream of the mixer. ⚠ And IPA5: the tempo map had no bound
//! and no order, so a hostile map was an O(n) walk per block on the audio thread
//! and a binary search answering wrongly.
//!
//! # ⛔ The rule, stated once
//!
//! - **Refused** — anything structural: a count past its bound, an entity filed
//!   under an id it does not carry, a reference to something that is not there,
//!   a device chain that is not `Note* Instrument? Audio*`, overlapping comp
//!   regions. There is no repair for these that does not guess.
//! - **Clamped, with a warning** — a number outside its documented range, or not
//!   a number at all, where the field has one obvious safe value: a fader, a
//!   pan, a send, an automation or envelope point, a tempo. Refusing those would
//!   lose a producer's whole project over one value an older build let through.
//! - **Sorted, with a warning** — a list whose only defect is its order: a tempo
//!   map, a metre map, a lane's points. Two marks on one tick keep the later one.

use wavelyne_project::automation::{AutomationLane, AutomationPoint, AutomationTarget};
use wavelyne_project::file;
use wavelyne_project::op::{Edit, OpKind, MAX_GAIN_DB};
use wavelyne_project::project::{Project, TempoCurve, TempoMark};
use wavelyne_project::takes::CompRegion;
use wavelyne_project::track::{Send, Track};
use wavelyne_project::{ops, AuthorId, TrackId, TrackKind};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

fn commit(project: &mut Project, gesture: (OpKind, Vec<Edit>)) {
    match project.commit(gesture, 1) {
        Ok(Some(_)) => {}
        other => panic!("the fixture gesture did not land: {other:?}"),
    }
}

fn a_session() -> (Project, TrackId) {
    let mut project = Project::new(AuthorId::new(), "Checked", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let id = track.id;
    commit(&mut project, ops::add_track(track));
    (project, id)
}

fn lane(value: f32) -> AutomationLane {
    AutomationLane {
        target: AutomationTarget::Volume,
        points: vec![
            AutomationPoint {
                tick: 0,
                value: 0.5,
                curve: 0.0,
            },
            AutomationPoint {
                tick: 3840,
                value,
                curve: 0.0,
            },
        ],
        stamps: Vec::new(),
    }
}

// ── The whole-track arm ─────────────────────────────────────────────────────

/// ⛔⛔ **A LANE AT 1000 IS +60 dB ON THE AUDIO THREAD.**
#[test]
fn a_whole_track_carrying_a_lane_value_of_a_thousand_is_refused() {
    let (mut project, id) = a_session();
    let mut track = project
        .track(id)
        .cloned()
        .unwrap_or_else(|| panic!("track"));
    track.automation = vec![lane(1000.0)];

    let result = project.commit(ops::replace_track(track), 2);
    assert!(
        result.is_err(),
        "⛔⛔ a whole-track write smuggled an automation point of 1000 past \
         `check_automation`: {result:?}"
    );
    assert!(
        project
            .track(id)
            .is_some_and(|track| track.automation.is_empty()),
        "and nothing was written"
    );
}

/// ⛔ **A send at 1000 dB is an infinity downstream.**
#[test]
fn a_whole_track_carrying_a_send_at_a_thousand_db_is_refused() {
    let (mut project, id) = a_session();
    let mut track = project
        .track(id)
        .cloned()
        .unwrap_or_else(|| panic!("track"));
    track.sends = vec![Send {
        to_track: TrackId::new(),
        gain_db: 1000.0,
        pre_fader: false,
    }];
    assert!(
        project.commit(ops::replace_track(track), 2).is_err(),
        "⛔ a send gain of 1000 dB passed the whole-track arm"
    );
}

/// ⛔ **A `NaN` control reaches the DSP as a coefficient.**
#[test]
fn a_whole_track_carrying_a_nan_device_control_is_refused() {
    let (mut project, id) = a_session();
    let mut track = project
        .track(id)
        .cloned()
        .unwrap_or_else(|| panic!("track"));
    track.chain.devices = vec![wavelyne_project::track::Device {
        id: wavelyne_project::id::DeviceId::new(),
        kind: wavelyne_project::track::DeviceKind::Stock {
            type_id: "gain".to_owned(),
        },
        domain: wavelyne_project::track::Domain::Audio,
        enabled: true,
        state: Vec::new(),
        params: vec![0.5, f64::NAN],
        samples: Vec::new(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    }];
    assert!(
        project.commit(ops::replace_track(track), 2).is_err(),
        "⛔ a NaN device control passed the whole-track arm"
    );
}

/// ⛔ **An overlapping comp is two answers to what is heard.**
#[test]
fn a_whole_track_carrying_an_overlapping_comp_is_refused() {
    let (mut project, id) = a_session();
    let mut track = project
        .track(id)
        .cloned()
        .unwrap_or_else(|| panic!("track"));
    track.comp = vec![
        CompRegion {
            from_tick: 0,
            to_tick: 3840,
            lane: 0,
        },
        CompRegion {
            from_tick: 1920,
            to_tick: 7680,
            lane: 1,
        },
    ];
    assert!(
        project.commit(ops::replace_track(track), 2).is_err(),
        "⛔ an overlapping comp passed the whole-track arm"
    );
}

/// ⛔ **A classic's title is a name, and a name has a length** — FR-118's
/// mark (`Track::classic`, TASK-408), the 425.2 review (F1R3). ▶ Every other
/// string a track carries is held to `MAX_NAME_LEN`; the mark is written by
/// a whole-track write — a peer's, or a file's — and nothing bounded it, so a
/// stranger's bytes could pin megabytes on a track that every refusal to drag
/// it then repeats.
#[test]
fn a_whole_track_carrying_a_classic_title_past_a_names_length_is_refused() {
    let (mut project, id) = a_session();
    let mut track = project
        .track(id)
        .cloned()
        .unwrap_or_else(|| panic!("track"));
    track.classic = Some("x".repeat(wavelyne_project::op::MAX_NAME_LEN + 1));
    assert!(
        project
            .commit(ops::replace_track(track.clone()), 2)
            .is_err(),
        "⛔ a classic's title past a name's length passed the whole-track arm"
    );
    assert!(
        project
            .track(id)
            .is_some_and(|track| track.classic.is_none()),
        "and nothing was written"
    );
    // ⚠ A real classic's title still lands.
    track.classic = Some("Ode to Joy".to_owned());
    assert!(matches!(
        project.commit(ops::replace_track(track), 3),
        Ok(Some(_))
    ));
}

/// ⛔ **And the same mark on a classic's PATTERN** — the 425.2 review (AR12):
/// the material carries the classic's title too (`MidiSource::classic`), so a
/// classic's clip moved to another track is still the classic's. A whole
/// pattern is the one door to it — a peer's, a file's — and it is held to a
/// name's length there, as the track's is: through an operation, and through a
/// file.
#[test]
fn a_whole_pattern_carrying_a_classic_title_past_a_names_length_is_refused() {
    let (mut project, _) = a_session();
    let mut source = wavelyne_project::source::MidiSource::empty("Melody", 3840);
    let id = source.id;
    source.classic = Some("x".repeat(wavelyne_project::op::MAX_NAME_LEN + 1));
    assert!(
        project
            .commit(ops::add_midi_source(source.clone()), 2)
            .is_err(),
        "⛔ a classic's title past a name's length passed the whole-pattern arm"
    );
    assert!(project.midi_source(id).is_none(), "and nothing was written");

    // ⚠ A real classic's title lands — and a file carrying one past the
    // length is refused, as a name past its length is.
    source.classic = Some("Ode to Joy".to_owned());
    commit(&mut project, ops::add_midi_source(source));
    let mut value = manifest_of(&project);
    value["midiSources"][id.to_string()]["classic"] =
        serde_json::json!("x".repeat(wavelyne_project::op::MAX_NAME_LEN + 1));
    assert!(
        file::manifest::read(&bytes_of(&value)).is_err(),
        "⛔ a file pinned a classic's title past a name's length on a pattern"
    );
}

/// ⛔ **A classic's pattern keeps its mark through a save, and a file written
/// before the mark opens with none** — AR12. ⚠ And a pattern that is not a
/// classic's writes no key at all, so every other file is the bytes it was.
#[test]
fn a_patterns_classic_mark_survives_a_save_and_an_older_file_opens_with_none() {
    let (mut project, _) = a_session();
    let mut melody = wavelyne_project::source::MidiSource::empty("Melody", 3840);
    melody.classic = Some("Ode to Joy".to_owned());
    let plain = wavelyne_project::source::MidiSource::empty("Mine", 3840);
    let (melody_id, plain_id) = (melody.id, plain.id);
    commit(&mut project, ops::add_midi_source(melody));
    commit(&mut project, ops::add_midi_source(plain));

    let value = manifest_of(&project);
    assert_eq!(
        value["midiSources"][melody_id.to_string()]["classic"],
        serde_json::json!("Ode to Joy"),
        "the mark is written"
    );
    assert!(
        value["midiSources"][plain_id.to_string()]
            .get("classic")
            .is_none(),
        "⚠ a pattern that is not a classic's wrote the key"
    );

    let bytes = file::to_bytes(&project, &serde_json::Map::new());
    let reopened = match file::from_bytes(&bytes) {
        Ok(opened) => opened.project,
        Err(error) => panic!("the saved project did not reopen: {error}"),
    };
    assert_eq!(
        reopened
            .midi_source(melody_id)
            .and_then(|source| source.classic.as_deref()),
        Some("Ode to Joy"),
        "⛔ the classic's mark was lost in a save"
    );
    assert_eq!(reopened, project);

    // ⚠ A file written before the mark: no key, no mark, nothing to say.
    let mut older = manifest_of(&project);
    if let Some(source) = older["midiSources"][melody_id.to_string()].as_object_mut() {
        source.remove("classic");
    }
    let opened = match file::manifest::read(&bytes_of(&older)) {
        Ok(opened) => opened,
        Err(error) => panic!("⛔⛔ a file from before the mark did not open: {error}"),
    };
    assert!(opened.repairs.is_empty(), "{:?}", opened.repairs);
    assert_eq!(
        opened
            .project
            .midi_source(melody_id)
            .map(|source| source.classic.clone()),
        Some(None)
    );
}

/// ⚠ **THE NEGATIVE CONTROL.** A clean replacement still lands, so the four
/// refusals above are about the values and not about the arm.
#[test]
fn a_whole_track_with_honest_values_still_lands() {
    let (mut project, id) = a_session();
    let mut track = project
        .track(id)
        .cloned()
        .unwrap_or_else(|| panic!("track"));
    track.automation = vec![lane(0.75)];
    track.gain_db = -6.0;
    assert!(matches!(
        project.commit(ops::replace_track(track), 2),
        Ok(Some(_))
    ));
}

// ── The tempo map — IPA5 ────────────────────────────────────────────────────

fn mark(tick: u64, bpm: f64) -> TempoMark {
    TempoMark {
        tick,
        bpm,
        curve: TempoCurve::Instant,
    }
}

/// ⛔⛔ **AN UNBOUNDED MAP IS AN O(n) WALK PER BLOCK ON THE AUDIO THREAD.**
#[test]
fn a_tempo_map_past_the_bound_is_refused() {
    let (mut project, _) = a_session();
    let map: Vec<TempoMark> = (0..=16_384_u64).map(|n| mark(n * 10, 120.0)).collect();
    let before = project.tempo_map().to_vec();
    assert!(
        project.commit(ops::set_tempo_map(map), 2).is_err(),
        "⛔⛔ a tempo map of 16 385 marks was accepted"
    );
    assert_eq!(project.tempo_map(), before.as_slice());
}

/// ⛔ **The map is binary-searched, so its order is not tidiness.**
#[test]
fn an_unsorted_or_duplicated_tempo_map_never_reaches_the_project() {
    let (mut project, _) = a_session();
    // ⚠ Through the builder, which is what a tempo-map editor calls: it must
    // hand the model a sorted map with one mark per tick, whatever the page sent.
    let _ = project.commit(
        ops::set_tempo_map(vec![mark(3840, 140.0), mark(0, 120.0), mark(3840, 150.0)]),
        2,
    );
    let ticks: Vec<u64> = project.tempo_map().iter().map(|mark| mark.tick).collect();
    assert_eq!(
        ticks,
        vec![0, 3840],
        "⛔ the project holds a tempo map out of order or with two marks on a tick"
    );
    assert!(
        (project.tempo_map()[1].bpm - 150.0).abs() < f64::EPSILON,
        "⚠ two marks on one tick keep the later one"
    );
}

/// ⛔ **And a hand-built edit — a file's log, a peer — is refused outright.**
#[test]
fn a_hand_built_unsorted_tempo_map_is_refused() {
    let (mut project, _) = a_session();
    let gesture = (
        OpKind::EditProject,
        vec![ops::edit(
            wavelyne_project::op::Target::ProjectField {
                field: wavelyne_project::op::ProjectField::TempoMap,
            },
            wavelyne_project::Value::TempoMap(vec![mark(3840, 140.0), mark(0, 120.0)]),
        )],
    );
    assert!(
        project.commit(gesture, 2).is_err(),
        "⛔ an unsorted tempo map arrived by hand and was accepted"
    );
}

// ── The file and the snapshot ───────────────────────────────────────────────

/// The manifest of a project, as JSON a hostile hand can edit.
fn manifest_of(project: &Project) -> serde_json::Value {
    let bytes = file::manifest::write(project, &serde_json::Map::new());
    match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(error) => panic!("a manifest is JSON: {error}"),
    }
}

fn bytes_of(value: &serde_json::Value) -> Vec<u8> {
    match serde_json::to_vec(value) {
        Ok(bytes) => bytes,
        Err(error) => panic!("JSON serialises: {error}"),
    }
}

/// ⛔⛔ **A FADER AT +1000 dB IN A FILE IS CLAMPED, NOT HEARD.**
///
/// ⚠ Clamped rather than refused: refusing would lose a producer's whole
/// project over one value an older build let through.
#[test]
fn a_file_carrying_a_fader_at_a_thousand_db_opens_with_it_clamped() {
    let (project, id) = a_session();
    let mut value = manifest_of(&project);
    value["tracks"][id.to_string()]["gainDb"] = serde_json::json!(1000.0);

    let opened = match file::manifest::read(&bytes_of(&value)) {
        Ok(opened) => opened,
        Err(error) => panic!("⚠ one wrong number must not lose the project: {error}"),
    };
    let gain = opened
        .project
        .track(id)
        .map_or(f32::NAN, |track| track.gain_db);
    assert!(
        gain <= MAX_GAIN_DB,
        "⛔⛔ an opened file put a fader at {gain} dB — nothing checked it"
    );
    assert!(
        !opened.repairs.is_empty(),
        "⚠ a value that was changed on the way in must be reported, or the          producer's mix sounds different and nothing says why"
    );
}

/// ⛔⛔ **AND A LANE AT 1000 — THE SAME READER A PEER'S SNAPSHOT USES.**
#[test]
fn a_snapshot_carrying_a_lane_value_of_a_thousand_arrives_clamped() {
    let (project, id) = a_session();
    let mut value = manifest_of(&project);
    let Ok(lane) = serde_json::to_value(lane(1000.0)) else {
        panic!("a lane serialises");
    };
    value["tracks"][id.to_string()]["automation"] = serde_json::json!([lane]);

    let opened = match file::manifest::read(&bytes_of(&value)) {
        Ok(opened) => opened,
        Err(error) => panic!("⚠ one wrong number must not lose the project: {error}"),
    };
    let highest = opened
        .project
        .track(id)
        .into_iter()
        .flat_map(|track| track.automation.iter())
        .flat_map(|lane| lane.points.iter())
        .map(|point| point.value)
        .fold(0.0_f32, f32::max);
    assert!(
        highest <= 1.0,
        "⛔⛔ an automation point of {highest} reached the project through the reader"
    );
}

/// ⛔⛔ **THE MASTER'S GRANULAR IN A FILE IS HELD TO ITS TRAVEL** — TASK-423,
/// the 425.2 review (F1R1).
///
/// ▶ `ProjectField::MasterGranular` is checked against the strips' Granular
/// travel when it is EDITED, and `Project::validate` / `Project::repaired` —
/// the door every opened file and every peer's snapshot comes through — never
/// looked at it: a file saying 7 opened with the master's knob at 700 %, the
/// mixer drew it there, and a save wrote it back. ⚠ Clamped and said, as the
/// master fader is; a number that is not one (`1e39` reads as an infinity) is
/// zero — Granular out of the path.
#[test]
fn a_file_carrying_the_masters_granular_past_its_travel_opens_with_it_clamped() {
    for (written, opens_at) in [(7.0_f64, 1.0_f32), (-3.0, 0.0), (1e39, 0.0)] {
        let (project, _) = a_session();
        let mut value = manifest_of(&project);
        value["masterGranular"] = serde_json::json!(written);
        let opened = match file::manifest::read(&bytes_of(&value)) {
            Ok(opened) => opened,
            Err(error) => panic!("⚠ one wrong number must not lose the project: {error}"),
        };
        let held = opened.project.master_granular();
        assert!(
            held.to_bits() == opens_at.to_bits(),
            "⛔⛔ a file's master Granular of {written} opened at {held}, not {opens_at}"
        );
        assert!(
            !opened.repairs.is_empty(),
            "⚠ the master's Granular was changed on the way in and nothing said so"
        );
        assert!(opened.project.validate().is_ok());
    }
}

/// ⛔⛔ **A STRIP COMPRESSOR SETTING THAT IS NOT A NUMBER OPENS AT ITS DEFAULT,
/// NOT AS A REFUSED FILE** — TASK-423, the 425.2 review (F1R2).
///
/// ▶ The repair turned every strip knob that is not a number into zero — the
/// seven's and Granular's "out of the path" — and then validated. Zero is
/// outside the compressor's ratio (1–20), attack (0.05–300 ms) and release
/// (5–3000 ms), so the repair made a value its own check refused, and the
/// WHOLE FILE was refused over one knob of a compressor that may not even be
/// switched on: exactly what the reader promises never to do. ⚠ And a
/// threshold that is not a number became 0 dB rather than its −18. ⛔ Not a
/// number is the knob's own default — zero for every knob that has zero as
/// its rest, Handscore's starting point for the compressor's settings.
#[test]
fn a_file_whose_strip_compressor_setting_is_not_a_number_opens_at_its_default() {
    use wavelyne_project::track::StripFxField;
    let knobs = [
        ("compressorRatio", StripFxField::CompressorRatio),
        ("compressorAttackMs", StripFxField::CompressorAttackMs),
        ("compressorReleaseMs", StripFxField::CompressorReleaseMs),
        ("compressorThresholdDb", StripFxField::CompressorThresholdDb),
        ("compressorMakeupDb", StripFxField::CompressorMakeupDb),
        ("granular", StripFxField::Granular),
        ("room", StripFxField::Room),
    ];
    for (key, knob) in knobs {
        let (project, id) = a_session();
        let mut value = manifest_of(&project);
        value["tracks"][id.to_string()]["fx"][key] = serde_json::json!(1e39);
        let opened = match file::manifest::read(&bytes_of(&value)) {
            Ok(opened) => opened,
            Err(error) => {
                panic!("⛔⛔ a file whose strip {key} is not a number was refused whole: {error}")
            }
        };
        let held = opened
            .project
            .track(id)
            .map_or(f32::NAN, |track| knob.get(&track.fx));
        assert!(
            held.to_bits() == knob.default_value().to_bits(),
            "⛔ the strip's {key}, not a number, opened at {held} rather than its default {}",
            knob.default_value()
        );
        assert!(
            !opened.repairs.is_empty(),
            "⚠ the strip's {key} was changed on the way in and nothing said so"
        );
    }
}

/// ⛔ **A reference to nothing is structural, and structural is refused.**
#[test]
fn a_file_whose_clip_sits_on_a_track_that_is_not_there_is_refused() {
    let (mut project, id) = a_session();
    let source = wavelyne_project::source::MidiSource::empty("Verse", 3840);
    let source_id = source.id;
    commit(&mut project, ops::add_midi_source(source));
    commit(
        &mut project,
        ops::place_pattern(id, source_id, 0, 3840, "Verse"),
    );
    let mut value = manifest_of(&project);
    let Some(clips) = value["clips"].as_object_mut() else {
        panic!("the manifest has clips");
    };
    for clip in clips.values_mut() {
        clip["trackId"] = serde_json::json!(TrackId::new().to_string());
    }
    assert!(
        file::manifest::read(&bytes_of(&value)).is_err(),
        "⛔ a clip on a track that does not exist was opened — it is counted, \
         indexed and saved, and nothing draws or plays it"
    );
}

/// ⛔ **A tempo map past the bound in a FILE is refused** — a count is
/// structural, and there is no repair that does not throw marks away.
#[test]
fn a_file_carrying_a_tempo_map_past_the_bound_is_refused() {
    let (project, _) = a_session();
    let mut value = manifest_of(&project);
    let marks: Vec<serde_json::Value> = (0..=16_384_u64)
        .map(|n| serde_json::json!({ "tick": n * 10, "bpm": 120.0, "curve": "instant" }))
        .collect();
    value["tempoMap"] = serde_json::Value::Array(marks);
    assert!(
        file::manifest::read(&bytes_of(&value)).is_err(),
        "⛔⛔ a file carrying 16 385 tempo marks was opened"
    );
}

/// ⚠ **An unsorted map in a file is SORTED, not refused** — its only defect is
/// its order, and the answer is not a guess.
#[test]
fn a_file_carrying_an_unsorted_tempo_map_opens_sorted() {
    let (project, _) = a_session();
    let mut value = manifest_of(&project);
    value["tempoMap"] = serde_json::json!([
        { "tick": 3840, "bpm": 140.0, "curve": "instant" },
        { "tick": 0, "bpm": 120.0, "curve": "instant" }
    ]);
    let opened = match file::manifest::read(&bytes_of(&value)) {
        Ok(opened) => opened,
        Err(error) => panic!("⚠ an unsorted map is repairable: {error}"),
    };
    let ticks: Vec<u64> = opened
        .project
        .tempo_map()
        .iter()
        .map(|mark| mark.tick)
        .collect();
    assert_eq!(ticks, vec![0, 3840]);
}

/// ⚠ **THE NEGATIVE CONTROL.** An honest project still opens untouched and
/// with nothing to say about it.
#[test]
fn an_honest_file_opens_exactly_and_quietly() {
    let (project, _) = a_session();
    let opened = match file::manifest::read(&bytes_of(&manifest_of(&project))) {
        Ok(opened) => opened,
        Err(error) => panic!("an honest file was refused: {error}"),
    };
    assert_eq!(opened.project, project);
    assert!(
        opened.repairs.is_empty(),
        "⚠ an honest file must open with nothing to say: {:?}",
        opened.repairs
    );
}

/// ⛔⛔ **A FILE WHOSE PLUGIN HOLDS SAMPLE SLOTS OPENS WITH THEM EMPTIED, AND
/// SAYS SO** — F3-4, the M3 review's third round (2026-10-31).
///
/// ▶ A hosted plugin never holds a sample slot — no edit writes one (R3-1),
/// and a whole track carrying one is refused now — but a file, or a peer's
/// snapshot, is somebody else's bytes. ⚠ Repaired rather than refused, as
/// every slot is (R3-6): a pinned sample nothing can play or remove is worth
/// emptying, not worth losing the project over.
#[test]
fn a_file_whose_plugin_holds_sample_slots_opens_with_them_emptied() {
    use wavelyne_project::track::{Device, DeviceKind, Domain, PluginIdentity};
    let mut project = Project::new(AuthorId::new(), "Checked", 0);
    let source = wavelyne_project::AudioSource {
        id: wavelyne_project::id::AudioSourceId::new(),
        name: "Kick".to_owned(),
        path: None,
        embedded: false,
        channels: 1,
        sample_rate: 48_000,
        frames: 4_800,
        peaks_chunk: None,
        sha256: [5; 32],
        need: None,
        recorded: false,
    };
    let source_id = source.id;
    commit(&mut project, ops::add_audio_source(source));
    let mut track = Track::new(TrackKind::Midi, "Keys");
    track.chain.devices.push(Device {
        id: wavelyne_project::id::DeviceId::new(),
        kind: DeviceKind::Vst3 {
            identity: PluginIdentity {
                uid: "com.example.sampler".to_owned(),
                name: "Sampler".to_owned(),
                vendor: "Example".to_owned(),
                version: "1".to_owned(),
            },
        },
        domain: Domain::Instrument,
        enabled: true,
        state: Vec::new(),
        params: Vec::new(),
        samples: Vec::new(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    });
    let id = track.id;
    commit(&mut project, ops::add_track(track));

    let mut value = manifest_of(&project);
    let Ok(slots) = serde_json::to_value(vec![Some(source_id)]) else {
        panic!("slots serialise");
    };
    // ⚠ A chain is written as its list of devices.
    value["tracks"][id.to_string()]["chain"][0]["samples"] = slots;
    let opened = match file::manifest::read(&bytes_of(&value)) {
        Ok(opened) => opened,
        Err(error) => panic!("⚠ a pinned slot must not lose the project: {error}"),
    };
    let held = opened
        .project
        .track(id)
        .and_then(|track| track.chain.devices.first())
        .map(|device| device.samples.clone());
    assert_eq!(
        held,
        Some(Vec::new()),
        "⛔⛔ a file pinned a sample on a hosted plugin"
    );
    assert!(
        !opened.repairs.is_empty(),
        "⚠ a slot emptied on the way in is said"
    );
    assert!(opened.project.validate().is_ok());
}
