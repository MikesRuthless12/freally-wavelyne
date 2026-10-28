//! Which finger plays each note (PRD FR-016): a Viterbi search, one hand at a
//! time, over the hand's slices.
//!
//! A state is the fingers on every key the hand holds at a slice — the notes
//! struck there and the notes it still holds from before — in order along the
//! keyboard: the thumb nearest the other hand (the right hand's fingers rise
//! with pitch, the left hand's fall). A held note keeps its finger. When a
//! held note is in the way, the hand may let it go early (as a pianist does
//! under the pedal), at [`RELEASE`] a note.
//!
//! The search is second order, so the paper's three-note rules (a change of
//! hand position, three-four-five) are part of it: its state is the pair of
//! the last two slices' states. Ties go to the first state in a fixed order —
//! fingerings low to high, held before let go — so the answer never depends
//! on the platform.

use crate::model::{Hand, PartKind};

use super::costs::{self, Key};
use super::{slices, PlanNote, Slice};

/// Letting a held note go before its end to free its finger.
pub const RELEASE: f64 = 3.0;

/// The fingers for one hand's notes.
#[derive(Clone, Debug, PartialEq)]
pub struct Fingering {
    /// Per note, in the order given: 1 (thumb) … 5, or `None` for a note no
    /// finger can reach (Raw voicing and imports only).
    pub fingers: Vec<Option<u8>>,
    /// The search's total cost.
    pub cost: f64,
}

/// Every way to put `n` (1–5) different fingers on `n` keys in order: the
/// fingers ascending, low combinations first.
pub fn combinations(n: usize) -> Vec<Vec<u8>> {
    fn grow(from: u8, left: usize, current: &mut Vec<u8>, out: &mut Vec<Vec<u8>>) {
        if left == 0 {
            out.push(current.clone());
            return;
        }
        for f in from..=5 {
            if usize::from(5 - f) + 1 < left {
                break;
            }
            current.push(f);
            grow(f + 1, left - 1, current, out);
            current.pop();
        }
    }
    let mut out = Vec::new();
    if (1..=5).contains(&n) {
        grow(1, n, &mut Vec::with_capacity(n), &mut out);
    }
    out
}

/// Whether one hand can hold `pitches` together (any order): five keys at
/// most, and some fingering within every pair's MaxPrac.
pub fn playable(pitches: &[u8], hand: Hand) -> bool {
    let mut keys: Vec<Key> = pitches
        .iter()
        .map(|&p| Key::new(p, hand == Hand::Left))
        .collect();
    keys.sort_by(|a, b| a.x.total_cmp(&b.x));
    keys.is_empty()
        || combinations(keys.len())
            .iter()
            .any(|fingers| costs::chord_cost(&keys, fingers).is_some())
}

/// One way to finger a slice.
#[derive(Clone, Debug)]
struct State {
    /// The notes fingered (indices into the hand's notes), along the hand.
    notes: Vec<usize>,
    fingers: Vec<u8>,
    keys: Vec<Key>,
    /// The held notes were let go.
    released: bool,
    /// What its struck notes cost to land on (weak fingers, the thumb's
    /// anchor, the thumb on black): a finger striking its own key again does
    /// not pay it twice.
    landing: f64,
    /// What holding this costs on its own: the chord rules and `landing`.
    cost: f64,
}

impl State {
    fn finger_of(&self, note: usize) -> Option<u8> {
        self.notes
            .iter()
            .position(|&n| n == note)
            .map(|i| self.fingers[i])
    }
}

/// How unlikely a part is to be let go when a hand cannot reach everything:
/// chord tones first, the melody and the bass last.
fn keep_rank(part: PartKind) -> u8 {
    match part {
        PartKind::Chords => 0,
        PartKind::Counter => 1,
        PartKind::Bass => 2,
        PartKind::Melody => 3,
    }
}

