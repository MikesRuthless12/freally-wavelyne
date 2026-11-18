//! ⛔ **The mallets' sticking** (Phase M14.2, TASK-956): which hand, and which of its two
//! mallets, strikes each bar — the way a mallet player sticks a line and voices a chord.
//!
//! - **A line** alternates hands, as a player's sticking does, the mallets passing bar by bar; a
//!   leap under both hands' last bars is the left's, a leap over both the right's.
//! - **Two notes struck together** are a hand each, the lower the left's.
//! - **Three or four**: the four-mallet grip — the left hand's outer and inner mallets on the two
//!   lowest, the right's inner and outer on the two highest; three, the left two and the right
//!   inner, or the left inner and the right two, whichever keeps each hand's two mallets within
//!   [`HAND_SPREAD`] of each other.
//! - **More than four**: the four a player would keep (the two lowest and the two highest); the
//!   rest unplayed.
//! - A note off the bars is unplayed (the plan's `unreachable`).
//!
//! ⛔ Rule-based and deterministic (the charter): the same song, the same sticking.

use crate::hands::{slices, PlanNote};
use crate::model::{Arrangement, Hand, HandPlan, InstrumentId, TouchEvent};

/// The most two mallets in one hand stretch apart, in semitones (an octave and a third).
pub const HAND_SPREAD: u8 = 16;

/// How far past both hands a note must lie, in semitones, to be the nearer side's rather than
/// the next in the sticking.
const LEAP: u8 = 2;

/// The bar a pitch is on (`art/blender/mallets/bars.py`'s node names).
pub fn bar(pitch: u8) -> String {
    format!("bar_{pitch:03}")
}

/// The sticking of `arrangement`'s heard notes on the bars `low..=high` of `instrument`.
pub fn plan(
    arrangement: &Arrangement,
    instrument: InstrumentId,
    (low, high): (u8, u8),
) -> HandPlan {
    let notes = crate::hands::plan::notes_of(arrangement);
    let mut touches = Vec::new();
    let mut unreachable = Vec::new();
    let (on, off): (Vec<PlanNote>, Vec<PlanNote>) = notes
        .into_iter()
        .partition(|n| (low..=high).contains(&n.pitch));
    unreachable.extend(off.iter().map(|n| n.id));
    // The last bar each hand struck, and the hand that struck last.
    let mut last_left: Option<u8> = None;
    let mut last_right: Option<u8> = None;
    let mut last_hand = Hand::Left;
    for slice in slices(&on) {
        let mut struck: Vec<&PlanNote> = slice.onsets.iter().map(|&i| &on[i]).collect();
        struck.sort_by_key(|n| (n.pitch, n.id));
        let doubles: Vec<u32> = slice.doubles.iter().map(|&(i, _)| on[i].id).collect();
        let voiced = voice(&struck, last_left, last_right, last_hand);
        for (note, who) in struck.iter().zip(&voiced) {
            match who {
                Some((hand, mallet)) => touches.push(TouchEvent {
                    note_id: note.id,
                    start_tick: note.start,
                    len_ticks: note.len,
                    pitch: note.pitch,
                    vel: note.vel,
                    hand: *hand,
                    finger: *mallet,
                    part: bar(note.pitch),
                    action: "strike".into(),
                    at: 0.0,
                }),
                None => unreachable.push(note.id),
            }
        }
        // A note struck in unison with another rides on the same mallet.
        unreachable.extend(doubles);
        for (note, who) in struck.iter().zip(&voiced) {
            if let Some((hand, _)) = who {
                match hand {
                    Hand::Left => last_left = Some(note.pitch),
                    Hand::Right => last_right = Some(note.pitch),
                }
                last_hand = *hand;
            }
        }
    }
    touches.sort_by_key(|t| (t.start_tick, t.pitch, t.note_id));
    unreachable.sort_unstable();
    unreachable.dedup();
    HandPlan {
        touches,
        unreachable,
        ..HandPlan::new(arrangement.id, instrument)
    }
}

