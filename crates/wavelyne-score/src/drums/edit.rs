//! The step sequencer's edits (PRD FR-147; roadmap TASK-332): the Drums part as a grid of
//! sixteenths, a hit set or cleared in a step, and the swing that moves the grid's off-beats.
//!
//! - **A step is a sixteenth.** Step `k` of the loop starts at [`step_tick`]: the even steps on
//!   the eighths, the odd ones [`Drums::swing`] of a sixteenth past straight.
//! - **A hit sits in its nearest step** ([`step_of`]): a take's hits, off the grid, keep their
//!   timing until their step is edited, and then take the grid.
//! - **Swing moves only what the grid holds:** a hit exactly on an off-beat step moves with
//!   the swing; one off the grid stays where it was played, and swinging back returns every
//!   moved hit exactly.
//! - Every edit makes the part the producer's ([`Drums::played`], the section's decision 7)
//!   and is one undo step ([`History`]).

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::drummap::DrumMap;
use crate::model::{Drums, PlayedNote, PPQ};
use crate::steps::Steps;

/// A step: a sixteenth.
pub const STEP: u32 = PPQ / 4;
/// The most swing: the off-beat sixteenth half a sixteenth late (75 % swing).
pub const SWING_MAX: f32 = 0.5;

/// Where step `step` starts with `swing`.
pub fn step_tick(step: u32, swing: f32) -> u32 {
    let pair = step / 2 * (2 * STEP);
    if step.is_multiple_of(2) {
        pair
    } else {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let late = (swing.clamp(0.0, SWING_MAX) * STEP as f32).round() as u32;
        pair + STEP + late
    }
}

/// The step of a grid `steps` long a hit at `tick` sits in with `swing`: the nearest one's
/// start — a hit just before the loop's end on its downbeat, the first step.
pub fn step_of(tick: u32, swing: f32, steps: u32) -> u32 {
    let pair = tick / (2 * STEP) * 2;
    let nearest = [pair, pair + 1, pair + 2]
        .into_iter()
        .min_by_key(|&k| step_tick(k, swing).abs_diff(tick))
        .unwrap_or(pair);
    nearest % steps.max(1)
}

/// A hit the sequencer sets: its step, its note and its velocity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StepHit {
    pub step: u32,
    pub pitch: u8,
    pub vel: u8,
}

/// A step's hit on a note, to clear.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StepRef {
    pub step: u32,
    pub pitch: u8,
}

/// One sequencer edit (PRD FR-147).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum DrumEdit {
    /// Hits set: a step already holding a hit on that note takes the velocity (and the grid);
    /// an empty one gains a sixteenth's hit. A click, a paint, a right-drag dragged back, a
    /// velocity bar.
    Set { hits: Vec<StepHit> },
    /// The hits in these steps on these notes taken away: a click on a hit, a right-drag.
    Clear { hits: Vec<StepRef> },
    /// The swing (0 straight … [`SWING_MAX`]).
    Swing { amount: f32 },
}

/// The most hits one edit names (a paint across 8 bars of every pad is 2,048).
pub const MAX_EDIT_HITS: usize = 4_096;

/// Why an edit was refused.
pub type Refused = &'static str;

/// `edit` on `drums`, a loop `loop_ticks` long: the part changed and the producer's.
pub fn apply(drums: &mut Drums, edit: &DrumEdit, loop_ticks: u32) -> Result<(), Refused> {
    let swing = drums.swing;
    let steps = loop_ticks.div_ceil(STEP);
    match edit {
        DrumEdit::Set { hits } => {
            if hits.len() > MAX_EDIT_HITS
                || hits
                    .iter()
                    .any(|h| h.step >= steps || h.pitch > 127 || !(1..=127).contains(&h.vel))
            {
                return Err("a step outside the loop, or a note or velocity outside MIDI's");
            }
            // Each step's hit on each note (the last named winning): its velocity, and the
            // length of a hit already there (a sixteenth for a new one).
            let mut set: HashMap<(u8, u32), (u8, Option<u32>)> = HashMap::with_capacity(hits.len());
            for hit in hits {
                set.entry((hit.pitch, hit.step))
                    .or_insert((hit.vel, None))
                    .0 = hit.vel;
            }
            // The step's hits on that note go; one takes the grid with the new velocity.
            drums.notes.retain(|n| {
                match set.get_mut(&(n.pitch, step_of(n.start_tick, swing, steps))) {
                    Some((_, len)) => {
                        len.get_or_insert(n.len_ticks);
                        false
                    }
                    None => true,
                }
            });
            for ((pitch, step), (vel, len)) in set {
                let at = step_tick(step, swing);
                if at < loop_ticks {
                    let len = len.unwrap_or(STEP).min(loop_ticks - at);
                    drums.notes.push(PlayedNote::new(0, at, len, pitch, vel));
                }
            }
        }
        DrumEdit::Clear { hits } => {
            if hits.len() > MAX_EDIT_HITS {
                return Err("too many hits in one edit");
            }
            let clear: HashSet<(u8, u32)> = hits.iter().map(|h| (h.pitch, h.step)).collect();
            drums
                .notes
                .retain(|n| !clear.contains(&(n.pitch, step_of(n.start_tick, swing, steps))));
        }
        DrumEdit::Swing { amount } => {
            if !(0.0..=SWING_MAX).contains(amount) {
                return Err("swing outside its range");
            }
            for note in &mut drums.notes {
                let step = step_of(note.start_tick, swing, steps);
                if !step.is_multiple_of(2) && note.start_tick == step_tick(step, swing) {
                    let to = step_tick(step, *amount);
                    if to < loop_ticks {
                        note.len_ticks = note.len_ticks.min(loop_ticks - to);
                        note.start_tick = to;
                    }
                }
            }
            drums.swing = *amount;
        }
    }
    drums.notes.sort_by_key(|n| (n.start_tick, n.pitch));
    drums.played = true;
    Ok(())
}

