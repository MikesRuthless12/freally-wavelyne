//! ⛔⛔ **HANDSCORE'S PAGE, ANSWERED FROM WAVELYNE'S PROJECT AND TRANSPORT** —
//! TASK-351, TASK-366.
//!
//! The wire is Handscore's: `{ id, command, args }` in, `{ id, ok }` or
//! `{ id, error }` out, and nothing the page sends can make it panic. The three
//! commands Phase M2 answers read Wavelyne: `transport_get` its transport (one
//! clock — Handscore's did not come in), `arrangement_get` its MIDI tracks.
//!
//! ⛔ **And the names are pinned to the page's own types**, both ways, because
//! the page binds by hand: `src/score/lib/bridge-types.ts` (the replies) and
//! `src/bindings/score.ts` (the song inside one). A field renamed on one side
//! fails here instead of leaving a control bound to `undefined` — Handscore's
//! `wire_names.rs`, carried.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{json, Value};
use wavelyne_app::score::{keys, Bridge};
use wavelyne_app::session::Session;
use wavelyne_audio::engine::Observed;
use wavelyne_audio::transport::SUBTICKS_PER_TICK;
use wavelyne_project::project::{TempoCurve, TempoMark};
use wavelyne_project::source::MidiSource;
use wavelyne_project::template::Template;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId};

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

fn session() -> Session {
    Session::new(AuthorId::new(), &Template::factory(), 0, None)
}

fn still() -> Observed {
    Observed::default()
}

/// One request through the shipped bridge, the whole response as JSON.
fn ask_with(session: &mut Session, transport: &Observed, body: &[u8]) -> Value {
    let answer = Bridge::shipped().handle(body, session, transport, 1);
    assert!(!answer.committed, "Phase M2's commands only read");
    serde_json::to_value(answer.response)
        .unwrap_or_else(|error| panic!("a response is JSON: {error}"))
}

fn ask(session: &mut Session, transport: &Observed, command: &str) -> Value {
    let body = json!({ "id": 9, "command": command }).to_string();
    let reply = ask_with(session, transport, body.as_bytes());
    assert_eq!(reply["id"], 9, "the id comes back: {reply}");
    assert!(
        reply.get("error").is_none(),
        "{command} was refused: {reply}"
    );
    reply["ok"].clone()
}

fn commit(session: &mut Session, gesture: wavelyne_project::ops::Gesture) {
    if let Err(error) = session.commit(gesture, 1) {
        panic!("the fixture's gesture did not commit: {error}");
    }
}

// ── The wire ───────────────────────────────────────────────────────────────

#[test]
fn what_is_not_an_envelope_is_unreadable_and_answers_id_zero() {
    let mut session = session();
    for body in [
        &b"not json"[..],
        b"[1,2,3]",
        br#"{"command":"app_info"}"#,
        br#"{"id":-1,"command":"app_info"}"#,
        &[0xff, 0xfe, 0x00][..],
    ] {
        let reply = ask_with(&mut session, &still(), body);
        assert_eq!(reply["id"], 0, "{reply}");
        assert_eq!(reply["error"]["key"], keys::UNREADABLE, "{reply}");
    }
    let huge = format!(
        r#"{{"id":3,"command":"app_info","args":"{}"}}"#,
        "x".repeat(wavelyne_app::score::MAX_BODY_BYTES)
    );
    let reply = ask_with(&mut session, &still(), huge.as_bytes());
    assert_eq!(
        reply["error"]["key"],
        keys::UNREADABLE,
        "a body past the bound"
    );
}

#[test]
fn arguments_a_command_does_not_take_are_refused_and_null_is_none() {
    let mut session = session();
    let refused = ask_with(
        &mut session,
        &still(),
        br#"{"id":4,"command":"transport_get","args":{}}"#,
    );
    assert_eq!(
        refused["error"],
        json!({ "key": keys::BAD_ARGS, "args": { "command": "transport_get" } })
    );
    let taken = ask_with(
        &mut session,
        &still(),
        br#"{"id":5,"command":"transport_get","args":null}"#,
    );
    assert!(taken.get("ok").is_some(), "`null` is no arguments: {taken}");
}

