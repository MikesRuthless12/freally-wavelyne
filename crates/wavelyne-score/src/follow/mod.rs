//! Score following (PRD FR-096): the learner's notes matched against a step's exercise —
//! **Wait** (pitch only; the music waits for the right keys), **Timed** (in tempo, each
//! expected onset matched to the nearest played onset of its pitch inside the window) and
//! **Performance** (Timed's matching, no interruption, stops counted). Then the exercise's own
//! checks — touch, loudness, balance, the pedal, the shape — on what was played.
//!
//! Pure: times in milliseconds from the take's first beat, no clock, no I/O. The audio thread
//! only queues notes; following runs on the editor thread (FR-096).

pub mod checks;
pub mod feedback;
pub mod heard;
pub mod timeline;

use timeline::Expected;

/// A key the learner played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Played {
    pub pitch: u8,
    pub on: f64,
    /// When it was let go; `None` while still held at the end.
    pub off: Option<f64>,
    pub velocity: u8,
}

/// The sustain pedal (CC 64) going down or up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pedal {
    pub at: f64,
    pub down: bool,
}

/// What happened to one expected note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    /// Inside the window: `delta` ms early (negative) or late (positive).
    OnTime {
        delta: f64,
        played: usize,
    },
    Early {
        by: f64,
        played: usize,
    },
    Late {
        by: f64,
        played: usize,
    },
    Missed,
}

impl Outcome {
    pub fn played(&self) -> Option<usize> {
        match *self {
            Outcome::OnTime { played, .. }
            | Outcome::Early { played, .. }
            | Outcome::Late { played, .. } => Some(played),
            Outcome::Missed => None,
        }
    }

    pub fn hit(&self) -> bool {
        matches!(self, Outcome::OnTime { .. })
    }
}

/// A Timed or Performance take, matched.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Matched {
    pub outcomes: Vec<Outcome>,
    /// Played keys no note asked for: (index into the played list).
    pub extra: Vec<usize>,
    /// Stops of more than a beat where notes were due.
    pub stops: u16,
}

impl Matched {
    /// The share of expected notes played (on time, or within twice the window for Wait-free
    /// counting: early and late still count as the right note).
    pub fn notes_share(&self) -> f32 {
        if self.outcomes.is_empty() {
            return 1.0;
        }
        let right = self
            .outcomes
            .iter()
            .filter(|o| o.played().is_some())
            .count();
        right as f32 / self.outcomes.len() as f32
    }

    pub fn timing_share(&self) -> f32 {
        if self.outcomes.is_empty() {
            return 1.0;
        }
        self.outcomes.iter().filter(|o| o.hit()).count() as f32 / self.outcomes.len() as f32
    }
}

/// Match a take against the expected notes. `window` is ms either side of each onset; a played
/// note further than twice the window from any expected onset of its pitch is extra.
pub fn timed(expected: &[Expected], played: &[Played], window: f64, beat_ms: f64) -> Matched {
    let mut used = vec![false; played.len()];
    let mut outcomes = Vec::with_capacity(expected.len());
    for e in expected {
        // The nearest unused onset of the same pitch, within twice the window.
        let best = played
            .iter()
            .enumerate()
            .filter(|(i, p)| !used[*i] && p.pitch == e.pitch && (p.on - e.on).abs() <= window * 2.0)
            .min_by(|a, b| (a.1.on - e.on).abs().total_cmp(&(b.1.on - e.on).abs()));
        outcomes.push(match best {
            Some((i, p)) => {
                used[i] = true;
                let delta = p.on - e.on;
                if delta.abs() <= window {
                    Outcome::OnTime { delta, played: i }
                } else if delta < 0.0 {
                    Outcome::Early {
                        by: -delta,
                        played: i,
                    }
                } else {
                    Outcome::Late {
                        by: delta,
                        played: i,
                    }
                }
            }
            None => Outcome::Missed,
        });
    }
    let extra = used
        .iter()
        .enumerate()
        .filter(|(_, u)| !**u)
        .map(|(i, _)| i)
        .collect();
    // A stop: more than a beat of silence (no new onset) while expected onsets fell inside it.
    let mut onsets: Vec<f64> = played.iter().map(|p| p.on).collect();
    onsets.sort_by(f64::total_cmp);
    let mut stops = 0;
    for w in onsets.windows(2) {
        let gap = w[1] - w[0];
        if gap > beat_ms * 1.5
            && expected
                .iter()
                .any(|e| e.on > w[0] + beat_ms * 0.5 && e.on < w[1] - beat_ms * 0.5)
        {
            stops += 1;
        }
    }
    Matched {
        outcomes,
        extra,
        stops,
    }
}

