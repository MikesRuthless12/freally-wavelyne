//! ⛔ **The woodwinds' fingering** (Phase M14.2, TASK-958): for each note, the keys and holes
//! closed and by which finger — the instrument's own chart, read at its written pitch.
//!
//! - **The saxophone** (alto in E♭, written a sixth above concert): the standard chart, the left
//!   thumb's octave key for the upper octave.
//! - **The flute** (in C) and **the piccolo** (written an octave under it sounds): the Boehm
//!   chart — the right little finger on the D♯ key for most notes, the left index lifted for D5
//!   and D♯5. ⚠ The third octave is fingered as the second here (its real fingerings are cross
//!   fingerings this chart does not hold yet).
//! - **The clarinet** (in B♭, written a tone above concert): the chalumeau register on the holes
//!   and the thumb hole, the throat notes on the A and G♯ keys, the clarion register a twelfth up
//!   with the register key.
//! - **The recorder** (soprano, written an octave under it sounds): the baroque chart, the thumb
//!   pinched for the upper octave.
//! - **The oboe and the English horn** (in F, written a fifth above): the six-finger chart with
//!   the octave key, as the saxophone's. **The bassoon**: ⚠ approximated on the same six fingers
//!   (its own thumb keys are not charted yet).
//! - One note at a time: of notes struck together the highest is played. A note off the
//!   instrument's range is unplayed.
//!
//! ⛔ Rule-based and deterministic (the charter).

use crate::hands::{slices, PlanNote};
use crate::model::{Arrangement, Hand, HandPlan, InstrumentId, TouchEvent, WindModel};

