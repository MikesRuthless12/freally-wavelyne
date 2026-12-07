//! ⛔⛔ **THE HIT-READINESS GRADE, THROUGH WAVELYNE'S CALL** — TASK-364.
//!
//! The page asks `song_craft` through the one Tauri command, `score`, and the
//! bridge answers it from the project (`score/grade.rs` writes the rules
//! down): the markers as sections, kind by name; the MIDI tracks as the stage's
//! parts; the Lyric Lane's words; the project's name. ⛔ An analysis, never a
//! generation — so every request here is a read, and `ask_with` fails the test
//! if one ever commits.

use serde_json::{json, Value};
use wavelyne_app::score::Bridge;
use wavelyne_app::session::Session;
use wavelyne_audio::engine::Observed;
use wavelyne_project::id::LyricTrackId;
use wavelyne_project::lyrics::{LyricLine, LyricTrack};
use wavelyne_project::project::Marker;
use wavelyne_project::source::MidiSource;
use wavelyne_project::template::Template;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId, TrackId};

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
use wavelyne_score as _;
use wavelyne_studio as _;

const BAR: u64 = 3840;
const BEAT: u64 = 960;

fn session() -> Session {
    Session::new(AuthorId::new(), &Template::factory(), 0, None)
}

fn commit(session: &mut Session, gesture: wavelyne_project::ops::Gesture) {
    if let Err(error) = session.commit(gesture, 1) {
        panic!("the fixture's gesture did not commit: {error}");
    }
}

/// `song_craft` through the shipped bridge: its answer, and ⛔ never a commit.
fn craft(session: &mut Session) -> Value {
    let body = json!({ "id": 4, "command": "song_craft" }).to_string();
    let answer = Bridge::shipped().handle(body.as_bytes(), session, &Observed::default(), 1);
    assert!(!answer.committed, "the grade only reads");
    let reply = serde_json::to_value(answer.response)
        .unwrap_or_else(|error| panic!("a response is JSON: {error}"));
    assert_eq!(reply["id"], 4);
    assert!(
        reply.get("error").is_none(),
        "song_craft was refused: {reply}"
    );
    reply["ok"].clone()
}

/// A MIDI track named `name` (a kit when `kit`) playing `notes` —
/// `(tick, length, pitch)` — from one pattern as long as `length`, at bar 1.
fn track(
    session: &mut Session,
    name: &str,
    kit: bool,
    length: u64,
    notes: &[(u64, u64, u8)],
) -> TrackId {
    let mut track = Track::new(TrackKind::Midi, name);
    track.drum_kit = kit;
    let id = track.id;
    commit(session, ops::add_track(track));
    let mut pattern = MidiSource::empty(name, length);
    let source = pattern.id;
    for &(start, len, pitch) in notes {
        let note = ops::note(AuthorId::nil(), start, len, pitch, 100);
        pattern.notes.insert(note.id, note);
    }
    commit(session, ops::add_midi_source(pattern));
    commit(session, ops::place_pattern(id, source, 0, length, name));
    id
}

fn markers(session: &mut Session, at: &[(u64, &str)]) {
    let markers = at
        .iter()
        .map(|&(bar, name)| Marker {
            tick: bar * BAR,
            name: name.to_owned(),
            color: 0,
            action: wavelyne_project::project::MarkerAction::None,
        })
        .collect();
    commit(session, ops::set_markers(markers));
}

/// Every bar of `bars`, the notes `each` returns for it.
fn bars(
    bars: std::ops::Range<u64>,
    each: impl Fn(u64) -> Vec<(u64, u64, u8)>,
) -> Vec<(u64, u64, u8)> {
    bars.flat_map(each).collect()
}

