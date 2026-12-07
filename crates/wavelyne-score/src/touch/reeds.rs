//! ⛔ **The free reeds** (Phase M14.2, TASK-953): what each hand presses, and the bellows or the
//! harmonica's place at the mouth.
//!
//! - **The accordion**: the right hand on its keyboard (F3–A6, `wkey_k<midi>`), every part but
//!   the Bass, up to three notes at once, fingered in a five-finger window that moves when a note
//!   leaves it; the left hand on its bass buttons (`wkey_b<pitch class>`), the Bass part's lowest
//!   note each time, by the middle finger; the bellows opening and closing every two bars.
//! - **The bandoneon**: as the accordion, its buttons on both sides (`wkey_k<midi>` the right
//!   hand's above C4, the left's below), every part.
//! - **The melodica**: the right hand on its keys (F3–C6), as the accordion's; the left holds it.
//! - **The harmonica** (diatonic, in C): the note's hole carried to the mouth (a slide, `at` the
//!   hole's place); a note no hole blows or draws is played on the nearest (⚠ bent).
//!
//! ⛔ Rule-based and deterministic (the charter).

use crate::hands::{slices, PlanNote};
use crate::model::{Arrangement, Hand, HandPlan, InstrumentId, PartKind, ReedModel, TouchEvent};

/// The notes each free reed plays.
pub const fn range(model: ReedModel) -> (u8, u8) {
    match model {
        ReedModel::Accordion => (41, 93),
        ReedModel::Bandoneon => (36, 93),
        ReedModel::Melodica => (53, 84),
        ReedModel::Harmonica => (60, 96),
    }
}

/// The accordion's and the melodica's keyboard, and the bandoneon's split between the hands.
const KEYS_LOW: u8 = 53;
const BANDONEON_SPLIT: u8 = 60;

/// The harmonica's holes, 1 … 10: each its blown note and its drawn one.
pub const HOLES: [(u8, u8); 10] = [
    (60, 62),
    (64, 67),
    (67, 71),
    (72, 74),
    (76, 77),
    (79, 81),
    (84, 83),
    (88, 86),
    (91, 89),
    (96, 93),
];

/// The hole (0 the lowest) that plays `pitch`: the one that blows or draws it, else the nearest.
pub fn hole(pitch: u8) -> usize {
    (0..HOLES.len())
        .min_by_key(|&i| {
            let (blow, draw) = HOLES[i];
            (blow.abs_diff(pitch).min(draw.abs_diff(pitch)), i)
        })
        .unwrap_or(0)
}

/// The bellows: open and close every this many ticks (two bars of 4/4 at 960 a quarter).
const BELLOWS_TICKS: u32 = 960 * 8;
/// How often the bellows' place is written (an eighth).
const BELLOWS_STEP: u32 = 480;

/// A five-finger window: the lowest key the thumb covers, moved when a note leaves it.
struct Window {
    base: Option<i16>,
}

impl Window {
    /// The finger (1 thumb … 5 little) for `pitch`: within the window, by its place in it (a
    /// fifth across: thumb … little); else the window moves so the note falls under the middle.
    fn finger(&mut self, pitch: u8) -> u8 {
        let p = i16::from(pitch);
        let base = match self.base {
            Some(b) if (b..=b + 7).contains(&p) => b,
            _ => p - 3,
        };
        self.base = Some(base);
        (1 + ((p - base) * 4 + 3) / 7).clamp(1, 5) as u8
    }
}

fn touch(n: &PlanNote, hand: Hand, finger: u8, part: String, action: &str, at: f32) -> TouchEvent {
    TouchEvent {
        note_id: n.id,
        start_tick: n.start,
        len_ticks: n.len,
        pitch: n.pitch,
        vel: n.vel,
        hand,
        finger,
        part,
        action: action.into(),
        at,
    }
}