/// Who strikes each of `struck` (sorted low to high): a hand and its mallet (1 inner, 2 outer),
/// or none.
fn voice(
    struck: &[&PlanNote],
    last_left: Option<u8>,
    last_right: Option<u8>,
    last_hand: Hand,
) -> Vec<Option<(Hand, u8)>> {
    let n = struck.len();
    let mut out = vec![None; n];
    match n {
        0 => {}
        1 => {
            let p = struck[0].pitch;
            let hand = match (last_left, last_right) {
                // A leap under both hands is the left's, over both the right's …
                (Some(l), Some(r)) if p + LEAP < l.min(r) => Hand::Left,
                (Some(l), Some(r)) if p > l.max(r) + LEAP => Hand::Right,
                // ⛔ … and a line alternates its sticking, the mallets passing bar by bar.
                (Some(_), Some(_)) | (None, Some(_)) | (Some(_), None) => other(last_hand),
                // The first note: under middle C the left's, else the right's.
                (None, None) if p < 60 => Hand::Left,
                (None, None) => Hand::Right,
            };
            out[0] = Some((hand, 1));
        }
        2 => {
            out[0] = Some((Hand::Left, 1));
            out[1] = Some((Hand::Right, 1));
        }
        3 => {
            let (a, b, c) = (struck[0].pitch, struck[1].pitch, struck[2].pitch);
            // The left two, else the right two, each within a hand's spread.
            if b - a <= HAND_SPREAD {
                out[0] = Some((Hand::Left, 2));
                out[1] = Some((Hand::Left, 1));
                out[2] = Some((Hand::Right, 1));
            } else if c - b <= HAND_SPREAD {
                out[0] = Some((Hand::Left, 1));
                out[1] = Some((Hand::Right, 1));
                out[2] = Some((Hand::Right, 2));
            } else {
                out[0] = Some((Hand::Left, 1));
                out[2] = Some((Hand::Right, 1));
            }
        }
        _ => {
            // The two lowest and the two highest: the four mallets.
            let (lo, hi) = (0, n - 1);
            if struck[1].pitch - struck[lo].pitch <= HAND_SPREAD {
                out[lo] = Some((Hand::Left, 2));
                out[1] = Some((Hand::Left, 1));
            } else {
                out[lo] = Some((Hand::Left, 1));
            }
            if struck[hi].pitch - struck[hi - 1].pitch <= HAND_SPREAD {
                out[hi - 1] = Some((Hand::Right, 1));
                out[hi] = Some((Hand::Right, 2));
            } else {
                out[hi] = Some((Hand::Right, 1));
            }
        }
    }
    out
}

const fn other(hand: Hand) -> Hand {
    match hand {
        Hand::Left => Hand::Right,
        Hand::Right => Hand::Left,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MalletModel, Origin, Part, PartKind, PlayedNote, Scale, Voicing};

    const MARIMBA: InstrumentId = InstrumentId::Mallets(MalletModel::Marimba);

    fn song(notes: &[(u32, u8)]) -> Arrangement {
        let notes = notes
            .iter()
            .enumerate()
            .map(|(i, &(start, pitch))| PlayedNote::new(i as u32 + 1, start, 200, pitch, 100))
            .collect();
        Arrangement {
            id: 0,
            origin: Origin::Hand,
            bpm: 120.0,
            time_sig: (4, 4),
            key_root: 0,
            scale: Scale::Major,
            bars: 2,
            ppq: 480,
            voicing: Voicing::Raw,
            parts: vec![Part::new(PartKind::Melody, notes)],
            loop_ticks: 3840,
            lyrics: Vec::new(),
            drums: None,
        }
    }

    fn who(plan: &HandPlan) -> Vec<(u8, Hand, u8)> {
        plan.touches
            .iter()
            .map(|t| (t.pitch, t.hand, t.finger))
            .collect()
    }

    #[test]
    fn a_line_alternates_its_hands_and_strikes_each_note_on_its_own_bar() {
        let plan = plan(
            &song(&[(0, 60), (240, 62), (480, 64), (720, 65)]),
            MARIMBA,
            (36, 96),
        );
        let hands: Vec<Hand> = plan.touches.iter().map(|t| t.hand).collect();
        assert_eq!(hands, [Hand::Right, Hand::Left, Hand::Right, Hand::Left]);
        assert!(plan
            .touches
            .iter()
            .all(|t| t.part == bar(t.pitch) && t.action == "strike"));
        assert!(plan.unreachable.is_empty());
    }

    #[test]
    fn a_note_under_both_hands_is_the_lefts_and_over_both_the_rights() {
        // Two notes set the hands; then one far below, one far above.
        let plan = plan(
            &song(&[(0, 60), (0, 67), (480, 48), (960, 84)]),
            MARIMBA,
            (36, 96),
        );
        let w = who(&plan);
        assert_eq!(w[2], (48, Hand::Left, 1));
        assert_eq!(w[3], (84, Hand::Right, 1));
    }

    #[test]
    fn four_notes_together_are_the_four_mallets_low_to_high() {
        let plan = plan(
            &song(&[(0, 48), (0, 55), (0, 64), (0, 71)]),
            MARIMBA,
            (36, 96),
        );
        assert_eq!(
            who(&plan),
            [
                (48, Hand::Left, 2),
                (55, Hand::Left, 1),
                (64, Hand::Right, 1),
                (71, Hand::Right, 2)
            ]
        );
    }

    #[test]
    fn more_than_four_keeps_the_outer_four_and_a_bar_off_the_keyboard_is_unplayed() {
        let plan = plan(
            &song(&[(0, 48), (0, 52), (0, 55), (0, 60), (0, 64), (480, 30)]),
            MARIMBA,
            (36, 96),
        );
        assert_eq!(plan.touches.len(), 4);
        // The middle of five (55) and the bar under the marimba (30) are unplayed.
        assert_eq!(plan.unreachable, [3, 6]);
    }

    #[test]
    fn the_same_song_is_stuck_the_same_way() {
        let s = song(&[(0, 60), (120, 64), (240, 67), (240, 72), (480, 59)]);
        assert_eq!(plan(&s, MARIMBA, (36, 96)), plan(&s, MARIMBA, (36, 96)));
    }
}
