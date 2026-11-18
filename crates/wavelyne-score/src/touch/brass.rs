//! ⛔ **The brass's fingering** (Phase M14.2, TASK-959): for each note, the valves pressed — or the
//! trombone's slide position — the way a brass player fingers it, from the instrument's own
//! harmonic series.
//!
//! - **One note at a time**: a brass instrument plays one; of notes struck together the highest is
//!   played, the rest unplayed.
//! - **Valves** (trumpet, French horn, tuba): the standard chart over the written range, the
//!   instrument read at its written pitch (a B♭ trumpet a tone above concert, a horn in F a fifth,
//!   a B♭ tuba two octaves and a tone below the trumpet's chart); each pressed valve is a touch of
//!   the finger that presses it, held for the note.
//! - **The trombone's slide**: the first position holding the note on a partial, the nearest of
//!   the seven, as a touch of the right hand on the slide, its `at` the position (0 first … 1
//!   seventh).
//! - A note off the instrument's range is unplayed.
//!
//! ⛔ Rule-based and deterministic (the charter).

use crate::hands::{slices, PlanNote};
use crate::model::{Arrangement, BrassModel, Hand, HandPlan, InstrumentId, TouchEvent};

/// The trumpet's standard fingering, written F♯3 (54) to C6 (84): each entry the valves pressed
/// (bit 0 the first, bit 1 the second, bit 2 the third).
const TRUMPET: [u8; 31] = [
    0b111, 0b101, 0b110, 0b011, 0b001, 0b010, 0b000, // F♯3 … C4
    0b111, 0b101, 0b110, 0b011, 0b001, 0b010, 0b000, // C♯4 … G4
    0b110, 0b011, 0b001, 0b010, 0b000, // G♯4 … C5
    0b011, 0b001, 0b010, 0b000, // C♯5 … E5
    0b001, 0b010, 0b000, // F5 … G5
    0b110, 0b011, 0b001, 0b010, 0b000, // G♯5 … C6
];
/// The chart's lowest written note.
const CHART_LOW: i16 = 54;

/// The notes each brass instrument plays, concert pitch, lowest and highest.
pub const fn range(model: BrassModel) -> (u8, u8) {
    match model {
        BrassModel::Trumpet => (52, 82),
        BrassModel::Trombone => (40, 77),
        BrassModel::FrenchHorn => (35, 77),
        BrassModel::Tuba => (28, 65),
    }
}

/// How far above concert pitch the chart is read for `model` (its transposition into the
/// trumpet's written chart).
const fn to_chart(model: BrassModel) -> i16 {
    match model {
        BrassModel::Trumpet => 2,
        // A horn in F reads a fifth above concert; its chart sits an octave under the trumpet's.
        BrassModel::FrenchHorn => 7 + 12,
        // A B♭ tuba sounds two octaves under the B♭ trumpet.
        BrassModel::Tuba => 2 + 24,
        BrassModel::Trombone => 0,
    }
}

/// The valves pressed for concert `pitch` on `model`: bits, the first valve bit 0. A note past the
/// chart is fingered as its octave within it.
pub fn valves(model: BrassModel, pitch: u8) -> u8 {
    let mut written = i16::from(pitch) + to_chart(model);
    while written < CHART_LOW {
        written += 12;
    }
    while written > CHART_LOW + TRUMPET.len() as i16 - 1 {
        written -= 12;
    }
    TRUMPET[(written - CHART_LOW) as usize]
}

/// The trombone's partials in first position, concert: B♭2's series.
const PARTIALS: [u8; 9] = [46, 53, 58, 62, 65, 68, 70, 72, 74];

/// The trombone's slide position for concert `pitch`, 1 to 7: the nearest that holds it on a
/// partial; none below the seventh position's lowest.
pub fn position(pitch: u8) -> Option<u8> {
    PARTIALS
        .iter()
        .filter(|&&p| p >= pitch && p - pitch <= 6)
        .map(|&p| p - pitch + 1)
        .min()
}

/// The hand and fingers that press `model`'s valves: the right hand's index, middle and ring
/// (and its little finger on a tuba's fourth); a horn's left hand.
const fn valve_hand(model: BrassModel) -> Hand {
    match model {
        BrassModel::FrenchHorn => Hand::Left,
        _ => Hand::Right,
    }
}