/// ⛔ **The fixture song**, 24 bars: an Intro of chords; a Verse with
/// everything; a Breakdown of chords and a counter line; a Chorus with the
/// chords, the melody and the drums but no bass. With `quiet_lead_in`, nothing
/// sounds in the Breakdown's last beat.
fn fixture(session: &mut Session, chorus: &str, quiet_lead_in: bool) -> TrackId {
    let length = 24 * BAR;
    let held = |bar: u64| {
        if quiet_lead_in && bar == 15 {
            3 * BEAT
        } else {
            BAR
        }
    };
    track(
        session,
        "Keys",
        false,
        length,
        &bars(0..24, |b| {
            [60, 64, 67]
                .into_iter()
                .map(|pitch| (b * BAR, held(b), pitch))
                .collect()
        }),
    );
    let tune = |b: u64| {
        [67, 69, 71, 69]
            .into_iter()
            .enumerate()
            .map(|(i, pitch)| (b * BAR + i as u64 * BEAT, BEAT, pitch))
            .collect()
    };
    let lead = track(
        session,
        "Lead",
        false,
        length,
        &[bars(4..12, tune), bars(16..24, tune)].concat(),
    );
    track(
        session,
        "Strings",
        false,
        length,
        &bars(12..16, |b| vec![(b * BAR, held(b), 55)]),
    );
    track(
        session,
        "Sub",
        false,
        length,
        &bars(4..12, |b| vec![(b * BAR, BAR, 36)]),
    );
    let beat = |b: u64| {
        vec![
            (b * BAR, 240, 36),
            (b * BAR + BEAT, 240, 38),
            (b * BAR + 2 * BEAT, 240, 36),
            (b * BAR + 3 * BEAT, 240, 38),
        ]
    };
    track(
        session,
        "Kit",
        true,
        length,
        &[bars(4..12, beat), bars(16..24, beat)].concat(),
    );
    markers(
        session,
        &[
            (0, "Intro"),
            (4, "Verse 1"),
            (12, "Breakdown"),
            (16, chorus),
        ],
    );
    lead
}

fn check<'a>(answer: &'a Value, id: &str) -> &'a Value {
    answer["grade"]["checks"]
        .as_array()
        .and_then(|checks| checks.iter().find(|c| c["id"] == id))
        .unwrap_or_else(|| panic!("no {id} check in {answer}"))
}

#[test]
fn nothing_to_grade_says_why() {
    let mut empty = session();
    let answer = craft(&mut empty);
    assert_eq!(answer["grade"], Value::Null);
    assert_eq!(answer["ungraded"], "noNotes");

    // ⛔ Notes and no marker: not graded, and the page can say how to add sections.
    let mut unmarked = session();
    track(&mut unmarked, "Keys", false, BAR, &[(0, BAR, 60)]);
    let answer = craft(&mut unmarked);
    assert_eq!(answer["grade"], Value::Null);
    assert_eq!(answer["ungraded"], "noSections");
    assert_eq!(answer["sections"], json!([]));
    assert_eq!(
        answer["parts"],
        json!([{ "part": "chords", "track": "Keys" }])
    );
}

