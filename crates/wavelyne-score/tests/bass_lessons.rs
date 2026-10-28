//! The bass course's exercises (roadmap TASK-266): every exercise of every Day, realised and
//! planned on the bass its lesson puts on stage — every note fretted where it is written,
//! nothing left unplayed — and the bass's TAB read as a bassist reads it.

// ⚠ `allow-*-in-tests` (`clippy.toml`) reaches `#[test]` bodies only, not the helpers beside
// them; the policy is already that a test may unwrap (Phase M1, TASK-315).
#![allow(clippy::unwrap_used, clippy::expect_used)]

// ⛔ Every dependency this test crate links, acknowledged once: `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

use wavelyne_score::arrange::guitar::Picking;
use wavelyne_score::lessons::day::{Exercise, Hands};
use wavelyne_score::lessons::realize::realize;
use wavelyne_score::lessons::song::{cut, song};
use wavelyne_score::lessons::{instrument_for, COURSES};
use wavelyne_score::model::{InstrumentId, PartKind};

fn exercise(toml: &str) -> Exercise {
    toml::from_str(toml).expect("an exercise reads")
}

/// The bass's TAB: string 1 the G … 4 the E, the plucking fingers and strokes, slap, pops and
/// ghost notes as written.
#[test]
fn a_bass_line_is_played_at_its_places_with_its_strokes() {
    let e = exercise(
        r#"id = "slap"
tempo = 80
picking = "slap"
bass = "4:0 e T, 2:2 e pop, 4:0 s x, 4:0 s T, 2:2 e i pop, r h""#,
    );
    let score = realize(&e, 151).unwrap();
    let played = song(&score, "slap", 80.0);
    let (kind, written) = played.fretted.clone().expect("a bass's exercise");
    assert_eq!(kind, PartKind::Bass);
    let plan = played.plan(InstrumentId::SlapBass, Default::default());
    assert!(plan.unreachable.is_empty());
    let places: Vec<(u8, u8)> = plan.frets.iter().map(|e| (e.string, e.fret)).collect();
    assert_eq!(places, [(0, 0), (2, 2), (0, 0), (0, 0), (2, 2)]);
    assert_eq!(plan.frets[2].technique, "ghost");
    assert!(written.ghosts.contains(&plan.frets[2].note_id));
    let strokes: Vec<(&str, &str)> = plan
        .strokes
        .iter()
        .map(|s| (s.direction.as_str(), s.by.as_str()))
        .collect();
    assert_eq!(
        strokes,
        [
            ("slap", "p"),
            ("pop", "i"),
            ("ghost", "p"),
            ("slap", "p"),
            ("pop", "i")
        ]
    );
}

/// The Slap Bass plays the slap Days and only those; a fingerstyle Day on a slap bass on stage
/// is the Pluck Bass's; the upright plays any Day but a slapped one.
#[test]
fn the_bass_course_picks_its_bass() {
    let course = &COURSES.iter().find(|c| c.id == "bass").unwrap().instruments;
    let slap = Some(Picking::Slap);
    let fingers = Some(Picking::FingerBass);
    assert_eq!(
        instrument_for(course, InstrumentId::default(), fingers),
        InstrumentId::PluckBass
    );
    assert_eq!(
        instrument_for(course, InstrumentId::PluckBass, slap),
        InstrumentId::SlapBass
    );
    assert_eq!(
        instrument_for(course, InstrumentId::SlapBass, fingers),
        InstrumentId::PluckBass
    );
    assert_eq!(
        instrument_for(course, InstrumentId::UprightBass, fingers),
        InstrumentId::UprightBass
    );
    assert_eq!(
        instrument_for(course, InstrumentId::UprightBass, slap),
        InstrumentId::SlapBass
    );
}

/// Every Day of the bass course: every exercise fretted where it is written, nothing left
/// unplayed, on the bass its lesson puts on stage (and the upright for every Day it may play).
#[test]
fn every_bass_day_is_played_where_it_is_written() {
    let course = COURSES.iter().find(|c| c.id == "bass").expect("the course");
    let mut exercises = 0;
    for day in course.days() {
        for e in &day.exercises {
            let score = realize(e, day.day).unwrap_or_else(|err| panic!("bass {}: {err:?}", e.id));
            let whole = cut(&score, Hands::Both, None);
            let played = song(&whole, &e.id, f32::from(e.tempo));
            let Some((_, written)) = played.fretted.clone() else {
                continue;
            };
            for on_stage in [InstrumentId::PluckBass, InstrumentId::UprightBass] {
                let bass = instrument_for(course.instruments, on_stage, e.picking);
                let plan = played.plan(bass, Default::default());
                assert!(
                    plan.unreachable.is_empty(),
                    "Day {} {} on {bass:?}: {:?}",
                    day.day,
                    e.id,
                    plan.unreachable
                );
                for f in &plan.frets {
                    if let Some(at) = written.places.get(&f.note_id) {
                        assert_eq!((f.string, f.fret), *at, "Day {} {}", day.day, e.id);
                    }
                }
            }
            exercises += 1;
        }
    }
    assert!(exercises > 0);
}
