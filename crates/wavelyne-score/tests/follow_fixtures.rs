//! FR-096's fixtures: a correct take, early, late, a wrong note, a missed chord tone, an extra
//! note and a held pedal — each with exactly its expected result, in Wait, Timed and
//! Performance.

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_score::follow::checks::{self, Miss};
use wavelyne_score::follow::feedback::{summarize, Issue, Next, Summary};
use wavelyne_score::follow::timeline::{expected, Clock, Expected};
use wavelyne_score::follow::{timed, Outcome, Pedal, Played, Step, Waiter};
use wavelyne_score::lessons::day::{Check, PedalRule};
use wavelyne_score::lessons::notes;
use wavelyne_score::model::PPQ;

const BPM: f64 = 60.0; // a beat a second: ticks are easy to read as ms
const BEAT: f64 = 1000.0;
const WINDOW: f64 = 120.0;

/// C4 D4 E4, then a C–E–G chord, in quarters (4/4).
fn score() -> Vec<Expected> {
    let right = notes::read("C4 q 1, D4 q 2, E4 q 3, C4+E4+G4 q 1+3+5", (4, 4), 0).unwrap();
    let clock = Clock {
        bpm: BPM,
        bar: PPQ * 4,
        swing: false,
        rit_bars: 0,
        end: PPQ * 4,
    };
    expected(&right, &[], &clock, 0, PPQ)
}

fn key(pitch: u8, on: f64) -> Played {
    Played {
        pitch,
        on,
        off: Some(on + 800.0),
        velocity: 80,
    }
}

fn take(shifts: &[(u8, f64)]) -> Vec<Played> {
    shifts.iter().map(|&(p, on)| key(p, on)).collect()
}

const RIGHT: [(u8, f64); 6] = [
    (60, 0.0),
    (62, 1000.0),
    (64, 2000.0),
    (60, 3000.0),
    (64, 3005.0),
    (67, 3010.0),
];

#[test]
fn a_correct_take_is_all_on_time() {
    let m = timed(&score(), &take(&RIGHT), WINDOW, BEAT);
    assert!(m.outcomes.iter().all(Outcome::hit), "{:?}", m.outcomes);
    assert!(m.extra.is_empty());
    assert_eq!(m.stops, 0);
    assert!(checks::run(&Check::default(), &score(), &take(&RIGHT), &[], &m, BEAT).is_empty());
}

#[test]
fn early_and_late_are_measured() {
    let mut t = RIGHT;
    t[1].1 = 1000.0 - 180.0; // D early
    t[2].1 = 2000.0 + 200.0; // E late
    let m = timed(&score(), &take(&t), WINDOW, BEAT);
    assert!(matches!(m.outcomes[1], Outcome::Early { by, .. } if (by - 180.0).abs() < 0.5));
    assert!(matches!(m.outcomes[2], Outcome::Late { by, .. } if (by - 200.0).abs() < 0.5));
    assert_eq!(
        m.notes_share(),
        1.0,
        "early and late are still the right notes"
    );
}

#[test]
fn a_wrong_note_is_missed_and_extra() {
    let mut t = RIGHT;
    t[1].0 = 63; // D# for D
    let m = timed(&score(), &take(&t), WINDOW, BEAT);
    assert_eq!(m.outcomes[1], Outcome::Missed);
    assert_eq!(m.extra, vec![1]);
}

#[test]
fn a_missed_chord_tone_is_named() {
    let t: Vec<(u8, f64)> = RIGHT
        .iter()
        .copied()
        .filter(|&(p, on)| !(p == 67 && on > 2500.0))
        .collect();
    let m = timed(&score(), &take(&t), WINDOW, BEAT);
    let missed: Vec<u8> = score()
        .iter()
        .zip(&m.outcomes)
        .filter(|(_, o)| matches!(o, Outcome::Missed))
        .map(|(e, _)| e.pitch)
        .collect();
    assert_eq!(missed, vec![67]);
}

/// ⛔⛔ **A note played twice in its window is scored by its first play, never the nearer one** —
/// Ubisoft's US 9,132,348 B2 (in force to 2027-10-01, claims 1 and 7) claims scoring a note
/// played at least twice within its time window by the shorter of the two plays' distances from
/// the exact time. So the first play of a pitch is the one scored, as it was played, and the
/// second is an extra note (or the next note of that pitch).
#[test]
fn a_note_played_twice_is_scored_by_its_first_play() {
    // D4 95 ms early (inside the 120 ms window), then again 10 ms late.
    let mut shifted = RIGHT;
    shifted[1].1 = 905.0;
    let mut t = take(&shifted);
    t.push(key(62, 1010.0));
    let m = timed(&score(), &t, WINDOW, BEAT);
    assert!(
        matches!(m.outcomes[1], Outcome::OnTime { delta, played: 1 } if (delta + 95.0).abs() < 1e-6),
        "{:?}",
        m.outcomes[1]
    );
    assert_eq!(m.extra, vec![6]);
}

#[test]
fn an_extra_note_is_extra_and_nothing_else() {
    let mut t = take(&RIGHT);
    t.push(key(72, 1500.0));
    let m = timed(&score(), &t, WINDOW, BEAT);
    assert!(m.outcomes.iter().all(Outcome::hit));
    assert_eq!(m.extra, vec![6]);
}

