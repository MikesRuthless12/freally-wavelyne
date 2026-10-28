//! The pad planner's fixtures (roadmap TASK-252, PRD FR-139): grooves written from finger
//! drummers' common practice — a boom-bap groove, four on the floor, a trap hi-hat roll, a
//! one-bar tom fill and Day 1's pulse — each with the pad, the hand and the finger of every hit,
//! in both layouts. All must pass exactly; and over generated drums, no finger ever strikes
//! again inside its limit.
//!
//! ⛔ **A failing fixture is fixed in the planner, never by editing the fixture.**

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use wavelyne_score::drums::{playable, LANES};
use wavelyne_score::model::{Hand, PadFingers, PlayedNote, PPQ};
use wavelyne_score::padmap::Layout;
use wavelyne_score::sticking::pads::{plan, FINGER_MIN_MS, REACH};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    about: String,
    bpm: f32,
    /// Steps in the bar: 16 for sixteenths, 32 for thirty-seconds.
    steps: u32,
    fingers: PadFingers,
    /// Each note's bar, a step a character: `x` a hit.
    hits: BTreeMap<String, String>,
    /// Every hit as `step:pad:hand+finger`, in the plan's order (by time, then pad).
    default: Vec<String>,
    performance: Vec<String>,
}

fn fixtures() -> Vec<(String, Fixture)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pads");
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

/// The fixture's hits as notes: a step's length each, at velocity 100.
fn notes(fixture: &Fixture) -> Vec<PlayedNote> {
    let step = PPQ * 4 / fixture.steps;
    let mut out = Vec::new();
    for (note, bar) in &fixture.hits {
        let pitch: u8 = note.parse().unwrap();
        assert_eq!(
            bar.chars().count(),
            fixture.steps as usize,
            "{}: {note}'s bar",
            fixture.about
        );
        for (k, c) in bar.chars().enumerate() {
            if c == 'x' {
                out.push(PlayedNote {
                    id: u32::try_from(out.len()).unwrap(),
                    start_tick: u32::try_from(k).unwrap() * step,
                    len_ticks: step,
                    pitch,
                    vel: 100,
                    slide_to: None,
                    slide_ms: None,
                    slide_overlap_ticks: None,
                });
            }
        }
    }
    out
}

#[test]
fn every_fixture_is_fingered_as_a_finger_drummer_plays_it_in_both_layouts() {
    let all = fixtures();
    assert!(all.len() >= 5, "the five fixtures");
    for (name, fixture) in &all {
        let step = PPQ * 4 / fixture.steps;
        for (layout, want) in [
            (Layout::Default, &fixture.default),
            (Layout::Performance, &fixture.performance),
        ] {
            let planned = plan(&notes(fixture), layout, fixture.fingers, fixture.bpm);
            assert!(
                planned.unplayable.is_empty() && planned.off_pads.is_empty(),
                "{name}"
            );
            let got: Vec<String> = planned
                .events
                .iter()
                .map(|e| {
                    let hand = if e.hand == Hand::Left { 'L' } else { 'R' };
                    format!("{}:{}:{hand}{}", e.start_tick / step, e.pad, e.finger)
                })
                .collect();
            assert_eq!(&got, want, "{name} ({layout:?}): {}", fixture.about);
        }
    }
}

/// A small fixed generator: the same "random" drums on every run.
fn lcg(seed: &mut u64) -> u64 {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    *seed >> 33
}

