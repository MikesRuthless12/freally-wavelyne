//! Which hand plays each note (PRD FR-015): a dynamic programme over the
//! slices. At each slice a split point divides the keys struck there — every
//! key below it to the left hand, every key at or above it to the right — and
//! a key still held from before stays with the hand that struck it.
//!
//! The state is the split and the hand holding each key that is still held
//! into the next slice, so what each hand holds at every instant is known
//! exactly, crossings included.
//!
//! Costs: a hand given keys it cannot hold (more than five, or wider than the
//! fingers reach — [`fingering::playable`]) is out ([`OUT`] a breach, so a Raw
//! voicing still gets the least-bad split and its leftovers are marked
//! unreachable); moving the split costs ½ a semitone; a Bass note in the right
//! hand or a Melody note in the left costs 8; the chords struck with a key in the
//! right hand, or the counter with one in the left, cost 3 a slice ([`LEAN`],
//! TASK-437J: the part's lean, never a note's); the hands crossed at a slice —
//! the left holding a key above one of the right's — cost half of [`OUT`]
//! (TASK-437K: never if an uncrossed split can play it). Ties go to the lower
//! split.

use std::collections::BTreeMap;

use crate::model::{Hand, PartKind, PIANO_HIGH, PIANO_LOW};

use super::costs;
use super::fingering;
use super::{slices, PlanNote, Slice};

/// Moving the split, a semitone.
pub const MOVE: f64 = 0.5;
/// A Bass note in the right hand, or a Melody note in the left.
pub const WRONG_HAND: f64 = 8.0;
/// ⛔ **The chords struck with a key in the right hand, or the counter with one in the left** —
/// once a slice ([`parts_cost`]) — TASK-437J (the owner's parts played together on one piano: the
/// bassline and the chords lean left, the melody and the counter right). A lean, not a rule: below [`WRONG_HAND`], so a Bass or a Melody note
/// is placed first; six semitones of moving the split, so a chord either hand can hold goes left
/// rather than to an idle right, and a counter note between the hands goes right.
pub const LEAN: f64 = 3.0;
/// The hands crossed at a slice.
///
/// ⛔⛔ **More than every choice but an unplayable one** — TASK-437K (the owner, 2026-11-04:
/// *"it should never cross the hands if at all possible"*). ▶ It was 20: forty semitones of
/// moving the split, or three melody notes in the left hand, and the planner crossed rather than
/// pay either. Half of [`OUT`] now: above any split move (88 semitones is 44) and any slice's
/// wrong hands, below a hand given keys it cannot hold — so the hands cross only when no
/// uncrossed split can play the slice.
pub const CROSSING: f64 = OUT / 2.0;
/// A hand given keys it cannot hold, per key too many or semitone too wide.
pub const OUT: f64 = 1000.0;

/// The splits: every key from A0 to C8 for the right hand's lowest, and one
/// past C8 (everything to the left hand).
const SPLITS: std::ops::RangeInclusive<u8> = PIANO_LOW..=PIANO_HIGH + 1;

/// The most states kept a slice; past it the dearest go (by cost, then key,
/// so the choice never depends on the platform).
const MAX_STATES: usize = 4096;

/// Every note's hand, in the order given, and what the split cost.
#[derive(Clone, Debug, PartialEq)]
pub struct Split {
    pub hands: Vec<Hand>,
    pub cost: f64,
}

/// How far one hand's keys are from holdable: 0 when it can hold them.
fn breach(pitches: &[u8], hand: Hand) -> f64 {
    if fingering::playable(pitches, hand) {
        return 0.0;
    }
    let (Some(&low), Some(&high)) = (pitches.iter().min(), pitches.iter().max()) else {
        return 0.0;
    };
    let wide = (f64::from(high - low) - costs::span(1, 5).max_prac).max(0.0);
    let many = pitches.len().saturating_sub(5) as f64;
    // Never 0: some keys within reach can still defeat every fingering.
    (wide + many).max(1.0)
}

