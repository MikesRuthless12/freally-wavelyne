//! Finger-drumming exercises (PRD FR-143): a drum pattern's grid lines made into the Drums
//! part's hits — on the pieces both pad layouts carry, with their accents, ghost notes and
//! sticking — and a take checked by pad, in time, and by weight.

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_score::follow::checks::{self, Miss};
use wavelyne_score::follow::feedback;
use wavelyne_score::follow::timeline::{expected, Clock};
use wavelyne_score::follow::{timed, Played};
use wavelyne_score::lessons::day::{Check, Exercise, Hands};
use wavelyne_score::lessons::realize::{realize, Drummer, RealizeError};
use wavelyne_score::lessons::song::{cut, song};
use wavelyne_score::model::{Hand, PadFingers, PPQ};
use wavelyne_score::padmap::Layout;

fn exercise(toml: &str) -> Exercise {
    toml::from_str(toml).expect("an exercise reads")
}

const BACKBEAT: &str = r#"id = "backbeat"
tempo = 90
fingers = "index"
pads = { kick = "x...|....|x...|....", snare = "....|X...|....|X...", hat = "x.x.|x.g.|x.x.|x.x." }"#;

#[test]
fn a_grid_is_hits_on_its_steps_each_on_a_pad_in_both_layouts() {
    let score = realize(&exercise(BACKBEAT), 1).unwrap();
    assert_eq!(score.drummer, Some(Drummer::Pads(PadFingers::Index)));
    let hits: Vec<(u32, u8, bool, bool)> = score
        .right
        .iter()
        .map(|n| (n.start, n.pitches[0], n.accent, n.ghost))
        .collect();
    let s = PPQ / 4;
    assert_eq!(
        hits,
        [
            (0, 36, false, false),
            (0, 42, false, false),
            (2 * s, 42, false, false),
            (4 * s, 38, true, false),
            (4 * s, 42, false, false),
            (6 * s, 42, false, true),
            (8 * s, 36, false, false),
            (8 * s, 42, false, false),
            (10 * s, 42, false, false),
            (12 * s, 38, true, false),
            (12 * s, 42, false, false),
            (14 * s, 42, false, false),
        ]
    );
    assert_eq!(score.length, 4 * PPQ);
    // ⛔ Every piece a grid names is on a pad in both layouts: a pad's note is the hit's note.
    for layout in [Layout::Default, Layout::Performance] {
        for n in &score.right {
            assert!(layout.notes().contains(&n.pitches[0]), "{layout:?} {n:?}");
        }
    }
}

#[test]
fn a_grid_says_what_is_wrong_with_it() {
    let bad = |pads: &str| {
        realize(
            &exercise(&format!("id = \"b\"\ntempo = 90\npads = {pads}")),
            1,
        )
    };
    assert!(matches!(
        bad(r#"{ kick = "x..y" , steps = 4 }"#),
        Err(RealizeError::Pads(_))
    ));
    assert!(matches!(
        bad(r#"{ kick = "x...", snare = "x.......", steps = 4 }"#),
        Err(RealizeError::Pads(_))
    ));
    assert!(matches!(
        bad(r#"{ kick = "x.x", steps = 4 }"#),
        Err(RealizeError::Pads(_))
    ));
    assert!(matches!(
        bad(r#"{ snare = "xxxx", steps = 4, sticking = "R L R" }"#),
        Err(RealizeError::Pads(_))
    ));
    assert!(matches!(
        bad(r#"{ snare = "xxxx", steps = 4, sticking = "R L R Q" }"#),
        Err(RealizeError::Pads(_))
    ));
    assert!(matches!(bad(r#"{ steps = 4 }"#), Err(RealizeError::Source)));
}

#[test]
fn a_paradiddle_is_struck_with_its_sticking_and_its_fingers() {
    let e = exercise(
        r#"id = "paradiddle"
tempo = 70
pads = { snare = "xxxxxxxx", steps = 8, sticking = "RLRR L2RLL" }"#,
    );
    let score = realize(&e, 1).unwrap();
    let played = song(&cut(&score, Hands::Both, None), "day-020/paradiddle", 70.0);
    assert!(played.arrangement.parts.is_empty());
    let drums = played.arrangement.drums.as_ref().unwrap();
    assert!(drums.played, "a pattern played in is never thinned");
    assert_eq!(drums.notes.len(), 8);
    let given: Vec<(Hand, Option<u8>)> = played.given.values().copied().collect();
    use Hand::{Left as L, Right as R};
    assert_eq!(
        given,
        [
            (R, None),
            (L, None),
            (R, None),
            (R, None),
            (L, Some(2)),
            (R, None),
            (L, None),
            (L, None)
        ]
    );
}

#[test]
fn accents_ring_out_and_ghost_notes_stay_soft() {
    let score = realize(&exercise(BACKBEAT), 1).unwrap();
    let played = song(&cut(&score, Hands::Both, None), "day-030/backbeat", 90.0);
    let vels: Vec<(u8, u8)> = played
        .arrangement
        .drums
        .as_ref()
        .unwrap()
        .notes
        .iter()
        .map(|n| (n.pitch, n.vel))
        .collect();
    assert!(vels.iter().any(|&(p, v)| p == 38 && v > 110), "{vels:?}");
    assert!(vels.iter().any(|&(p, v)| p == 42 && v < 60), "{vels:?}");

    // A take: right pads, on time — then checked by weight.
    let clock = Clock {
        bpm: 90.0,
        bar: PPQ * 4,
        swing: false,
        rit_bars: 0,
        end: score.length,
    };
    let want = expected(&score.right, &score.left, &clock, 0, PPQ);
    let take = |accent: u8, ghost: u8| -> Vec<Played> {
        want.iter()
            .map(|e| Played {
                pitch: e.pitch,
                on: e.on + 5.0,
                off: Some(e.on + 60.0),
                velocity: if e.accent {
                    accent
                } else if e.ghost {
                    ghost
                } else {
                    90
                },
            })
            .collect()
    };
    let check = Check {
        accents: Some(wavelyne_score::lessons::day::Accents::Written),
        ..Check::default()
    };
    let judge = |played: &[Played]| {
        let beat = clock.ms_per_tick() * f64::from(PPQ);
        let m = timed(&want, played, 120.0, beat);
        checks::run(&check, &want, played, &[], &m, beat)
    };
    assert!(judge(&take(120, 45)).is_empty());
    assert!(matches!(
        judge(&take(92, 45))[..],
        [Miss::Weight {
            bar: 1,
            ghost: false
        }]
    ));
    assert!(matches!(
        judge(&take(120, 85))[..],
        [Miss::Weight {
            bar: 1,
            ghost: true
        }]
    ));
    // The mouse or the computer's keys: every hit one velocity, nothing to judge it by.
    assert!(judge(&take(90, 90)).is_empty());
    // Late by 5 ms every hit: the take's drift says so, its spread none.
    let m = timed(&want, &take(120, 45), 120.0, 600.0);
    let drift = feedback::drift(&m).unwrap();
    assert!(
        (drift.mean_ms - 5.0).abs() < 0.01 && drift.spread_ms < 0.01,
        "{drift:?}"
    );
}
