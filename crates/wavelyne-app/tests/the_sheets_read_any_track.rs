//! ⛔⛔ **ANY MIDI TRACK AS ITS SHEET READS IT: `sheets_get`** — Phase M4,
//! TASK-391, TASK-392 (PRD FR-105, FR-106).
//!
//! The page engraves (`src/sheets/`); the bridge answers what from. ▶ Every
//! case asks through the shipped bridge, the page's own envelope in and its
//! JSON out:
//!
//! - **the song's maps whole** — a 4/4 → 7/8 → 3/4 time-signature map and a
//!   tempo change come back mark for mark, never the opening metre alone;
//! - **a track's notes where its clips play them**, the same ids as the stage's
//!   (`stage_get`), the lyric sheets linked to it, the chords it strikes;
//! - ⛔ **a guitar's and a bass's TAB is the stage's**: the frets `sheets_get`
//!   sends are `stage_get`'s plan, fret for fret;
//! - ⛔ **a drum track's sticking** is the kit's own plan, R / L / RF / LF —
//!   muted or not;
//! - **sent once**: what the page holds is answered by name;
//! - **bounded** as the stage is (R1-5), and an id that is no track refused or
//!   answered as nothing;
//! - every field named as the page's `src/score/lib/bridge-types.ts` names it.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{json, Value};
use wavelyne_app::clipwindow::placed_notes;
use wavelyne_app::score::{keys, Bridge};
use wavelyne_app::session::Session;
use wavelyne_audio::engine::Observed;
use wavelyne_project::id::{DeviceId, LyricTrackId};
use wavelyne_project::lyrics::{LyricLine, LyricSyllable, LyricTrack};
use wavelyne_project::op::TrackField;
use wavelyne_project::project::{Marker, TempoCurve, TempoMark, TimeSigMark};
use wavelyne_project::source::MidiSource;
use wavelyne_project::template::Template;
use wavelyne_project::track::{Device, DeviceKind, Domain, Track, TrackKind};
use wavelyne_project::{ops, AuthorId, TrackId};
use wavelyne_score::edit::MAX_NOTES;

// ⚠ Workspace dependencies this test does not use.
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
use wavelyne_studio as _;

const BAR: u64 = 3840;

fn session() -> Session {
    Session::new(AuthorId::new(), &Template::factory(), 0, None)
}

fn commit(session: &mut Session, gesture: ops::Gesture) {
    if let Err(error) = session.commit(gesture, 1) {
        panic!("the fixture's gesture did not commit: {error}");
    }
}

/// One request through the shipped bridge, the whole response as JSON.
fn ask_raw(session: &mut Session, command: &str, args: Option<Value>) -> Value {
    let body = match args {
        Some(args) => json!({ "id": 3, "command": command, "args": args }),
        None => json!({ "id": 3, "command": command }),
    };
    let answer = Bridge::shipped().handle(
        body.to_string().as_bytes(),
        session,
        &Observed::default(),
        1,
    );
    assert!(!answer.committed, "{command} only reads");
    serde_json::to_value(answer.response)
        .unwrap_or_else(|error| panic!("a response is JSON: {error}"))
}

/// `sheets_get` with `args`, answered.
fn sheets(session: &mut Session, args: Option<Value>) -> Value {
    let reply = ask_raw(session, "sheets_get", args);
    assert!(
        reply.get("error").is_none(),
        "sheets_get was refused: {reply}"
    );
    reply["ok"].clone()
}

/// `track`'s entry in a whole answer.
fn entry(answer: &Value, track: TrackId) -> Value {
    answer["tracks"]
        .as_array()
        .unwrap_or_else(|| panic!("an answer's tracks: {answer}"))
        .iter()
        .find(|t| t["trackId"] == track.to_string())
        .cloned()
        .unwrap_or_else(|| panic!("{track} is answered: {answer}"))
}

/// Every MIDI track of the project that holds a note, in the arrangement's order.
fn midi_ids(session: &Session) -> Vec<String> {
    let project = session.project();
    project
        .tracks()
        .into_iter()
        .filter(|track| track.kind == TrackKind::Midi)
        .filter(|track| {
            project
                .clips_on(track.id)
                .into_iter()
                .any(|clip| placed_notes(project, clip).next().is_some())
        })
        .map(|track| track.id.to_string())
        .collect()
}

