//! The fretting hand's legato (roadmap TASK-077, PRD FR-067): fixtures from standard guitar
//! pedagogy — a hammer-on and pull-off trill on one string, a legato run through the A minor
//! pentatonic box, and a shift slide up the neck — each note's string, fret, finger and how it
//! is sounded. All must pass exactly.
//!
//! A fixture (`tests/fixtures/legato/*.json`): its notes, sixteenths at 100 BPM, as MIDI
//! pitches; where each is written (`string:fret`, as a lesson's TAB writes it); and for each,
//! `string:fret:finger:technique` — `pick`, `hammer`, `pull`, or `slide:<from fret>`.
//!
//! ⛔ **Written before the legato rules. A failing fixture is fixed in the planner, never by
//! editing the fixture.**

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;
use wavelyne_score::arrange::guitar::GuitarStyle;
use wavelyne_score::frets::{plan_given, COSTS};
use wavelyne_score::model::{
    ms_per_tick, Arrangement, InstrumentId, Origin, Part, PartAssignment, PartKind, PlayedNote,
    Scale, Voicing, PPQ,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    about: String,
    places: String,
    slices: String,
    want: String,
}

const SIXTEENTH: u32 = PPQ / 4;
const BPM: f32 = 100.0;

fn fixtures() -> Vec<(String, Fixture)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/legato");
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

fn line(fixture: &Fixture) -> (Arrangement, BTreeMap<u32, (u8, u8)>) {
    let notes: Vec<PlayedNote> = fixture
        .slices
        .split_whitespace()
        .enumerate()
        .map(|(k, p)| {
            PlayedNote::new(
                k as u32,
                k as u32 * SIXTEENTH,
                SIXTEENTH,
                p.parse().unwrap(),
                90,
            )
        })
        .collect();
    let given = fixture
        .places
        .split_whitespace()
        .enumerate()
        .map(|(k, at)| {
            let (s, f) = at.split_once(':').unwrap();
            (k as u32, (s.parse().unwrap(), f.parse().unwrap()))
        })
        .collect();
    let bars = (notes.len() as u32 * SIXTEENTH).div_ceil(4 * PPQ).max(1);
    let a = Arrangement {
        id: 1,
        origin: Origin::Classic {
            id: "fixture".into(),
        },
        bpm: BPM,
        time_sig: (4, 4),
        key_root: 9,
        scale: Scale::Major,
        bars: bars as u16,
        ppq: PPQ,
        voicing: Voicing::Raw,
        parts: vec![Part::new(PartKind::Melody, notes)],
        loop_ticks: bars * 4 * PPQ,
        lyrics: Vec::new(),
        drums: None,
    };
    (a, given)
}

#[test]
fn every_fixture_is_played_exactly() {
    let all = fixtures();
    assert_eq!(all.len(), 3);
    let mut failed = Vec::new();
    for (name, fixture) in &all {
        let (a, given) = line(fixture);
        let assignment = PartAssignment {
            plays: vec![PartKind::Melody],
            ..PartAssignment::default_for(InstrumentId::ElectricGuitar)
        };
        let plan = plan_given(&a, &assignment, GuitarStyle::Rock, &COSTS, &given);
        let got: Vec<String> = plan
            .frets
            .iter()
            .map(|e| {
                let mut word = format!("{}:{}:{}:{}", e.string, e.fret, e.finger, e.technique);
                if let Some(from) = e.slide_from {
                    word.push_str(&format!(":{from}"));
                }
                word
            })
            .collect();
        let got = got.join(" ");
        if got != fixture.want {
            failed.push(format!(
                "{name} ({})\n  want {}\n  got  {got}",
                fixture.about, fixture.want
            ));
        }
        // ⛔ A legato note is never picked (FR-059): the picking hand has no stroke for it.
        for e in plan.frets.iter().filter(|e| e.technique != "pick") {
            assert!(
                plan.strokes.iter().all(|s| !s.notes.contains(&e.note_id)),
                "{name}: a stroke for the {} at {}",
                e.technique,
                e.start_tick
            );
        }
    }
    assert!(failed.is_empty(), "\n{}", failed.join("\n"));
}

/// A slide's steps: one a fret crossed, the last on the slid-to note's onset, each after the
/// note slid from has begun — 30 ms a fret at most, never more than half of it.
#[test]
fn a_slide_steps_a_fret_at_a_time_onto_its_note() {
    let all = fixtures();
    let (_, slide) = all.iter().find(|(n, _)| n == "shift-slide").unwrap();
    let (a, given) = line(slide);
    let assignment = PartAssignment {
        plays: vec![PartKind::Melody],
        ..PartAssignment::default_for(InstrumentId::ElectricGuitar)
    };
    let plan = plan_given(&a, &assignment, GuitarStyle::Rock, &COSTS, &given);
    let slid = plan.frets.iter().find(|e| e.technique == "slide").unwrap();
    let from = plan
        .frets
        .iter()
        .rev()
        .find(|e| e.string == slid.string && e.start_tick < slid.start_tick)
        .unwrap();
    assert_eq!(slid.steps.len(), 2, "from the 4th fret to the 6th");
    assert_eq!(*slid.steps.last().unwrap(), slid.start_tick);
    assert!(slid.steps.windows(2).all(|w| w[0] < w[1]));
    assert!(slid.steps[0] > from.start_tick);
    let ms = f64::from(slid.start_tick - slid.steps[0]) * ms_per_tick(BPM);
    assert!(ms <= 30.0 * 2.0 + 1.0, "{ms} ms");
}

/// FR-067: a fast line's notes may be legato; the same line held long is picked note by note.
#[test]
fn a_slow_line_is_picked() {
    let all = fixtures();
    let (_, trill) = all.iter().find(|(n, _)| n == "trill").unwrap();
    let (mut a, given) = line(trill);
    for n in &mut a.parts[0].notes {
        n.start_tick *= 4;
        n.len_ticks *= 4;
    }
    a.loop_ticks *= 4;
    a.bars *= 4;
    let assignment = PartAssignment {
        plays: vec![PartKind::Melody],
        ..PartAssignment::default_for(InstrumentId::ElectricGuitar)
    };
    let plan = plan_given(&a, &assignment, GuitarStyle::Rock, &COSTS, &given);
    assert!(
        plan.frets.iter().all(|e| e.technique == "pick"),
        "quarter notes at 100 BPM"
    );
}

/// A slide close after the note it leaves, at the song's top: its steps stay between the two
/// onsets, never before the song or the note slid from.
#[test]
fn a_slide_close_after_its_note_steps_between_them() {
    use wavelyne_score::frets::slide_steps;
    use wavelyne_score::model::FretEvent;
    let note = |id: u32, start: u32, fret: u8, slide_from: Option<u8>| FretEvent {
        note_id: id,
        start_tick: start,
        len_ticks: 120,
        string: 3,
        fret,
        finger: 1,
        barre_to: None,
        technique: if slide_from.is_some() {
            "slide"
        } else {
            "pick"
        }
        .into(),
        slide_from,
        slide_to: None,
        steps: Vec::new(),
    };
    let mut frets = vec![note(0, 0, 2, None), note(1, 2, 7, Some(2))];
    slide_steps(&mut frets, 120.0);
    assert_eq!(frets[1].steps.len(), 5);
    assert!(
        frets[1].steps.iter().all(|&s| s <= 2) && frets[1].steps.windows(2).all(|w| w[0] <= w[1]),
        "{:?}",
        frets[1].steps
    );
}