#[test]
fn a_command_not_answered_is_refused_with_its_fate() {
    let mut session = session();
    let body = |command: &str| json!({ "id": 6, "command": command }).to_string();
    let generate = ask_with(&mut session, &still(), body("generate").as_bytes());
    assert_eq!(
        generate["error"],
        json!({ "key": keys::UNKNOWN_COMMAND, "args": { "command": "generate", "fate": "never" } })
    );
    // ⚠ An *wavelyne* row: by M2's end the grade and the intake answer, by
    // M4's the sheets and the Lyric Lane's words (`words_get`), and by M5's
    // every lesson's command (the flow takes last, 2026-11-04), so no
    // `m2-later`, `m4` or `m5` row is left unanswered to be the example. A
    // working song's title is the lesson project's own name, renamed by
    // Wavelyne's own rename.
    let title = ask_with(&mut session, &still(), body("song_title_set").as_bytes());
    assert_eq!(title["error"]["args"]["fate"], "wavelyne");
    let stage = ask_with(&mut session, &still(), body("instruments_list").as_bytes());
    assert_eq!(stage["error"]["args"]["fate"], "m3");
    let nobody = ask_with(&mut session, &still(), body("make_coffee").as_bytes());
    assert_eq!(
        nobody["error"],
        json!({ "key": keys::UNKNOWN_COMMAND, "args": { "command": "make_coffee" } })
    );
}

// ── app_info ────────────────────────────────────────────────────────────────