/// The plan of `arrangement`'s heard notes on `model`.
pub fn plan(arrangement: &Arrangement, instrument: InstrumentId, model: ReedModel) -> HandPlan {
    let (low, high) = range(model);
    let notes = crate::hands::plan::notes_of(arrangement);
    let mut touches = Vec::new();
    let mut unreachable = Vec::new();
    let mut right = Window { base: None };
    let mut left = Window { base: None };
    let mut end = 0u32;
    for slice in slices(&notes) {
        unreachable.extend(slice.doubles.iter().map(|&(i, _)| notes[i].id));
        let mut struck: Vec<&PlanNote> = slice.onsets.iter().map(|&i| &notes[i]).collect();
        struck.sort_by_key(|n| (std::cmp::Reverse(n.pitch), n.id));
        for n in &struck {
            end = end.max(n.end());
        }
        let (inside, outside): (Vec<&PlanNote>, Vec<&PlanNote>) = struck
            .into_iter()
            .partition(|n| (low..=high).contains(&n.pitch));
        unreachable.extend(outside.iter().map(|n| n.id));
        match model {
            ReedModel::Harmonica => {
                // One hole at a time: the highest note.
                let Some((top, rest)) = inside.split_first() else {
                    continue;
                };
                unreachable.extend(rest.iter().map(|n| n.id));
                let at = hole(top.pitch) as f32 / (HOLES.len() - 1) as f32;
                touches.push(touch(top, Hand::Right, 0, "slide".into(), "slide", at));
            }
            ReedModel::Accordion | ReedModel::Melodica => {
                let (bass, treble): (Vec<&PlanNote>, Vec<&PlanNote>) = inside
                    .into_iter()
                    .partition(|n| n.part == PartKind::Bass || n.pitch < KEYS_LOW);
                // The right hand: three notes at most, the highest first.
                let (play, drop) = treble.split_at(treble.len().min(3));
                unreachable.extend(drop.iter().map(|n| n.id));
                let mut used = 6u8;
                for n in play {
                    if n.pitch < KEYS_LOW {
                        unreachable.push(n.id);
                        continue;
                    }
                    let finger = right.finger(n.pitch).min(used - 1).max(1);
                    used = finger;
                    let key = format!("wkey_k{:03}", n.pitch);
                    touches.push(touch(n, Hand::Right, finger, key, "press", 0.0));
                }
                if model == ReedModel::Melodica {
                    // Held by the left hand: its bass is not played.
                    unreachable.extend(bass.iter().map(|n| n.id));
                    continue;
                }
                // The left hand: the Bass's lowest on its button, the rest of it unplayed.
                if let Some((root, rest)) = bass.split_last() {
                    unreachable.extend(rest.iter().map(|n| n.id));
                    let button = format!("wkey_b{:02}", root.pitch % 12);
                    touches.push(touch(root, Hand::Left, 3, button, "press", 0.0));
                }
            }
            ReedModel::Bandoneon => {
                let (treble, bass): (Vec<&PlanNote>, Vec<&PlanNote>) =
                    inside.into_iter().partition(|n| n.pitch >= BANDONEON_SPLIT);
                for (side, notes, window) in [
                    (Hand::Right, treble, &mut right),
                    (Hand::Left, bass, &mut left),
                ] {
                    let (play, drop) = notes.split_at(notes.len().min(3));
                    unreachable.extend(drop.iter().map(|n| n.id));
                    let mut used = 6u8;
                    for n in play {
                        let finger = window.finger(n.pitch).min(used - 1).max(1);
                        used = finger;
                        let key = format!("wkey_k{:03}", n.pitch);
                        touches.push(touch(n, side, finger, key, "press", 0.0));
                    }
                }
            }
        }
    }
    if matches!(model, ReedModel::Accordion | ReedModel::Bandoneon) && end > 0 {
        let sounding: Vec<(u32, u32)> = notes.iter().map(|n| (n.start, n.end())).collect();
        touches.extend(bellows(end, &sounding, arrangement.ppq.max(1)));
    }
    touches.sort_by_key(|t| (t.start_tick, t.hand == Hand::Right, t.finger, t.note_id));
    unreachable.sort_unstable();
    unreachable.dedup();
    HandPlan {
        touches,
        unreachable,
        ..HandPlan::new(arrangement.id, instrument)
    }
}