/// A state: the split, and which of the keys carried into the next slice the
/// left hand holds (a bit per key, in [`carried`]'s order).
type Key = (u8, u64);

/// One slice's states: each one's cost and the state before it.
type Layer = BTreeMap<Key, (f64, Option<Key>)>;

/// The notes sounding at `slice` that are still held at the next one, in a
/// fixed order (at most 64: no two hands hold more).
fn carried(slice: &Slice, next: Option<&Slice>) -> Vec<usize> {
    let Some(next) = next else {
        return Vec::new();
    };
    let mut out: Vec<usize> = slice
        .onsets
        .iter()
        .chain(&slice.held)
        .copied()
        .filter(|n| next.held.contains(n))
        .collect();
    out.sort_unstable();
    out.truncate(64);
    out
}

/// Split `notes` (sorted by start, then pitch) between the hands.
// ⚠ An empty passage returns before the search, and every slice has a state.
#[allow(clippy::expect_used)]
pub fn split(notes: &[PlanNote]) -> Split {
    let slices = slices(notes);
    let mut hands = vec![Hand::Right; notes.len()];
    if slices.is_empty() {
        return Split { hands, cost: 0.0 };
    }
    let carry: Vec<Vec<usize>> = (0..slices.len())
        .map(|t| carried(&slices[t], slices.get(t + 1)))
        .collect();
    // The cost of a slice on its own, by the left hand's held keys and the split.
    let mut layers: Vec<Layer> = Vec::with_capacity(slices.len());
    let mut cache: BTreeMap<(u64, u8), f64> = BTreeMap::new();
    for (t, slice) in slices.iter().enumerate() {
        cache.clear();
        let mut layer: Layer = BTreeMap::new();
        let previous: Vec<(Key, f64)> = match t {
            0 => vec![((0, 0), 0.0)],
            _ => layers[t - 1].iter().map(|(&k, &(c, _))| (k, c)).collect(),
        };
        for &((was, left_mask), before) in &previous {
            // The held keys' hands, as the state before says.
            let held_left: u64 = if t == 0 {
                0
            } else {
                slice
                    .held
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| {
                        carry[t - 1]
                            .iter()
                            .position(|c| c == *n)
                            .is_some_and(|i| left_mask & (1 << i) != 0)
                    })
                    .fold(0, |mask, (i, _)| mask | 1 << i)
            };
            // For each way to divide the struck keys, the split nearest the
            // one before: the movement is linear, so moving now or later
            // costs the same. The first slice tries every split.
            let candidates = (0..=slice.onsets.len()).flat_map(|p| {
                let low = match p {
                    0 => *SPLITS.start(),
                    _ => notes[slice.onsets[p - 1]].pitch + 1,
                };
                let high = match slice.onsets.get(p) {
                    Some(&n) => notes[n].pitch,
                    None => *SPLITS.end(),
                };
                let (from, to) = if t == 0 {
                    (low, high)
                } else {
                    let at = was.clamp(low, high);
                    (at, at)
                };
                (from..=to).map(move |at| (p, at))
            });
            for (p, at) in candidates {
                let local = *cache
                    .entry((held_left, p as u8))
                    .or_insert_with(|| local_cost(notes, slice, held_left, p));
                let movement = if t == 0 {
                    0.0
                } else {
                    MOVE * f64::from(at.abs_diff(was))
                };
                let cost = before + local + movement + parts_cost(notes, slice, at);
                // The carried keys' hands from here: held ones keep theirs,
                // struck ones take the split's.
                let mask = carry[t].iter().enumerate().fold(0u64, |mask, (i, &n)| {
                    let left = match slice.held.iter().position(|&h| h == n) {
                        Some(j) => held_left & (1 << j) != 0,
                        None => notes[n].pitch < at,
                    };
                    if left {
                        mask | 1 << i
                    } else {
                        mask
                    }
                });
                let key = (at, mask);
                let from = (t > 0).then_some((was, left_mask));
                match layer.get(&key) {
                    Some(&(c, _)) if c <= cost => {}
                    _ => {
                        layer.insert(key, (cost, from));
                    }
                }
            }
        }
        if layer.len() > MAX_STATES {
            let mut ranked: Vec<(Key, (f64, Option<Key>))> = layer.into_iter().collect();
            ranked.sort_by(|a, b| a.1 .0.total_cmp(&b.1 .0).then(a.0.cmp(&b.0)));
            ranked.truncate(MAX_STATES);
            layer = ranked.into_iter().collect();
        }
        layers.push(layer);
    }
    // The cheapest last state (the lowest split on a tie), then back.
    let (mut key, cost) = layers[slices.len() - 1]
        .iter()
        .fold(None, |best: Option<(Key, f64)>, (&k, &(c, _))| match best {
            Some((_, b)) if b <= c => best,
            _ => Some((k, c)),
        })
        .expect("a slice always has a state");
    for t in (0..slices.len()).rev() {
        let at = key.0;
        let slice = &slices[t];
        for &n in slice
            .onsets
            .iter()
            .chain(slice.doubles.iter().map(|(d, _)| d))
        {
            hands[n] = if notes[n].pitch < at {
                Hand::Left
            } else {
                Hand::Right
            };
        }
        match layers[t][&key].1 {
            Some(prev) => key = prev,
            None => break,
        }
    }
    Split { hands, cost }
}