#[test]
fn app_info_tells_the_truth_about_this_build() {
    let mut session = session();
    let info = ask(&mut session, &still(), "app_info");
    assert_eq!(info["product"], "Freally Wavelyne");
    assert_eq!(info["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        info["build"],
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    );
    assert_eq!(info["surface"], "standalone");
}

// ── transport_get: one clock, Wavelyne's ───────────────────────────────────

#[test]
fn transport_get_reads_oscillates_transport_in_handscores_ticks() {
    let mut session = session();
    commit(&mut session, ops::set_tempo(90.0));
    // Three beats and half a tick in, rolling, wrapping a loop over bar 2.
    let transport = Observed {
        position: 3 * 960 * SUBTICKS_PER_TICK + SUBTICKS_PER_TICK / 2,
        rolling: true,
        looping: Some((BAR, 2 * BAR)),
        ..Observed::default()
    };
    let reply = ask(&mut session, &transport, "transport_get");
    assert_eq!(reply["playing"], true);
    // ⛔ Both sides are PPQ 960; the subticks are the fraction, not thrown away.
    assert_eq!(reply["tick"], 2880.5);
    assert_eq!(reply["bpm"], 90.0);
    assert_eq!(reply["loopStart"], BAR);
    assert_eq!(reply["loopTicks"], BAR);
    assert_eq!(reply["arrangementId"], session.serial().to_string());
}

#[test]
fn transport_get_follows_the_tempo_map_and_a_stopped_transport_has_no_loop() {
    let mut session = session();
    let mark = |tick: u64, bpm: f64| TempoMark {
        tick,
        bpm,
        curve: TempoCurve::Instant,
    };
    commit(
        &mut session,
        ops::set_tempo_map(vec![mark(0, 120.0), mark(BAR, 60.0)]),
    );
    let before = Observed {
        position: (BAR - 1) * SUBTICKS_PER_TICK,
        ..Observed::default()
    };
    let after = Observed {
        position: (BAR + 1) * SUBTICKS_PER_TICK,
        ..Observed::default()
    };
    assert_eq!(ask(&mut session, &before, "transport_get")["bpm"], 120.0);
    let reply = ask(&mut session, &after, "transport_get");
    assert_eq!(reply["bpm"], 60.0, "the tempo AT the playhead");
    assert_eq!(reply["playing"], false);
    assert_eq!(
        reply["loopTicks"], 0,
        "no loop the transport is wrapping at"
    );
}

#[test]
fn the_arrangement_id_moves_with_the_project_and_not_with_a_read() {
    let mut session = session();
    let first = ask(&mut session, &still(), "transport_get")["arrangementId"].clone();
    let again = ask(&mut session, &still(), "transport_get")["arrangementId"].clone();
    assert_eq!(first, again, "a read moves nothing");
    midi_track(&mut session, "Keys", false, 0, &[(0, 60)]);
    let changed = ask(&mut session, &still(), "transport_get")["arrangementId"].clone();
    assert_ne!(first, changed, "an edit is a new arrangement id");
    assert_eq!(
        ask(&mut session, &still(), "arrangement_get")["arrangement"]["id"],
        changed,
        "the id `transport_get` names is the arrangement's own"
    );
}

// ── arrangement_get: the MIDI tracks as Handscore's parts ──────────────────

/// A MIDI track named `name` with one pattern of `notes` (`(tick, pitch)`)
/// placed at `at`, as a drum kit when `kit`.
fn midi_track(session: &mut Session, name: &str, kit: bool, at: u64, notes: &[(u64, u8)]) {
    let author = AuthorId::nil();
    let mut track = Track::new(TrackKind::Midi, name);
    track.drum_kit = kit;
    let track_id = track.id;
    commit(session, ops::add_track(track));
    let mut pattern = MidiSource::empty(name, BAR);
    let source = pattern.id;
    for &(start, pitch) in notes {
        let note = ops::note(author, start, 480, pitch, 100);
        pattern.notes.insert(note.id, note);
    }
    commit(session, ops::add_midi_source(pattern));
    commit(session, ops::place_pattern(track_id, source, at, BAR, name));
}

#[test]
fn nothing_on_stage_is_handscores_own_nothing() {
    let mut session = session();
    // ⚠ A MIDI track with no note, and a kit full of them: neither is a part.
    midi_track(&mut session, "Empty", false, 0, &[]);
    midi_track(&mut session, "Drums", true, 0, &[(0, 36), (960, 38)]);
    let reply = ask(&mut session, &still(), "arrangement_get");
    assert_eq!(
        reply,
        json!({ "arrangement": null, "handPlan": null, "match": null })
    );
}

#[test]
fn the_midi_tracks_are_the_parts_in_order_and_kits_are_not() {
    let mut session = session();
    midi_track(
        &mut session,
        "Keys",
        false,
        0,
        &[(960, 64), (0, 60), (0, 60)],
    );
    midi_track(&mut session, "Drums", true, 0, &[(0, 36)]);
    // Placed at bar 2, so the song runs to the end of bar 3; one note off the
    // piano (C-1) the stage could not draw.
    midi_track(&mut session, "Sub", false, BAR, &[(0, 36), (0, 12)]);

    let reply = ask(&mut session, &still(), "arrangement_get");
    let arrangement = &reply["arrangement"];
    assert_eq!(arrangement["id"], session.serial().to_string());
    assert_eq!(arrangement["origin"], json!({ "type": "hand" }));
    assert_eq!(arrangement["voicing"], "raw");
    assert_eq!(arrangement["ppq"], 960);
    assert_eq!(arrangement["timeSig"], json!([4, 4]));
    assert_eq!(arrangement["bars"], 2);
    assert_eq!(arrangement["loopTicks"], 2 * BAR);
    assert_eq!(arrangement["scale"], "major");
    assert_eq!(reply["handPlan"], Value::Null);
    assert_eq!(reply["match"], Value::Null);

    let parts = arrangement["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 2, "the kit is not a part: {parts:?}");
    assert_eq!(parts[0]["kind"], "chords");
    assert_eq!(parts[0]["label"], "Keys");
    assert_eq!(parts[1]["kind"], "melody");
    assert_eq!(parts[1]["label"], "Sub");

    let notes = |part: &Value| -> Vec<(u64, u64)> {
        part["notes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| {
                (
                    n["startTick"].as_u64().unwrap(),
                    n["pitch"].as_u64().unwrap(),
                )
            })
            .collect()
    };
    // Sorted, and the doubled C4 is one note.
    assert_eq!(notes(&parts[0]), vec![(0, 60), (960, 64)]);
    // Where the clip PLAYS it, and the note off the piano left out.
    assert_eq!(notes(&parts[1]), vec![(BAR, 36)]);
    let ids: Vec<u64> = parts
        .iter()
        .flat_map(|part| part["notes"].as_array().unwrap().iter())
        .map(|n| n["id"].as_u64().unwrap())
        .collect();
    assert_eq!(
        ids,
        vec![0, 1, 2],
        "every note numbered once, across the parts"
    );
}

#[test]
fn a_fifth_midi_track_is_not_on_stage() {
    let mut session = session();
    for name in ["One", "Two", "Three", "Four", "Five"] {
        midi_track(&mut session, name, false, 0, &[(0, 60)]);
    }
    let reply = ask(&mut session, &still(), "arrangement_get");
    let kinds: Vec<&str> = reply["arrangement"]["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|part| part["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, vec!["chords", "melody", "counter", "bass"]);
}

// ── The names, pinned to the page's own types ──────────────────────────────

/// The repository's root, from this crate's manifest.
fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn read(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative))
        .unwrap_or_else(|_| panic!("{relative} is readable"))
}

