//! ⛔ **The other strings** (Phase M14.2, TASK-954, TASK-955, TASK-957): each note a string
//! stopped and played — the way the player's two hands do it.
//!
//! - **Stopped and plucked** (the ukulele, the mandolin, the banjo, the dulcimer, the sitar):
//!   each note on a string of its own, at the lowest place within the hand's four frets (the
//!   hand moving when a note leaves them), stopped by the finger for its fret (index … little;
//!   an open string by none: `wkey_f<s>_<fret>`) and plucked at its string's point
//!   (`wkey_p<s>`) — the thumb on the lowest string of a chord, the fingers above it.
//! - **Stopped and bowed** (the violin, the viola, the cello, the double bass, the erhu): the
//!   highest note (or the only one), stopped as above; the bow drawn through it at an even pace,
//!   down then up in turn (`bow`, `at` from one end to the other, `slide`).
//! - **Plucked open, both hands** (the harp, the koto): each string its pitch (`wkey_s<midi>`);
//!   on the harp the left hand the Bass and the notes under C4, the right the rest, each hand's
//!   highest note its thumb's; on the koto the right hand alone (thumb, index, middle), a note
//!   between its strings on the nearer (⚠ pressed sharp behind the bridge in life).
//! - A note off the instrument is unplayed.
//!
//! ⛔ Rule-based and deterministic (the charter).

use crate::hands::{slices, PlanNote};
use crate::model::{Arrangement, Hand, HandPlan, InstrumentId, PartKind, StrungModel, TouchEvent};

/// How a strung instrument is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Played {
    Plucked,
    Bowed,
    /// Every string open, plucked where it is.
    Open,
}

/// An instrument's strings, low string first (as strung: a re-entrant one as it lies), its
/// stopping places, and how it is played.
#[derive(Clone, Copy, Debug)]
pub struct Strung {
    pub tuning: &'static [u8],
    pub frets: u8,
    pub played: Played,
}

/// The harp's strings: C1 to G7, every white note (its pedals set to C major; ⚠ a sharp is
/// played on the string under it, its pedal moved in life).
pub const HARP_LOW: u8 = 24;
pub const HARP_HIGH: u8 = 103;
/// The koto's thirteen strings in the hirajoshi tuning.
pub const KOTO: [u8; 13] = [50, 55, 57, 58, 62, 63, 67, 69, 70, 74, 75, 79, 81];

/// Each instrument's strings.
pub const fn strung(model: StrungModel) -> Strung {
    let (tuning, frets, played): (&'static [u8], u8, Played) = match model {
        // Re-entrant: its G string an octave up, nearest the player's thumb.
        StrungModel::Ukulele => (&[67, 60, 64, 69], 15, Played::Plucked),
        StrungModel::Mandolin => (&[55, 62, 69, 76], 17, Played::Plucked),
        // The five-string's short drone string first, as it lies on the neck.
        StrungModel::Banjo => (&[67, 50, 55, 59, 62], 17, Played::Plucked),
        StrungModel::Dulcimer => (&[50, 57, 62], 14, Played::Plucked),
        StrungModel::Sitar => (&[53, 60], 19, Played::Plucked),
        StrungModel::Violin => (&[55, 62, 69, 76], 19, Played::Bowed),
        StrungModel::Viola => (&[48, 55, 62, 69], 19, Played::Bowed),
        StrungModel::Cello => (&[36, 43, 50, 57], 19, Played::Bowed),
        StrungModel::DoubleBass => (&[28, 33, 38, 43], 17, Played::Bowed),
        StrungModel::Erhu => (&[62, 69], 19, Played::Bowed),
        StrungModel::Harp => (&[], 0, Played::Open),
        StrungModel::Koto => (&KOTO, 0, Played::Open),
    };
    Strung {
        tuning,
        frets,
        played,
    }
}

/// The notes each plays.
pub fn range(model: StrungModel) -> (u8, u8) {
    match model {
        StrungModel::Harp => (HARP_LOW, HARP_HIGH),
        StrungModel::Koto => (KOTO[0], KOTO[KOTO.len() - 1]),
        _ => {
            let s = strung(model);
            let low = *s.tuning.iter().min().unwrap_or(&0);
            let high = *s.tuning.iter().max().unwrap_or(&0) + s.frets;
            (low, high)
        }
    }
}