#[test]
fn over_generated_drums_no_finger_strikes_again_inside_its_limit() {
    let mut seed = 0x5eed_u64;
    let notes_of: Vec<u8> = LANES
        .iter()
        .map(|&l| wavelyne_score::drums::gm_drum_note(l))
        .collect();
    for round in 0..200 {
        let bpm = 70.0 + (lcg(&mut seed) % 110) as f32;
        let mut notes = Vec::new();
        for k in 0..64u32 {
            for _ in 0..(lcg(&mut seed) % 4) {
                let pitch = notes_of[(lcg(&mut seed) as usize) % notes_of.len()];
                notes.push(PlayedNote {
                    id: u32::try_from(notes.len()).unwrap(),
                    start_tick: k * PPQ / 4,
                    len_ticks: PPQ / 4,
                    pitch,
                    vel: 1 + u8::try_from(lcg(&mut seed) % 127).unwrap(),
                    slide_to: None,
                    slide_ms: None,
                    slide_overlap_ticks: None,
                });
            }
        }
        notes.sort_by_key(|n| (n.start_tick, n.pitch));
        notes.dedup_by(|b, a| a.start_tick == b.start_tick && a.pitch == b.pitch);
        let ms = 60_000.0 / (f64::from(bpm) * f64::from(PPQ));
        for layout in [Layout::Default, Layout::Performance] {
            for fingers in [
                PadFingers::Index,
                PadFingers::Thumbs,
                PadFingers::IndexMiddle,
                PadFingers::Full,
            ] {
                let planned = plan(&notes, layout, fingers, bpm);
                let mut last: BTreeMap<(bool, u8), f64> = BTreeMap::new();
                let mut at: BTreeMap<(u32, bool), Vec<(u8, u8)>> = BTreeMap::new();
                for e in &planned.events {
                    let left = e.hand == Hand::Left;
                    let now = f64::from(e.start_tick) * ms;
                    let moment = at.entry((e.start_tick, left)).or_default();
                    // A layer sounds with the strike it shares (the kick and its sub-kick).
                    if moment.iter().any(|&(pad, f)| pad == e.pad && f == e.finger) {
                        continue;
                    }
                    if let Some(&t) = last.get(&(left, e.finger)) {
                        assert!(
                            now - t >= FINGER_MIN_MS - 1e-6,
                            "round {round} {layout:?} {fingers:?}: a finger again after {} ms",
                            now - t
                        );
                    }
                    last.insert((left, e.finger), now);
                    assert!(
                        !moment.iter().any(|&(_, f)| f == e.finger),
                        "two pads on one finger"
                    );
                    for &(pad, _) in moment.iter() {
                        let (a, b) = (usize::from(pad), usize::from(e.pad));
                        let apart = (a / 4).abs_diff(b / 4).max((a % 4).abs_diff(b % 4));
                        assert!(apart <= REACH + 1, "one hand {apart} pads apart");
                    }
                    moment.push((e.pad, e.finger));
                }
                // Playable drums are always playable on the pads with the mature fingers.
                if fingers == PadFingers::Full {
                    let kept = playable(&notes, bpm);
                    let on_pads = plan(&kept, layout, fingers, bpm);
                    let why: Vec<String> = on_pads
                        .unplayable
                        .iter()
                        .map(|&id| {
                            let n = kept.iter().find(|n| n.id == id).unwrap();
                            let with: Vec<String> = on_pads
                                .events
                                .iter()
                                .filter(|e| e.start_tick.abs_diff(n.start_tick) <= PPQ / 4)
                                .map(|e| {
                                    format!(
                                        "t{} {}@{}{:?}{}",
                                        e.start_tick, e.pitch, e.pad, e.hand, e.finger
                                    )
                                })
                                .collect();
                            format!("note {} at {} with {:?}", n.pitch, n.start_tick, with)
                        })
                        .collect();
                    assert!(
                        on_pads.unplayable.is_empty(),
                        "round {round} {layout:?} at {bpm} BPM: Playable drums unplayable: {why:#?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_lessons_sticking_is_kept() {
    let fixture = &fixtures()
        .into_iter()
        .find(|(n, _)| n == "pulse-one-index")
        .unwrap()
        .1;
    let notes = notes(fixture);
    // A single-stroke roll on the closed hat: right, left, right, left.
    let given: BTreeMap<u32, (Hand, Option<u8>)> = notes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            (
                n.id,
                (if i % 2 == 0 { Hand::Right } else { Hand::Left }, Some(2)),
            )
        })
        .collect();
    let planned = wavelyne_score::sticking::pads::plan_given(
        &notes,
        Layout::Default,
        PadFingers::Index,
        fixture.bpm,
        &given,
    );
    let hands: Vec<Hand> = planned.events.iter().map(|e| e.hand).collect();
    assert_eq!(
        hands,
        vec![Hand::Right, Hand::Left, Hand::Right, Hand::Left]
    );
}