/// The field names of `export interface <name> {` in a hand-written file.
fn interface_fields(text: &str, name: &str) -> BTreeSet<String> {
    let start = text
        .find(&format!("export interface {name} "))
        .unwrap_or_else(|| panic!("no interface {name}"));
    fields_in(&text[start..])
}

/// The field names of `export type <name> = {` in a ts-rs binding.
fn type_fields(text: &str, name: &str) -> BTreeSet<String> {
    let start = text
        .find(&format!("export type {name} = {{"))
        .unwrap_or_else(|| panic!("no type {name}"));
    fields_in(&text[start..])
}

/// The top-level `field:` names of the first `{ … }` in `text`.
fn fields_in(text: &str) -> BTreeSet<String> {
    let open = text
        .find('{')
        .unwrap_or_else(|| panic!("a type with no body"));
    let body = &text[open + 1..];
    let mut fields = BTreeSet::new();
    let mut depth = 0_i32;
    // ⚠ ts-rs writes several fields to a line and comments between them, so
    // the body is walked as text rather than line by line.
    let mut token = String::new();
    let mut in_comment = false;
    let chars: Vec<char> = body.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_comment {
            if c == '*' && chars.get(i + 1) == Some(&'/') {
                in_comment = false;
                i += 1;
            }
        } else if c == '/' && chars.get(i + 1) == Some(&'*') {
            in_comment = true;
            i += 1;
        } else if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '{' || c == '[' || c == '(' || c == '<' {
            depth += 1;
            token.clear();
        } else if c == '}' || c == ']' || c == ')' || c == '>' {
            if depth == 0 {
                break;
            }
            depth -= 1;
            token.clear();
        } else if c == ':' && depth == 0 {
            let name = token
                .trim()
                .trim_end_matches('?')
                .trim_matches('"')
                .to_owned();
            if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                fields.insert(name);
            }
            token.clear();
        } else if c == ',' || c == ';' || c == '\n' || c == '|' || c == '=' {
            token.clear();
        } else {
            token.push(c);
        }
        i += 1;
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
fn the_replies_are_the_page_types_field_for_field() {
    let types = read("src/score/lib/bridge-types.ts");
    let mut session = session();
    midi_track(&mut session, "Keys", false, 0, &[(0, 60)]);
    assert_eq!(
        keys_of(&ask(&mut session, &still(), "app_info")),
        interface_fields(&types, "AppInfo")
    );
    assert_eq!(
        keys_of(&ask(&mut session, &still(), "transport_get")),
        interface_fields(&types, "TransportState")
    );
    assert_eq!(
        keys_of(&ask(&mut session, &still(), "arrangement_get")),
        interface_fields(&types, "Loaded")
    );
    // ⛔ The track the stage follows (TASK-372), and the song inside its answer.
    let keys = session
        .project()
        .tracks()
        .into_iter()
        .find(|track| track.name == "Keys")
        .map(|track| track.id.to_string())
        .expect("the fixture's track");
    let body = json!({ "id": 9, "command": "stage_get", "args": { "trackId": keys } }).to_string();
    let followed = ask_with(&mut session, &still(), body.as_bytes())["ok"].clone();
    // ⚠ `tooMany` is optional on the answer: only a track past the stage's
    // bound answers it (R1-5, held whole in `the_stage_follows_one_track.rs`),
    // and this one-note track answers none.
    let mut wanted = interface_fields(&types, "StageAnswer");
    assert!(
        wanted.remove("tooMany"),
        "the page's StageAnswer lost tooMany"
    );
    assert_eq!(keys_of(&followed), wanted);
    assert_eq!(
        keys_of(&followed["song"]),
        interface_fields(&types, "StageSongAnswer")
    );
}