/// The sequencer's Undo and Redo: the part before each edit.
pub type History = Steps<Drums>;

impl History {
    /// `edit` on `drums` (an imported part's through `map`: [`super::import::edit`]),
    /// remembered for Undo.
    pub fn apply(
        &mut self,
        drums: &mut Drums,
        map: &DrumMap,
        edit: &DrumEdit,
        loop_ticks: u32,
    ) -> Result<(), Refused> {
        let before = drums.clone();
        super::import::edit(drums, map, edit, loop_ticks)?;
        self.keep(before);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR: u32 = 4 * PPQ;

    fn drums(hits: &[(u32, u8)]) -> Drums {
        Drums {
            notes: hits
                .iter()
                .map(|&(tick, pitch)| PlayedNote::new(0, tick, STEP, pitch, 100))
                .collect(),
            ..Drums::default()
        }
    }

    fn ticks(d: &Drums) -> Vec<(u32, u8)> {
        d.notes.iter().map(|n| (n.start_tick, n.pitch)).collect()
    }

    #[test]
    fn a_set_and_a_clear_change_exactly_their_steps() {
        let mut d = drums(&[(0, 36), (2 * STEP, 42)]);
        apply(
            &mut d,
            &DrumEdit::Set {
                hits: vec![StepHit {
                    step: 4,
                    pitch: 38,
                    vel: 90,
                }],
            },
            BAR,
        )
        .unwrap();
        assert_eq!(ticks(&d), vec![(0, 36), (2 * STEP, 42), (4 * STEP, 38)]);
        assert!(d.played, "an edit makes the part the producer's");
        apply(
            &mut d,
            &DrumEdit::Clear {
                hits: vec![StepRef { step: 2, pitch: 42 }],
            },
            BAR,
        )
        .unwrap();
        assert_eq!(ticks(&d), vec![(0, 36), (4 * STEP, 38)]);
    }

    #[test]
    fn a_step_set_again_takes_the_velocity_and_the_grid() {
        // A take's hit played a little late, in step 4.
        let mut d = drums(&[(4 * STEP + 7, 38)]);
        apply(
            &mut d,
            &DrumEdit::Set {
                hits: vec![StepHit {
                    step: 4,
                    pitch: 38,
                    vel: 40,
                }],
            },
            BAR,
        )
        .unwrap();
        assert_eq!(d.notes.len(), 1);
        assert_eq!((d.notes[0].start_tick, d.notes[0].vel), (4 * STEP, 40));
    }

    #[test]
    fn swing_moves_only_the_grids_off_beats_and_back_exactly() {
        // On the grid: the downbeat, an off-beat sixteenth; off it: a take's hit.
        let mut d = drums(&[(0, 42), (STEP, 42), (6 * STEP + 5, 38)]);
        let before = ticks(&d);
        apply(&mut d, &DrumEdit::Swing { amount: 0.3 }, BAR).unwrap();
        let late = (0.3 * STEP as f32).round() as u32;
        assert_eq!(
            ticks(&d),
            vec![(0, 42), (STEP + late, 42), (6 * STEP + 5, 38)]
        );
        apply(&mut d, &DrumEdit::Swing { amount: 0.0 }, BAR).unwrap();
        assert_eq!(ticks(&d), before);
        assert!(apply(&mut d, &DrumEdit::Swing { amount: 0.9 }, BAR).is_err());
    }

    #[test]
    fn a_hit_just_before_the_loops_end_sits_on_its_downbeat_and_is_cleared_there() {
        let mut d = drums(&[(BAR - 10, 36)]);
        let clear = DrumEdit::Clear {
            hits: vec![StepRef { step: 0, pitch: 36 }],
        };
        apply(&mut d, &clear, BAR).unwrap();
        assert!(d.notes.is_empty());
    }

    #[test]
    fn a_step_outside_the_loop_is_refused() {
        let mut d = drums(&[]);
        let edit = DrumEdit::Set {
            hits: vec![StepHit {
                step: 16,
                pitch: 36,
                vel: 100,
            }],
        };
        assert!(apply(&mut d, &edit, BAR).is_err());
        assert!(d.notes.is_empty());
    }

    #[test]
    fn undo_returns_the_part_and_redo_the_edit() {
        let mut history = History::default();
        let mut d = drums(&[(0, 36)]);
        let start = d.clone();
        let edit = DrumEdit::Set {
            hits: vec![StepHit {
                step: 8,
                pitch: 38,
                vel: 100,
            }],
        };
        history
            .apply(&mut d, &DrumMap::default(), &edit, BAR)
            .unwrap();
        let edited = d.clone();
        let back = history.undo(&d).unwrap();
        assert_eq!(back, start);
        let again = history.redo(&back).unwrap();
        assert_eq!(again, edited);
        assert!(history.can_undo() && !history.can_redo());
    }
}
