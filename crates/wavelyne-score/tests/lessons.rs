//! FR-094's and FR-122's acceptance over every course: every Day of every written section
//! loads and checks clean, every checked step's exercise makes notes, every review points back
//! within its course, and no Day names an exam board, a method book or a source.
//!
//! ▶ **Changed in Phase M1 (TASK-315):** `no_day_names_a_roster_artist` read the artists' names
//! out of Handscore's style roster — MIDI Master's dataset, compiled in — and no dataset came
//! into Wavelyne. The Days came across unchanged from Handscore `v0.15.0`, where that test
//! was green; Phase M5, which points the lessons at the bundled MIDI Master, holds them to its
//! roster again. And a Day's style (a Chart, a making step's start) is no longer looked up by
//! `check` (see `lessons::check`), for the same reason.

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_score::lessons::{self, check, day::Step, realize::realize, COURSES};

#[test]
fn every_course_has_every_day_of_its_sections_in_order() {
    for c in &COURSES {
        let days = c.days();
        assert_eq!(c.day_count(), days.len(), "{}: the picker's count", c.id);
        assert_eq!(
            days.len(),
            usize::from(c.last_day()),
            "{} has {} Days of {}",
            c.id,
            days.len(),
            c.last_day()
        );
        assert!(
            days.iter()
                .enumerate()
                .all(|(i, d)| usize::from(d.day) == i + 1),
            "{}: a Day out of place",
            c.id
        );
    }
    let piano = lessons::piano();
    assert_eq!(piano.section_of(90).map(|s| s.id), Some("beginner"));
    assert_eq!(piano.section_of(91).map(|s| s.id), Some("elementary"));
    assert_eq!(piano.section_of(401).map(|s| s.id), Some("intermediate"));
}

#[test]
fn every_day_checks_clean() {
    for c in &COURSES {
        let problems = check::course(c);
        assert!(
            problems.is_empty(),
            "{}: {} problems, the first: {:?}",
            c.id,
            problems.len(),
            problems.first()
        );
    }
}

#[test]
fn every_played_step_has_notes_to_play() {
    for c in &COURSES {
        for d in c.days() {
            for s in &d.steps {
                if let Some(id) = s.exercise() {
                    let e = d
                        .exercise(id)
                        .unwrap_or_else(|| panic!("{} day {} has no {id}", c.id, d.day));
                    let score = realize(e, d.day)
                        .unwrap_or_else(|err| panic!("{} day {} {id}: {err:?}", c.id, d.day));
                    assert!(
                        e.drill.is_some() || !score.right.is_empty() || !score.left.is_empty(),
                        "{} day {} {id} makes no notes",
                        c.id,
                        d.day
                    );
                }
            }
        }
    }
}

#[test]
fn a_review_points_back_at_an_earlier_day_of_its_course() {
    for c in &COURSES {
        for d in c.days() {
            for s in &d.steps {
                if let Step::Review { item, .. } = s {
                    if item == "due" {
                        continue;
                    }
                    let (from, _) = c
                        .item(item)
                        .unwrap_or_else(|| panic!("{} day {}: no {item}", c.id, d.day));
                    assert!(from.day < d.day, "{} day {} reviews {item}", c.id, d.day);
                }
            }
        }
    }
}

/// Every word a Day says, lower case.
fn said(d: &lessons::DayFile) -> String {
    let mut text = d.title.clone();
    for s in &d.steps {
        if let Some(t) = s.text() {
            text.push(' ');
            text.push_str(t);
        }
    }
    text
}

#[test]
fn no_day_names_a_board_a_method_or_a_source() {
    const NEVER: [&str; 16] = [
        "abrsm",
        "trinity",
        "rcm",
        "royal conservatory",
        "faber",
        "alfred",
        "bastien",
        "suzuki",
        "hal leonard",
        "piano adventures",
        "research",
        "source",
        "berklee",
        "pattison",
        "chas williams",
        "kodály",
    ];
    for c in &COURSES {
        for d in c.days() {
            let text = said(d).to_lowercase();
            for word in NEVER {
                assert!(!text.contains(word), "{} day {} says {word:?}", c.id, d.day);
            }
        }
    }
}

#[test]
fn the_same_day_is_the_same_each_time() {
    for c in &COURSES {
        let Some(d) = c.day(5) else { continue };
        for e in &d.exercises {
            let a = realize(e, d.day).unwrap();
            let b = realize(e, d.day).unwrap();
            assert_eq!(a.right, b.right, "{} day 5 {}", c.id, e.id);
            assert_eq!(a.left, b.left, "{} day 5 {}", c.id, e.id);
        }
    }
}
