//! The bass fretting planner's fixtures (roadmap TASK-089, PRD FR-058): passages written from
//! standard bass pedagogy — E minor pentatonic in 7th position, a walking line in 1st position
//! and an octave funk line — each with the string, the fret and the finger of every note: one
//! finger a fret from the 5th fret up, the low positions' 1-2-4 spacing below it. All must pass
//! exactly; and a price taken away turns one red.
//!
//! A fixture (`tests/fixtures/bass/*.json`): its notes, a quarter note each, separated by
//! spaces (MIDI pitches); and for each, `string:fret:finger` — string 0 the lowest (the E, or
//! the low B on a 5-string), fret 0 open, finger 0 none. `strings` (4 or 5) chooses the neck.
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
use wavelyne_score::frets::{plan_styled, Costs, BASS_COSTS};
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
    #[serde(default)]
    strings: Option<u8>,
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
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bass");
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

/// The fixture's notes as the Bass part, a quarter note each.
fn arrangement(fixture: &Fixture) -> Arrangement {
    let notes: Vec<PlayedNote> = fixture
        .slices
        .split_whitespace()
        .enumerate()
        .map(|(k, p)| PlayedNote::new(k as u32, k as u32 * PPQ, PPQ, p.parse().unwrap(), 90))
        .collect();
    let slices = notes.len() as u32;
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
        parts: vec![Part::new(PartKind::Bass, notes)],
        loop_ticks: slices.div_ceil(4) * 4 * PPQ,
        lyrics: Vec::new(),
        drums: None,
    }
}

/// What the planner fretted, in the fixture's own words.
fn played(fixture: &Fixture, costs: &Costs) -> String {
    let a = arrangement(fixture);
    let assignment = PartAssignment {
        strings: fixture.strings.unwrap_or(4),
        ..PartAssignment::default_for(fixture.instrument)
    };
    let plan = plan_styled(&a, &assignment, style(&fixture.style), costs);
    assert!(
        plan.unreachable.is_empty(),
        "{}: {:?}",
        fixture.about,
        plan.unreachable
    );
    let mut frets = plan.frets.clone();
    frets.sort_by_key(|e| e.start_tick);
    frets
        .iter()
        .map(|e| format!("{}:{}:{}", e.string, e.fret, e.finger))
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn every_fixture_is_fretted_exactly() {
    let all = fixtures();
    assert!(all.len() >= 3, "the three passages of TASK-089");
    let mut failed = Vec::new();
    for (name, fixture) in &all {
        let got = played(fixture, &BASS_COSTS);
        if got != fixture.want {
            failed.push(format!(
                "{name} ({})\n  want {}\n  got  {got}",
                fixture.about, fixture.want
            ));
        }
    }
    assert!(failed.is_empty(), "\n{}", failed.join("\n"));
}

/// The fixtures hold the prices: without the price of a stretch the pentatonic leaves its
/// position's fingers; without the shape's reward the octave line plays a root with the little
/// finger and moves the hand inside the octave; without the price of a shift the walking line
/// leaves 1st position; without the guide finger's the upright moves inside a whole step.
#[test]
fn a_price_taken_away_turns_a_fixture_red() {
    let all = fixtures();
    let fixture = |name: &str| &all.iter().find(|(n, _)| n == name).unwrap().1;
    for (name, costs) in [
        (
            "e-minor-pentatonic-7th",
            Costs {
                stretch: 0.0,
                ..BASS_COSTS
            },
        ),
        (
            "octave-funk",
            Costs {
                shape: 0.0,
                ..BASS_COSTS
            },
        ),
        (
            "walking-1st-position",
            Costs {
                shift: 0.0,
                shift_fret: 0.0,
                ..BASS_COSTS
            },
        ),
        (
            "walking-half-and-1st-upright",
            Costs {
                guide: 0.0,
                ..BASS_COSTS
            },
        ),
    ] {
        let f = fixture(name);
        assert_ne!(played(f, &costs), f.want, "{name}: {costs:?}");
    }
}

/// A slapped funk line's soft, short notes are ghost notes (PRD FR-059): the fretting hand only
/// touches the string, and the plucking hand strikes it as it strikes its string.
#[test]
fn a_slapped_lines_soft_short_notes_are_ghosts() {
    let mut a = arrangement(&Fixture {
        about: String::new(),
        instrument: InstrumentId::SlapBass,
        style: "funk".into(),
        strings: None,
        slices: "28 28 40 28".into(),
        want: String::new(),
    });
    for n in &mut a.parts[0].notes {
        if n.id == 1 {
            n.vel = 40;
            n.len_ticks = PPQ / 4;
        }
    }
    let assignment = PartAssignment::default_for(InstrumentId::SlapBass);
    let plan = plan_styled(&a, &assignment, GuitarStyle::Funk, &BASS_COSTS);
    let technique: Vec<&str> = plan.frets.iter().map(|e| e.technique.as_str()).collect();
    assert_eq!(technique, ["pick", "ghost", "pick", "pick"]);
    let strokes: Vec<(&str, &str)> = plan
        .strokes
        .iter()
        .map(|s| (s.direction.as_str(), s.by.as_str()))
        .collect();
    assert_eq!(
        strokes,
        [("slap", "p"), ("ghost", "p"), ("pop", "i"), ("slap", "p")]
    );
}

/// A higher note on a lower string (the A string's 7th fret after the open D) is no shape, and
/// plans without a fault.
#[test]
fn a_higher_note_on_a_lower_string_plans() {
    let a = arrangement(&Fixture {
        about: String::new(),
        instrument: InstrumentId::PluckBass,
        style: "rock".into(),
        strings: None,
        slices: "38 40 38 40".into(),
        want: String::new(),
    });
    let assignment = PartAssignment::default_for(InstrumentId::PluckBass);
    let plan = plan_styled(&a, &assignment, GuitarStyle::Rock, &BASS_COSTS);
    assert_eq!(plan.frets.len(), 4);
}

/// The stage's review (2026-10-23): the upright bass plays below its thumb positions (TASK-094)
/// — a jazz line climbing to G3 is stopped at the 12th place at most, never on the D string's
/// 14th with the little finger; and a phrase reaching past G3 is played an octave down.
#[test]
fn the_upright_stays_below_its_thumb_positions() {
    use wavelyne_score::frets::bass::THUMB_POSITION;
    let line = |slices: &str| {
        arrangement(&Fixture {
            about: String::new(),
            instrument: InstrumentId::UprightBass,
            style: "jazz".into(),
            strings: None,
            slices: slices.into(),
            want: String::new(),
        })
    };
    let assignment = PartAssignment::default_for(InstrumentId::UprightBass);
    let a = line("43 45 47 48 50 52 54 55 54 52 50 48");
    let plan = plan_styled(&a, &assignment, GuitarStyle::Open, &BASS_COSTS);
    assert_eq!(plan.frets.len(), 12);
    let top = plan.frets.iter().map(|e| e.fret).max().unwrap();
    assert!(top <= THUMB_POSITION, "{:?}", plan.frets);
    let mut high = line("50 52 54 55 57 59 57 55");
    high.voicing = wavelyne_score::model::Voicing::Playable;
    wavelyne_score::arrange::bass::stage(&mut high, &assignment, &[]);
    let pitches: Vec<u8> = high.parts[0].notes.iter().map(|n| n.pitch).collect();
    assert_eq!(pitches, [38, 40, 42, 43, 45, 47, 45, 43]);
}
