//! Drum-kit exercises (PRD FR-155): a kit pattern's grid lines made into the Drums part's hits
//! — every piece of the kit, with its accents and ghost notes — the hands' sticking given to
//! the hand hits in turn, and the feet's to the kicks.

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_score::lessons::day::Exercise;
use wavelyne_score::lessons::realize::{realize, Drummer, RealizeError, Score};
use wavelyne_score::model::{Hand, PPQ};
use wavelyne_score::sticking::kit::{Implement, KitOptions};

fn exercise(toml: &str) -> Exercise {
    toml::from_str(toml).expect("an exercise reads")
}

/// How the kit plays a score's pattern.
fn kit(score: &Score) -> KitOptions {
    match score.drummer {
        Some(Drummer::Kit(options)) => options,
        other => panic!("a kit pattern, not {other:?}"),
    }
}

const ROCK: &str = r#"id = "rock"
tempo = 90
kit = { steps = 8, hat = "xxxxxxxx", snare = "..X...X.", kick = "x...xx..", sticking = "R R RL R R R RL R" }"#;

#[test]
fn a_kit_grid_is_hits_on_its_steps_and_the_sticking_is_the_hands() {
    let score = realize(&exercise(ROCK), 1).unwrap();
    let options = kit(&score);
    assert_eq!(options.implement, Some(Implement::Sticks));
    assert!(!options.open_handed);
    let e = PPQ / 2;
    let hits: Vec<(u32, u8, Option<Hand>, bool)> = score
        .right
        .iter()
        .map(|n| (n.start, n.pitches[0], n.hand, n.accent))
        .collect();
    let (r, l) = (Some(Hand::Right), Some(Hand::Left));
    assert_eq!(
        hits,
        [
            (0, 36, None, false),
            (0, 42, r, false),
            (e, 42, r, false),
            (2 * e, 38, r, true),
            (2 * e, 42, l, false),
            (3 * e, 42, r, false),
            (4 * e, 36, None, false),
            (4 * e, 42, r, false),
            (5 * e, 36, None, false),
            (5 * e, 42, r, false),
            (6 * e, 38, r, true),
            (6 * e, 42, l, false),
            (7 * e, 42, r, false),
        ],
        "at one moment from the lowest note up: the snare before the hat"
    );
    assert_eq!(score.length, 4 * PPQ);
}

#[test]
fn the_feet_go_to_the_kicks_on_a_double_pedal() {
    let ex = exercise(
        r#"id = "double"
tempo = 160
kit = { kick = "xxxxxxxxxxxxxxxx", hat = "x...x...x...x...", feet = "RLRL RLRL RLRL RLRL" }"#,
    );
    let score = realize(&ex, 1).unwrap();
    let kicks: Vec<Option<Hand>> = score
        .right
        .iter()
        .filter(|n| n.pitches[0] == 36)
        .map(|n| n.hand)
        .collect();
    assert_eq!(kicks.len(), 16);
    assert!(kicks
        .chunks(2)
        .all(|pair| pair == [Some(Hand::Right), Some(Hand::Left)]));
    // The hats keep the planner's choice: no sticking was given for them.
    assert!(score
        .right
        .iter()
        .filter(|n| n.pitches[0] == 42)
        .all(|n| n.hand.is_none()));
}

#[test]
fn a_sticking_that_does_not_fit_or_names_a_finger_is_refused() {
    let short = exercise(
        r#"id = "short"
tempo = 80
kit = { steps = 4, snare = "xxxx", sticking = "RLR" }"#,
    );
    assert!(matches!(realize(&short, 1), Err(RealizeError::Pads(_))));
    let finger = exercise(
        r#"id = "finger"
tempo = 80
kit = { steps = 4, snare = "xxxx", sticking = "R2 L R L" }"#,
    );
    assert!(matches!(realize(&finger, 1), Err(RealizeError::Pads(_))));
    let brushes = exercise(
        r#"id = "brushes"
tempo = 80
kit = { steps = 4, snare = "xxxx", implement = "brushes", open_handed = true }"#,
    );
    let options = kit(&realize(&brushes, 1).unwrap());
    assert_eq!(options.implement, Some(Implement::Brushes));
    assert!(options.open_handed);
}
