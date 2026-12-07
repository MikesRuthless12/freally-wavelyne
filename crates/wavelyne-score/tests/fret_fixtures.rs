//! The fretting planner's fixtures (roadmap TASK-075, PRD FR-058): passages written from
//! standard guitar pedagogy — the C major scale in open position, the A minor pentatonic box
//! at the 5th fret, the open chords E, A, D, G and C, the F and B♭ barres, and G major over two
//! octaves in 2nd position — each with the string, the fret and the finger of every note. All
//! must pass exactly; and a price taken away turns one red.
//!
//! A fixture (`tests/fixtures/frets/*.json`): its slices, a quarter note each, separated by
//! spaces, the notes of a chord joined with `+` (MIDI pitches); and for each, every note low to
//! high as `string:fret:finger[:barreTo]` — string 0 the low E, fret 0 open, finger 0 none.
//!
//! ⛔ **Written before the planner. A failing fixture is fixed in the planner's prices, never by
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
use wavelyne_score::arrange::guitar::GuitarStyle;
use wavelyne_score::frets::{plan_styled, Costs, COSTS};
use wavelyne_score::model::{
    Arrangement, InstrumentId, Origin, Part, PartAssignment, PartKind, PlayedNote, Scale, Voicing,
    PPQ,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    about: String,
    instrument: InstrumentId,
    style: String,
    slices: String,
    want: String,
}

fn style(name: &str) -> GuitarStyle {
    match name {
        "open" => GuitarStyle::Open,
        "rock" => GuitarStyle::Rock,
        "jazz" => GuitarStyle::Jazz,
        "funk" => GuitarStyle::Funk,
        other => panic!("no style {other}"),
    }
}

fn fixtures() -> Vec<(String, Fixture)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/frets");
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

/// The fixture's slices as one part, a quarter note each: Chords when any slice is a chord.
fn arrangement(fixture: &Fixture) -> Arrangement {
    let mut notes = Vec::new();
    let mut chordal = false;
    for (k, slice) in fixture.slices.split_whitespace().enumerate() {
        let pitches: Vec<u8> = slice.split('+').map(|p| p.parse().unwrap()).collect();
        chordal |= pitches.len() > 1;
        for pitch in pitches {
            let id = notes.len() as u32;
            notes.push(PlayedNote::new(id, k as u32 * PPQ, PPQ, pitch, 90));
        }
    }
    let kind = if chordal {
        PartKind::Chords
    } else {
        PartKind::Melody
    };
    let slices = fixture.slices.split_whitespace().count() as u32;
    Arrangement {
        id: 1,
        origin: Origin::Classic {
            id: "fixture".into(),
        },
        bpm: 90.0,
        time_sig: (4, 4),
        key_root: 0,
        scale: Scale::Major,
        bars: slices.div_ceil(4) as u16,
        ppq: PPQ,
        voicing: Voicing::Raw,
        parts: vec![Part::new(kind, notes)],
        loop_ticks: slices.div_ceil(4) * 4 * PPQ,
        lyrics: Vec::new(),
        drums: None,
    }
}

/// What the planner fretted, in the fixture's own words.
fn played(fixture: &Fixture, costs: &Costs) -> String {
    let a = arrangement(fixture);
    let kind = a.parts[0].kind;
    let assignment = PartAssignment {
        plays: vec![kind],
        ..PartAssignment::default_for(fixture.instrument)
    };
    let plan = plan_styled(&a, &assignment, style(&fixture.style), costs);
    assert!(
        plan.unreachable.is_empty(),
        "{}: {:?}",
        fixture.about,
        plan.unreachable
    );
    let pitch = |id: u32| a.parts[0].notes.iter().find(|n| n.id == id).unwrap().pitch;
    let mut slices: Vec<String> = Vec::new();
    for k in 0..fixture.slices.split_whitespace().count() as u32 {
        let mut here: Vec<_> = plan
            .frets
            .iter()
            .filter(|e| e.start_tick == k * PPQ)
            .collect();
        here.sort_by_key(|e| (pitch(e.note_id), e.string));
        let notes: Vec<String> = here
            .iter()
            .map(|e| match e.barre_to {
                Some(to) => format!("{}:{}:{}:{to}", e.string, e.fret, e.finger),
                None => format!("{}:{}:{}", e.string, e.fret, e.finger),
            })
            .collect();
        slices.push(notes.join("+"));
    }
    slices.join(" ")
}

#[test]
fn every_fixture_is_fretted_exactly() {
    let all = fixtures();
    assert_eq!(all.len(), 5, "the five passages of FR-058");
    let mut failed = Vec::new();
    for (name, fixture) in &all {
        let got = played(fixture, &COSTS);
        if got != fixture.want {
            failed.push(format!(
                "{name} ({})\n  want {}\n  got  {got}",
                fixture.about, fixture.want
            ));
        }
    }
    assert!(failed.is_empty(), "\n{}", failed.join("\n"));
}

/// The fixtures hold the prices: without the price of a stretch, or of an open string in a
/// closed style, the scale in 2nd position leaves its position — and a chord that is a table
/// shape is played as that shape whatever the prices say.
#[test]
fn a_price_taken_away_turns_a_fixture_red() {
    let all = fixtures();
    let fixture = |name: &str| &all.iter().find(|(n, _)| n == name).unwrap().1;
    let scale = fixture("g-major-2nd-position");
    for costs in [
        Costs {
            stretch: 0.0,
            ..COSTS
        },
        Costs {
            open_closed: 0.0,
            ..COSTS
        },
    ] {
        assert_ne!(played(scale, &costs), scale.want, "{costs:?}");
    }
    let chords = fixture("open-chords");
    let no_shapes = Costs {
        shape: 0.0,
        ..COSTS
    };
    assert_eq!(played(chords, &no_shapes), chords.want);
}