#[test]
fn the_arrangement_is_the_score_models_field_for_field() {
    let score = read("src/bindings/score.ts");
    let mut session = session();
    midi_track(&mut session, "Keys", false, 0, &[(0, 60)]);
    let reply = ask(&mut session, &still(), "arrangement_get");
    let arrangement = &reply["arrangement"];
    let part = &arrangement["parts"][0];

    // ⚠ `drums` is optional on the model and this answers none.
    let mut wanted = type_fields(&score, "Arrangement");
    wanted.remove("drums");
    assert_eq!(keys_of(arrangement), wanted, "Arrangement");
    let mut wanted = type_fields(&score, "ArrangementPart");
    wanted.remove("envelopes");
    assert_eq!(keys_of(part), wanted, "ArrangementPart");
    let mut wanted = type_fields(&score, "PlayedNote");
    wanted.remove("slideOverlapTicks");
    assert_eq!(keys_of(&part["notes"][0]), wanted, "PlayedNote");
    assert_eq!(
        keys_of(&part["sound"]),
        type_fields(&score, "StripSound"),
        "StripSound"
    );
    assert_eq!(
        keys_of(&part["compressor"]),
        type_fields(&score, "StripCompressor"),
        "StripCompressor"
    );
}

#[test]
fn the_neutral_compressor_is_the_score_models_own_default() {
    // ⛔ The copy in `score/stage.rs` against `impl Default for StripCompressor`
    // in `wavelyne-score`'s model, value by value.
    let model = read("crates/wavelyne-score/src/model.rs");
    let at = model
        .find("impl Default for StripCompressor")
        .expect("the model's compressor default");
    let body = &model[at..at + model[at..].find("\n}\n").unwrap()];
    let mut session = session();
    midi_track(&mut session, "Keys", false, 0, &[(0, 60)]);
    let reply = ask(&mut session, &still(), "arrangement_get");
    let compressor = &reply["arrangement"]["parts"][0]["compressor"];
    let mut seen = 0;
    for line in body.lines() {
        let Some((field, value)) = line.trim().trim_end_matches(',').split_once(':') else {
            continue;
        };
        let camel: String = field
            .split('_')
            .enumerate()
            .map(|(i, word)| {
                if i == 0 {
                    word.to_owned()
                } else {
                    word[..1].to_uppercase() + &word[1..]
                }
            })
            .collect();
        let value = value.trim();
        let expected: Value = match value {
            "true" => json!(true),
            "false" => json!(false),
            number => json!(number
                .parse::<f64>()
                .unwrap_or_else(|_| panic!("{field}: {number}"))),
        };
        let found = &compressor[&camel];
        assert!(
            found == &expected || (found.as_f64().is_some() && found.as_f64() == expected.as_f64()),
            "{camel}: the model's default is {expected}, the bridge answers {found}"
        );
        seen += 1;
    }
    assert_eq!(seen, 8, "every one of the compressor's fields was compared");
}
