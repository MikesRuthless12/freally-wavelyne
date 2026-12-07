//! The guitar courses' exercises (roadmap TASK-265): every exercise of every Day the two
//! courses have, realised and planned on the course's own guitar as the lesson stage plans it —
//! every note fretted, a note written at a place played at that place, the legato written
//! sounded as written — and TAB and shapes read as a guitarist reads them.

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_score::lessons::day::Exercise;
use wavelyne_score::lessons::day::Hands;
use wavelyne_score::lessons::realize::realize;
use wavelyne_score::lessons::song::{cut, song};
use wavelyne_score::lessons::COURSES;
use wavelyne_score::model::{InstrumentId, PartKind, PPQ};

fn exercise(toml: &str) -> Exercise {
    toml::from_str(toml).expect("an exercise reads")
}

/// TAB written as a guitarist reads it: string 1 the high E, a hammer-on played as one.
#[test]
fn a_tab_exercise_is_played_at_its_places_with_its_legato() {
    let e = exercise(
        r#"id = "hp"
tempo = 60
picking = "pick"
tab = "3:2 q 1, 3:4 q 3 H, 3:2 q 1 P, 3:0 q | 6:3+5:2+4:0+3:0+2:0+1:3 w""#,
    );
    let score = realize(&e, 1).unwrap();
    let played = song(&score, "hp", 60.0);
    let (kind, written) = played.fretted.clone().expect("a guitar's exercise");
    assert_eq!(
        kind,
        PartKind::Chords,
        "TAB with a chord in it is the Chords"
    );
    let plan = played.plan(InstrumentId::Guitar, Default::default());
    assert!(plan.unreachable.is_empty());
    assert_eq!(plan.frets.len(), 10);
    for e in &plan.frets {
        assert_eq!(
            Some(&(e.string, e.fret)),
            written.places.get(&e.note_id),
            "{e:?}"
        );
    }
    let tech: Vec<&str> = plan.frets[..4]
        .iter()
        .map(|e| e.technique.as_str())
        .collect();
    assert_eq!(
        tech,
        ["pick", "hammer", "pull", "pick"],
        "written legato, slow as it is"
    );
    assert!(plan
        .strokes
        .iter()
        .all(|s| !s.notes.contains(&plan.frets[1].note_id)));
    // The G chord is struck as one strum.
    assert!(plan
        .strokes
        .iter()
        .any(|s| s.tick == 4 * PPQ && s.strings.len() == 6));
}

/// Every Day of the guitar courses: every exercise fretted where it is written, nothing left
/// unplayed, on each guitar its course is played on.
#[test]
fn every_guitar_day_is_played_where_it_is_written() {
    let mut exercises = 0;
    for id in ["guitar", "classicalguitar"] {
        let course = COURSES.iter().find(|c| c.id == id).expect("the course");
        assert!(
            !course.instruments.is_empty() && course.instruments.iter().all(|i| i.is_fretted())
        );
        for day in course.days() {
            for e in &day.exercises {
                let score =
                    realize(e, day.day).unwrap_or_else(|err| panic!("{id} {}: {err:?}", e.id));
                let whole = cut(&score, Hands::Both, None);
                let played = song(&whole, &e.id, f32::from(e.tempo));
                for &instrument in course.instruments {
                    let plan = played.plan(instrument, Default::default());
                    assert!(
                        plan.unreachable.is_empty(),
                        "{id} Day {} {} on {instrument:?}: {:?} unplayed",
                        day.day,
                        e.id,
                        plan.unreachable
                    );
                    if let Some((_, written)) = &played.fretted {
                        for f in &plan.frets {
                            if let Some(at) = written.places.get(&f.note_id) {
                                assert_eq!(
                                    *at,
                                    (f.string, f.fret),
                                    "{id} Day {} {}",
                                    day.day,
                                    e.id
                                );
                            }
                        }
                    }
                }
                exercises += 1;
            }
        }
    }
    assert!(exercises >= 4, "{exercises}");
}

/// A finger written in TAB is the finger the stage frets with (FORMAT.md: "the fretting planner
/// fingers what is not written") — first position in D, where the planner alone moves up.
#[test]
fn a_finger_written_in_tab_is_played_with_that_finger() {
    let e = exercise(
        r#"id = "first"
tempo = 80
tab = "3:2 q 2, 3:4 q 4, 2:2 q 2, 2:3 q 3 | 1:0 q, 1:2 q 2, 1:3 q 3, 2:3 q 3""#,
    );
    let score = realize(&e, 1).unwrap();
    let played = song(&score, "first", 80.0);
    let plan = played.plan(InstrumentId::NylonGuitar, Default::default());
    let fingers: Vec<u8> = plan.frets.iter().map(|f| f.finger).collect();
    assert_eq!(fingers, [2, 4, 2, 3, 0, 2, 3, 3], "{:?}", plan.frets);
}