/// The harp's string for `pitch`: its own white note, a sharp the one under it.
pub fn harp_string(pitch: u8) -> u8 {
    if matches!(pitch % 12, 1 | 3 | 6 | 8 | 10) {
        pitch - 1
    } else {
        pitch
    }
}

/// The koto's string for `pitch`: the nearest (the lower of two as near).
pub fn koto_string(pitch: u8) -> u8 {
    KOTO.iter()
        .copied()
        .min_by_key(|&s| (s.abs_diff(pitch), s))
        .unwrap_or(KOTO[0])
}

/// The hand's place: the lowest fret its index covers (0: the open position).
struct Position {
    fret: u8,
}

impl Position {
    /// A string and fret for each of `pitches` (high to low), each on its own string: within
    /// the hand's four frets where it can be, else the lowest place, the hand moving there.
    fn place(&mut self, s: &Strung, pitches: &[u8]) -> Vec<Option<(usize, u8)>> {
        let mut used = vec![false; s.tuning.len()];
        let mut out = Vec::with_capacity(pitches.len());
        for &p in pitches {
            let options: Vec<(usize, u8)> = (0..s.tuning.len())
                .filter(|&i| !used[i] && p >= s.tuning[i] && p - s.tuning[i] <= s.frets)
                .map(|i| (i, p - s.tuning[i]))
                .collect();
            let within = |f: u8| f == 0 || (self.fret.max(1)..=self.fret.max(1) + 3).contains(&f);
            let pick = options
                .iter()
                .copied()
                .filter(|&(_, f)| within(f))
                .min_by_key(|&(_, f)| f)
                .or_else(|| options.iter().copied().min_by_key(|&(_, f)| f));
            if let Some((i, f)) = pick {
                used[i] = true;
                if !within(f) {
                    self.fret = f;
                }
            }
            out.push(pick);
        }
        out
    }

