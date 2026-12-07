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
use crate::model::{Arrangement, Hand, HandPlan, InstrumentId, MalletModel, TouchEvent};

/// The most two mallets in one hand stretch apart, in semitones (an octave and a third).
pub const HAND_SPREAD: u8 = 16;

/// How far past both hands a note must lie, in semitones, to be the nearer side's rather than
/// the next in the sticking.
const LEAP: u8 = 2;

/// The bar a pitch is on (`art/blender/mallets/bars.py`'s node names).
pub fn bar(pitch: u8) -> String {
    format!("bar_{pitch:03}")
}

/// ⛔ How an instrument is struck (TASK-956): its notes, the mallets in each hand (two: the
/// four-mallet grip; one: a stick, a hammer or a beater a hand), and the part a note is struck on.
#[derive(Clone, Copy)]
pub struct Bars {
    pub low: u8,
    pub high: u8,
    pub per_hand: u8,
    pub part: fn(u8) -> String,
}

/// The timpani's four drums, the largest first: each the notes its pedal tunes it to.
pub const TIMPANI: [(u8, u8); 4] = [(38, 45), (41, 48), (46, 53), (50, 57)];

/// The drum a note is played on: the one it lies nearest the middle of.
pub fn drum(pitch: u8) -> usize {
    (0..TIMPANI.len())
        .min_by_key(|&i| {
            let (lo, hi) = TIMPANI[i];
            let out = lo.saturating_sub(pitch) + pitch.saturating_sub(hi);
            (
                out,
                (u16::from(lo) + u16::from(hi)).abs_diff(2 * u16::from(pitch)),
                i,
            )
        })
        .unwrap_or(0)
}

fn timpani_part(pitch: u8) -> String {
    bar(drum(pitch) as u8)
}

fn gong_part(_: u8) -> String {
    bar(0)
}

/// Each struck instrument's bars.
pub const fn bars_of(model: MalletModel) -> Bars {
    let (low, high, per_hand, part): (u8, u8, u8, fn(u8) -> String) = match model {
        MalletModel::Marimba => (36, 96, 2, bar),
        MalletModel::Xylophone => (53, 96, 2, bar),
        MalletModel::Vibraphone => (53, 89, 2, bar),
        MalletModel::Glockenspiel => (55, 84, 2, bar),
        MalletModel::TubularBells => (60, 77, 1, bar),
        MalletModel::Timpani => (38, 57, 1, timpani_part),
        MalletModel::Steelpan => (60, 88, 1, bar),
        MalletModel::Gong => (0, 127, 1, gong_part),
        // Played by the thumbs (`touch::thumbs`), never struck.
        MalletModel::Kalimba => (60, 88, 1, bar),
    };
    Bars {
        low,
        high,
        per_hand,
        part,
    }
}

/// The sticking of `arrangement`'s heard notes on `instrument`'s `bars`.
pub fn plan(arrangement: &Arrangement, instrument: InstrumentId, bars: Bars) -> HandPlan {
    let (low, high) = (bars.low, bars.high);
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
        // One mallet a hand: the lowest and the highest, the rest unplayed.
        if bars.per_hand == 1 && struck.len() > 2 {
            let inner = struck.len() - 1;
            unreachable.extend(struck[1..inner].iter().map(|n| n.id));
            struck = vec![struck[0], struck[inner]];
        }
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
                    part: (bars.part)(note.pitch),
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
    fn one_mallet_a_hand_plays_the_lowest_and_the_highest_of_a_chord() {
        let s = song(&[(0, 60), (0, 64), (0, 67), (0, 72)]);
        let plan = plan(&s, MARIMBA, bars_of(MalletModel::TubularBells));
        let struck: Vec<(Hand, u8, u8)> = plan
            .touches
            .iter()
            .map(|t| (t.hand, t.finger, t.pitch))
            .collect();
        assert_eq!(struck, [(Hand::Left, 1, 60), (Hand::Right, 1, 72)]);
        assert_eq!(plan.unreachable.len(), 2);
    }

    #[test]
    fn the_timpani_play_each_note_on_the_drum_it_sits_in_the_middle_of_and_a_gong_on_its_one() {
        assert_eq!(drum(38), 0);
        assert_eq!(drum(44), 1);
        assert_eq!(drum(49), 2);
        assert_eq!(drum(55), 3);
        assert_eq!((bars_of(MalletModel::Timpani).part)(55), "bar_003");
        assert_eq!((bars_of(MalletModel::Gong).part)(90), "bar_000");
    }

    #[test]
    fn a_line_alternates_its_hands_and_strikes_each_note_on_its_own_bar() {
        let plan = plan(
            &song(&[(0, 60), (240, 62), (480, 64), (720, 65)]),
            MARIMBA,
            bars_of(MalletModel::Marimba),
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
            bars_of(MalletModel::Marimba),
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
            bars_of(MalletModel::Marimba),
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
            bars_of(MalletModel::Marimba),
        );
        assert_eq!(plan.touches.len(), 4);
        // The middle of five (55) and the bar under the marimba (30) are unplayed.
        assert_eq!(plan.unreachable, [3, 6]);
    }

    #[test]
    fn the_same_song_is_stuck_the_same_way() {
        let s = song(&[(0, 60), (120, 64), (240, 67), (240, 72), (480, 59)]);
        assert_eq!(
            plan(&s, MARIMBA, bars_of(MalletModel::Marimba)),
            plan(&s, MARIMBA, bars_of(MalletModel::Marimba))
        );
    }
}