/// The slice's struck notes the hand can reach, along the hand; the rest are
/// added to `unreachable`. Too many keys: a chord tone from the middle goes
/// first; too wide: the end nearer the other hand, unless the far end is the
/// lesser part.
fn reachable(
    notes: &[PlanNote],
    slice: &Slice,
    hand: Hand,
    unreachable: &mut Vec<usize>,
) -> Vec<usize> {
    let mirrored = hand == Hand::Left;
    let mut kept: Vec<usize> = slice.onsets.clone();
    // Along the hand: thumb end first.
    if mirrored {
        kept.reverse();
    }
    loop {
        let pitches: Vec<u8> = kept.iter().map(|&n| notes[n].pitch).collect();
        if playable(&pitches, hand) {
            return kept;
        }
        let victim = if kept.len() > 5 {
            (1..kept.len() - 1)
                .min_by_key(|&i| (keep_rank(notes[kept[i]].part), i))
                .unwrap_or(0)
        } else {
            let last = kept.len() - 1;
            if keep_rank(notes[kept[last]].part) < keep_rank(notes[kept[0]].part) {
                last
            } else {
                0
            }
        };
        unreachable.push(kept.remove(victim));
    }
}

/// Every way to finger `fingered` (along the hand), costed alone.
#[allow(clippy::too_many_arguments)]
fn states_for(
    notes: &[PlanNote],
    fingered: &[usize],
    struck: &[usize],
    released: bool,
    mirrored: bool,
    tonic: Option<u8>,
    out: &mut Vec<State>,
) {
    if fingered.is_empty() || fingered.len() > 5 {
        return;
    }
    let keys: Vec<Key> = fingered
        .iter()
        .map(|&n| Key::new(notes[n].pitch, mirrored))
        .collect();
    for fingers in combinations(fingered.len()) {
        let Some(chord) = costs::chord_cost(&keys, &fingers) else {
            continue;
        };
        let mut landing = 0.0;
        for (i, &n) in fingered.iter().enumerate() {
            if !struck.contains(&n) {
                continue;
            }
            // 6. Weak finger: 4 or 5, every time it plays.
            if fingers[i] >= 4 {
                landing += 1.0;
            }
            // The thumb on one of the key's anchors, playing alone.
            if fingers[i] == 1
                && fingered.len() == 1
                && tonic.is_some_and(|t| costs::anchor(notes[n].pitch, t, mirrored))
            {
                landing -= costs::ANCHOR;
            }
            // 10. Thumb on black: 1 (its neighbours' 2s are the steps').
            if fingers[i] == 1 && keys[i].black {
                landing += 1.0;
            }
        }
        out.push(State {
            notes: fingered.to_vec(),
            fingers,
            keys: keys.clone(),
            released,
            landing,
            cost: chord + landing,
        });
    }
}

/// The struck note's key and finger, when the slice strikes exactly one.
fn single(state: &State, struck: &[usize]) -> Option<(u8, Key)> {
    if struck.len() != 1 {
        return None;
    }
    let i = state.notes.iter().position(|&n| n == struck[0])?;
    Some((state.fingers[i], state.keys[i]))
}

/// Going from `from` (at a slice that struck `from_struck`) to `to`: `None`
/// when `to` holds a note `from` did not, or holds it with another finger.
fn step(
    from: &State,
    from_struck: &[usize],
    to: &State,
    to_struck: &[usize],
    held: &[usize],
) -> Option<f64> {
    let mut cost = 0.0;
    if to.released {
        // Every held note the hand still had is let go.
        cost += RELEASE * held.iter().filter(|&&h| from.notes.contains(&h)).count() as f64;
    } else {
        for &h in held {
            if to.finger_of(h) != Some(from.finger_of(h)?) {
                return None;
            }
        }
    }
    cost += match (single(from, from_struck), single(to, to_struck)) {
        // A finger striking its own key again is not a new choice of finger:
        // what landing there cost is not counted twice.
        (Some((f, a)), Some((g, b))) if f == g && a.pitch == b.pitch => -to.landing,
        (Some((f, a)), Some((g, b))) => costs::step_cost(f, a, g, b),
        _ => {
            costs::SHIFT
                * (costs::thumb_x(&to.keys, &to.fingers)
                    - costs::thumb_x(&from.keys, &from.fingers))
                .abs()
        }
    };
    Some(cost)
}

