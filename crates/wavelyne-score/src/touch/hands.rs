//! ⛔ **The hand percussion** (Phase M14.2, TASK-960): the hand is the mallet — each note a hand
//! falling flat onto a zone of its drum (`bar_NNN`, its strike point `c_bar_NNN`), by the mallets'
//! own sticking ([`super::mallets::plan`], one a hand): a line alternates the hands, two at once
//! are a hand each.
//!
//! - **The zones**: a drum's low notes on its middle (a bass tone, a doum), its high on its edge
//!   (a tone, a tek, a slap) — or, on a pair (congas, bongos, the tabla), the low on the larger
//!   drum; the handpan's on its tone field nearest the note.
//! - **The tabla's hands keep their drums**: the left on the bayan, the right on the dayan.
//! - **The percussion table** (woodblock, claves, triangle, cowbell, shakers …): each sound on its
//!   own instrument, struck with a stick a hand.
//!
//! ⛔ Rule-based and deterministic (the charter).

use super::mallets::{self, bar, Bars};
use crate::model::{Arrangement, Hand, HandDrumModel, HandPlan, InstrumentId, SmallPercussion};

/// The handpan's tone fields: the ding (D3) in the middle, then the scale round it.
pub const HANDPAN: [u8; 9] = [50, 57, 58, 60, 62, 64, 65, 67, 69];

/// Under this a note is the drum's middle, a pair's larger drum; at it and over, its edge.
const SPLIT: u8 = 60;

fn two(pitch: u8) -> String {
    bar(u8::from(pitch >= SPLIT))
}

fn djembe(pitch: u8) -> String {
    // Bass in the middle, tone at the edge, slap at the edge's top.
    bar(match pitch {
        0..=54 => 0,
        55..=66 => 1,
        _ => 2,
    })
}

fn handpan(pitch: u8) -> String {
    let field = HANDPAN
        .iter()
        .copied()
        .min_by_key(|&f| (f.abs_diff(pitch), f))
        .unwrap_or(HANDPAN[0]);
    bar(field)
}

fn table(_: u8) -> String {
    bar(0)
}

/// Each hand drum's zones: every note, one hand a stroke.
pub fn bars_of(model: HandDrumModel) -> Bars {
    let part: fn(u8) -> String = match model {
        HandDrumModel::Djembe => djembe,
        HandDrumModel::Handpan => handpan,
        HandDrumModel::Table(_) => table,
        _ => two,
    };
    Bars {
        low: 0,
        high: 127,
        per_hand: 1,
        part,
    }
}

/// The table's zone for `kind`: its own instrument on the table (`art/blender/hands/table.py`).
pub const fn zone(kind: SmallPercussion) -> u8 {
    kind as u8
}

/// The plan of `arrangement`'s heard notes on hand drum `model`.
pub fn plan(arrangement: &Arrangement, instrument: InstrumentId, model: HandDrumModel) -> HandPlan {
    let mut plan = mallets::plan(arrangement, instrument, bars_of(model));
    for t in &mut plan.touches {
        match model {
            // The tabla's hands keep their drums: the bayan the left's, the dayan the right's.
            HandDrumModel::Tabla => {
                t.hand = if t.part == bar(0) {
                    Hand::Left
                } else {
                    Hand::Right
                }
            }
            // Each small instrument's own place on the table.
            HandDrumModel::Table(kind) => t.part = bar(zone(kind)),
            _ => {}
        }
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drum_s_low_notes_are_its_middle_and_its_high_its_edge() {
        assert_eq!(two(48), "bar_000");
        assert_eq!(two(64), "bar_001");
        assert_eq!(djembe(40), "bar_000");
        assert_eq!(djembe(60), "bar_001");
        assert_eq!(djembe(72), "bar_002");
    }

    #[test]
    fn the_handpan_plays_each_note_on_its_nearest_tone_field() {
        assert_eq!(handpan(50), "bar_050");
        assert_eq!(handpan(61), "bar_060");
        assert_eq!(handpan(90), "bar_069");
    }

    #[test]
    fn each_small_instrument_has_its_own_place_on_the_table() {
        assert_eq!(zone(SmallPercussion::Woodblock), 0);
        assert_ne!(
            zone(SmallPercussion::Claves),
            zone(SmallPercussion::Triangle)
        );
    }
}