/// The breaches and the crossing at `slice`: the held keys the left hand has
/// (`held_left`, a bit per `slice.held`), and the lowest `p` struck keys.
fn local_cost(notes: &[PlanNote], slice: &Slice, held_left: u64, p: usize) -> f64 {
    let mut left: Vec<u8> = Vec::new();
    let mut right: Vec<u8> = Vec::new();
    for (i, &n) in slice.held.iter().enumerate() {
        if held_left & (1 << i) != 0 {
            left.push(notes[n].pitch);
        } else {
            right.push(notes[n].pitch);
        }
    }
    for (i, &n) in slice.onsets.iter().enumerate() {
        if i < p {
            left.push(notes[n].pitch);
        } else {
            right.push(notes[n].pitch);
        }
    }
    let crossed = match (left.iter().max(), right.iter().min()) {
        (Some(l), Some(r)) => l > r,
        _ => false,
    };
    OUT * (breach(&left, Hand::Left) + breach(&right, Hand::Right))
        + if crossed { CROSSING } else { 0.0 }
}

/// FR-015's part costs for the keys struck at `slice`, split at `at`.
///
/// ⛔ TASK-437J's lean is the PART's, paid once a slice — the chords struck with any key in the
/// right hand, the counter with any key in the left — never a note's. ▶ Per note, a ii–V–I's
/// chord lost its lowest key to the left hand for one note's saving: the left hand stretched an
/// octave (bass and chord root, 5 and 1) where it had played the bass alone, and the pose could
/// not land it (`motion.test.ts`). Once a slice, a chord the left hand can hold whole goes there,
/// and one it cannot stays whole in the right.
fn parts_cost(notes: &[PlanNote], slice: &Slice, at: u8) -> f64 {
    let (mut cost, mut chords_right, mut counter_left) = (0.0, false, false);
    for &n in slice
        .onsets
        .iter()
        .chain(slice.doubles.iter().map(|(d, _)| d))
    {
        let left = notes[n].pitch < at;
        match notes[n].part {
            PartKind::Bass if !left => cost += WRONG_HAND,
            PartKind::Melody if left => cost += WRONG_HAND,
            PartKind::Chords if !left => chords_right = true,
            PartKind::Counter if left => counter_left = true,
            _ => {}
        }
    }
    cost + LEAN * f64::from(u8::from(chords_right) + u8::from(counter_left))
}