/// Wait mode: the next chord (or note) waits until all its keys are down together. Feed key
/// presses one at a time; each answers what happened.
#[derive(Clone, Debug)]
pub struct Waiter {
    groups: Vec<Vec<u8>>,
    at: usize,
    down: Vec<u8>,
    /// Wrong keys so far, by group.
    pub wrong: Vec<(usize, u8)>,
    /// Any one key of a group completes it (a drill's "any C"), not all of them (a chord).
    any: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// A right key; more of this chord to come.
    Part,
    /// The chord (or note) is complete; the music moves on.
    Advance,
    /// Not a key this note or chord asks for: marked, not taken.
    Wrong,
    /// Everything is played.
    Done,
}

impl Waiter {
    /// The expected notes grouped by onset (a chord is one group).
    pub fn new(expected: &[Expected]) -> Self {
        let mut groups: Vec<(f64, Vec<u8>)> = Vec::new();
        for e in expected {
            match groups.last_mut() {
                Some((on, g)) if (*on - e.on).abs() < 1.0 => g.push(e.pitch),
                _ => groups.push((e.on, vec![e.pitch])),
            }
        }
        Self {
            groups: groups.into_iter().map(|(_, g)| g).collect(),
            at: 0,
            down: Vec::new(),
            wrong: Vec::new(),
            any: false,
        }
    }

    /// A waiter whose every group is done by any one of its keys (a drill: any key of a name),
    /// the first of them the one the stage lights.
    pub fn any_of(groups: Vec<Vec<u8>>) -> Self {
        Self {
            groups,
            at: 0,
            down: Vec::new(),
            wrong: Vec::new(),
            any: true,
        }
    }

    /// The keys the stage lights next.
    pub fn next(&self) -> Option<&[u8]> {
        let group = self.groups.get(self.at)?;
        Some(if self.any {
            &group[..group.len().min(1)]
        } else {
            group
        })
    }

    pub fn press(&mut self, pitch: u8) -> Step {
        let Some(group) = self.groups.get(self.at) else {
            return Step::Done;
        };
        if !group.contains(&pitch) {
            self.wrong.push((self.at, pitch));
            return Step::Wrong;
        }
        if !self.down.contains(&pitch) {
            self.down.push(pitch);
        }
        if self.any || group.iter().all(|p| self.down.contains(p)) {
            self.at += 1;
            self.down.clear();
            if self.at == self.groups.len() {
                return Step::Done;
            }
            return Step::Advance;
        }
        Step::Part
    }

    /// The keys of the group waited for still to come (all of [`Self::next`] until one is
    /// down): what a note heard is read against (PRD FR-164) — a chord sung a note at a time,
    /// each name taken for the note of it not yet sung.
    pub fn pending(&self) -> Vec<u8> {
        self.next()
            .map(|group| {
                group
                    .iter()
                    .copied()
                    .filter(|p| !self.down.contains(p))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// A key let go before its chord was complete no longer counts towards it.
    pub fn release(&mut self, pitch: u8) {
        self.down.retain(|p| *p != pitch);
    }

    pub fn finished(&self) -> bool {
        self.at >= self.groups.len()
    }

    /// The group waited for now (its place among the onsets).
    pub fn at(&self) -> usize {
        self.at
    }

    /// Every note it waits for, chords counted note by note (a drill's target is one).
    pub fn notes(&self) -> usize {
        if self.any {
            self.groups.len()
        } else {
            self.groups.iter().map(Vec::len).sum()
        }
    }
}