#[test]
fn a_held_pedal_is_checked() {
    let check = Check {
        pedal: Some(PedalRule::DownUp),
        ..Check::default()
    };
    let m = timed(&score(), &take(&RIGHT), WINDOW, BEAT);
    // Held down the whole time: never lifted between the changes.
    let held = [Pedal {
        at: -10.0,
        down: true,
    }];
    let misses = checks::run(&check, &score(), &take(&RIGHT), &held, &m, BEAT);
    assert!(
        misses.iter().any(|x| matches!(x, Miss::Pedal { .. })),
        "{misses:?}"
    );
}

#[test]
fn wait_mode_waits_for_the_right_keys() {
    let mut w = Waiter::new(&score());
    assert_eq!(w.next(), Some(&[60][..]));
    assert_eq!(w.press(61), Step::Wrong);
    assert_eq!(w.press(60), Step::Advance);
    assert_eq!(w.press(62), Step::Advance);
    assert_eq!(w.press(64), Step::Advance);
    // The chord: each key part of it, the last completes it.
    assert_eq!(w.press(60), Step::Part);
    assert_eq!(w.press(64), Step::Part);
    assert_eq!(w.press(67), Step::Done);
    assert_eq!(w.wrong, vec![(0, 61)]);
}

#[test]
fn a_stop_is_counted_in_a_performance() {
    let mut t = RIGHT;
    // Two beats of nothing where D and E were due, then they come late.
    t[1].1 = 3600.0;
    t[2].1 = 3700.0;
    let m = timed(&score(), &take(&t), WINDOW, BEAT);
    assert_eq!(m.stops, 1);
}

/// Each fixture summed up as a teacher would (FR-097, TASK-229): what to fix by bar and beat,
/// what went well, and the next step.
#[test]
fn each_fixture_is_summed_up_as_a_teacher_would() {
    let sum = |t: &[Played], pedal: &[Pedal], check: &Check| {
        let m = timed(&score(), t, WINDOW, BEAT);
        let misses = checks::run(check, &score(), t, pedal, &m, BEAT);
        summarize(&score(), &m, &misses, 60)
    };
    let plain = Check::default();
    let mut early_late = RIGHT;
    early_late[1].1 = 1000.0 - 180.0;
    early_late[2].1 = 2000.0 + 200.0;
    let mut wrong = RIGHT;
    wrong[1].0 = 63;
    let chord: Vec<(u8, f64)> = RIGHT
        .iter()
        .copied()
        .filter(|&(p, on)| !(p == 67 && on > 2500.0))
        .collect();
    let mut extra = take(&RIGHT);
    extra.push(key(72, 1500.0));
    let pedal = Check {
        pedal: Some(PedalRule::DownUp),
        ..Check::default()
    };
    let held = [Pedal {
        at: -10.0,
        down: true,
    }];
    let mut stop = RIGHT;
    stop[1].1 = 3600.0;
    stop[2].1 = 3700.0;
    let good = |g: &[&str]| g.iter().map(|g| (*g).to_string()).collect::<Vec<_>>();
    // Bar 1 with one either side is bar 1 alone here, at 85 % of ♩ = 60, three times right.
    let next = Some(Next {
        from_bar: 1,
        to_bar: 1,
        bpm: 51,
        times: 3,
    });
    let all = good(&["allNotes", "steady", "keptGoing"]);

    let right = sum(&take(&RIGHT), &[], &plain);
    assert_eq!(
        (right.issues, right.good, right.next),
        (vec![], all.clone(), None)
    );

    // The bar's worst: the E late, not the D early.
    let s = sum(&take(&early_late), &[], &plain);
    let late = Issue::Time {
        bar: 1,
        beat: 3.0,
        ms: 200,
        late: true,
    };
    assert_eq!(
        (s.issues, s.good, s.next),
        (vec![late], good(&["allNotes", "keptGoing"]), next.clone())
    );

    let note = |beat: f32, missed: u8| Issue::Note {
        bar: 1,
        beat,
        missed,
        right_hand: true,
        from: 1,
        to: 1,
    };
    let s = sum(&take(&wrong), &[], &plain);
    assert_eq!(
        (s.issues, s.good, s.next),
        (vec![note(2.0, 1)], good(&["keptGoing"]), next.clone())
    );

    let s = sum(&take(&chord), &[], &plain);
    assert_eq!((s.issues, s.next), (vec![note(4.0, 1)], next.clone()));

    // An extra key spoils the take's count, never its words.
    let s = sum(&extra, &[], &plain);
    assert_eq!((s.issues, s.good), (vec![], all.clone()));

    let s = sum(&take(&RIGHT), &held, &pedal);
    let change = Issue::Pedal {
        bar: 1,
        legato: false,
    };
    assert_eq!(
        (s.issues, s.good, s.next),
        (vec![change], all, next.clone())
    );

    // Two notes lost to the stop, then the stop itself; nothing went well.
    let s: Summary = sum(&take(&stop), &[], &plain);
    assert_eq!(
        (s.issues, s.good, s.next),
        (vec![note(2.0, 2), Issue::Stops { count: 1 }], vec![], next)
    );
}