    /// The finger stopping `fret`: index on the hand's first … little on its fourth.
    fn finger(&self, fret: u8) -> u8 {
        let first = self.fret.max(1);
        2 + fret.saturating_sub(first).min(3)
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

/// The plan of `arrangement`'s heard notes on strung instrument `model`.
pub fn plan(arrangement: &Arrangement, instrument: InstrumentId, model: StrungModel) -> HandPlan {
    let s = strung(model);
    let (low, high) = range(model);
    let notes = crate::hands::plan::notes_of(arrangement);
    let mut touches = Vec::new();
    let mut unreachable = Vec::new();
    let mut hand = Position { fret: 1 };
    // Where the bow stands (0 at the frog … 1 at the tip).
    let mut bow = 0.0f32;
    for slice in slices(&notes) {
        unreachable.extend(slice.doubles.iter().map(|&(i, _)| notes[i].id));
        let mut struck: Vec<&PlanNote> = slice.onsets.iter().map(|&i| &notes[i]).collect();
        struck.sort_by_key(|n| (std::cmp::Reverse(n.pitch), n.id));
        let (inside, outside): (Vec<&PlanNote>, Vec<&PlanNote>) = struck
            .into_iter()
            .partition(|n| (low..=high).contains(&n.pitch));
        unreachable.extend(outside.iter().map(|n| n.id));
        if inside.is_empty() {
            continue;
        }
        match s.played {
            Played::Open => {
                let (left, right): (Vec<&PlanNote>, Vec<&PlanNote>) = if model == StrungModel::Koto
                {
                    (Vec::new(), inside)
                } else {
                    inside
                        .into_iter()
                        .partition(|n| n.part == PartKind::Bass || n.pitch < 60)
                };
                for (side, group) in [(Hand::Left, left), (Hand::Right, right)] {
                    // Four fingers a hand on the harp, three on the koto; the highest the thumb's.
                    let most = if model == StrungModel::Koto { 3 } else { 4 };
                    let (play, drop) = group.split_at(group.len().min(most));
                    unreachable.extend(drop.iter().map(|n| n.id));
                    for (k, n) in play.iter().enumerate() {
                        let string = if model == StrungModel::Koto {
                            koto_string(n.pitch)
                        } else {
                            harp_string(n.pitch)
                        };
                        let part = format!("wkey_s{string:03}");
                        touches.push(touch(n, side, 1 + k as u8, part, "press", 0.0));
                    }
                }
            }
            Played::Plucked | Played::Bowed => {
                let bowed = s.played == Played::Bowed;
                let (play, drop) = if bowed {
                    inside.split_at(1)
                } else {
                    inside.split_at(inside.len().min(s.tuning.len()))
                };
                unreachable.extend(drop.iter().map(|n| n.id));
                let pitches: Vec<u8> = play.iter().map(|n| n.pitch).collect();
                let placed = hand.place(&s, &pitches);
                // The chord's strings, lowest first, for the plucking fingers.
                let mut strings: Vec<usize> = placed.iter().flatten().map(|&(i, _)| i).collect();
                strings.sort_unstable_by_key(|&i| s.tuning[i]);
                for (n, at) in play.iter().zip(&placed) {
                    let Some((string, fret)) = *at else {
                        unreachable.push(n.id);
                        continue;
                    };
                    if fret > 0 {
                        let part = format!("wkey_f{string}_{fret:02}");
                        touches.push(touch(n, Hand::Left, hand.finger(fret), part, "press", 0.0));
                    }
                    if bowed {
                        // Drawn through the note, from where the bow stands to its other end.
                        let to = if bow < 0.5 { 0.92 } else { 0.08 };
                        let from = if bow < 0.5 { 0.08 } else { 0.92 };
                        touches.push(touch(n, Hand::Right, 0, "slide".into(), "bow", from));
                        let mut end = touch(n, Hand::Right, 0, "slide".into(), "bow", to);
                        end.start_tick = n.end().saturating_sub(1).max(n.start + 1);
                        touches.push(end);
                        bow = to;
                    } else {
                        let k = strings.iter().position(|&i| i == string).unwrap_or(0);
                        // The thumb on the lowest, the fingers above it.
                        let finger = if k == 0 { 1 } else { (1 + k as u8).min(4) };
                        let part = format!("wkey_p{string}");
                        touches.push(touch(n, Hand::Right, finger, part, "press", 0.0));
                    }
                }
            }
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
    fn a_note_is_stopped_low_within_the_hand_and_the_hand_moves_when_it_must() {
        let violin = strung(StrungModel::Violin);
        let mut hand = Position { fret: 1 };
        // A4: the open A string.
        assert_eq!(hand.place(&violin, &[69]), [Some((2, 0))]);
        // B4: the A string's second place, the middle finger.
        assert_eq!(hand.place(&violin, &[71]), [Some((2, 2))]);
        assert_eq!(hand.finger(2), 3);
        // A6: past the hand — it moves.
        let far = hand.place(&violin, &[93]);
        assert_eq!(far, [Some((3, 17))]);
        assert_eq!(hand.finger(17), 2);
    }

    #[test]
    fn a_chord_takes_a_string_a_note() {
        let uke = strung(StrungModel::Ukulele);
        let mut hand = Position { fret: 1 };
        let placed = hand.place(&uke, &[72, 67, 64, 60]);
        let strings: Vec<usize> = placed.iter().flatten().map(|&(i, _)| i).collect();
        let mut unique = strings.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), 4);
    }

    #[test]
    fn the_harp_s_sharps_are_on_the_string_under_them_and_the_koto_s_on_the_nearest() {
        assert_eq!(harp_string(61), 60);
        assert_eq!(harp_string(64), 64);
        assert_eq!(koto_string(60), 58);
        assert_eq!(koto_string(81), 81);
    }

    #[test]
    fn every_strung_instrument_reaches_its_own_open_strings() {
        for model in [
            StrungModel::Ukulele,
            StrungModel::Mandolin,
            StrungModel::Banjo,
            StrungModel::Dulcimer,
            StrungModel::Sitar,
            StrungModel::Violin,
            StrungModel::Viola,
            StrungModel::Cello,
            StrungModel::DoubleBass,
            StrungModel::Erhu,
        ] {
            let (low, high) = range(model);
            for &t in strung(model).tuning {
                assert!((low..=high).contains(&t), "{model:?}");
            }
        }
    }
}
