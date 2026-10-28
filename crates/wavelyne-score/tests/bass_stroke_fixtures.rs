//! The bassist's plucking hand's fixtures (roadmap TASK-090, PRD FR-059): fingerstyle index
//! and middle with a rake, a slap octave pattern, a funk slap line with ghost notes and an
//! upright's pizzicato walk — every stroke's tick, its string, its stroke and what strikes it.
//! All must pass exactly.
//!
//! A fixture (`tests/fixtures/bass_strokes/*.json`): the fretting hand's notes as
//! `tick length string:fret[:x]` (one a line; string 0 the lowest, `x` a ghost note — the
//! fretting hand only touching the string), how the hand plays (`fingerBass`, `slap`,
//! `pizzicato`), the neck's strings, and each stroke as `tick string stroke by`.
//!
//! ⛔ **Written before the plucking hand. A failing fixture is fixed in the code, never by
//! editing the fixture.**

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::fs;
use std::path::Path;

use wavelyne_score::arrange::guitar::Picking;
use wavelyne_score::model::{FretEvent, StrokeEvent};
use wavelyne_score::strokes::strokes;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    about: String,
    picking: String,
    strings: usize,
    events: Vec<String>,
    want: Vec<String>,
}

fn fixtures() -> Vec<(String, Fixture)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bass_strokes");
    let mut files: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let text = fs::read_to_string(&p).unwrap();
            (
                p.file_stem().unwrap().to_string_lossy().into_owned(),
                serde_json::from_str(&text).unwrap(),
            )
        })
        .collect()
}

fn events(fixture: &Fixture) -> Vec<FretEvent> {
    fixture
        .events
        .iter()
        .enumerate()
        .map(|(id, line)| {
            let mut words = line.split_whitespace();
            let tick: u32 = words.next().unwrap().parse().unwrap();
            let len: u32 = words.next().unwrap().parse().unwrap();
            let mut place = words.next().unwrap().split(':');
            let string = place.next().unwrap().parse().unwrap();
            let fret = place.next().unwrap().parse().unwrap();
            let ghost = place.next() == Some("x");
            FretEvent {
                note_id: id as u32,
                start_tick: tick,
                len_ticks: len,
                string,
                fret,
                finger: 0,
                barre_to: None,
                technique: if ghost { "ghost" } else { "pick" }.into(),
                slide_from: None,
                slide_to: None,
                steps: Vec::new(),
            }
        })
        .collect()
}

fn picking(name: &str) -> Picking {
    match name {
        "fingerBass" => Picking::FingerBass,
        "slap" => Picking::Slap,
        "pizzicato" => Picking::Pizzicato,
        other => panic!("no picking {other}"),
    }
}

fn said(stroke: &StrokeEvent) -> String {
    let strings: Vec<String> = stroke.strings.iter().map(u8::to_string).collect();
    format!(
        "{} {} {} {}",
        stroke.tick,
        strings.join("+"),
        stroke.direction,
        stroke.by
    )
}

#[test]
fn every_fixture_is_plucked_exactly() {
    let all = fixtures();
    assert_eq!(all.len(), 4);
    let mut failed = Vec::new();
    for (name, fixture) in &all {
        let got: Vec<String> = strokes(
            &events(fixture),
            &|_| 96,
            picking(&fixture.picking),
            100.0,
            fixture.strings,
        )
        .iter()
        .map(said)
        .collect();
        if got != fixture.want {
            failed.push(format!(
                "{name} ({})\n  want {:?}\n  got  {got:?}",
                fixture.about, fixture.want
            ));
        }
    }
    assert!(failed.is_empty(), "\n{}", failed.join("\n"));
}

/// On the 5-string the thumb slaps the three low strings (B, E and A) and the fingers pop the
/// top two, as on the 4-string's E and A against its D and G.
#[test]
fn the_5_strings_thumb_slaps_its_three_low_strings() {
    let ev: Vec<FretEvent> = (0u8..5)
        .map(|s| FretEvent {
            note_id: u32::from(s),
            start_tick: u32::from(s) * 960,
            len_ticks: 480,
            string: s,
            fret: 0,
            finger: 0,
            barre_to: None,
            technique: "pick".into(),
            slide_from: None,
            slide_to: None,
            steps: Vec::new(),
        })
        .collect();
    let made = strokes(&ev, &|_| 96, Picking::Slap, 100.0, 5);
    let kinds: Vec<&str> = made.iter().map(|s| s.direction.as_str()).collect();
    assert_eq!(kinds, ["slap", "slap", "slap", "pop", "pop"]);
}
