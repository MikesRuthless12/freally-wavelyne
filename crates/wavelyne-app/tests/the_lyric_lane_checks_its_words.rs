//! ⛔⛔ **THE LYRIC LANE'S CHECKS, READ FROM ITS OWN SHEET** — TASK-395,
//! FR-109 (Freally Handscore's FR-091, FR-128, FR-130).
//!
//! `lyrics_craft` answers, for one track's lyric sheet: each line's fit to the
//! track's notes inside its own span (`-` splits, `_` holds), where its
//! syllables go (one tick per syllable, its note's onset — what the lane's
//! split writes, so ticks stay the truth), the stressed syllables, each line
//! end's rhyme and its section's scheme (a section is a marker's), and the flow
//! grid and pocket from the syllables as the sheet stores them. ⛔ An analysis:
//! it never commits.

use serde_json::{json, Value};
use wavelyne_app::lyrics::{self, LyricEdit};
use wavelyne_app::score::{keys, Bridge};
use wavelyne_app::session::Session;
use wavelyne_audio::engine::Observed;
use wavelyne_project::lyrics::LyricSyllable;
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

/// A track of `kind` with one pattern of `notes` (`(tick, pitch)`, a beat
/// long each … minus a little) when it is MIDI.
fn track(session: &mut Session, kind: TrackKind, notes: &[(u64, u8)]) -> TrackId {
    let made = Track::new(kind, "Lead");
    let id = made.id;
    commit(session, ops::add_track(made));
    if kind == TrackKind::Midi {
        let mut pattern = MidiSource::empty("Lead", BAR * 4);
        let source = pattern.id;
        for &(start, pitch) in notes {
            let note = ops::note(AuthorId::nil(), start, 480, pitch, 100);
            pattern.notes.insert(note.id, note);
        }
        commit(session, ops::add_midi_source(pattern));
        commit(session, ops::place_pattern(id, source, 0, BAR * 4, "Lead"));
    }
    id
}

/// One lyric edit through the lane's own seam.
fn edit(session: &mut Session, track: TrackId, edit: &LyricEdit) {
    let gesture = lyrics::gesture(session.project(), &track.to_string(), edit)
        .unwrap_or_else(|why| panic!("the seam refused {edit:?}: {why}"));
    commit(session, gesture);
}

/// A sheet on `track` of `lines` (`(from, to, text)`).
fn sheet(session: &mut Session, track: TrackId, lines: &[(u64, u64, &str)]) {
    edit(
        session,
        track,
        &LyricEdit::Link {
            name: "Verse".into(),
        },
    );
    for &(start_tick, end_tick, text) in lines {
        edit(
            session,
            track,
            &LyricEdit::AddLine {
                start_tick,
                end_tick,
                text: text.into(),
            },
        );
    }
}

/// `lyrics_craft` for `track`, through the shipped bridge.
fn craft(session: &mut Session, track: TrackId) -> Value {
    let body =
        json!({ "id": 3, "command": "lyrics_craft", "args": { "track": track.to_string() } });
    let answer = Bridge::shipped().handle(
        body.to_string().as_bytes(),
        session,
        &Observed::default(),
        1,
    );
    assert!(!answer.committed, "⛔ the checks are a read");
    let reply = serde_json::to_value(answer.response)
        .unwrap_or_else(|error| panic!("a response is JSON: {error}"));
    assert!(reply.get("error").is_none(), "refused: {reply}");
    reply["ok"].clone()
}

