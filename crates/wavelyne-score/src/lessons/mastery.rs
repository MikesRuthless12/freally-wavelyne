//! Mastery and spaced review (FR-099): a step passes after three correct takes in a row; a
//! Day passes when its gate is played at its tempo with at least 90 % of the notes, no stops,
//! timing inside the section's window; a passed item comes back after 1, 3, 7, 14 and 30
//! days — sooner after a miss; each Day opens with what is due (one recent, one older).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The review intervals, in days, after each successful review.
pub const INTERVALS: [u32; 5] = [1, 3, 7, 14, 30];
/// Correct takes in a row to pass a step (research § 7.10).
pub const IN_A_ROW: u8 = 3;
/// Misses in a row before the step eases (a slower rung, one hand, or a shorter chunk).
pub const EASE_AFTER: u8 = 3;

/// One take's result, as `core::follow` reports it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Take {
    /// Share of the notes right, 0–1.
    pub notes: f32,
    /// Stops of more than a beat.
    pub stops: u16,
    /// Every played note inside the window (and every other check of the exercise met).
    pub in_window: bool,
}

impl Take {
    pub fn correct(&self, need: f32) -> bool {
        self.notes >= need && self.stops == 0 && self.in_window
    }
}

/// A step's run of takes: when it passes, and when it should ease.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Streak {
    pub right: u8,
    pub wrong: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Again,
    Passed,
    Ease,
}

impl Streak {
    pub fn record(&mut self, correct: bool, reps: u8) -> Verdict {
        if correct {
            self.right += 1;
            self.wrong = 0;
            if self.right >= reps.max(1) {
                return Verdict::Passed;
            }
        } else {
            self.wrong += 1;
            self.right = 0;
            if self.wrong >= EASE_AFTER {
                self.wrong = 0;
                return Verdict::Ease;
            }
        }
        Verdict::Again
    }
}

/// A tempo ladder (FR-098): up a step after three clean takes, down one after three misses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ladder {
    pub from: u16,
    pub to: u16,
    pub step: u16,
    pub at: u16,
}

impl Ladder {
    pub fn new(from: u16, to: u16, step: u16) -> Self {
        Self {
            from,
            to,
            step: step.max(1),
            at: from,
        }
    }

    /// The rung after a verdict; `None` once the top is passed.
    pub fn after(&mut self, verdict: Verdict) -> Option<u16> {
        match verdict {
            Verdict::Passed if self.at >= self.to => None,
            Verdict::Passed => {
                self.at = (self.at + self.step).min(self.to);
                Some(self.at)
            }
            Verdict::Ease => {
                // About 15 % slower, never below 60 % of the target (research § 7.10).
                let floor = (u32::from(self.to) * 6 / 10) as u16;
                self.at = self
                    .at
                    .saturating_sub(self.step.max(self.at * 15 / 100))
                    .max(floor.min(self.from));
                Some(self.at)
            }
            Verdict::Again => Some(self.at),
        }
    }
}

/// An item's place in the review schedule.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    /// How many reviews in a row went well (an index into [`INTERVALS`]).
    pub level: u8,
    /// The day number (days since 1970-01-01, local) it is next due.
    pub due: u32,
    /// The day it was last seen.
    pub seen: u32,
}

impl Review {
    /// After passing the item (first time, or a review) on `today`.
    pub fn passed(&mut self, today: u32) {
        let wait = INTERVALS[usize::from(self.level).min(INTERVALS.len() - 1)];
        self.level = (self.level + 1).min(INTERVALS.len() as u8);
        self.due = today + wait;
        self.seen = today;
    }

    /// After missing it on review: back to the start, due the next day.
    pub fn missed(&mut self, today: u32) {
        self.level = 0;
        self.due = today + 1;
        self.seen = today;
    }
}

/// What is due on `today`, at most `limit`: a recent item (reviewed at most once) first, then
/// the most overdue (FR-099: one recent, one older). Only items already passed are in `reviews`.
pub fn due(reviews: &BTreeMap<String, Review>, today: u32, limit: usize) -> Vec<String> {
    let mut due: Vec<(&String, &Review)> = reviews.iter().filter(|(_, r)| r.due <= today).collect();
    // Most overdue first; among equals, the least practised.
    due.sort_by_key(|(k, r)| (r.due, r.level, (*k).clone()));
    let mut out: Vec<String> = Vec::new();
    if let Some(recent) = due
        .iter()
        .filter(|(_, r)| r.level <= 1)
        .map(|(k, _)| (*k).clone())
        .next()
    {
        out.push(recent);
    }
    for (k, _) in &due {
        if out.len() >= limit {
            break;
        }
        if !out.contains(k) {
            out.push((*k).clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_right_in_a_row_pass_and_three_misses_ease() {
        let mut s = Streak::default();
        assert_eq!(s.record(true, 3), Verdict::Again);
        assert_eq!(s.record(false, 3), Verdict::Again);
        assert_eq!(s.record(true, 3), Verdict::Again);
        assert_eq!(s.record(true, 3), Verdict::Again);
        assert_eq!(s.record(true, 3), Verdict::Passed);
        let mut s = Streak::default();
        s.record(false, 3);
        s.record(false, 3);
        assert_eq!(s.record(false, 3), Verdict::Ease);
    }

    #[test]
    fn the_ladder_climbs_and_eases() {
        let mut l = Ladder::new(56, 72, 4);
        assert_eq!(l.after(Verdict::Passed), Some(60));
        // About 15 % slower: 60 → 51.
        assert_eq!(l.after(Verdict::Ease), Some(51));
        l.at = 72;
        assert_eq!(l.after(Verdict::Passed), None);
    }

    #[test]
    fn reviews_space_out_and_a_miss_comes_back_tomorrow() {
        let mut r = Review::default();
        r.passed(100);
        assert_eq!(r.due, 101);
        r.passed(101);
        assert_eq!(r.due, 104);
        r.passed(104);
        assert_eq!(r.due, 111);
        r.missed(111);
        assert_eq!((r.level, r.due), (0, 112));
    }

    #[test]
    fn due_brings_one_recent_and_one_older() {
        let mut m = BTreeMap::new();
        m.insert(
            "day-001/a".to_string(),
            Review {
                level: 4,
                due: 90,
                seen: 60,
            },
        );
        m.insert(
            "day-010/b".to_string(),
            Review {
                level: 1,
                due: 100,
                seen: 99,
            },
        );
        m.insert(
            "day-011/c".to_string(),
            Review {
                level: 0,
                due: 200,
                seen: 99,
            },
        );
        assert_eq!(
            due(&m, 100, 2),
            vec!["day-010/b".to_string(), "day-001/a".to_string()]
        );
    }
}