/// The fingering of `arrangement`'s heard notes on `model`.
pub fn plan(arrangement: &Arrangement, instrument: InstrumentId, model: BrassModel) -> HandPlan {
    let (low, high) = range(model);
    let notes = crate::hands::plan::notes_of(arrangement);
    let mut touches = Vec::new();
    let mut unreachable = Vec::new();
    for slice in slices(&notes) {
        let mut struck: Vec<&PlanNote> = slice.onsets.iter().map(|&i| &notes[i]).collect();
        struck.sort_by_key(|n| (std::cmp::Reverse(n.pitch), n.id));
        unreachable.extend(slice.doubles.iter().map(|&(i, _)| notes[i].id));
        // ⛔ One note at a time: the highest.
        let Some((top, rest)) = struck.split_first() else {
            continue;
        };
        unreachable.extend(rest.iter().map(|n| n.id));
        if !(low..=high).contains(&top.pitch) {
            unreachable.push(top.id);
            continue;
        }
        let touch = |part: String, finger: u8, action: &str, at: f32, hand: Hand| TouchEvent {
            note_id: top.id,
            start_tick: top.start,
            len_ticks: top.len,
            pitch: top.pitch,
            vel: top.vel,
            hand,
            finger,
            part,
            action: action.into(),
            at,
        };
        if model == BrassModel::Trombone {
            match position(top.pitch) {
                Some(pos) => touches.push(touch(
                    "slide".into(),
                    0,
                    "slide",
                    f32::from(pos - 1) / 6.0,
                    Hand::Right,
                )),
                None => unreachable.push(top.id),
            }
            continue;
        }
        let pressed = valves(model, top.pitch);
        for valve in 0..3u8 {
            if pressed & (1 << valve) != 0 {
                // The index presses the first valve: finger 2, then 3, then 4.
                touches.push(touch(
                    format!("valve_{}", valve + 1),
                    valve + 2,
                    "press",
                    0.0,
                    valve_hand(model),
                ));
            }
        }
    }
    touches.sort_by_key(|t| (t.start_tick, t.finger, t.note_id));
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
    fn the_trumpet_fingers_its_open_notes_open_and_the_rest_as_the_chart() {
        // Concert B♭3 is written C4: open. Concert C4 is written D4: first and third.
        assert_eq!(valves(BrassModel::Trumpet, 58), 0);
        assert_eq!(valves(BrassModel::Trumpet, 60), 0b101);
        // Concert G4 (written A4): first and second; concert A♭4 (written B♭4): first.
        assert_eq!(valves(BrassModel::Trumpet, 67), 0b011);
        assert_eq!(valves(BrassModel::Trumpet, 68), 0b001);
        // The lowest, concert E3 (written F♯3): all three.
        assert_eq!(valves(BrassModel::Trumpet, 52), 0b111);
    }

    #[test]
    fn every_note_in_range_is_fingered_and_each_open_note_is_on_the_harmonic_series() {
        for model in [
            BrassModel::Trumpet,
            BrassModel::FrenchHorn,
            BrassModel::Tuba,
        ] {
            let (low, high) = range(model);
            for pitch in low..=high {
                let v = valves(model, pitch);
                assert!(v < 8, "{model:?} {pitch}");
            }
        }
        // The trumpet's open notes, concert: B♭3, F4, B♭4, D5, F5, B♭5.
        let open: Vec<u8> = (52..=82)
            .filter(|&p| valves(BrassModel::Trumpet, p) == 0)
            .collect();
        assert_eq!(open, [58, 65, 70, 74, 77, 82]);
    }

    #[test]
    fn the_trombone_plays_each_note_in_the_nearest_position() {
        assert_eq!(position(58), Some(1)); // B♭3, first
        assert_eq!(position(57), Some(2)); // A3, second
        assert_eq!(position(52), Some(2)); // E3, second (on F3's partial)
        assert_eq!(position(64), Some(2)); // E4, second (on F4's partial)
        assert_eq!(position(47), Some(7)); // B2, seventh (on F3's partial)
        assert_eq!(position(40), Some(7)); // E2, seventh
        assert_eq!(position(39), None);
    }
}
