//! A whole course checked against its model (FR-094's and FR-122's acceptance): every Day
//! loads, its numbering is unbroken, every checked step has an exercise, every exercise makes
//! notes that fit the piano and its bars, every review points back at an earlier Day's item of
//! the same course, every making step's targets are ones the course can check, and every Day's
//! gate is one of its own exercises or making steps.

use super::day::{DayFile, Step};
use super::make;
use super::realize::realize;
use super::{item_in, Course};
use crate::model;

/// A problem, said so the author can find it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub day: u16,
    pub what: String,
}

/// Every problem in a compiled-in course; none means it ships.
pub fn course(c: &'static Course) -> Vec<Problem> {
    days(c, c.days())
}

/// Every problem in `all`, read as course `c`'s Days (from the build, or from disk).
pub fn days(c: &Course, all: &[DayFile]) -> Vec<Problem> {
    let mut out = Vec::new();
    for (i, d) in all.iter().enumerate() {
        let want = i as u16 + 1;
        if d.day != want {
            out.push(Problem {
                day: d.day,
                what: format!("Day {want} is missing (found Day {})", d.day),
            });
            break;
        }
        one(c, all, d, &mut out);
    }
    out
}

fn one(c: &Course, all: &[DayFile], d: &DayFile, out: &mut Vec<Problem>) {
    let mut say = |what: String| out.push(Problem { day: d.day, what });
    let section = c.section_of(d.day);
    if section.is_none() {
        say("outside every section".into());
    }
    let makes: Vec<&str> = d
        .steps
        .iter()
        .filter_map(|s| match s {
            Step::Make { id, .. } => Some(id.as_str()),
            _ => None,
        })
        .collect();
    if d.exercise(&d.gate).is_none() && !makes.contains(&d.gate.as_str()) {
        say(format!(
            "its gate {:?} is not one of its exercises or making steps",
            d.gate
        ));
    }
    let mut seen = std::collections::HashSet::new();
    for id in d
        .exercises
        .iter()
        .map(|e| e.id.as_str())
        .chain(makes.iter().copied())
    {
        if !seen.insert(id) {
            say(format!("two exercises or making steps called {id:?}"));
        }
    }
    for e in &d.exercises {
        let sources = [
            e.right.is_some() || e.left.is_some() || e.chords.is_some(),
            e.classic.is_some(),
            e.five.is_some(),
            e.scale.is_some(),
            e.arpeggio.is_some(),
            e.drill.is_some(),
            e.rhythm.is_some(),
            e.read.is_some(),
            e.sight.is_some(),
            e.ear.is_some(),
            e.pads.is_some(),
            e.kit.is_some(),
            e.tab.is_some(),
            e.shape.is_some(),
            e.bass.is_some(),
        ];
        if sources.iter().filter(|s| **s).count() != 1 {
            say(format!("{}: needs exactly one source", e.id));
        }
        if e.fingers.is_some() && e.pads.is_none() {
            say(format!("{}: fingers are a pad exercise's", e.id));
        }
        if e.picking.is_some() && e.tab.is_none() && e.shape.is_none() && e.bass.is_none() {
            say(format!(
                "{}: picking is a guitar exercise's (tab or shape)",
                e.id
            ));
        }
        match realize(e, d.day) {
            Ok(score) => {
                for n in score.right.iter().chain(score.left.iter()) {
                    if n.pitches
                        .iter()
                        .any(|p| !(model::PIANO_LOW..=model::PIANO_HIGH).contains(p))
                    {
                        say(format!("{}: a note off the piano in bar {}", e.id, n.bar));
                    }
                }
                if e.drill.is_none() && score.right.is_empty() && score.left.is_empty() {
                    say(format!("{}: makes no notes", e.id));
                }
            }
            Err(err) => say(format!("{}: {err:?}", e.id)),
        }
        if let Some(r) = &e.rhythm {
            for (hand, pattern) in std::iter::once(("right", r.pattern.as_str()))
                .chain(r.left.as_deref().map(|l| ("left", l)))
            {
                if let Some(why) = super::realize::rhythm_bars(pattern, e.meter) {
                    say(format!("{}: the {hand} rhythm: {why}", e.id));
                }
            }
        }
        if !(20..=240).contains(&e.tempo) {
            say(format!("{}: tempo {} outside 20–240", e.id, e.tempo));
        }
        if let Some(l) = e.ladder {
            if !(l.from <= l.to && l.step > 0) {
                say(format!("{}: a ladder that does not climb", e.id));
            }
        }
    }
    for (k, s) in d.steps.iter().enumerate() {
        let at = k + 1;
        if let Some(id) = s.exercise() {
            match d.exercise(id) {
                None => say(format!("step {at}: no exercise {id:?}")),
                Some(e) if matches!(s, Step::Ask { .. }) && e.ear.is_none() => {
                    say(format!("step {at}: asks {id:?}, which is not an ear drill"));
                }
                _ => {}
            }
        }
        match s {
            Step::Review {
                item: reference, ..
            } if reference != "due" => match item_in(all, reference) {
                Some((from, _)) if from.day < d.day => {}
                Some(_) => say(format!(
                    "step {at}: reviews {reference}, not an earlier Day"
                )),
                None => say(format!("step {at}: no item {reference} in this course")),
            },
            Step::Read { text } | Step::Break { text } if text.trim().is_empty() => {
                say(format!("step {at}: no text"));
            }
            // ⚠ **A Chart's style, and a making step's starting style, are not looked up.**
            // Handscore checked each against its style roster (MIDI Master's dataset,
            // compiled in), and generated the song or the loop the step starts from. No
            // dataset and no generator came into Wavelyne (Phase M1, TASK-315), so the
            // style is MIDI Master's to resolve: Phase M5 points these steps at the bundled
            // MIDI Master, or rewords them, and checks the styles there.
            Step::Make {
                targets,
                text,
                tool,
                start,
                ..
            } => {
                if text.trim().is_empty() {
                    say(format!("step {at}: no text"));
                }
                if let Some(start) = start {
                    if start.bars.is_some_and(|b| ![4, 8, 16].contains(&b)) {
                        say(format!("step {at}: a loop is 4, 8 or 16 bars"));
                    }
                }
                for t in targets {
                    if let Err(why) = make::Target::parse(t, *tool) {
                        say(format!("step {at}: target {t:?}: {why}"));
                    }
                }
            }
            _ => {}
        }
    }
    let does = d.steps.iter().any(|s| {
        s.checks()
            || matches!(
                s,
                Step::Review { .. } | Step::Make { .. } | Step::Chart { .. }
            )
    });
    if !does {
        say("nothing is played or made".into());
    }
}