/// The answer for `track` alone.
fn sheet_of(session: &mut Session, track: TrackId) -> Value {
    let answer = sheets(session, Some(json!({ "trackIds": [track.to_string()] })));
    answer["tracks"][0].clone()
}

/// A MIDI track named `name` with one pattern of `notes` (`(tick, pitch)`, an
/// eighth long) placed at `at` for a bar, as a drum kit when `kit`.
fn midi_track(
    session: &mut Session,
    name: &str,
    kit: bool,
    at: u64,
    notes: &[(u64, u8)],
) -> TrackId {
    let mut track = Track::new(TrackKind::Midi, name);
    track.drum_kit = kit;
    let id = track.id;
    commit(session, ops::add_track(track));
    place(session, id, name, at, notes);
    id
}

/// One more pattern of `notes` on `track`, placed at `at` for a bar.
fn place(session: &mut Session, track: TrackId, name: &str, at: u64, notes: &[(u64, u8)]) {
    let mut pattern = MidiSource::empty(name, BAR);
    let source = pattern.id;
    for &(start, pitch) in notes {
        let note = ops::note(AuthorId::nil(), start, 480, pitch, 100);
        pattern.notes.insert(note.id, note);
    }
    commit(session, ops::add_midi_source(pattern));
    commit(session, ops::place_pattern(track, source, at, BAR, name));
}

/// ⛔ `type_id` in `track`'s instrument slot — the way the browser puts one there.
fn instrument(session: &mut Session, track: TrackId, type_id: &str) {
    let device = Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: type_id.to_owned(),
        },
        domain: Domain::Instrument,
        enabled: true,
        params: Vec::new(),
        group: None,
        preset_name: None,
        state: Vec::new(),
        latency_samples: 0,
        samples: Vec::new(),
    };
    let Some(on) = session.project().track(track) else {
        panic!("the fixture's track is in the project");
    };
    match wavelyne_project::chain::add_device(on, device, 0) {
        Ok(gesture) => commit(session, gesture),
        Err(refusal) => panic!("the chain refused {type_id}: {refusal:?}"),
    }
}

fn whole(value: &Value, field: &str) -> u64 {
    value[field]
        .as_u64()
        .unwrap_or_else(|| panic!("{field} is a whole number: {value}"))
}

/// `(on, off, pitch)` of every note of a sheet, in its order.
fn notes_of(sheet: &Value) -> Vec<(u64, u64, u64)> {
    sheet["notes"]
        .as_array()
        .unwrap_or_else(|| panic!("a sheet's notes: {sheet}"))
        .iter()
        .map(|n| {
            let on = whole(n, "startTick");
            (on, on + whole(n, "lenTicks"), whole(n, "pitch"))
        })
        .collect()
}

/// ⛔ **The track's own answer**: every note its clips play, by the rule every
/// reader asks (`clipwindow::placed_notes`).
fn track_notes(session: &Session, track: TrackId) -> BTreeSet<(u64, u64, u64)> {
    let project = session.project();
    project
        .clips_on(track)
        .into_iter()
        .flat_map(|clip| placed_notes(project, clip))
        .map(|p| (p.on_tick, p.off_tick, u64::from(p.pitch)))
        .collect()
}