#[test]
fn a_line_fits_the_notes_its_span_covers_and_says_where_its_syllables_go() {
    let mut session = session();
    let lead = track(
        &mut session,
        TrackKind::Midi,
        &[(0, 60), (BEAT, 62), (2 * BEAT, 64), (3 * BEAT, 65)],
    );
    sheet(
        &mut session,
        lead,
        &[(0, BAR, "Hel-lo dark_"), (BAR, 2 * BAR, "my old friend")],
    );
    let read = craft(&mut session, lead);
    assert_eq!(read["notes"], true, "{read}");
    let first = &read["lines"][0];
    // Three syllables and a hold ask four notes, and the bar has four.
    assert_eq!(first["asks"], 4, "{first}");
    assert_eq!(first["notes"], 4);
    assert_eq!(first["fit"], json!({ "kind": "fits" }));
    // ⛔ One tick per SUNG syllable — the hold takes the fourth note, no tick.
    assert_eq!(first["place"], json!([0, BEAT, 2 * BEAT]));
    assert_eq!(first["fitted"], false, "nothing split yet");
    // ⛔ What does not fit is said, never forced: no notes under line two.
    let second = &read["lines"][1];
    assert_eq!(
        second["fit"],
        json!({ "kind": "long", "by": 3 }),
        "{second}"
    );
    assert_eq!(second["place"], json!([]));

    // The lane's split writes those ticks — and then the line reads as fitted.
    edit(
        &mut session,
        lead,
        &LyricEdit::SplitSyllables {
            line: 0,
            syllables: vec![
                LyricSyllable {
                    tick: 0,
                    text: "Hel".into(),
                },
                LyricSyllable {
                    tick: BEAT,
                    text: "lo ".into(),
                },
                LyricSyllable {
                    tick: 2 * BEAT,
                    text: "dark".into(),
                },
            ],
        },
    );
    let read = craft(&mut session, lead);
    assert_eq!(read["lines"][0]["fitted"], true, "{read}");

    // ⛔ The flow grid reads the STORED syllables: cells 0, 4 and 8 of bar 0.
    let bar = &read["flow"][0];
    assert_eq!(bar["bar"], 0, "{bar}");
    let cells: Vec<(u64, String)> = bar["cells"]
        .as_array()
        .expect("cells")
        .iter()
        .map(|cell| {
            (
                cell["cell"].as_u64().unwrap_or(99),
                cell["text"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        cells,
        vec![(0, "Hel".into()), (4, "lo".into()), (8, "dark".into())]
    );
    assert_eq!(bar["syllables"], 3);
    assert_eq!(bar["endsOnFour"], false, "the last lands on beat three");
    // Every syllable on the grid: the pocket is on it.
    assert_eq!(read["pocket"], json!({ "lean": 0.0, "off": 0.0 }));
    assert_eq!(read["meter"], json!([4, 4]));
}

#[test]
fn stresses_rhymes_and_schemes_are_read_from_the_words_a_section_a_marker() {
    let mut session = session();
    let lead = track(&mut session, TrackKind::Audio, &[]);
    sheet(
        &mut session,
        lead,
        &[
            (0, BAR, "to-night I saw the light"),
            (BAR, 2 * BAR, "I lost the day"),
            (2 * BAR, 3 * BAR, "deep in the night"),
            (3 * BAR, 4 * BAR, "I lost my way"),
        ],
    );
    let read = craft(&mut session, lead);
    // ⚠ An audio vocal plays no notes: no fit is claimed for its lines.
    assert_eq!(read["notes"], false, "{read}");
    assert_eq!(read["lines"][0]["fit"], Value::Null);
    assert_eq!(read["lines"][0]["place"], json!([]));
    // ⛔ "to-NIGHT": the dictionary stresses its second syllable.
    assert_eq!(
        read["lines"][0]["stressed"],
        json!([1]),
        "{}",
        read["lines"][0]
    );
    // One section with no markers, and its scheme.
    assert_eq!(
        read["sections"],
        json!([{ "first": 0, "last": 3, "name": null, "scheme": "ABAB" }])
    );
    assert_eq!(
        read["lines"][2]["rhyme"],
        json!({ "kind": "perfect", "with": 0 }),
        "night rhymes with light"
    );
    assert_eq!(
        read["lines"][3]["rhyme"],
        json!({ "kind": "perfect", "with": 1 })
    );
    assert_eq!(read["lines"][3]["letter"], "B");

    // ⛔ A marker opens a section: the lines past it rhyme among themselves.
    commit(
        &mut session,
        ops::set_markers(vec![Marker {
            tick: 2 * BAR,
            name: "Chorus".into(),
            color: 0,
            action: wavelyne_project::project::MarkerAction::None,
        }]),
    );
    let read = craft(&mut session, lead);
    assert_eq!(
        read["sections"],
        json!([
            { "first": 0, "last": 1, "name": null, "scheme": "XX" },
            { "first": 2, "last": 3, "name": "Chorus", "scheme": "XX" },
        ]),
        "{read}"
    );
    assert_eq!(
        read["lines"][2]["rhyme"],
        Value::Null,
        "light is in another section"
    );
}

/// ⛔ **The checks read the notes the track's sheet shows** (SIMP#10): the
/// stage's own reading (`stage::notes_on`, the piano's keys for a melodic
/// track), so the lane and the sheet number one track's notes alike. ⚠ A
/// keyswitch below the piano's lowest key is no note a line is sung on.
#[test]
fn the_checks_read_the_notes_the_sheet_shows() {
    let mut session = session();
    let lead = track(
        &mut session,
        TrackKind::Midi,
        &[(0, 60), (BEAT, 62), (2 * BEAT, 5)],
    );
    sheet(&mut session, lead, &[(0, BAR, "la la")]);
    let read = craft(&mut session, lead);
    let first = &read["lines"][0];
    assert_eq!(
        first["notes"], 2,
        "⛔ a note the sheet does not show: {first}"
    );
    assert_eq!(first["fit"], json!({ "kind": "fits" }));

    let body = json!({
        "id": 5,
        "command": "sheets_get",
        "args": { "trackIds": [lead.to_string()] },
    });
    let answer = Bridge::shipped().handle(
        body.to_string().as_bytes(),
        &mut session,
        &Observed::default(),
        1,
    );
    let reply = serde_json::to_value(answer.response).expect("JSON");
    let shown = reply["ok"]["tracks"][0]["sheet"]["notes"]
        .as_array()
        .map_or(0, Vec::len);
    assert_eq!(shown, 2, "the sheet shows the same two: {reply}");
}

/// ⛔ **A section is a NAMED marker's, by the grade's own rule** (REUSE#26,
/// `score::grade`): a marker with no name opens nothing, and a name is read
/// trimmed.
#[test]
fn an_unnamed_marker_opens_no_section() {
    let mut session = session();
    let lead = track(&mut session, TrackKind::Audio, &[]);
    sheet(
        &mut session,
        lead,
        &[
            (0, BAR, "to-night I saw the light"),
            (BAR, 2 * BAR, "I lost the day"),
            (2 * BAR, 3 * BAR, "deep in the night"),
            (3 * BAR, 4 * BAR, "I lost my way"),
        ],
    );
    commit(
        &mut session,
        ops::set_markers(vec![
            Marker {
                tick: BAR,
                name: "   ".into(),
                color: 0,
                action: wavelyne_project::project::MarkerAction::None,
            },
            Marker {
                tick: 2 * BAR,
                name: " Chorus ".into(),
                color: 0,
                action: wavelyne_project::project::MarkerAction::None,
            },
        ]),
    );
    let read = craft(&mut session, lead);
    assert_eq!(
        read["sections"],
        json!([
            { "first": 0, "last": 1, "name": null, "scheme": "XX" },
            { "first": 2, "last": 3, "name": "Chorus", "scheme": "XX" },
        ]),
        "{read}"
    );
}

#[test]
fn a_track_with_no_words_answers_an_empty_sheet_and_bad_arguments_are_refused() {
    let mut session = session();
    let lead = track(&mut session, TrackKind::Midi, &[(0, 60)]);
    let read = craft(&mut session, lead);
    assert_eq!(read["sheet"], Value::Null, "{read}");
    assert_eq!(read["lines"], json!([]));

    for args in [
        json!({}),
        json!({ "track": "not a track" }),
        json!({ "track": TrackId::new().to_string() }),
        json!({ "track": lead.to_string(), "more": 1 }),
    ] {
        let body = json!({ "id": 4, "command": "lyrics_craft", "args": args });
        let answer = Bridge::shipped().handle(
            body.to_string().as_bytes(),
            &mut session,
            &Observed::default(),
            1,
        );
        let reply = serde_json::to_value(answer.response).expect("JSON");
        assert_eq!(reply["error"]["key"], keys::BAD_ARGS, "{reply}");
    }
}