/// A chord a Day writes is fingered as its diagram: a shape's barre is laid (the A shape's
/// minor, a barre the index cannot lay alone), a chord written in TAB that is a shape of the
/// table is that shape's fingers, and a shape fingerpicked string by string keeps them.
#[test]
fn a_days_chord_is_fingered_as_its_diagram() {
    let fingers = |toml: &str| -> Vec<(u8, u8, u8, Option<u8>)> {
        let e = exercise(toml);
        let score = realize(&e, 1).unwrap();
        let played = song(&score, &e.id, f32::from(e.tempo));
        let plan = played.plan(InstrumentId::Guitar, Default::default());
        assert!(
            plan.unreachable.is_empty(),
            "{toml}: {:?}",
            plan.unreachable
        );
        let mut frets: Vec<_> = plan
            .frets
            .iter()
            .filter(|f| f.start_tick == 0)
            .map(|f| (f.string, f.fret, f.finger, f.barre_to))
            .collect();
        frets.sort_unstable();
        frets
    };
    assert_eq!(
        fingers(
            r#"id = "bm"
tempo = 80
shape = { chord = "Bm", kind = "barre", string = 5 }"#
        ),
        [
            (1, 2, 1, Some(5)),
            (2, 4, 3, None),
            (3, 4, 4, None),
            (4, 3, 2, None),
            (5, 2, 1, Some(5))
        ]
    );
    assert_eq!(
        fingers(
            r#"id = "d"
tempo = 80
tab = "4:0+3:2+2:3+1:2 w""#
        ),
        [
            (2, 0, 0, None),
            (3, 2, 1, None),
            (4, 3, 3, None),
            (5, 2, 2, None)
        ]
    );
    let e = exercise(
        r#"id = "g"
tempo = 80
shape = { chord = "G", pattern = "p i m a m i p i" }"#,
    );
    let score = realize(&e, 1).unwrap();
    let plan = song(&score, "g", 80.0).plan(InstrumentId::Guitar, Default::default());
    let g = [2, 1, 0, 0, 0, 3];
    for f in &plan.frets {
        assert_eq!(f.finger, g[usize::from(f.string)], "{f:?}");
    }
}

/// The picking hand as a Day writes it: a melody's i and m taking turns across the strings, a
/// free stroke where the Day asks for one, the thumb on a treble note — which a line of notes
/// alone cannot tell from an arpeggio's p i m a.
#[test]
fn a_plucking_finger_written_in_tab_plucks_the_note() {
    let e = exercise(
        r#"id = "im"
tempo = 72
picking = "fingers"
tab = "1:0 q i, 2:3 q 3 m, 1:0 q i free, 2:1 q 1 m | 3:0 q p rest, 3:2 q 2, 2:0 q, 1:0 q""#,
    );
    let score = realize(&e, 1).unwrap();
    let plan = song(&score, "im", 72.0).plan(InstrumentId::NylonGuitar, Default::default());
    let said: Vec<String> = plan
        .strokes
        .iter()
        .map(|s| format!("{} {}", s.by, s.direction))
        .collect();
    assert_eq!(
        said,
        ["i rest", "m rest", "i free", "m rest", "p rest", "i rest", "m rest", "a rest"],
        "unwritten: the string's own finger, never one twice running on a string"
    );
    assert!(realize(
        &exercise(
            r#"id = "two"
tempo = 72
tab = "6:3+1:3 w p""#
        ),
        1
    )
    .is_err());
}

/// The instrument a lesson stands: the course's guitar, the one on stage when it is one of
/// the course's, the muted guitar only for a palm-muted exercise; a keyboard's course on the
/// keyboard on stage, a guitar giving way to the Grand.
#[test]
fn a_lesson_stands_its_courses_instrument() {
    use wavelyne_score::arrange::guitar::Picking;
    use wavelyne_score::lessons::instrument_for;
    use wavelyne_score::model::PianoModel;
    let course = COURSES
        .iter()
        .find(|c| c.id == "guitar")
        .unwrap()
        .instruments;
    let upright = InstrumentId::Piano(PianoModel::Upright);
    assert_eq!(
        instrument_for(course, upright, Some(Picking::Strum)),
        InstrumentId::Guitar
    );
    let electric = InstrumentId::ElectricGuitar;
    assert_eq!(
        instrument_for(course, electric, Some(Picking::Pick)),
        electric
    );
    let muted = InstrumentId::MutedGuitar;
    assert_eq!(
        instrument_for(course, electric, Some(Picking::PalmMute)),
        muted
    );
    assert_eq!(
        instrument_for(course, muted, Some(Picking::Strum)),
        InstrumentId::Guitar
    );
    assert_eq!(instrument_for(&[], upright, None), upright);
    assert_eq!(instrument_for(&[], electric, None), InstrumentId::default());
}

/// A hammer-on written after a rest has no note to hammer from: it is picked, so nothing
/// sounds through the rest (a chain is one note struck and held to its last).
#[test]
fn legato_written_after_a_rest_is_picked() {
    let e = exercise(
        r#"id = "gap"
tempo = 60
picking = "pick"
tab = "3:2 q 1, r q, 3:4 q 3 H, 3:2 q 1 P""#,
    );
    let score = realize(&e, 1).unwrap();
    let plan = song(&score, "gap", 60.0).plan(InstrumentId::Guitar, Default::default());
    let tech: Vec<&str> = plan.frets.iter().map(|f| f.technique.as_str()).collect();
    assert_eq!(tech, ["pick", "pick", "pull"], "{:?}", plan.frets);
}
