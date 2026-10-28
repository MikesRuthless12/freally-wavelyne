//! The finger planner for the pad controller (PRD FR-139; roadmap TASK-252): every drum hit
//! given a pad, a hand and a finger, the same every time.
//!
//! - **Pads.** A hit plays on its note's pad in the layout ([`Layout::pads_of`]); a mirrored
//!   pair gives two, and the hands share them.
//! - **Hands.** The left two columns are the left hand's home, the right two the right's; a
//!   hand reaches one column across the middle, taken only when the home hand cannot, and
//!   crosses to the far column only when nothing else can. With one index finger
//!   ([`PadFingers::OneIndex`]) the right hand plays every pad.
//! - **Layers.** Hits at one moment on one note (a kick and its sub-kick, folded together) are
//!   one strike, as the drums' Playable voicing counts them.
//! - **Fingers.** By the piece and the fingers in use: the thumbs on the kick, the index
//!   fingers on the snare, the hats alternating index and middle (or middle and ring in the
//!   mature set, which alternates a fill's toms too) when they come faster than
//!   [`ALTERNATE_MS`] apart.
//! - **Habit.** A piece stays with the hand that played it last unless that hand is busy, and
//!   between two hands equally placed the one that rested longer plays.
//! - **Limits.** A finger never strikes again within [`FINGER_MIN_MS`], nor two pads at once;
//!   one hand's strikes at the same moment are at most [`REACH`] pads apart — the whole grid
//!   only at a stretch, the thumb on the bottom row and a finger on the top. A hit no free
//!   finger can take is unplayable — none are in Playable voicing (FR-119), whose limits are
//!   stricter.

use std::collections::BTreeMap;

use crate::model::{Hand, PadEvent, PadFingers, PlayedNote};
use crate::padmap::{Layout, PADS};

/// The soonest one finger strikes again (ms).
pub const FINGER_MIN_MS: f64 = 60.0;
/// Hats closer together than this (ms) alternate between two fingers, where two are in use.
pub const ALTERNATE_MS: f64 = 180.0;
/// How many pads apart (across or along) one hand's strikes at the same moment are comfortably;
/// one more, the grid's whole span, at a stretch.
pub const REACH: usize = 2;

/// The plan for the Drums part on the pads: its events (sorted by start, then pad), the
/// hits with no piece on the pads, and the hits no free finger could take.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PadPlan {
    pub events: Vec<PadEvent>,
    pub off_pads: Vec<u32>,
    pub unplayable: Vec<u32>,
}

/// What a pad plays, for its fingers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Piece {
    Kick,
    Snare,
    Hat,
    Tom,
    Cymbal,
}

fn piece(note: u8) -> Piece {
    match note {
        35 | 36 => Piece::Kick,
        37..=40 => Piece::Snare,
        42 | 44 | 46 => Piece::Hat,
        49 | 51 | 52 | 53 | 55 | 57 | 59 => Piece::Cymbal,
        _ => Piece::Tom,
    }
}

/// The fingers a piece is played with, in the order they are tried, and whether they alternate.
fn fingers_for(piece: Piece, fingers: PadFingers) -> (&'static [u8], bool) {
    use PadFingers as F;
    use Piece as P;
    match (fingers, piece) {
        (F::OneIndex | F::Index, _) => (&[2], false),
        (F::Thumbs | F::IndexMiddle | F::Full, P::Kick) => (&[1], false),
        (F::Thumbs, _) => (&[2], false),
        (F::IndexMiddle, P::Hat) => (&[2, 3], true),
        (F::IndexMiddle, _) => (&[2], false),
        (F::Full, P::Snare) => (&[2, 3], false),
        (F::Full, P::Hat) => (&[3, 4], true),
        (F::Full, P::Tom | P::Cymbal) => (&[3, 4, 2], true),
    }
}

const fn row_col(pad: usize) -> (usize, usize) {
    (pad / 4, pad % 4)
}

fn home(pad: usize) -> Hand {
    if row_col(pad).1 < 2 {
        Hand::Left
    } else {
        Hand::Right
    }
}

/// What it costs `hand` to strike `pad`: nothing on its home columns, more one column across
/// the middle, most at the far column; `None` where it cannot (the left hand with one index).
fn reach(hand: Hand, pad: usize, fingers: PadFingers) -> Option<u32> {
    let col = row_col(pad).1;
    let across = match hand {
        Hand::Left => col.saturating_sub(1),
        Hand::Right => 2usize.saturating_sub(col),
    };
    match (fingers, hand, across) {
        (PadFingers::OneIndex, Hand::Left, _) => None,
        (PadFingers::OneIndex, Hand::Right, _) => Some(if col >= 2 { 0 } else { 10 }),
        (_, _, 0) => Some(0),
        (_, _, 1) => Some(if hand == home(pad) { 0 } else { 10 }),
        _ => Some(30),
    }
}

fn apart(a: usize, b: usize) -> usize {
    let (ra, ca) = row_col(a);
    let (rb, cb) = row_col(b);
    ra.abs_diff(rb).max(ca.abs_diff(cb))
}

const fn side(hand: Hand) -> usize {
    match hand {
        Hand::Left => 0,
        Hand::Right => 1,
    }
}

/// The plan for `notes` (the Drums part) on `layout` with `fingers`, at `bpm`.
pub fn plan(notes: &[PlayedNote], layout: Layout, fingers: PadFingers, bpm: f32) -> PadPlan {
    plan_given(notes, layout, fingers, bpm, &BTreeMap::new())
}