#[test]
fn the_maps_come_whole_and_a_track_is_its_notes_where_its_clips_play_them() {
    let mut session = session();
    // ⛔ 4/4 for a bar, 7/8 for two, then 3/4 — and a tempo change.
    let metre = |tick: u64, numerator: u8, denominator: u8| TimeSigMark {
        tick,
        numerator,
        denominator,
    };
    let seven = 3 * 960 + 480;
    let metres = vec![
        metre(0, 4, 4),
        metre(BAR, 7, 8),
        metre(BAR + 2 * seven, 3, 4),
    ];
    commit(&mut session, ops::set_time_sig_map(metres.clone()));
    let tempo = |tick: u64, bpm: f64| TempoMark {
        tick,
        bpm,
        curve: TempoCurve::Instant,
    };
    commit(
        &mut session,
        ops::set_tempo_map(vec![tempo(0, 120.0), tempo(BAR, 90.0)]),
    );
    commit(
        &mut session,
        ops::set_markers(vec![
            Marker {
                tick: 0,
                name: "Verse".into(),
                color: 1,
                action: wavelyne_project::project::MarkerAction::None,
            },
            Marker {
                tick: BAR,
                name: "Chorus".into(),
                color: 2,
                action: wavelyne_project::project::MarkerAction::None,
            },
        ]),
    );
    commit(&mut session, ops::rename_project("Seven Eight"));
    // An audio track is no sheet.
    commit(&mut session, ops::add_new_track(TrackKind::Audio, "Vox"));
    let keys = midi_track(&mut session, "Keys", false, 0, &[(0, 60), (960, 64)]);
    place(&mut session, keys, "Two", BAR, &[(0, 67), (480, 72)]);
    // ⛔ The words linked to it, and a sheet linked to another track.
    let words = LyricTrack {
        id: LyricTrackId::new(),
        linked_track_id: keys,
        name: "Verse words".into(),
        lines: vec![LyricLine {
            start_tick: 0,
            end_tick: BAR,
            text: "hel-lo world".into(),
            syllables: vec![LyricSyllable {
                tick: 0,
                text: "hel".into(),
            }],
        }],
    };
    // ⚠ An older sheet linked to it first: a rewritten verse forks, and the
    // newest is the words (`Project::lyrics_for`).
    commit(
        &mut session,
        ops::set_lyrics(LyricTrack {
            id: LyricTrackId::new(),
            linked_track_id: keys,
            name: "Old words".into(),
            lines: Vec::new(),
        }),
    );
    commit(&mut session, ops::set_lyrics(words.clone()));
    let other = midi_track(&mut session, "Pad", false, 0, &[(0, 48)]);
    commit(
        &mut session,
        ops::set_lyrics(LyricTrack {
            id: LyricTrackId::new(),
            linked_track_id: other,
            name: "Elsewhere".into(),
            lines: Vec::new(),
        }),
    );

    let answer = sheets(&mut session, None);
    let maps = &answer["song"]["maps"];
    assert_eq!(maps["ppq"], 960);
    assert_eq!(maps["title"], "Seven Eight");
    assert_eq!(
        maps["metres"],
        json!(metres),
        "the whole metre map, mark for mark"
    );
    assert_eq!(
        maps["tempos"],
        json!([
            { "tick": 0, "bpm": 120.0, "curve": "instant" },
            { "tick": BAR, "bpm": 90.0, "curve": "instant" },
        ])
    );
    assert_eq!(
        maps["keys"],
        json!([{ "tick": 0, "root": 0, "scale": "major" }])
    );
    assert_eq!(maps["markers"][1]["name"], "Chorus");
    // ⛔ Every MIDI track that holds a note, in the arrangement's order (owner,
    // 2026-11-02) — not the template's empty ones, nor an audio track.
    let ids: Vec<String> = answer["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["trackId"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(ids, midi_ids(&session));
    assert_eq!(ids, vec![keys.to_string(), other.to_string()]);
    assert!(
        session
            .project()
            .tracks()
            .into_iter()
            .filter(|track| track.kind == TrackKind::Midi)
            .count()
            > 2,
        "the template's empty MIDI tracks are there, and answered nothing"
    );
    let keys_entry = entry(&answer, keys);
    let sheet = &keys_entry["sheet"];
    assert_eq!(sheet["name"], "Keys");
    assert_eq!(sheet["family"], "keys");
    assert_eq!(sheet["plays"], "melody");
    assert_eq!(sheet["strings"], 0);
    // ⛔ The track's notes where its clips play them, tick for tick.
    let got: BTreeSet<_> = notes_of(sheet).into_iter().collect();
    assert_eq!(got, track_notes(&session, keys));
    assert_eq!(got.len(), 4);
    // ⛔ Numbered from 0 as the stage numbers them: the same ids as `stage_get`'s.
    let ids: Vec<u64> = sheet["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| whole(n, "id"))
        .collect();
    assert_eq!(ids, vec![0, 1, 2, 3]);
    let stage = ask_raw(
        &mut session,
        "stage_get",
        Some(json!({ "trackId": keys.to_string() })),
    );
    assert_eq!(
        stage["ok"]["song"]["arrangement"]["parts"][0]["notes"], sheet["notes"],
        "the stage's notes and the sheet's are one list"
    );
    // ⛔ Its words: the newest sheet linked to it, never another track's.
    assert_eq!(sheet["lyrics"], json!(words));
    assert_eq!(sheet["kit"], Value::Null);
    assert_eq!(sheet["frets"], json!([]));
}

#[test]
fn any_number_of_tracks_is_answered_in_the_arrangements_order() {
    let mut session = session();
    // ⛔ No cap (owner, 2026-11-02): forty tracks, each its sheet, in order.
    let made: Vec<String> = (0..40_u8)
        .map(|i| midi_track(&mut session, &format!("T{i}"), false, 0, &[(0, 40 + i)]).to_string())
        .collect();
    let answer = sheets(&mut session, None);
    let ids: Vec<String> = answer["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["trackId"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(ids, made);
    assert!(answer["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .all(|t| t["sheet"]["notes"].as_array().map(Vec::len) == Some(1)));
    // An empty track is answered when it is named.
    let empty = session
        .project()
        .tracks()
        .into_iter()
        .find(|track| {
            track.kind == TrackKind::Midi && track.name != "T0" && !track.name.starts_with('T')
        })
        .map(|track| track.id)
        .expect("the template's empty MIDI track");
    let named = sheet_of(&mut session, empty);
    assert_eq!(named["sheet"]["notes"], json!([]));
}

#[test]
fn a_track_the_page_holds_is_answered_by_name_and_a_change_is_sent_again() {
    let mut session = session();
    let keys = midi_track(&mut session, "Keys", false, 0, &[(0, 60)]);
    let first = sheets(&mut session, None);
    let song = first["song"]["revision"].as_str().unwrap().to_owned();
    let held = entry(&first, keys)["revision"].as_str().unwrap().to_owned();
    let known = json!({
        "trackIds": [keys.to_string()],
        "known": { keys.to_string(): held },
        "songKnown": song,
    });
    // ⛔ What the page holds is named, never sent again (the stamp is the
    // answer's own — `an_unchanged_project_is_answered_by_its_stamp`).
    let named = sheets(&mut session, Some(known.clone()));
    assert!(named["stamp"].is_string(), "{named}");
    assert_eq!(
        named,
        json!({
            "stamp": named["stamp"],
            "song": { "revision": song, "maps": null },
            "tracks": [{ "trackId": keys.to_string(), "revision": held, "sheet": null }],
        })
    );
    // ⚠ A fader, a mute: nothing a sheet prints — the same sheet.
    commit(&mut session, ops::set_track_gain(keys, -6.0));
    commit(
        &mut session,
        ops::set_track_flag(keys, TrackField::Muted, true),
    );
    assert_eq!(
        sheets(&mut session, Some(known.clone()))["tracks"][0]["sheet"],
        Value::Null
    );
    // A note added: a new sheet; a tempo changed: new maps.
    place(&mut session, keys, "More", BAR, &[(0, 62)]);
    commit(&mut session, ops::set_tempo(96.0));
    let again = sheets(&mut session, Some(known));
    assert_ne!(again["tracks"][0]["revision"], json!(held));
    assert_eq!(notes_of(&again["tracks"][0]["sheet"]).len(), 2);
    assert_ne!(again["song"]["revision"], json!(song));
    assert_eq!(again["song"]["maps"]["tempos"][0]["bpm"], 96.0);
}

/// What the page holds after `answer`: its question (`known`, `songKnown`,
/// `stampKnown`), as `src/sheets/data.ts` asks it.
fn held_after(answer: &Value) -> Value {
    let known: serde_json::Map<String, Value> = answer["tracks"]
        .as_array()
        .unwrap_or_else(|| panic!("an answer's tracks: {answer}"))
        .iter()
        .map(|t| {
            (
                t["trackId"].as_str().unwrap_or("").to_owned(),
                t["revision"].clone(),
            )
        })
        .collect();
    json!({
        "known": known,
        "songKnown": answer["song"]["revision"],
        "stampKnown": answer["stamp"],
    })
}

/// ⛔⛔ **An unchanged project is answered as unchanged, by its stamp** (EFF#1):
/// the page asks whenever the session's serial moves — a fader frame, the
/// tray's own balance slider — and while nothing a sheet is made from moved,
/// every track it holds comes back by name alone, the maps `null`, and no
/// track's notes are read for it. A note moves the stamp, and the sheet that
/// changed comes again.
#[test]
fn an_unchanged_project_is_answered_by_its_stamp() {
    let mut session = session();
    let keys = midi_track(&mut session, "Keys", false, 0, &[(0, 60)]);
    let drums = midi_track(&mut session, "Drums", true, 0, &[(0, 36), (960, 38)]);
    let first = sheets(&mut session, None);
    let stamp = first["stamp"]
        .as_str()
        .unwrap_or_else(|| panic!("⛔ the answer carries no stamp: {first}"))
        .to_owned();
    let held = held_after(&first);
    let named: Vec<Value> = first["tracks"]
        .as_array()
        .unwrap_or_else(|| panic!("an answer's tracks: {first}"))
        .iter()
        .map(|t| json!({ "trackId": t["trackId"], "revision": t["revision"], "sheet": null }))
        .collect();
    assert_eq!(
        sheets(&mut session, Some(held.clone())),
        json!({
            "stamp": stamp,
            "song": { "revision": first["song"]["revision"], "maps": null },
            "tracks": named,
        }),
        "⛔ an unchanged project is every held track by name, in the same order"
    );
    // ⚠ A fader, a mute, the balance: nothing a sheet prints — the same stamp.
    commit(&mut session, ops::set_track_gain(keys, -6.0));
    commit(
        &mut session,
        ops::set_track_flag(drums, TrackField::Muted, true),
    );
    assert_eq!(
        sheets(&mut session, Some(held.clone()))["stamp"],
        json!(stamp)
    );
    // A rename is printed: a new stamp.
    commit(&mut session, ops::rename_track(keys, "Piano"));
    let renamed = sheets(&mut session, Some(held.clone()));
    assert_ne!(renamed["stamp"], json!(stamp));
    assert_eq!(entry(&renamed, keys)["sheet"]["name"], "Piano");
    // A note: a new stamp, and that track's sheet sent again — the other by name.
    let held = held_after(&renamed);
    place(&mut session, keys, "More", BAR, &[(0, 62)]);
    let noted = sheets(&mut session, Some(held));
    assert_ne!(noted["stamp"], renamed["stamp"]);
    assert_eq!(notes_of(&entry(&noted, keys)["sheet"]).len(), 2);
    assert_eq!(entry(&noted, drums)["sheet"], Value::Null);
}

/// An E minor chord struck on every beat of a bar: E2 B2 E3 G3 B3 E4.
fn strums() -> Vec<(u64, u8)> {
    (0..4)
        .flat_map(|beat| [40, 47, 52, 55, 59, 64].map(|pitch| (beat * 960, pitch)))
        .collect()
}

#[test]
fn a_guitars_and_a_basss_tab_is_the_stages_plan_fret_for_fret() {
    for (type_id, family, strings) in [
        ("factory.guitar", "guitar", 6),
        ("factory.electricguitar", "guitar", 6),
        ("factory.pluckbass", "bass", 4),
        ("factory.uprightbass", "bass", 4),
    ] {
        let mut session = session();
        let notes = if family == "bass" {
            vec![(0, 28), (960, 31), (1920, 33), (2880, 35)]
        } else {
            strums()
        };
        let track = midi_track(&mut session, "Strings", false, 0, &notes);
        instrument(&mut session, track, type_id);
        let sheet = sheet_of(&mut session, track)["sheet"].clone();
        assert_eq!(sheet["family"], family, "{type_id}");
        assert_eq!(sheet["strings"], strings, "{type_id}");
        assert_eq!(
            sheet["fretted"]["tuning"].as_array().map(Vec::len),
            Some(strings),
            "{type_id}: the neck's strings are the TAB's lines"
        );
        let stage = ask_raw(
            &mut session,
            "stage_get",
            Some(json!({ "trackId": track.to_string() })),
        );
        let song = &stage["ok"]["song"];
        // ⛔ The TAB is the stage's: its frets, its strokes and its notes, whole.
        assert!(!sheet["frets"].as_array().unwrap().is_empty(), "{type_id}");
        assert_eq!(sheet["frets"], song["handPlan"]["frets"], "{type_id}");
        assert_eq!(sheet["strokes"], song["handPlan"]["strokes"], "{type_id}");
        assert_eq!(
            sheet["notes"], song["arrangement"]["parts"][0]["notes"],
            "{type_id}"
        );
        assert_eq!(sheet["plays"], song["stand"]["plays"], "{type_id}");
    }
}

#[test]
fn a_drum_tracks_sticking_is_the_kits_plan_heard_or_not() {
    let mut session = session();
    let drums = midi_track(
        &mut session,
        "Drums",
        true,
        0,
        &[
            (0, 36),
            (0, 42),
            (480, 42),
            (960, 38),
            (960, 42),
            (1440, 44),
        ],
    );
    // ⚠ Muted: a sheet is read whether it is heard or not.
    commit(
        &mut session,
        ops::set_track_flag(drums, TrackField::Muted, true),
    );
    let sheet = sheet_of(&mut session, drums)["sheet"].clone();
    assert_eq!(sheet["family"], "drums");
    assert_eq!(sheet["plays"], Value::Null);
    assert_eq!(notes_of(&sheet).len(), 6);
    let events = sheet["kit"]["events"].as_array().unwrap();
    // ⛔ A limb for every hit: the kick's right foot, the pedal hat's left.
    let limbs: BTreeSet<(u64, String)> = events
        .iter()
        .flat_map(|e| {
            let limb = e["limb"].as_str().unwrap().to_owned();
            let mut ids = vec![whole(e, "noteId")];
            ids.extend(
                e["layered"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|id| id.as_u64().unwrap()),
            );
            ids.into_iter().map(move |id| (id, limb.clone()))
        })
        .collect();
    let pitch = |id: u64| {
        sheet["notes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| whole(n, "id") == id)
            .map(|n| whole(n, "pitch"))
            .unwrap()
    };
    assert_eq!(
        limbs.iter().map(|(id, _)| *id).collect::<BTreeSet<_>>(),
        (0..6).collect(),
        "every hit has its limb"
    );
    for (id, limb) in &limbs {
        match pitch(*id) {
            36 => assert_eq!(limb, "rightFoot"),
            44 => assert_eq!(limb, "leftFoot"),
            _ => assert!(limb == "rightHand" || limb == "leftHand", "{id}: {limb}"),
        }
    }
    assert_eq!(sheet["symbols"], json!([]));
}

#[test]
fn a_track_names_the_chords_it_strikes() {
    let mut session = session();
    // C major for two beats, F major for two, then C again twice: C, F, C.
    let keys = midi_track(
        &mut session,
        "Keys",
        false,
        0,
        &[
            (0, 60),
            (0, 64),
            (0, 67),
            (1920, 65),
            (1920, 69),
            (1920, 72),
            (2880, 60),
            (2880, 64),
            (2880, 67),
        ],
    );
    let sheet = sheet_of(&mut session, keys)["sheet"].clone();
    assert_eq!(
        sheet["symbols"],
        json!([[0, "C"], [1920, "F"], [2880, "C"]])
    );
}

/// `(tick, pitch)` for `count` notes, one a pitch a moment.
fn wall(count: usize, step: u64, pitches: std::ops::Range<u8>) -> Vec<(u64, u8)> {
    (0..)
        .flat_map(|at: u64| pitches.clone().map(move |pitch| (at * step, pitch)))
        .take(count)
        .collect()
}

#[test]
fn a_track_past_the_bound_is_refused_before_it_is_planned_and_no_track_is_nothing() {
    let mut session = session();
    let wall = midi_track(&mut session, "Wall", false, 0, &wall(5120, 60, 21..101));
    let answer = sheet_of(&mut session, wall);
    assert_eq!(answer["sheet"], Value::Null);
    assert_eq!(
        answer["tooMany"],
        json!({ "notes": 5120, "most": MAX_NOTES })
    );
    assert!(answer["revision"].is_string());
    // An audio track, and a track the project does not have: nothing.
    commit(&mut session, ops::add_new_track(TrackKind::Audio, "Vox"));
    let audio = session
        .project()
        .tracks()
        .into_iter()
        .find(|track| track.kind == TrackKind::Audio)
        .map(|track| track.id)
        .unwrap();
    for id in [audio, TrackId::new()] {
        assert_eq!(
            sheet_of(&mut session, id),
            json!({ "trackId": id.to_string(), "revision": null, "sheet": null })
        );
    }
    // ⛔ What is not a track id, or not a question it takes, is refused whole.
    let refused = json!({ "key": keys::BAD_ARGS, "args": { "command": "sheets_get" } });
    for args in [
        json!({ "trackIds": ["not a track"] }),
        json!({ "trackId": wall.to_string() }),
        json!({ "known": "x" }),
    ] {
        assert_eq!(
            ask_raw(&mut session, "sheets_get", Some(args.clone()))["error"],
            refused,
            "{args}"
        );
    }
}

// ── The names, pinned to the page's own types ──────────────────────────────

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// The field names of `export interface <name> {` in a hand-written file.
fn interface_fields(text: &str, name: &str) -> BTreeSet<String> {
    let start = text
        .find(&format!("export interface {name} "))
        .unwrap_or_else(|| panic!("no interface {name}"));
    let open = start
        + text[start..]
            .find('{')
            .unwrap_or_else(|| panic!("{name} has no body"));
    let mut fields = BTreeSet::new();
    let mut depth = 0_i32;
    let mut in_comment = false;
    for line in text[open + 1..].lines() {
        let trimmed = line.trim();
        if in_comment {
            if trimmed.contains("*/") {
                in_comment = false;
            }
            continue;
        }
        if trimmed.starts_with("/*") {
            in_comment = !trimmed.contains("*/");
            continue;
        }
        if depth == 0 && trimmed.starts_with('}') {
            break;
        }
        if depth == 0 {
            if let Some((name, _)) = trimmed.split_once(':') {
                let name = name.trim().trim_end_matches('?');
                if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric()) {
                    fields.insert(name.to_owned());
                }
            }
        }
        depth += i32::try_from(trimmed.matches('{').count()).unwrap_or(0);
        depth -= i32::try_from(trimmed.matches('}').count()).unwrap_or(0);
    }
    fields
}

fn keys_of(value: &Value) -> BTreeSet<String> {
    value
        .as_object()
        .unwrap_or_else(|| panic!("an object: {value}"))
        .keys()
        .cloned()
        .collect()
}

#[test]
fn the_answer_is_the_page_types_field_for_field() {
    let types = std::fs::read_to_string(root().join("src/score/lib/bridge-types.ts"))
        .expect("the page's bridge types are readable");
    let mut session = session();
    let keys = midi_track(&mut session, "Keys", false, 0, &[(0, 60)]);
    let answer = sheets(
        &mut session,
        Some(json!({ "trackIds": [keys.to_string()] })),
    );
    assert_eq!(keys_of(&answer), interface_fields(&types, "SheetsAnswer"));
    assert_eq!(
        keys_of(&answer["song"]),
        interface_fields(&types, "SheetsSong")
    );
    assert_eq!(
        keys_of(&answer["song"]["maps"]),
        interface_fields(&types, "SongMaps")
    );
    assert_eq!(
        keys_of(&answer["song"]["maps"]["keys"][0]),
        interface_fields(&types, "KeyMark")
    );
    // ⚠ `tooMany` is optional: only a track past the bound answers it.
    let mut wanted = interface_fields(&types, "TrackSheetAnswer");
    assert!(wanted.remove("tooMany"), "the page lost tooMany");
    assert_eq!(keys_of(&answer["tracks"][0]), wanted);
    assert_eq!(
        keys_of(&answer["tracks"][0]["sheet"]),
        interface_fields(&types, "TrackSheet")
    );
    assert_eq!(answer["tracks"][0]["trackId"], keys.to_string());
}
