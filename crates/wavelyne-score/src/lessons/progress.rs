//! The learner's progress (PRD FR-100): one learner per computer user (owner instruction 107),
//! kept in `lessons.json` in Handscore's data folder — shared by the standalone and every DAW,
//! never in a project. The Days passed, each item's mastery and next review, the clocks, and
//! the place to continue from. The plugin reads and writes the file (aside, then moved); this
//! is its shape and its rules.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::day::Hands;
use super::mastery::Review;
use crate::model::View;

/// The file's shape. Unknown fields are kept out; a newer build's file is read as far as it
/// is understood (its `version` above ours stops writes, so nothing of it is lost).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Progress {
    pub version: u32,
    /// Per course (`piano` now; more courses in later phases).
    pub courses: BTreeMap<String, CourseProgress>,
    /// Read Aloud: on or off (off until the learner turns it on), the voice, the pace.
    pub read_aloud: ReadAloud,
    /// The course open last (Continue opens its place).
    pub last: Option<String>,
}

pub const VERSION: u32 = 1;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct CourseProgress {
    /// The Days passed, each with the local day number it was passed on.
    pub passed: BTreeMap<u16, u32>,
    /// Each taught item (`day-NNN/<exercise>`) in the review schedule.
    #[ts(type = "Record<string, { level: number; due: number; seen: number }>")]
    pub reviews: BTreeMap<String, Review>,
    /// The tempo each item last reached on its ladder.
    pub tempo: BTreeMap<String, u16>,
    pub clocks: Clocks,
    pub place: Option<Place>,
    /// Each making step passed (`day-NNN/<step id>`), with the local day it passed on.
    pub made: BTreeMap<String, u32>,
    /// The targets the learner marked *intended*, by making step (FR-127).
    pub intended: BTreeMap<String, Vec<String>>,
}

/// The lesson clocks (owner instruction 42; TASK-276): seconds in each Day and in all lessons,
/// and the days practised. The page decides what counts (in view, not idle — `lessonClock.ts`);
/// these are the sums. Seconds fit a `u32` for 136 years, and reach the page as numbers.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Clocks {
    pub per_day: BTreeMap<u16, u32>,
    pub total: u32,
    /// The local day numbers on which anything was practised.
    pub days_practised: Vec<u32>,
}

/// Where to continue (owner instruction 43; TASK-277).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub day: u16,
    /// The step, from 0.
    pub step: u16,
    /// The word Read Aloud had reached in the step's text (a character offset).
    pub word: u32,
    /// The exercise's bar range, tempo and hand while practising.
    pub bars: Option<(u16, u16)>,
    pub tempo: Option<u16>,
    pub hand: Option<Hands>,
    pub view: Option<View>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ReadAloud {
    pub on: bool,
    pub voice: Option<String>,
    /// 0.5 to 2.0.
    pub pace: f32,
}

impl Default for ReadAloud {
    fn default() -> Self {
        Self {
            on: false,
            voice: None,
            pace: 1.0,
        }
    }
}

impl Clocks {
    /// Count `seconds` of lesson time in Day `day`, on local day `today` (days since 1970 in
    /// the learner's time zone, from the page).
    pub fn add(&mut self, day: u16, seconds: u32, today: u32) {
        if seconds == 0 {
            return;
        }
        let in_day = self.per_day.entry(day).or_default();
        *in_day = in_day.saturating_add(seconds);
        self.total = self.total.saturating_add(seconds);
        if let Err(at) = self.days_practised.binary_search(&today) {
            self.days_practised.insert(at, today);
        }
    }
}

impl Progress {
    pub fn course(&mut self, id: &str) -> &mut CourseProgress {
        self.courses.entry(id.to_string()).or_default()
    }

    /// Whether this build may write the file back (never over a newer build's).
    pub fn writable(&self) -> bool {
        self.version <= VERSION
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clocks_count_days_and_totals() {
        let mut c = Clocks::default();
        c.add(1, 90, 20_000);
        c.add(1, 30, 20_000);
        c.add(2, 60, 20_001);
        // A Day practised again after another: each day counted once, in order.
        c.add(1, 0, 19_999);
        c.add(1, 5, 19_998);
        assert_eq!(c.per_day[&1], 125);
        assert_eq!(c.total, 185);
        assert_eq!(c.days_practised, vec![19_998, 20_000, 20_001]);
    }

    #[test]
    fn progress_survives_a_round_trip() {
        let mut p = Progress {
            version: VERSION,
            ..Progress::default()
        };
        let course = p.course("piano");
        course.passed.insert(1, 20_000);
        course.place = Some(Place {
            day: 12,
            step: 3,
            word: 41,
            bars: Some((1, 4)),
            tempo: Some(60),
            hand: Some(Hands::Right),
            view: Some(View::Top),
        });
        let text = serde_json::to_string(&p).unwrap();
        let back: Progress = serde_json::from_str(&text).unwrap();
        assert_eq!(back, p);
        assert!(!back.read_aloud.on, "Read Aloud is off until switched on");
    }
}
