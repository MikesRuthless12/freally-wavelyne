//! The fingering fixtures (roadmap TASK-036, PRD FR-016): our own passages,
//! written from standard pedagogy — the scales, triads and their inversions,
//! an arpeggio, octaves, five-finger patterns and repeated notes — each with
//! the fingering every method teaches. All must pass exactly.
//!
//! ⛔ **A failing fixture is fixed in the cost model, never by editing the
//! fixture.**

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::fs;
use std::path::Path;

use serde::Deserialize;
use wavelyne_score::hands::fingering::finger;
use wavelyne_score::hands::PlanNote;
use wavelyne_score::model::{Hand, PartKind};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    about: String,
    hand: String,
    /// The keys struck together, low to high, a quarter note each.
    slices: Vec<Vec<u8>>,
    /// The fingers on those keys, in the same order.
    fingers: Vec<Vec<u8>>,
}

fn fixtures() -> Vec<(String, Fixture)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fingering");
    let mut out: Vec<(String, Fixture)> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .map(|path| {
            let text = fs::read_to_string(&path).unwrap();
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            let fixture = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
            (name, fixture)
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// The fingers the planner chooses for `fixture`, slice by slice.
fn planned(fixture: &Fixture) -> Vec<Vec<u8>> {
    let hand = match fixture.hand.as_str() {
        "right" => Hand::Right,
        "left" => Hand::Left,
        other => panic!("no hand {other}"),
    };
    let mut notes = Vec::new();
    for (k, slice) in fixture.slices.iter().enumerate() {
        for &pitch in slice {
            notes.push(PlanNote {
                id: notes.len() as u32,
                part: PartKind::Melody,
                start: k as u32 * 480,
                len: 480,
                pitch,
                vel: 90,
            });
        }
    }
    // Every passage starts on its key's tonic.
    let tonic = fixture
        .slices
        .first()
        .and_then(|s| s.first())
        .map(|p| p % 12);
    let fingered = finger(&notes, hand, tonic);
    let mut at = 0;
    fixture
        .slices
        .iter()
        .map(|slice| {
            let out = slice
                .iter()
                .map(|_| {
                    let f = fingered.fingers[at].unwrap_or(0);
                    at += 1;
                    f
                })
                .collect();
            out
        })
        .collect()
}

#[test]
fn every_fixture_is_fingered_as_the_methods_teach() {
    let fixtures = fixtures();
    assert!(fixtures.len() >= 24, "the suite is all there");
    let mut wrong = Vec::new();
    for (name, fixture) in &fixtures {
        assert_eq!(fixture.slices.len(), fixture.fingers.len(), "{name}");
        let got = planned(fixture);
        if got != fixture.fingers {
            wrong.push(format!(
                "{name} ({}):\n    want {:?}\n    got  {:?}",
                fixture.about, fixture.fingers, got
            ));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// PRD FR-016: ≤ 2 ms a bar a hand. Sixteen bars of sixteenth notes, the
/// right hand.
#[test]
fn a_bar_is_fingered_in_under_two_milliseconds() {
    let steps = [0u8, 2, 4, 5, 7, 9, 11, 12, 14, 12, 11, 9, 7, 5, 4, 2];
    let notes: Vec<PlanNote> = (0..16 * 16)
        .map(|i| PlanNote {
            id: i,
            part: PartKind::Melody,
            start: i * 240,
            len: 240,
            pitch: 60 + steps[i as usize % 16],
            vel: 90,
        })
        .collect();
    let started = std::time::Instant::now();
    let fingered = finger(&notes, Hand::Right, Some(0));
    let per_bar = started.elapsed().as_secs_f64() * 1000.0 / 16.0;
    assert!(fingered.fingers.iter().all(Option::is_some));
    assert!(per_bar < 2.0, "{per_bar:.3} ms a bar");
}