/// As [`plan`], with a lesson's hand (and, if it says, finger) for some hits by note id — a
/// rudiment's sticking: those are struck so where they can be.
pub fn plan_given(
    notes: &[PlayedNote],
    layout: Layout,
    fingers: PadFingers,
    bpm: f32,
    given: &BTreeMap<u32, (Hand, Option<u8>)>,
) -> PadPlan {
    let ms_per_tick = crate::model::ms_per_tick(bpm);
    // When each hand's fingers last struck (ms); the finger and the time of each hand's last
    // stroke on a piece; and the hand that played each piece last.
    let mut last = [[f64::NEG_INFINITY; 6]; 2];
    // When a hand last struck: its fingers' latest.
    let latest =
        |last: &[[f64; 6]; 2], h: usize| last[h].iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let event = |note: &PlayedNote, pitch: u8, pad: usize, hand: Hand, finger: u8| PadEvent {
        note_id: note.id,
        start_tick: note.start_tick,
        len_ticks: note.len_ticks,
        pitch,
        vel: note.vel,
        pad: u8::try_from(pad).unwrap_or(0),
        hand,
        finger,
    };
    let mut last_on: BTreeMap<(usize, Piece), (u8, f64)> = BTreeMap::new();
    let mut piece_hand: BTreeMap<Piece, Hand> = BTreeMap::new();
    let mut out = PadPlan::default();
    let mut sorted: Vec<&PlayedNote> = notes.iter().collect();
    sorted.sort_by_key(|n| (n.start_tick, n.pitch, n.id));
    let mut i = 0;
    while i < sorted.len() {
        let tick = sorted[i].start_tick;
        let mut j = i;
        while j < sorted.len() && sorted[j].start_tick == tick {
            j += 1;
        }
        let now = f64::from(tick) * ms_per_tick;
        // This moment's hits, the kick first, then the snare, the hats, the toms, the cymbals.
        let mut moment: Vec<&PlayedNote> = sorted[i..j].to_vec();
        moment.sort_by_key(|n| (layout.fold(n.pitch).map(piece), n.pitch, n.id));
        // What each hand strikes now: (pad, finger); and each note struck now, by whom.
        let mut now_struck: [Vec<(usize, u8)>; 2] = [Vec::new(), Vec::new()];
        let mut layered: BTreeMap<u8, (usize, Hand, u8)> = BTreeMap::new();
        for note in moment {
            let Some(folded) = layout.fold(note.pitch) else {
                out.off_pads.push(note.id);
                continue;
            };
            // A layer on a note already struck now sounds with that strike.
            if let Some(&(pad, hand, finger)) = layered.get(&folded) {
                out.events.push(event(note, folded, pad, hand, finger));
                continue;
            }
            let pads = layout.pads_of(folded);
            let struck = piece(folded);
            let (prefs, alternates) = fingers_for(struck, fingers);
            let wanted = given.get(&note.id).copied();
            let mut best: Option<(u32, usize, Hand, u8)> = None;
            for &pad in &pads {
                for hand in [home(pad), other(home(pad))] {
                    let Some(far) = reach(hand, pad, fingers) else {
                        continue;
                    };
                    let h = side(hand);
                    // One hand's strikes together stay within its reach, or stretch.
                    let stretch = now_struck[h].iter().any(|&(p, _)| apart(p, pad) > REACH);
                    for (rank, &f) in prefs.iter().enumerate() {
                        let fi = usize::from(f);
                        if now_struck[h].iter().any(|&(_, g)| g == f)
                            || now - last[h][fi] < FINGER_MIN_MS
                        {
                            continue;
                        }
                        let mut cost = u32::try_from(rank).unwrap_or(9) + far;
                        if stretch {
                            cost += 20;
                        }
                        if let Some((w, wf)) = wanted {
                            if w != hand {
                                cost += 100;
                            }
                            if wf.is_some_and(|wf| wf != f) {
                                cost += 50;
                            }
                        }
                        // Fast hats (and a fill's toms) alternate: the finger that struck
                        // the last one waits.
                        if alternates
                            && last_on
                                .get(&(h, struck))
                                .is_some_and(|&(g, t)| g == f && now - t < ALTERNATE_MS)
                        {
                            cost += 3;
                        }
                        // A piece stays with its hand.
                        if piece_hand.get(&struck).is_some_and(|&p| p != hand) {
                            cost += 3;
                        }
                        // The hand that rested longer, and the hands sharing a moment.
                        if latest(&last, h) > latest(&last, 1 - h) {
                            cost += 1;
                        }
                        cost += u32::try_from(now_struck[h].len()).unwrap_or(9);
                        if best.is_none_or(|b| cost < b.0) {
                            best = Some((cost, pad, hand, f));
                        }
                    }
                }
            }
            match best {
                Some((_, pad, hand, finger)) => {
                    let h = side(hand);
                    last[h][usize::from(finger)] = now;
                    now_struck[h].push((pad, finger));
                    last_on.insert((h, struck), (finger, now));
                    piece_hand.insert(struck, hand);
                    layered.insert(folded, (pad, hand, finger));
                    out.events.push(event(note, folded, pad, hand, finger));
                }
                None => out.unplayable.push(note.id),
            }
        }
        i = j;
    }
    out.events.sort_by_key(|e| (e.start_tick, e.pad, e.note_id));
    out.off_pads.sort_unstable();
    out.unplayable.sort_unstable();
    debug_assert!(out.events.iter().all(|e| usize::from(e.pad) < PADS));
    out
}

const fn other(hand: Hand) -> Hand {
    match hand {
        Hand::Left => Hand::Right,
        Hand::Right => Hand::Left,
    }
}