/// Finger one hand's `notes` (sorted by start, then pitch), in the key whose
/// tonic is pitch class `tonic` (if known).
pub fn finger(notes: &[PlanNote], hand: Hand, tonic: Option<u8>) -> Fingering {
    let mirrored = hand == Hand::Left;
    let mut fingers: Vec<Option<u8>> = vec![None; notes.len()];
    let slices = slices(notes);
    let mut unreachable = Vec::new();
    // Per slice: what it strikes (reachable, along the hand), what it holds,
    // and every state.
    let mut struck: Vec<Vec<usize>> = Vec::with_capacity(slices.len());
    let mut held: Vec<Vec<usize>> = Vec::with_capacity(slices.len());
    let mut states: Vec<Vec<State>> = Vec::with_capacity(slices.len());
    for slice in &slices {
        let hit = reachable(notes, slice, hand, &mut unreachable);
        let mut hold: Vec<usize> = slice
            .held
            .iter()
            .copied()
            .filter(|h| !unreachable.contains(h))
            .collect();
        let mut all: Vec<usize> = hit.iter().chain(&hold).copied().collect();
        let along = |n: &usize| {
            let x = costs::x(notes[*n].pitch);
            if mirrored {
                -x
            } else {
                x
            }
        };
        all.sort_by(|a, b| along(a).total_cmp(&along(b)));
        hold.sort_by(|a, b| along(a).total_cmp(&along(b)));
        let mut here = Vec::new();
        states_for(notes, &all, &hit, false, mirrored, tonic, &mut here);
        if !hold.is_empty() {
            states_for(notes, &hit, &hit, true, mirrored, tonic, &mut here);
        }
        struck.push(hit);
        held.push(hold);
        states.push(here);
    }
    // Slices whose struck notes were all out of reach play nothing.
    let live: Vec<usize> = (0..slices.len())
        .filter(|&k| !states[k].is_empty())
        .collect();
    let mut total = 0.0;
    if let Some(path) = search(&live, &struck, &held, &states, &mut total) {
        for (&k, &s) in live.iter().zip(&path) {
            let state = &states[k][s];
            for &n in &struck[k] {
                fingers[n] = state.finger_of(n);
            }
        }
    }
    // Two parts in unison: one finger on one key.
    for slice in &slices {
        for &(double, with) in &slice.doubles {
            fingers[double] = fingers[with];
        }
    }
    Fingering {
        fingers,
        cost: total,
    }
}

