//! Feedback (PRD FR-097): what a take did well and what to fix, said the way a teacher says
//! it — the bar and beat, the dimension (notes, time, touch, pedal, sound), and the fix — and
//! praising the work, never the person. The words themselves are the page's (`lessons.fb.*`
//! in every language); this module chooses and orders them.

use serde::Serialize;
use ts_rs::TS;

use super::checks::Miss;
use super::timeline::{Expected, Hand};
use super::{Matched, Outcome};

/// One thing to fix, costliest first. (Its fields are camelCase on the page: `rename_all`
/// on an enum renames only the variants.)
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Issue {
    /// A wrong or missed note, and the bars to play slowly round it.
    Note {
        bar: u16,
        beat: f32,
        missed: u8,
        #[serde(rename = "rightHand")]
        right_hand: bool,
        from: u16,
        to: u16,
    },
    /// Early or late: by about `ms`.
    Time {
        bar: u16,
        beat: f32,
        ms: u16,
        late: bool,
    },
    Stops {
        count: u16,
    },
    Touch {
        bar: u16,
        staccato: bool,
        #[serde(rename = "rightHand")]
        right_hand: bool,
    },
    Loudness {
        soft: bool,
    },
    Balance {
        #[serde(rename = "tuneInBass")]
        tune_in_bass: bool,
    },
    Top {
        bar: u16,
    },
    Held {
        bar: u16,
    },
    Together {
        bar: u16,
    },
    Pedal {
        bar: u16,
        legato: bool,
    },
    Shape {
        shape: String,
    },
    Pulse {
        bar: u16,
    },
    /// A written accent not played out, or a ghost note too loud (FR-143).
    Weight {
        bar: u16,
        ghost: bool,
    },
}

/// The summary after a take (a Performance take always gets one).
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    /// Share of the notes right, 0–100.
    pub notes: u8,
    /// Share on time, 0–100.
    pub timing: u8,
    pub good: Vec<String>,
    /// At most three, the costliest first.
    pub issues: Vec<Issue>,
    /// The next practice step: the bars to loop and the tempo to try them at.
    pub next: Option<Next>,
    /// A drum take's place against the grid (FR-143, quantise as a diagnosis): its hits' mean
    /// offset (ms, late positive) and their spread.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub drift: Option<Drift>,
    /// Judged by ear (PRD FR-164): listened to, its notes and time judged and nothing a
    /// microphone cannot tell (`heard::by_ear`).
    pub heard: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Drift {
    pub mean_ms: f32,
    pub spread_ms: f32,
}

/// The played notes' offsets from their notes (ms, late positive): their mean and spread, or
/// `None` for fewer than two.
pub fn drift(m: &Matched) -> Option<Drift> {
    let deltas: Vec<f64> = m
        .outcomes
        .iter()
        .filter_map(|o| match *o {
            Outcome::OnTime { delta, .. } => Some(delta),
            Outcome::Early { by, .. } => Some(-by),
            Outcome::Late { by, .. } => Some(by),
            _ => None,
        })
        .collect();
    if deltas.len() < 2 {
        return None;
    }
    let (mean, spread) = mean_spread(&deltas)?;
    #[allow(clippy::cast_possible_truncation)]
    Some(Drift {
        mean_ms: mean as f32,
        spread_ms: spread as f32,
    })
}

