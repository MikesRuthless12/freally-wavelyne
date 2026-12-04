//! The picking hand's fixtures (roadmap TASK-076, PRD FR-059): an eighth-note strum
//! D D U U D U, alternate-picked sixteenths, a Travis pattern and a slow melody (never a finger
//! twice running on one string) — every stroke's tick, its strings in the order struck, its
//! direction and what strikes. All must pass exactly.
//!
//! A fixture (`tests/fixtures/strokes/*.json`): the fretting hand's notes as
//! `tick length string:fret …` (one line a moment; string 0 the low E), how the hand plays
//! (`strum`, `pick`, `fingers`, `palmMute`), and each stroke as `tick strings direction by` —
//! the strings `0-5` low to high, `5-0` high to low, one string by its number, `-` a stroke
//! that misses.
//!
//! ⛔ **Written before the picking hand. A failing fixture is fixed in the code, never by
//! editing the fixture.**

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::fs;
use std::path::Path;

use serde::Deserialize;
use wavelyne_score::arrange::guitar::Picking;
use wavelyne_score::model::{FretEvent, StrokeEvent, PPQ};
use wavelyne_score::strokes::{strokes, strum_spread_ms};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    about: String,
    picking: String,
    events: Vec<String>,
    want: Vec<String>,
}

fn fixtures() -> Vec<(String, Fixture)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/strokes");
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
    let mut out = Vec::new();
    for line in &fixture.events {
        let mut words = line.split_whitespace();
        let tick: u32 = words.next().unwrap().parse().unwrap();
        let len: u32 = words.next().unwrap().parse().unwrap();
        for place in words {
            let (string, fret) = place.split_once(':').unwrap();
            out.push(FretEvent {
                note_id: out.len() as u32,
                start_tick: tick,
                len_ticks: len,
                string: string.parse().unwrap(),
                fret: fret.parse().unwrap(),
                finger: 0,
                barre_to: None,
                technique: "pick".into(),
                slide_from: None,
                slide_to: None,
                steps: Vec::new(),
            });
        }
    }
    out
}

fn picking(name: &str) -> Picking {
    match name {
        "strum" => Picking::Strum,
        "pick" => Picking::Pick,
        "fingers" => Picking::Fingers,
        "palmMute" => Picking::PalmMute,
        other => panic!("no picking {other}"),
    }
}

fn said(stroke: &StrokeEvent) -> String {
    let strings = match stroke.strings.as_slice() {
        [] => "-".to_owned(),
        [one] => one.to_string(),
        many => format!("{}-{}", many[0], many[many.len() - 1]),
    };
    format!(
        "{} {strings} {} {}",
        stroke.tick, stroke.direction, stroke.by
    )
}

#[test]
fn every_fixture_is_picked_exactly() {
    let all = fixtures();
    assert_eq!(all.len(), 5);
    let mut failed = Vec::new();
    for (name, fixture) in &all {
        let got: Vec<String> = strokes(
            &events(fixture),
            &|_| 96,
            picking(&fixture.picking),
            100.0,
            6,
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

/// PRD FR-064: a strum's strings 8–25 ms apart, the low string first down and the high first
/// up, each string's note named beside its time.
#[test]
fn a_strums_strings_sound_eight_to_twenty_five_ms_apart() {
    let all = fixtures();
    let (_, strum) = all.iter().find(|(n, _)| n == "strum-ddu-udu").unwrap();
    let ev = events(strum);
    for vel in [1u8, 64, 127] {
        let made = strokes(&ev, &|_| vel, Picking::Strum, 100.0, 6);
        let ms_per_tick = 60_000.0 / (100.0 * f64::from(PPQ));
        for s in made.iter().filter(|s| !s.strings.is_empty()) {
            assert_eq!(s.offsets.len(), s.strings.len());
            assert_eq!(s.notes.len(), s.strings.len());
            assert_eq!(s.offsets[0], 0);
            for w in s.offsets.windows(2) {
                let ms = f64::from(w[1] - w[0]) * ms_per_tick;
                assert!((7.0..=26.0).contains(&ms), "{ms} ms at {vel}");
            }
            let down = s.direction == "down";
            assert_eq!(s.strings[0], if down { 0 } else { 5 });
        }
        assert!(strum_spread_ms(vel, true) >= 8.0 && strum_spread_ms(vel, true) <= 25.0);
    }
}