/// A key or hole and the finger that closes it: (name, hand, finger 1 thumb … 5 little).
pub type Key = (&'static str, Hand, u8);

const L: Hand = Hand::Left;
const R: Hand = Hand::Right;

/// Every key the charts name, and its finger.
pub const KEYS: &[Key] = &[
    ("th", L, 1), // the left thumb: a flute's B key, a clarinet's and a recorder's thumb hole
    ("oct", L, 1), // the left thumb's octave key (saxophone, oboe)
    ("reg", L, 1), // the clarinet's register key, by the left thumb
    ("l1", L, 2),
    ("l2", L, 3),
    ("l3", L, 4),
    ("a", L, 2),   // the clarinet's A key, by the left index
    ("gs", L, 5),  // the G♯ key, by the left little finger (the clarinet's: its index)
    ("lcs", L, 5), // the low C♯ / B keys, by the left little finger
    ("r1", R, 2),
    ("r2", R, 3),
    ("r3", R, 4),
    ("r4", R, 5),  // the recorder's lowest hole; the right little finger's keys
    ("eb", R, 5),  // the D♯ (E♭) key, by the right little finger
    ("c", R, 5),   // the low C key, by the right little finger
    ("l4", L, 5),  // an ocarina's left little finger
    ("rth", R, 1), // an ocarina's right thumb
];

/// The finger on `key`.
pub fn finger_of(key: &str) -> Option<(Hand, u8)> {
    KEYS.iter()
        .find(|(name, _, _)| *name == key)
        .map(|&(_, hand, finger)| (hand, finger))
}

/// The saxophone's chart, written B♭3 (58) up: each the keys closed.
const SAX: &[&[&str]] = &[
    &["l1", "l2", "l3", "lcs", "r1", "r2", "r3", "c"], // B♭3
    &["l1", "l2", "l3", "lcs", "r1", "r2", "r3", "c"], // B3
    &["l1", "l2", "l3", "r1", "r2", "r3", "c"],        // C4
    &["l1", "l2", "l3", "lcs", "r1", "r2", "r3", "c"], // C♯4
    &["l1", "l2", "l3", "r1", "r2", "r3"],             // D4
    &["l1", "l2", "l3", "r1", "r2", "r3", "eb"],       // D♯4
    &["l1", "l2", "l3", "r1", "r2"],                   // E4
    &["l1", "l2", "l3", "r1"],                         // F4
    &["l1", "l2", "l3", "r2"],                         // F♯4
    &["l1", "l2", "l3"],                               // G4
    &["l1", "l2", "l3", "gs"],                         // G♯4
    &["l1", "l2"],                                     // A4
    &["l1", "r1"],                                     // B♭4 (one and one)
    &["l1"],                                           // B4
    &["l2"],                                           // C5
    &[],                                               // C♯5
];
const SAX_LOW: u8 = 58;

/// The flute's chart, C4 (60) up to C♯6: each the keys closed.
const FLUTE: &[&[&str]] = &[
    &["th", "l1", "l2", "l3", "r1", "r2", "r3", "c"], // C4
    &["th", "l1", "l2", "l3", "r1", "r2", "r3", "c"], // C♯4
    &["th", "l1", "l2", "l3", "r1", "r2", "r3"],      // D4
    &["th", "l1", "l2", "l3", "r1", "r2", "r3", "eb"], // D♯4
    &["th", "l1", "l2", "l3", "r1", "r2", "eb"],      // E4
    &["th", "l1", "l2", "l3", "r1", "eb"],            // F4
    &["th", "l1", "l2", "l3", "r3", "eb"],            // F♯4
    &["th", "l1", "l2", "l3", "eb"],                  // G4
    &["th", "l1", "l2", "l3", "gs", "eb"],            // G♯4
    &["th", "l1", "l2", "eb"],                        // A4
    &["th", "l1", "r1", "eb"],                        // B♭4
    &["th", "l1", "eb"],                              // B4
    &["l1", "eb"],                                    // C5
    &["eb"],                                          // C♯5
    &["th", "l2", "l3", "r1", "r2", "r3"],            // D5: the index up
    &["th", "l2", "l3", "r1", "r2", "r3", "eb"],      // D♯5
];
const FLUTE_LOW: u8 = 60;

/// The clarinet's chalumeau and throat, written E3 (52) up to B♭4: each the keys closed.
const CLARINET: &[&[&str]] = &[
    &["th", "l1", "l2", "l3", "lcs", "r1", "r2", "r3"], // E3
    &["th", "l1", "l2", "l3", "r1", "r2", "r3", "r4"],  // F3
    &["th", "l1", "l2", "l3", "lcs", "r1", "r2", "r3"], // F♯3
    &["th", "l1", "l2", "l3", "r1", "r2", "r3"],        // G3
    &["th", "l1", "l2", "l3", "r1", "r2", "r3", "r4"],  // G♯3
    &["th", "l1", "l2", "l3", "r1", "r2"],              // A3
    &["th", "l1", "l2", "l3", "r1", "r3"],              // B♭3
    &["th", "l1", "l2", "l3", "r1"],                    // B3
    &["th", "l1", "l2", "l3"],                          // C4
    &["th", "l1", "l2", "l3", "lcs"],                   // C♯4
    &["th", "l1", "l2"],                                // D4
    &["th", "l1", "l3"],                                // D♯4
    &["th", "l1"],                                      // E4
    &["th"],                                            // F4
    &["l1"],                                            // F♯4
    &[],                                                // G4
    &["gs"],                                            // G♯4
    &["a"],                                             // A4
    &["a", "reg"],                                      // B♭4
];
const CLARINET_LOW: u8 = 52;

/// The recorder's chart, written C4 (60) up to D6: each the holes closed ("th" pinched above E5).
const RECORDER: &[&[&str]] = &[
    &["th", "l1", "l2", "l3", "r1", "r2", "r3", "r4"], // C4
    &["th", "l1", "l2", "l3", "r1", "r2", "r3"],       // C♯4
    &["th", "l1", "l2", "l3", "r1", "r2", "r3"],       // D4
    &["th", "l1", "l2", "l3", "r1", "r2"],             // D♯4
    &["th", "l1", "l2", "l3", "r1", "r2"],             // E4
    &["th", "l1", "l2", "l3", "r1", "r3", "r4"],       // F4
    &["th", "l1", "l2", "l3", "r2", "r3"],             // F♯4
    &["th", "l1", "l2", "l3"],                         // G4
    &["th", "l1", "l2", "r1", "r2"],                   // G♯4
    &["th", "l1", "l2"],                               // A4
    &["th", "l1", "l3", "r1"],                         // B♭4
    &["th", "l1"],                                     // B4
    &["th", "l2"],                                     // C5
    &["l1", "l2"],                                     // C♯5
    &["l2"],                                           // D5
    &["l2", "l3", "r1", "r2", "r3"],                   // D♯5
    &["th", "l1", "l2", "l3", "r1", "r2"],             // E5 (pinched)
    &["th", "l1", "l2", "l3", "r1", "r3"],             // F5
    &["th", "l1", "l2", "l3", "r2"],                   // F♯5
    &["th", "l1", "l2", "l3"],                         // G5
    &["th", "l1", "l2", "r1"],                         // G♯5
    &["th", "l1", "l2"],                               // A5
    &["th", "l1", "l2", "l3", "r1", "r2", "r3"],       // B♭5
    &["th", "l1", "l2", "r1", "r2"],                   // B5
    &["th", "l1", "r1", "r2"],                         // C6
    &["th", "l1", "r1", "r2", "r4"],                   // C♯6
    &["th", "l1", "r1", "r2"],                         // D6
];
const RECORDER_LOW: u8 = 60;

/// The tin whistle's chart from D5 (74): the six holes, a sharp half-holed as the note under it.
const WHISTLE: &[&[&str]] = &[
    &["l1", "l2", "l3", "r1", "r2", "r3"], // D
    &["l1", "l2", "l3", "r1", "r2", "r3"], // D♯
    &["l1", "l2", "l3", "r1", "r2"],       // E
    &["l1", "l2", "l3", "r1", "r2"],       // F
    &["l1", "l2", "l3", "r1"],             // F♯
    &["l1", "l2", "l3"],                   // G
    &["l1", "l2", "l3"],                   // G♯
    &["l1", "l2"],                         // A
    &["l1", "l3", "r1"],                   // B♭
    &["l1"],                               // B
    &["l2", "l3"],                         // C
    &[],                                   // C♯
];
const WHISTLE_LOW: u8 = 74;

/// The shakuhachi's chart from D4 (62): ro, tsu, re, chi, ri — each semitone between by meri (the
/// head lowered), fingered as the note above it.
const SHAKUHACHI: &[&[&str]] = &[
    &["th", "l1", "l3", "r1", "r3"], // D: ro
    &["th", "l1", "l3", "r1"],       // D♯: tsu meri
    &["th", "l1", "l3", "r1"],       // E
    &["th", "l1", "l3", "r1"],       // F: tsu
    &["th", "l1", "l3"],             // F♯: re meri
    &["th", "l1", "l3"],             // G: re
    &["th", "l1"],                   // G♯: chi meri
    &["th", "l1"],                   // A: chi
    &["th"],                         // B♭: ri meri
    &["th"],                         // B
    &["th"],                         // C: ri
    &[],                             // C♯
];
const SHAKUHACHI_LOW: u8 = 62;

/// The ten-hole ocarina's chart from C5 (72) to F6: a hole lifted for each step of the scale, the
/// right little finger's first and the thumbs' last; ⚠ a sharp is fingered as the note under it
/// (half-holed).
const OCARINA_NATURALS: &[&[&str]] = &[
    &["th", "rth", "l1", "l2", "l3", "l4", "r1", "r2", "r3", "r4"], // C5
    &["th", "rth", "l1", "l2", "l3", "l4", "r1", "r2", "r3"],       // D5
    &["th", "rth", "l1", "l2", "l3", "l4", "r1", "r2"],             // E5
    &["th", "rth", "l1", "l2", "l3", "l4", "r1"],                   // F5
    &["th", "rth", "l1", "l2", "l3", "l4"],                         // G5
    &["th", "rth", "l1", "l2", "l3"],                               // A5
    &["th", "rth", "l1", "l2"],                                     // B5
    &["th", "rth", "l1"],                                           // C6
    &["th", "rth"],                                                 // D6
    &["rth"],                                                       // E6
    &[],                                                            // F6
];
const OCARINA_LOW: u8 = 72;
/// The C major scale's steps from C, in semitones: each natural's place in the chart.
const NATURALS: [i16; 7] = [0, 2, 4, 5, 7, 9, 11];

/// ⛔ The pan flute's twenty pipes, G4 up the G major scale (TASK-958): each note on its pipe, a
/// sharp on the pipe under it (the flute tilted), the slide's `at` the pipe's place, 0 the
/// lowest … 1 the highest.
pub const PAN_PIPES: usize = 20;
const PAN_LOW: u8 = 67;
/// The G major scale's steps from G.
const G_MAJOR: [i16; 7] = [0, 2, 4, 5, 7, 9, 11];

/// The pipe of `pitch` on the pan flute (0 the lowest): its own, or the one under it.
pub fn pan_pipe(pitch: u8) -> usize {
    let from = i16::from(pitch) - i16::from(PAN_LOW);
    let mut pipe = 0usize;
    for i in 0..PAN_PIPES {
        let step = (i / 7) as i16 * 12 + G_MAJOR[i % 7];
        if step <= from {
            pipe = i;
        }
    }
    pipe
}

/// Where `at` lies within `chart` from `low`: folded into its octave.
fn folded(chart: &[&[&'static str]], low: u8, written: i16) -> Vec<&'static str> {
    let low = i16::from(low);
    let top = low + chart.len() as i16 - 1;
    let mut at = written;
    while at > top {
        at -= 12;
    }
    while at < low {
        at += 12;
    }
    chart[(at - low) as usize].to_vec()
}

/// The notes each woodwind plays, concert pitch.
pub const fn range(model: WindModel) -> (u8, u8) {
    match model {
        WindModel::Saxophone => (49, 80),
        WindModel::Flute => (60, 96),
        WindModel::Piccolo => (74, 108),
        WindModel::Clarinet => (50, 91),
        WindModel::Oboe => (58, 91),
        WindModel::EnglishHorn => (52, 81),
        WindModel::Bassoon => (34, 75),
        WindModel::Recorder => (72, 98),
        WindModel::PanFlute => (67, 100),
        WindModel::Ocarina => (72, 89),
        WindModel::Shakuhachi => (62, 86),
        WindModel::Whistle => (74, 98),
    }
}

/// How far above concert pitch `model` is written.
const fn written(model: WindModel) -> i16 {
    match model {
        WindModel::Saxophone => 9,
        WindModel::Flute
        | WindModel::Oboe
        | WindModel::PanFlute
        | WindModel::Ocarina
        | WindModel::Shakuhachi
        | WindModel::Whistle => 0,
        WindModel::Piccolo | WindModel::Recorder => -12,
        WindModel::Clarinet => 2,
        WindModel::EnglishHorn => 7,
        WindModel::Bassoon => 24,
    }
}

/// The keys closed for concert `pitch` on `model`: its chart's, its octave key or register key
/// added for the notes above the chart's first octave; a note past the chart, its octave in it.
pub fn fingering(model: WindModel, pitch: u8) -> Vec<&'static str> {
    let w = i16::from(pitch) + written(model);
    match model {
        WindModel::Flute | WindModel::Piccolo => {
            // The second octave overblown on the first's fingers, D5 and D♯5 their own.
            let low = i16::from(FLUTE_LOW);
            let top = low + FLUTE.len() as i16 - 1;
            let mut at = w;
            while at > top {
                at -= 12;
            }
            while at < low {
                at += 12;
            }
            FLUTE[(at - low) as usize].to_vec()
        }
        WindModel::Clarinet => {
            let low = i16::from(CLARINET_LOW);
            let throat = low + CLARINET.len() as i16 - 1;
            if w <= throat {
                return CLARINET[(w.max(low) - low) as usize].to_vec();
            }
            // The clarion: a twelfth above the chalumeau, with the register key.
            let mut at = w - 19;
            while at > throat {
                at -= 12;
            }
            let mut keys = CLARINET[(at.max(low) - low) as usize].to_vec();
            if !keys.contains(&"reg") {
                keys.push("reg");
            }
            keys
        }
        WindModel::Recorder => folded(RECORDER, RECORDER_LOW, w),
        WindModel::Whistle => folded(WHISTLE, WHISTLE_LOW, w),
        WindModel::Shakuhachi => folded(SHAKUHACHI, SHAKUHACHI_LOW, w),
        WindModel::Ocarina => {
            // The natural at or under it: its step of the scale.
            let from = (w - i16::from(OCARINA_LOW)).clamp(0, 17);
            let step = (from / 12) as usize * 7
                + NATURALS.iter().rposition(|&n| n <= from % 12).unwrap_or(0);
            OCARINA_NATURALS[step.min(OCARINA_NATURALS.len() - 1)].to_vec()
        }
        // No finger closes a pan flute: its pipe is the slide's (`plan`).
        WindModel::PanFlute => Vec::new(),
        WindModel::Saxophone | WindModel::Oboe | WindModel::EnglishHorn | WindModel::Bassoon => {
            let low = i16::from(SAX_LOW);
            let first = low + SAX.len() as i16 - 1;
            let mut at = w;
            let mut octave = false;
            while at > first {
                at -= 12;
                octave = true;
            }
            while at < low {
                at += 12;
            }
            let mut keys = SAX[(at - low) as usize].to_vec();
            if octave {
                keys.push("oct");
            }
            keys
        }
    }
}

/// The fingering of `arrangement`'s heard notes on `model`.
pub fn plan(arrangement: &Arrangement, instrument: InstrumentId, model: WindModel) -> HandPlan {
    let (low, high) = range(model);
    let notes = crate::hands::plan::notes_of(arrangement);
    let mut touches = Vec::new();
    let mut unreachable = Vec::new();
    for slice in slices(&notes) {
        let mut struck: Vec<&PlanNote> = slice.onsets.iter().map(|&i| &notes[i]).collect();
        struck.sort_by_key(|n| (std::cmp::Reverse(n.pitch), n.id));
        unreachable.extend(slice.doubles.iter().map(|&(i, _)| notes[i].id));
        let Some((top, rest)) = struck.split_first() else {
            continue;
        };
        unreachable.extend(rest.iter().map(|n| n.id));
        if !(low..=high).contains(&top.pitch) {
            unreachable.push(top.id);
            continue;
        }
        if model == WindModel::PanFlute {
            // The pipes carried past the mouth: the slide at the note's pipe, both hands on it.
            touches.push(TouchEvent {
                note_id: top.id,
                start_tick: top.start,
                len_ticks: top.len,
                pitch: top.pitch,
                vel: top.vel,
                hand: Hand::Right,
                finger: 0,
                part: "slide".into(),
                action: "slide".into(),
                at: pan_pipe(top.pitch) as f32 / (PAN_PIPES - 1) as f32,
            });
            continue;
        }
        for key in fingering(model, top.pitch) {
            let Some((hand, finger)) = finger_of(key) else {
                continue;
            };
            touches.push(TouchEvent {
                note_id: top.id,
                start_tick: top.start,
                len_ticks: top.len,
                pitch: top.pitch,
                vel: top.vel,
                hand,
                finger,
                part: format!("wkey_{key}"),
                action: "press".into(),
                at: 0.0,
            });
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_saxophone_closes_six_for_its_low_d_and_adds_the_octave_key_above() {
        // Alto concert F4 is written D5: the octave key and six fingers.
        let d5 = fingering(WindModel::Saxophone, 65);
        assert_eq!(d5, ["l1", "l2", "l3", "r1", "r2", "r3", "oct"]);
        // Concert C4 is written A4: two fingers.
        assert_eq!(fingering(WindModel::Saxophone, 60), ["l1", "l2"]);
    }

    #[test]
    fn the_flute_lifts_its_index_for_d5_and_overblows_the_rest_of_its_second_octave() {
        assert_eq!(
            fingering(WindModel::Flute, 74),
            ["th", "l2", "l3", "r1", "r2", "r3"]
        );
        assert_eq!(
            fingering(WindModel::Flute, 76),
            fingering(WindModel::Flute, 64)
        );
        assert_eq!(fingering(WindModel::Flute, 72), ["l1", "eb"]);
    }

    #[test]
    fn the_clarinet_overblows_a_twelfth_with_its_register_key() {
        // Concert A4 is written B4: the register key on the written E3 fingering.
        let b4 = fingering(WindModel::Clarinet, 69);
        assert!(b4.contains(&"reg"));
        assert_eq!(b4.len(), CLARINET[0].len() + 1);
        // Concert F4 is written G4: open.
        assert!(fingering(WindModel::Clarinet, 65).is_empty());
    }

    #[test]
    fn the_pan_flute_carries_each_note_s_pipe_a_sharp_on_the_one_under_it() {
        assert_eq!(pan_pipe(67), 0); // G4
        assert_eq!(pan_pipe(69), 1); // A4
        assert_eq!(pan_pipe(70), 1); // B♭4: the A's pipe, tilted
        assert_eq!(pan_pipe(79), 7); // G5
        assert_eq!(pan_pipe(100), PAN_PIPES - 1);
    }

    #[test]
    fn the_ocarina_lifts_a_hole_a_step_and_the_shakuhachi_plays_ro_with_every_hole_closed() {
        assert_eq!(fingering(WindModel::Ocarina, 72).len(), 10);
        assert_eq!(fingering(WindModel::Ocarina, 74).len(), 9);
        assert!(fingering(WindModel::Ocarina, 89).is_empty());
        assert_eq!(fingering(WindModel::Shakuhachi, 62).len(), 5);
        assert_eq!(
            fingering(WindModel::Shakuhachi, 74),
            fingering(WindModel::Shakuhachi, 62)
        );
        assert_eq!(fingering(WindModel::Whistle, 74).len(), 6);
    }

    #[test]
    fn every_key_a_chart_names_has_its_finger() {
        for chart in [
            SAX,
            FLUTE,
            CLARINET,
            RECORDER,
            WHISTLE,
            SHAKUHACHI,
            OCARINA_NATURALS,
        ] {
            for keys in chart {
                for key in *keys {
                    assert!(finger_of(key).is_some(), "{key}");
                }
            }
        }
    }

    #[test]
    fn every_note_in_range_is_fingered_on_every_woodwind() {
        for model in [
            WindModel::Saxophone,
            WindModel::Flute,
            WindModel::Piccolo,
            WindModel::Clarinet,
            WindModel::Oboe,
            WindModel::EnglishHorn,
            WindModel::Bassoon,
            WindModel::Recorder,
            WindModel::PanFlute,
            WindModel::Ocarina,
            WindModel::Shakuhachi,
            WindModel::Whistle,
        ] {
            let (low, high) = range(model);
            for pitch in low..=high {
                let keys = fingering(model, pitch);
                assert!(
                    keys.iter().all(|k| finger_of(k).is_some()),
                    "{model:?} {pitch}"
                );
            }
        }
    }
}
