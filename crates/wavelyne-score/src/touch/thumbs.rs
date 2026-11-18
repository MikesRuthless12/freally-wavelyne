//! ⛔ **The kalimba's thumbs** (Phase M14.2, TASK-957): seventeen tines in C, the lowest in the
//! middle and the rest outward a side at a time — D on the left, E on the right, F on the left …
//! — each pressed and let go by its side's thumb (`wkey_t<midi>`). A note off the tines (a sharp)
//! is unplayed; two at once are a thumb each when they lie on both sides.
//!
//! ⛔ Rule-based and deterministic (the charter).

use crate::hands::{slices, PlanNote};
use crate::model::{Arrangement, Hand, HandPlan, InstrumentId, TouchEvent};

/// The tines, low to high: C4's major scale over two octaves and a third.
pub const TINES: [u8; 17] = [
    60, 62, 64, 65, 67, 69, 71, 72, 74, 76, 77, 79, 81, 83, 84, 86, 88,
];

/// The side a tine lies on: the lowest in the middle (the right thumb's), then left, right, …
pub fn side(pitch: u8) -> Option<Hand> {
    let i = TINES.iter().position(|&t| t == pitch)?;
    Some(if i % 2 == 0 { Hand::Right } else { Hand::Left })
}

/// The thumbs' plan of `arrangement`'s heard notes.
pub fn plan(arrangement: &Arrangement, instrument: InstrumentId) -> HandPlan {
    let notes = crate::hands::plan::notes_of(arrangement);
    let mut touches = Vec::new();
    let mut unreachable = Vec::new();
    for slice in slices(&notes) {
        unreachable.extend(slice.doubles.iter().map(|&(i, _)| notes[i].id));
        let mut struck: Vec<&PlanNote> = slice.onsets.iter().map(|&i| &notes[i]).collect();
        struck.sort_by_key(|n| (std::cmp::Reverse(n.pitch), n.id));
        let mut used = [false; 2];
        for n in struck {
            let Some(hand) = side(n.pitch) else {
                unreachable.push(n.id);
                continue;
            };
            let thumb = usize::from(hand == Hand::Right);
            if used[thumb] {
                unreachable.push(n.id);
                continue;
            }
            used[thumb] = true;
            touches.push(TouchEvent {
                note_id: n.id,
                start_tick: n.start,
                len_ticks: n.len.min(240),
                pitch: n.pitch,
                vel: n.vel,
                hand,
                finger: 1,
                part: format!("wkey_t{:03}", n.pitch),
                action: "press".into(),
                at: 0.0,
            });
        }
    }
    touches.sort_by_key(|t| (t.start_tick, t.hand == Hand::Right, t.note_id));
    unreachable.sort_unstable();
    unreachable.dedup();
    HandPlan {
        touches,
        unreachable,
        ..HandPlan::new(arrangement.id, instrument)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tines_go_outward_a_side_at_a_time_from_the_lowest_in_the_middle() {
        assert_eq!(side(60), Some(Hand::Right));
        assert_eq!(side(62), Some(Hand::Left));
        assert_eq!(side(64), Some(Hand::Right));
        assert_eq!(side(88), Some(Hand::Right));
        assert_eq!(side(61), None);
    }
}