/// The mean of `xs` and their spread (the population standard deviation); `None` for none.
pub fn mean_spread(xs: &[f64]) -> Option<(f64, f64)> {
    if xs.is_empty() {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let n = xs.len() as f64;
    let mean = xs.iter().sum::<f64>() / n;
    let spread = (xs.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / n).sqrt();
    Some((mean, spread))
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Next {
    pub from_bar: u16,
    pub to_bar: u16,
    pub bpm: u16,
    pub times: u8,
}

/// Build the summary of a take. `bpm` is the tempo it was played at.
pub fn summarize(expected: &[Expected], m: &Matched, misses: &[Miss], bpm: u16) -> Summary {
    let last_bar = expected.iter().map(|e| e.bar).max().unwrap_or(1);
    // A bar with one either side, inside the exercise.
    let around = |bar: u16| {
        (
            bar.saturating_sub(1).max(1),
            (bar + 1).min(last_bar).max(bar),
        )
    };
    let mut issues: Vec<(u32, Issue)> = Vec::new();
    // Notes: each missed note costs most.
    let mut missed_by_bar: std::collections::BTreeMap<u16, (f32, u8, bool)> =
        std::collections::BTreeMap::new();
    for (e, o) in expected.iter().zip(&m.outcomes) {
        if matches!(o, Outcome::Missed) {
            let entry = missed_by_bar
                .entry(e.bar)
                .or_insert((e.beat, 0, e.hand == Hand::Right));
            entry.1 = entry.1.saturating_add(1);
        }
    }
    for (bar, (beat, missed, right_hand)) in &missed_by_bar {
        let (from, to) = around(*bar);
        issues.push((
            100 * u32::from(*missed),
            Issue::Note {
                bar: *bar,
                beat: *beat,
                missed: *missed,
                right_hand: *right_hand,
                from,
                to,
            },
        ));
    }
    // Timing: the worst early or late note of each bar.
    let mut worst: std::collections::BTreeMap<u16, (f64, f32, bool)> =
        std::collections::BTreeMap::new();
    for (e, o) in expected.iter().zip(&m.outcomes) {
        let (by, late) = match *o {
            Outcome::Early { by, .. } => (by, false),
            Outcome::Late { by, .. } => (by, true),
            _ => continue,
        };
        let w = worst.entry(e.bar).or_insert((0.0, e.beat, late));
        if by > w.0 {
            *w = (by, e.beat, late);
        }
    }
    for (bar, (ms, beat, late)) in worst {
        issues.push((
            ms as u32,
            Issue::Time {
                bar,
                beat,
                ms: ((ms / 10.0).round() * 10.0) as u16,
                late,
            },
        ));
    }
    if m.stops > 0 {
        issues.push((150 * u32::from(m.stops), Issue::Stops { count: m.stops }));
    }
    for miss in misses {
        let (cost, issue) = match miss {
            Miss::Touch { hand, want, bar } => (
                60,
                Issue::Touch {
                    bar: *bar,
                    staccato: matches!(want, crate::lessons::day::Touch::Staccato),
                    right_hand: *hand == Hand::Right,
                },
            ),
            Miss::Level { want, .. } => (
                40,
                Issue::Loudness {
                    soft: matches!(want, crate::lessons::day::Level::Soft),
                },
            ),
            Miss::Balance { want, .. } => (
                50,
                Issue::Balance {
                    tune_in_bass: *want < 0,
                },
            ),
            Miss::Top { bar } => (45, Issue::Top { bar: *bar }),
            Miss::Held { bar } => (40, Issue::Held { bar: *bar }),
            Miss::Spread { bar, .. } => (55, Issue::Together { bar: *bar }),
            Miss::Pedal { want, bar } => (
                70,
                Issue::Pedal {
                    bar: *bar,
                    legato: matches!(want, crate::lessons::day::PedalRule::Legato),
                },
            ),
            Miss::Shape { want } => (
                35,
                Issue::Shape {
                    shape: format!("{want:?}").to_lowercase(),
                },
            ),
            Miss::Accents { bar } => (30, Issue::Pulse { bar: *bar }),
            Miss::Weight { bar, ghost } => (
                30,
                Issue::Weight {
                    bar: *bar,
                    ghost: *ghost,
                },
            ),
            Miss::Notes { .. } | Miss::Stops(_) => continue,
        };
        issues.push((cost, issue));
    }
    issues.sort_by_key(|(cost, _)| std::cmp::Reverse(*cost));
    let issues: Vec<Issue> = issues.into_iter().take(3).map(|(_, i)| i).collect();
    let notes = (m.notes_share() * 100.0).round() as u8;
    let timing = (m.timing_share() * 100.0).round() as u8;
    let mut good = Vec::new();
    if notes == 100 {
        good.push("allNotes".to_string());
    } else if notes >= 90 {
        good.push("mostNotes".to_string());
    }
    if timing >= 90 {
        good.push("steady".to_string());
    }
    if m.stops == 0 {
        good.push("keptGoing".to_string());
    }
    let next = issues.first().map(|i| {
        let bar = match i {
            Issue::Note { bar, .. }
            | Issue::Time { bar, .. }
            | Issue::Touch { bar, .. }
            | Issue::Top { bar }
            | Issue::Held { bar }
            | Issue::Together { bar }
            | Issue::Pedal { bar, .. }
            | Issue::Pulse { bar } => *bar,
            _ => 1,
        };
        // Loop the bar with one either side, about 15 % slower, three times right.
        let (from_bar, to_bar) = around(bar);
        Next {
            from_bar,
            to_bar,
            bpm: (u32::from(bpm) * 85 / 100) as u16,
            times: 3,
        }
    });
    Summary {
        notes,
        timing,
        good,
        issues,
        next,
        drift: None,
        heard: false,
    }
}