#[test]
fn markers_become_sections_kind_by_name() {
    let mut s = session();
    fixture(&mut s, "Chorus", false);
    let answer = craft(&mut s);
    assert_eq!(answer["ungraded"], Value::Null, "{answer}");
    assert_eq!(answer["before"], 0);
    let sections: Vec<(String, String, bool, u64, u64)> = answer["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["name"].as_str().unwrap().to_owned(),
                s["kind"].as_str().unwrap().to_owned(),
                s["known"].as_bool().unwrap(),
                s["firstBar"].as_u64().unwrap(),
                s["bars"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        sections,
        vec![
            ("Intro".into(), "intro".into(), true, 0, 4),
            ("Verse 1".into(), "verse".into(), true, 4, 8),
            ("Breakdown".into(), "bridge".into(), true, 12, 4),
            ("Chorus".into(), "hook".into(), true, 16, 8),
        ]
    );
    for section in answer["sections"].as_array().unwrap() {
        let energy = section["energy"].as_u64().unwrap();
        assert!((1..=5).contains(&energy), "{section}");
    }
    // ⛔ The stage's mapping, named by track, the kit last.
    assert_eq!(
        answer["parts"],
        json!([
            { "part": "chords", "track": "Keys" },
            { "part": "melody", "track": "Lead" },
            { "part": "counter", "track": "Strings" },
            { "part": "bass", "track": "Sub" },
            { "part": "drums", "track": "Kit" },
        ])
    );
    // Four kinds, and the clips that come back are shared: the chords of the
    // Intro and the Breakdown, of the Verse and the Chorus, and the melody.
    let variety = check(&answer, "variety");
    assert_eq!(variety["found"]["kinds"], 4);
    assert!(
        variety["found"]["shared"].as_i64().unwrap() >= 2,
        "{variety}"
    );
}

#[test]
fn the_same_project_always_gets_the_same_grade() {
    let mut one = session();
    fixture(&mut one, "Chorus", false);
    let mut two = session();
    fixture(&mut two, "Chorus", false);
    let first = craft(&mut one);
    assert_ne!(first["grade"], Value::Null);
    assert_eq!(craft(&mut one), first, "asked again");
    assert_eq!(craft(&mut two), first, "the same song built again");
}

#[test]
fn the_grade_is_twelve_checks_and_the_tempo_is_not_graded() {
    let mut s = session();
    fixture(&mut s, "Chorus", false);
    let answer = craft(&mut s);
    let grade = &answer["grade"];
    assert_eq!(grade["checks"].as_array().unwrap().len(), 12);
    let weights: u64 = grade["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["weight"].as_u64().unwrap())
        .sum();
    assert_eq!(weights, 100);
    let score = grade["score"].as_u64().unwrap();
    assert!(score <= 100);
    let letter = match score {
        90.. => "A",
        80..=89 => "B",
        70..=79 => "C",
        60..=69 => "D",
        _ => "F",
    };
    assert_eq!(grade["letter"], letter);
    // ⛔ No style, so no range: the tempo check is left out, and says why.
    let tempo = check(&answer, "tempo");
    assert_eq!(tempo["outcome"], "notGraded");
    assert_eq!(tempo["missing"], "noStyle");
    assert_eq!(tempo["points"], 0);
    // No lyric sheet: the three word checks are left out too.
    assert_eq!(check(&answer, "refrain")["missing"], "noWords");
    assert_eq!(answer["words"], Value::Null);
}

#[test]
fn the_drop_and_the_drop_outs_come_back_for_a_fixture_song() {
    let mut s = session();
    fixture(&mut s, "Chorus", false);
    let answer = craft(&mut s);
    let drop = &answer["drop"];
    // ⛔ The one hook, rising from the breakdown: bring the bass in, the melody out.
    assert_eq!(drop["section"], 3, "{answer}");
    assert_eq!(drop["named"], false);
    assert!(
        drop["from"].as_u64().unwrap() < drop["to"].as_u64().unwrap(),
        "{drop}"
    );
    assert_eq!(drop["bringIn"], json!(["bass"]));
    assert_eq!(drop["takeOut"], json!(["melody"]));
    // The chords ring through the breakdown's last beat: a beat of silence
    // would go at the end of bar 16 (15 from 0).
    assert_eq!(
        answer["dropOuts"],
        json!([{ "before": 3, "bar": 15, "present": false }])
    );
    // The melody and the drums sit out the breakdown between two they play in.
    assert_eq!(answer["sitsOut"], true);
}

#[test]
fn a_named_drop_is_the_drop_and_a_silent_last_beat_is_a_drop_out_already() {
    let mut s = session();
    fixture(&mut s, "Drop", true);
    let answer = craft(&mut s);
    assert_eq!(answer["sections"][3]["kind"], "hook");
    assert_eq!(answer["drop"]["section"], 3);
    assert_eq!(answer["drop"]["named"], true);
    assert_eq!(
        answer["dropOuts"],
        json!([{ "before": 3, "bar": 15, "present": true }])
    );
}

#[test]
fn the_words_are_the_lyric_lanes_and_the_title_the_projects() {
    let mut s = session();
    let lead = fixture(&mut s, "Chorus", false);
    commit(&mut s, ops::rename_project("Night Drive"));
    let line = |bar: u64, text: &str| LyricLine {
        start_tick: bar * BAR,
        end_tick: (bar + 1) * BAR,
        text: text.to_owned(),
        syllables: Vec::new(),
    };
    commit(
        &mut s,
        ops::set_lyrics(LyricTrack {
            id: LyricTrackId::new(),
            linked_track_id: lead,
            name: "Words".into(),
            lines: vec![
                line(4, "we rise tonight"),
                line(5, "under the light"),
                line(16, "we rise tonight"),
                line(17, "under the light"),
            ],
        }),
    );
    let answer = craft(&mut s);
    assert_eq!(answer["words"], "Lead");
    assert_eq!(answer["title"], "Night Drive");
    // A line comes back word for word, and the lines rhyme.
    assert_eq!(check(&answer, "refrain")["outcome"], "pass");
    assert_eq!(check(&answer, "rhyme")["outcome"], "pass");
    assert_ne!(check(&answer, "syllables")["outcome"], "notGraded");
}

/// ⛔⛔ **WORDS PAST THE SONG'S BOUND ARE CUT AT A LINE, NEVER INSIDE A
/// CHARACTER** — `/code-review`, Phase M2 (A2-1).
///
/// ▶ The words were cut at byte 32,768 with a slice, and a byte inside a
/// three-byte kana is no place to cut a `String`: `song_craft` panicked inside
/// the session lock, which poisoned it — every later command, Save included,
/// then failed until the app was restarted. ⚠ 110 bars of あ, a hundred to a
/// line: 33,109 bytes, and byte 32,768 falls inside the 87th あ of bar 109.
#[test]
fn words_past_the_bound_are_cut_at_a_line_and_the_grade_still_answers() {
    let mut s = session();
    let lead = track(
        &mut s,
        "Lead",
        false,
        110 * BAR,
        &bars(0..110, |b| vec![(b * BAR, BAR, 60)]),
    );
    markers(&mut s, &[(0, "Verse")]);
    let line = "あ".repeat(100);
    commit(
        &mut s,
        ops::set_lyrics(LyricTrack {
            id: LyricTrackId::new(),
            linked_track_id: lead,
            name: "Words".into(),
            lines: (0..110)
                .map(|bar| LyricLine {
                    start_tick: bar * BAR,
                    end_tick: (bar + 1) * BAR,
                    text: line.clone(),
                    syllables: Vec::new(),
                })
                .collect(),
        }),
    );
    // ⚠ The fixture really is past the bound, and its cut really is mid-character.
    let joined = vec![line.as_str(); 110].join("\n");
    assert!(
        joined.len() > 32 * 1024 && !joined.is_char_boundary(32 * 1024),
        "the fixture was meant to cross the bound inside a character"
    );

    let answer = craft(&mut s);
    // ⛔ Graded, so the words the song carried passed its own bound
    // (`SongDoc::check`): over it, the answer would be `tooBig`.
    assert_eq!(answer["ungraded"], Value::Null, "{answer}");
    assert_ne!(answer["grade"], Value::Null);
    assert_eq!(answer["words"], "Lead");
    assert_ne!(check(&answer, "refrain")["outcome"], "notGraded");
}

// ── The names, pinned to the page's own types ──────────────────────────────

/// The field names of `export interface <name> {` in `src/score/lib/bridge-types.ts`:
/// one field a line, as that file writes them.
fn fields_of(name: &str) -> std::collections::BTreeSet<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../src/score/lib/bridge-types.ts");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let head = format!("export interface {name} {{");
    let at = text
        .find(&head)
        .unwrap_or_else(|| panic!("no `{head}` in bridge-types.ts"));
    let body = &text[at + head.len()..];
    let body = &body[..body.find("\n}").unwrap_or(body.len())];
    body.lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('*') && !line.starts_with("/*") && !line.starts_with("//"))
        .filter_map(|line| line.split_once(':'))
        .map(|(field, _)| field.trim_end_matches('?').to_owned())
        .filter(|field| !field.is_empty() && field.chars().all(char::is_alphanumeric))
        .collect()
}

fn keys(value: &Value) -> std::collections::BTreeSet<String> {
    value
        .as_object()
        .unwrap_or_else(|| panic!("not an object: {value}"))
        .keys()
        .cloned()
        .collect()
}

#[test]
fn the_answer_is_the_page_types_field_for_field() {
    let mut s = session();
    fixture(&mut s, "Chorus", false);
    let answer = craft(&mut s);
    assert_eq!(keys(&answer), fields_of("SongCraft"), "SongCraft");
    assert_eq!(
        keys(&answer["sections"][0]),
        fields_of("CraftSection"),
        "CraftSection"
    );
    assert_eq!(
        keys(&answer["parts"][0]),
        fields_of("CraftPart"),
        "CraftPart"
    );
    assert_eq!(keys(&answer["drop"]), fields_of("CraftDrop"), "CraftDrop");
    assert_eq!(
        keys(&answer["dropOuts"][0]),
        fields_of("CraftDropOut"),
        "CraftDropOut"
    );
}

#[test]
fn a_section_longer_than_a_clip_is_not_graded_and_named() {
    let mut s = session();
    track(
        &mut s,
        "Keys",
        false,
        130 * BAR,
        &[(0, BAR, 60), (129 * BAR, BAR, 62)],
    );
    markers(&mut s, &[(0, "Everything")]);
    let answer = craft(&mut s);
    assert_eq!(answer["grade"], Value::Null);
    assert_eq!(answer["ungraded"], "longSection");
    assert_eq!(answer["long"], "Everything");
    assert_eq!(answer["sections"][0]["known"], false);
}