/// ⛔ **The bellows' places to the song's end** (TASK-953), an eighth at a time (`at` 0.15
/// closed … 0.85 open, each glided to from the one before): they travel one way through a
/// phrase, a whole opening or closing over two bars, and **turn only between phrases** — in the
/// rest before a phrase's first note, once they are past half their travel, as a player turns
/// them in a breath (a rest of a beat or more ends a phrase). ⚠ A phrase longer than their
/// whole travel turns them where they run out, as it must. `sounding` is each note's
/// `(start, end)`; with none, they open and close every two bars.
fn bellows(end: u32, sounding: &[(u32, u32)], beat: u32) -> Vec<TouchEvent> {
    // Where each phrase after the first begins: a note starting a beat or more after
    // everything before it has ended.
    let mut sorted = sounding.to_vec();
    sorted.sort_unstable();
    let mut phrases = Vec::new();
    let mut last_end: Option<u32> = None;
    for &(on, off) in &sorted {
        if last_end.is_some_and(|e| on >= e.saturating_add(beat)) {
            phrases.push(on);
        }
        last_end = Some(last_end.map_or(off, |e| e.max(off)));
    }
    #[allow(clippy::cast_precision_loss)]
    let rate = BELLOWS_STEP as f32 / BELLOWS_TICKS as f32;
    let (mut place, mut way) = (0.0f32, 1.0f32);
    let mut next = 0;
    let mut out = Vec::new();
    for i in 0..=end / BELLOWS_STEP {
        let tick = i * BELLOWS_STEP;
        // ⛔ A phrase starts before the next place: turn here, in its rest, if past halfway.
        while next < phrases.len() && phrases[next] < tick + BELLOWS_STEP {
            if phrases[next] >= tick && (way > 0.0 && place >= 0.5 || way < 0.0 && place <= 0.5) {
                way = -way;
            }
            next += 1;
        }
        out.push(TouchEvent {
            note_id: u32::MAX,
            start_tick: tick,
            len_ticks: BELLOWS_STEP,
            pitch: 0,
            vel: 0,
            hand: Hand::Left,
            finger: 0,
            part: "slide".into(),
            action: "bellows".into(),
            at: 0.15 + 0.7 * place,
        });
        let moved = place + way * rate;
        if (0.0..=1.0).contains(&moved) {
            place = moved;
        } else {
            // Run out of travel: they turn where they are.
            way = -way;
            place = (place + way * rate).clamp(0.0, 1.0);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_harmonica_blows_and_draws_each_hole_s_notes_and_bends_to_the_nearest() {
        assert_eq!(hole(60), 0);
        assert_eq!(hole(62), 0);
        assert_eq!(hole(67), 1);
        assert_eq!(hole(83), 6);
        assert_eq!(hole(96), 9);
        // F♯4: no hole plays it; the nearest (the second's blow, E4, or its draw, G4).
        assert_eq!(hole(66), 1);
    }

    #[test]
    fn a_five_finger_window_keeps_its_place_and_moves_when_a_note_leaves_it() {
        let mut w = Window { base: None };
        let first = w.finger(60);
        assert_eq!(first, 3);
        assert_eq!(w.finger(57), 1);
        assert_eq!(w.finger(64), 5);
        // Out of the window: it moves, the note under the middle finger.
        assert_eq!(w.finger(72), 3);
    }

    /// ⛔ TASK-953's *Verify*: **the bellows reverse only between phrases**. Two phrases each
    /// shorter than the bellows' whole travel, a rest of a beat and a half between them: the one
    /// turn falls in the rest, never while a note sounds.
    #[test]
    fn the_bellows_turn_in_the_rest_between_two_phrases() {
        use crate::model::{Origin, Part, PlayedNote, Scale, Voicing};
        // Phrase one: eighths from 0 to 6,000; a rest; phrase two from 7,440 to 13,200.
        let mut notes = Vec::new();
        let mut id = 0;
        for (from, to) in [(0u32, 6_000u32), (7_440, 13_200)] {
            let mut t = from;
            while t < to {
                id += 1;
                notes.push(PlayedNote::new(id, t, 480, 72, 100));
                t += 480;
            }
        }
        let sounding: Vec<(u32, u32)> = notes
            .iter()
            .map(|n| (n.start_tick, n.start_tick + n.len_ticks))
            .collect();
        let arrangement = Arrangement {
            id: 0,
            origin: Origin::Hand,
            bpm: 120.0,
            time_sig: (4, 4),
            key_root: 0,
            scale: Scale::Major,
            bars: 4,
            ppq: 960,
            voicing: Voicing::Raw,
            parts: vec![Part::new(PartKind::Melody, notes)],
            loop_ticks: 960 * 16,
            lyrics: Vec::new(),
            drums: None,
        };
        let plan = plan(
            &arrangement,
            InstrumentId::Reeds(ReedModel::Accordion),
            ReedModel::Accordion,
        );
        let places: Vec<(u32, f32)> = plan
            .touches
            .iter()
            .filter(|t| t.action == "bellows")
            .map(|t| (t.start_tick, t.at))
            .collect();
        assert!(places.len() > 4, "no bellows");
        // A turn: the way they move changes at a place.
        let turns: Vec<u32> = places
            .windows(3)
            .filter(|w| (w[1].1 - w[0].1).signum() * (w[2].1 - w[1].1).signum() < 0.0)
            .map(|w| w[1].0)
            .filter(|&tick| tick < 13_200)
            .collect();
        assert!(
            !turns.is_empty(),
            "the bellows never turned over two phrases"
        );
        for tick in turns {
            assert!(
                !sounding.iter().any(|&(on, off)| on <= tick && tick < off),
                "the bellows turned at {tick}, while a note sounds"
            );
        }
    }

    #[test]
    fn the_bellows_open_over_two_bars_and_close_over_the_next_two() {
        let b = bellows(960 * 16, &[], 960);
        let at = |tick: u32| b.iter().find(|t| t.start_tick == tick).unwrap().at;
        assert!((at(0) - 0.15).abs() < 1e-6);
        assert!((at(BELLOWS_TICKS) - 0.85).abs() < 1e-6);
        assert!((at(2 * BELLOWS_TICKS) - 0.15).abs() < 1e-6);
        assert!(at(BELLOWS_TICKS / 2) > 0.4 && at(BELLOWS_TICKS / 2) < 0.6);
    }
}