/// The cheapest path of states through the `live` slices (second-order
/// Viterbi): one state index per live slice.
fn search(
    live: &[usize],
    struck: &[Vec<usize>],
    held: &[Vec<usize>],
    states: &[Vec<State>],
    total: &mut f64,
) -> Option<Vec<usize>> {
    let first = *live.first()?;
    let n0 = states[first].len();
    if live.len() == 1 {
        let (best, cost) =
            states[first]
                .iter()
                .enumerate()
                .fold((0, f64::INFINITY), |(b, c), (i, s)| {
                    if s.cost < c {
                        (i, s.cost)
                    } else {
                        (b, c)
                    }
                });
        *total = cost;
        return Some(vec![best]);
    }
    // dp[j * len(curr) + i]: the cheapest path ending in state j, then i.
    let k1 = live[1];
    let n1 = states[k1].len();
    let mut dp = vec![f64::INFINITY; n0 * n1];
    for (j, from) in states[first].iter().enumerate() {
        for (i, to) in states[k1].iter().enumerate() {
            if let Some(c) = step(from, &struck[first], to, &struck[k1], &held[k1]) {
                dp[j * n1 + i] = from.cost + c + to.cost;
            }
        }
    }
    // back[t][j * len + i]: the state before j on the best path to (j, i).
    let mut back: Vec<Vec<usize>> = Vec::with_capacity(live.len());
    back.push(Vec::new());
    back.push(Vec::new());
    for t in 2..live.len() {
        let (a, b, c) = (live[t - 2], live[t - 1], live[t]);
        let (nb, nc) = (states[b].len(), states[c].len());
        let mut next = vec![f64::INFINITY; nb * nc];
        let mut from_h = vec![usize::MAX; nb * nc];
        for (j, mid) in states[b].iter().enumerate() {
            for (i, to) in states[c].iter().enumerate() {
                let Some(move_cost) = step(mid, &struck[b], to, &struck[c], &held[c]) else {
                    continue;
                };
                let triple = |h: usize| match (
                    single(&states[a][h], &struck[a]),
                    single(mid, &struck[b]),
                    single(to, &struck[c]),
                ) {
                    (Some((f, x)), Some((g, y)), Some((h, z))) => {
                        costs::triple_cost(f, x, g, y, h, z)
                    }
                    _ => 0.0,
                };
                let mut best = f64::INFINITY;
                let mut best_h = usize::MAX;
                for h in 0..states[a].len() {
                    let before = dp[h * nb + j];
                    if !before.is_finite() {
                        continue;
                    }
                    let cost = before + triple(h);
                    if cost < best {
                        best = cost;
                        best_h = h;
                    }
                }
                if best.is_finite() {
                    next[j * nc + i] = best + move_cost + to.cost;
                    from_h[j * nc + i] = best_h;
                }
            }
        }
        dp = next;
        back.push(from_h);
    }
    // The cheapest ending pair, then back along the pointers.
    let last = live.len() - 1;
    let nc = states[live[last]].len();
    let (mut best, mut cost) = (usize::MAX, f64::INFINITY);
    for (index, &c) in dp.iter().enumerate() {
        if c < cost {
            cost = c;
            best = index;
        }
    }
    if best == usize::MAX {
        return None;
    }
    *total = cost;
    let mut path = vec![0; live.len()];
    let (mut j, mut i) = (best / nc, best % nc);
    path[last] = i;
    path[last - 1] = j;
    for t in (2..live.len()).rev() {
        let nc_t = states[live[t]].len();
        let h = back[t][j * nc_t + i];
        path[t - 2] = h;
        i = j;
        j = h;
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combinations_are_ascending_and_complete() {
        assert_eq!(combinations(1).len(), 5);
        assert_eq!(combinations(2).len(), 10);
        assert_eq!(combinations(3).len(), 10);
        assert_eq!(combinations(5), vec![vec![1, 2, 3, 4, 5]]);
        assert_eq!(combinations(3)[0], vec![1, 2, 3]);
        assert!(combinations(6).is_empty());
    }

    #[test]
    fn a_finger_striking_its_own_key_again_pays_nothing_more() {
        // The thumb's anchor (G in G major), a white key and a black key: each
        // finger, striking its key a second time, costs nothing more.
        for (pitch, tonic) in [(67, Some(7)), (64, None), (66, None)] {
            let note = |id, start| PlanNote {
                id,
                part: PartKind::Melody,
                start,
                len: 480,
                pitch,
                vel: 90,
            };
            let notes = [note(0, 0), note(1, 480)];
            let (mut first, mut again) = (Vec::new(), Vec::new());
            states_for(&notes, &[0], &[0], false, false, tonic, &mut first);
            states_for(&notes, &[1], &[1], false, false, tonic, &mut again);
            assert_eq!(again.len(), 5);
            for (from, to) in first.iter().zip(&again) {
                let repeat = to.cost + step(from, &[0], to, &[1], &[]).unwrap();
                assert_eq!(repeat, 0.0, "finger {} on {pitch}", to.fingers[0]);
            }
        }
    }

    #[test]
    fn a_hand_holds_a_minor_tenth_but_not_a_major_one() {
        assert!(playable(&[60, 72], Hand::Right));
        assert!(playable(&[60, 64, 67, 72], Hand::Left));
        assert!(playable(&[60, 75], Hand::Right), "C4–E♭5: 1-5's MaxPrac");
        assert!(!playable(&[60, 76], Hand::Right), "C4–E5 is wider");
        assert!(!playable(&[60, 84], Hand::Right));
        assert!(
            !playable(&[60, 62, 64, 65, 67, 69], Hand::Right),
            "six keys"
        );
    }
}
