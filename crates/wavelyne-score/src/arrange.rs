//! The pianist's arranger (PRD FR-022, "Playable voicing"): the four parts
//! MIDI Master's generators wrote, voiced so that two hands can play every
//! note at once — the bass in the left hand, the melody on top in the right,
//! the counter-melody under it, and the chords in whichever hand is free.
//!
//! ⛔ **The melody, the counter-melody and the bass are never dropped** and
//! keep their rhythm and pitch classes: only their octave moves. Only chord
//! tones are let go or left out, and a chord never gains a pitch class its
//! source did not have.
//!
//! **Checked as the hands will play it.** After voicing, every moment (a
//! slice: the keys struck together and the keys still held, `hands::slices`)
//! is split between the hands the way the hand planner splits it — a key held
//! stays with the hand that struck it — and a moment one hand cannot hold is
//! made playable: first by letting held chord tones go (a pianist lifts a held
//! chord to move), then by leaving struck chord tones out (doubled → 5th →
//! the root the bass already plays → extensions → the rest).
//!
//! `Voicing::Raw` leaves the notes exactly as generated (folded onto the
//! keyboard by `generate`).

pub mod bass;
pub mod guitar;
pub mod shapes;

use std::collections::BTreeMap;

use crate::hands::fingering::playable;
use crate::hands::{slices, PlanNote, TOGETHER_TICKS};
use crate::model::{
    chord_at, Arrangement, ChordMark, Hand, Part, PartAssignment, PartKind, PlayedNote, Voicing,
    PPQ,
};

/// `arrangement` as the instrument `assignment` puts on stage plays it (PRD FR-057, FR-067): a
/// guitar's part written for the guitar ([`guitar::stage`]), a bass's onto its neck
/// ([`bass::stage`]) — the producer's own edits (`keep`) as they are — and every note that
/// slides but is not a bass's to glide played as MIDI Master's overlapping pair
/// ([`crate::slides`]): a key, a guitar string or a plugin cannot glide.
pub fn stage(
    arrangement: &mut Arrangement,
    chords: &[ChordMark],
    assignment: &PartAssignment,
    keep: &[PartKind],
) {
    if assignment.instrument.is_bass() {
        bass::stage(arrangement, assignment, keep);
    } else {
        guitar::stage(arrangement, chords, assignment, keep);
    }
    let glides = |kind: PartKind| assignment.instrument.is_bass() && assignment.plays(kind);
    let mut paired = false;
    for part in &mut arrangement.parts {
        if !glides(part.kind)
            && part
                .notes
                .iter()
                .any(|n| crate::slides::target(n).is_some())
        {
            part.notes = crate::slides::paired(&part.notes);
            paired = true;
        }
    }
    if paired {
        crate::parts::number(arrangement);
    }
}

/// The bass's zone, E1–C4, and where it would rather sit, C2–B2.
const BASS_ZONE: (u8, u8) = (28, 60);
const BASS_HOME: f64 = 41.5;
/// The melody's zone, C4–C7.
const MELODY_ZONE: (u8, u8) = (60, 96);
/// A counter-melody on its own, C4–C6.
const COUNTER_ZONE: (u8, u8) = (60, 84);
/// The chords' zone, F3–E5.
const CHORD_ZONE: (u8, u8) = (53, 76);
/// The most chord tones voiced at once.
const MAX_TONES: usize = 4;
/// A rest this long ends a phrase: a phrase moves by octaves as one.
const PHRASE_GAP: u32 = PPQ;

/// `parts` voiced for two hands (or left as they are, `Raw`), against the
/// harmonic plan they were written over.
pub fn pianist(parts: &[Part], chords: &[ChordMark], voicing: Voicing) -> Vec<Part> {
    let mut out: Vec<Part> = parts.to_vec();
    if voicing == Voicing::Raw {
        return out;
    }
    let get = |out: &[Part], kind| out.iter().position(|p: &Part| p.kind == kind);

    // 1. The bass into the left hand's zone, phrase by phrase.
    if let Some(i) = get(&out, PartKind::Bass) {
        fold_phrases(&mut out[i].notes, BASS_ZONE, Some(BASS_HOME));
    }
    // 2. The melody on top, in the right hand's zone.
    if let Some(i) = get(&out, PartKind::Melody) {
        fold_phrases(&mut out[i].notes, MELODY_ZONE, None);
    }
    let melody: Vec<PlayedNote> = get(&out, PartKind::Melody)
        .map(|i| out[i].notes.clone())
        .unwrap_or_default();
    // 3. The counter-melody under the melody.
    if let Some(i) = get(&out, PartKind::Counter) {
        under_melody(&mut out[i].notes, &melody);
    }
    // 4. The chords in the free hand.
    if let Some(i) = get(&out, PartKind::Chords) {
        let bass: Vec<PlayedNote> = get(&out, PartKind::Bass)
            .map(|b| out[b].notes.clone())
            .unwrap_or_default();
        let counter: Vec<PlayedNote> = get(&out, PartKind::Counter)
            .map(|c| out[c].notes.clone())
            .unwrap_or_default();
        out[i].notes = voice_chords(&out[i].notes, chords, &melody, &counter, &bass);
    }
    // 5. Every moment playable.
    make_playable(&mut out, chords);
    for part in &mut out {
        part.notes.sort_by_key(|n| (n.start_tick, n.pitch));
    }
    out
}

/// `pitch` moved by octaves into `zone`, as near `near` as it can be.
pub(crate) fn octave_near(pitch: u8, near: i32, zone: (u8, u8)) -> u8 {
    let pc = i32::from(pitch % 12);
    (i32::from(zone.0)..=i32::from(zone.1))
        .filter(|p| p.rem_euclid(12) == pc)
        .min_by_key(|p| ((p - near).abs(), *p))
        .map_or(pitch, |p| p as u8)
}

/// Move each phrase of `notes` by one octave shift into `zone` — keeping its
/// contour — nearest `home` (or its own register); a phrase too wide for the
/// zone folds note by note, each as near the note before as it can be.
pub(crate) fn fold_phrases(notes: &mut [PlayedNote], zone: (u8, u8), home: Option<f64>) {
    let mut start = 0;
    while start < notes.len() {
        let mut end = start + 1;
        let mut reach = notes[start].start_tick + notes[start].len_ticks;
        while end < notes.len() && notes[end].start_tick < reach + PHRASE_GAP {
            reach = reach.max(notes[end].start_tick + notes[end].len_ticks);
            end += 1;
        }
        let phrase = &mut notes[start..end];
        // An 808 slide's target moves with its note, so it too must land in the zone.
        let reached = |n: &PlayedNote| [Some(n.pitch), n.slide_to].into_iter().flatten();
        let low = phrase
            .iter()
            .flat_map(reached)
            .map(i32::from)
            .min()
            .unwrap_or(0);
        let high = phrase
            .iter()
            .flat_map(reached)
            .map(i32::from)
            .max()
            .unwrap_or(0);
        let mut pitches: Vec<i32> = phrase.iter().map(|n| i32::from(n.pitch)).collect();
        pitches.sort_unstable();
        let median = f64::from(pitches[pitches.len() / 2]);
        let shift = (-8..=8)
            .map(|k| k * 12)
            .filter(|s| low + s >= i32::from(zone.0) && high + s <= i32::from(zone.1))
            .min_by(|a, b| {
                let cost = |s: i32| match home {
                    Some(home) => (median + f64::from(s) - home).abs(),
                    None => f64::from(s.abs()),
                };
                cost(*a).total_cmp(&cost(*b)).then(a.abs().cmp(&b.abs()))
            });
        match shift {
            Some(s) => {
                for n in phrase.iter_mut() {
                    moved(n, (i32::from(n.pitch) + s) as u8);
                }
            }
            None => {
                let mut near = home.map_or(median, |h| h) as i32;
                for n in phrase.iter_mut() {
                    moved(n, octave_near(n.pitch, near, zone));
                    near = i32::from(n.pitch);
                }
            }
        }
        start = end;
    }
}

/// `note` moved to `pitch`, its slide's target by as much (dropped where that leaves MIDI's
/// range).
pub(crate) fn moved(note: &mut PlayedNote, pitch: u8) {
    let by = i16::from(pitch) - i16::from(note.pitch);
    note.slide_to = note
        .slide_to
        .and_then(|to| u8::try_from(i16::from(to) + by).ok())
        .filter(|to| *to <= 127);
    note.pitch = pitch;
}

/// The notes of `line` sounding over `[from, to)` — beyond a legato touch.
fn sounding(line: &[PlayedNote], from: u32, to: u32) -> impl Iterator<Item = &PlayedNote> {
    line.iter().filter(move |n| {
        n.start_tick < to.saturating_sub(TOGETHER_TICKS).max(from + 1)
            && n.start_tick + n.len_ticks > from + TOGETHER_TICKS
    })
}

/// The notes of `line` sounding as a strike at `at` lands: struck with it (in
/// the same [`TOGETHER_TICKS`]) or held over it.
fn at_onset(line: &[PlayedNote], at: u32) -> impl Iterator<Item = &PlayedNote> {
    line.iter().filter(move |n| {
        n.start_tick <= at + TOGETHER_TICKS && n.start_tick + n.len_ticks > at + TOGETHER_TICKS
    })
}

/// Step 3: each counter note within an octave under the melody note it is
/// struck against (or, struck in a rest, the first melody note it meets); on
/// its own, in C4–C6 near the note before. A long note the melody moves away
/// from is let go by step 5, as a pianist lifts it to follow.
fn under_melody(counter: &mut [PlayedNote], melody: &[PlayedNote]) {
    let mut near: Option<i32> = None;
    for c in counter.iter_mut() {
        let end = c.start_tick + c.len_ticks;
        let struck_with: Vec<i32> = at_onset(melody, c.start_tick)
            .map(|m| i32::from(m.pitch))
            .collect();
        let against = if struck_with.is_empty() {
            sounding(melody, c.start_tick, end)
                .next()
                .map(|m| i32::from(m.pitch))
        } else {
            struck_with.iter().min().copied()
        };
        let pc = i32::from(c.pitch % 12);
        c.pitch = match against {
            Some(low) => ((low - 12).max(0)..low)
                .rev()
                .find(|p| p.rem_euclid(12) == pc)
                .map_or(c.pitch, |p| p as u8),
            None => octave_near(c.pitch, near.unwrap_or(i32::from(c.pitch)), COUNTER_ZONE),
        };
        near = Some(i32::from(c.pitch));
    }
}

/// How a chord tone ranks for keeping, against the chord's root: the root,
/// the 3rd, the 7th, the 5th, then the extensions (PRD FR-022 step 4).
fn rank(pc: u8, root: u8) -> u8 {
    match (pc + 12 - root) % 12 {
        0 => 0,
        3 | 4 => 1,
        10 | 11 => 2,
        7 => 3,
        _ => 4,
    }
}

/// The struck groups of `notes`: notes starting together.
fn groups(notes: &[PlayedNote]) -> Vec<Vec<PlayedNote>> {
    let mut out: Vec<Vec<PlayedNote>> = Vec::new();
    for n in notes {
        match out.last_mut() {
            Some(g) if n.start_tick <= g[0].start_tick + TOGETHER_TICKS => g.push(n.clone()),
            _ => out.push(vec![n.clone()]),
        }
    }
    out
}

/// A close voicing of `pcs` (in the order given, the first lowest unless
/// placed from the top) — from the top down, every tone just under the one
/// above, starting under `top`; or from the bottom up from `bottom`.
fn close_voicing(pcs: &[u8], top: Option<i32>, bottom: Option<i32>) -> Vec<i32> {
    let mut sorted = pcs.to_vec();
    let mut out = Vec::new();
    if let Some(top) = top {
        // From the top: the highest instance of each pc below the one before.
        sorted.sort_by_key(|&pc| {
            // The tone nearest under `top` goes first.
            (top - 1 - i32::from(pc)).rem_euclid(12)
        });
        let mut ceiling = top;
        for pc in sorted {
            let p = (0..ceiling)
                .rev()
                .find(|p| p.rem_euclid(12) == i32::from(pc));
            if let Some(p) = p {
                out.push(p);
                ceiling = p;
            }
        }
    } else if let Some(bottom) = bottom {
        sorted.sort_by_key(|&pc| (i32::from(pc) - bottom).rem_euclid(12));
        let mut floor = bottom - 1;
        for pc in sorted {
            let p = ((floor + 1)..128).find(|p| p.rem_euclid(12) == i32::from(pc));
            if let Some(p) = p {
                out.push(p);
                floor = p;
            }
        }
    }
    out.sort_unstable();
    out
}

/// Step 4: each struck chord, its tones chosen and voiced close — under the
/// right hand's melody and counter when that hand can take them, else above
/// the bass in the left, else in F3–E5.
fn voice_chords(
    notes: &[PlayedNote],
    chords: &[ChordMark],
    melody: &[PlayedNote],
    counter: &[PlayedNote],
    bass: &[PlayedNote],
) -> Vec<PlayedNote> {
    let mut out = Vec::new();
    for group in groups(notes) {
        let at = group[0].start_tick;
        let len = group.iter().map(|n| n.len_ticks).max().unwrap_or(1);
        let end = at + len;
        let mut pcs: Vec<u8> = group.iter().map(|n| n.pitch % 12).collect();
        pcs.sort_unstable();
        pcs.dedup();
        let root = chord_at(chords, at).map_or_else(
            || group.iter().map(|n| n.pitch).min().unwrap_or(0) % 12,
            |c| c.root % 12,
        );
        let bass_now: Vec<u8> = at_onset(bass, at).map(|n| n.pitch).collect();
        // The root is left to the bass when the bass plays it.
        if pcs.len() > 1 && bass_now.iter().any(|b| b % 12 == root) {
            pcs.retain(|&pc| pc != root);
        }
        pcs.sort_by_key(|&pc| (rank(pc, root), (pc + 12 - root) % 12));
        pcs.truncate(MAX_TONES);
        let vel = {
            let mut v: Vec<u8> = group.iter().map(|n| n.vel).collect();
            v.sort_unstable();
            v[v.len() / 2]
        };
        let right: Vec<u8> = sounding(melody, at, end)
            .chain(sounding(counter, at, end))
            .map(|n| n.pitch)
            .collect();
        let right_now: Vec<u8> = at_onset(melody, at)
            .chain(at_onset(counter, at))
            .map(|n| n.pitch)
            .collect();
        let in_zone = |v: &[i32]| {
            v.iter()
                .all(|&p| (i32::from(CHORD_ZONE.0)..=i32::from(CHORD_ZONE.1)).contains(&p))
        };
        // Under the right hand's lowest note, if that hand can hold it with `with`.
        let under = |with: &[u8]| {
            with.iter()
                .min()
                .map(|&low| close_voicing(&pcs, Some(i32::from(low)), None))
                .filter(|v| {
                    in_zone(v) && {
                        let mut hand = with.to_vec();
                        hand.extend(v.iter().map(|&p| p as u8));
                        playable(&hand, Hand::Right)
                    }
                })
        };
        // Just above the bass, if the left hand can hold both.
        let over_bass = || {
            bass_now
                .iter()
                .max()
                .map(|&b| close_voicing(&pcs, None, Some(i32::from(b) + 1)))
                .filter(|v| {
                    let mut hand = bass_now.clone();
                    hand.extend(v.iter().map(|&p| p as u8));
                    playable(&hand, Hand::Left)
                })
        };
        // The right hand for the whole chord, else the left at its strike, else
        // the right at its strike (step 5 lifts it when the melody moves away),
        // else F3 up.
        let voiced = under(&right)
            .or_else(over_bass)
            .or_else(|| under(&right_now))
            .unwrap_or_else(|| close_voicing(&pcs, None, Some(i32::from(CHORD_ZONE.0))));
        // ⛔ The melody stays on top: a tone at or over the melody note it is
        // struck with goes down an octave (or out, past the keyboard's foot).
        let top = melody
            .iter()
            .filter(|m| m.start_tick <= at + TOGETHER_TICKS && m.start_tick + m.len_ticks > at)
            .map(|m| i32::from(m.pitch))
            .min();
        let mut voiced: Vec<i32> = voiced
            .into_iter()
            .filter_map(|mut p| {
                while top.is_some_and(|t| p >= t) {
                    p -= 12;
                }
                (p >= i32::from(crate::model::PIANO_LOW)).then_some(p)
            })
            .collect();
        voiced.sort_unstable();
        voiced.dedup();
        for p in voiced {
            out.push(PlayedNote {
                id: 0,
                start_tick: at,
                len_ticks: len,
                pitch: p.clamp(0, 127) as u8,
                vel,
                slide_to: None,
                slide_ms: None,
                slide_overlap_ticks: None,
            });
        }
    }
    out
}

/// Where one note lives in the parts: `(part, note)`.
type At = (usize, usize);

/// Every note, flat, sorted as the planner reads them, and where each came from.
fn flatten(parts: &[Part]) -> (Vec<PlanNote>, Vec<At>) {
    let mut all: Vec<(PlanNote, At)> = Vec::new();
    for (pi, part) in parts.iter().enumerate() {
        for (ni, n) in part.notes.iter().enumerate() {
            all.push((
                PlanNote {
                    id: 0,
                    part: part.kind,
                    start: n.start_tick,
                    len: n.len_ticks.max(1),
                    pitch: n.pitch,
                    vel: n.vel,
                },
                (pi, ni),
            ));
        }
    }
    all.sort_by_key(|(n, at)| (n.start, n.pitch, n.part, *at));
    all.into_iter().unzip()
}

/// The best split of one slice's struck keys (`onsets`, low to high) between
/// the hands — how many go to the left — given the keys each hand holds, or
/// `None` when no split lets both hands hold their keys.
fn best_split(
    notes: &[PlanNote],
    struck: &[usize],
    held_left: &[u8],
    held_right: &[u8],
    previous: Option<usize>,
) -> Option<usize> {
    let mut best: Option<(f64, usize)> = None;
    for p in 0..=struck.len() {
        let mut left = held_left.to_vec();
        left.extend(struck[..p].iter().map(|&o| notes[o].pitch));
        let mut right = held_right.to_vec();
        right.extend(struck[p..].iter().map(|&o| notes[o].pitch));
        if !playable(&left, Hand::Left) || !playable(&right, Hand::Right) {
            continue;
        }
        // The planner's own prices: a part in the wrong hand, the hands crossed.
        let wrong = struck[..p]
            .iter()
            .filter(|&&o| notes[o].part == PartKind::Melody)
            .count()
            + struck[p..]
                .iter()
                .filter(|&&o| notes[o].part == PartKind::Bass)
                .count();
        let crossed = match (left.iter().max(), right.iter().min()) {
            (Some(l), Some(r)) if l > r => 20.0,
            _ => 0.0,
        };
        let moved = previous.map_or(0.0, |q| (q as f64 - p as f64).abs() * 0.01);
        let cost = 8.0 * wrong as f64 + crossed + moved;
        if best.is_none_or(|(c, _)| cost < c) {
            best = Some((cost, p));
        }
    }
    best.map(|(_, p)| p)
}

/// The keys of `held` that `hand` holds.
fn held_by(
    notes: &[PlanNote],
    held: &[usize],
    hand_of: &BTreeMap<usize, Hand>,
    hand: Hand,
) -> Vec<u8> {
    held.iter()
        .filter(|h| (hand_of.get(h) == Some(&Hand::Left)) == (hand == Hand::Left))
        .map(|&h| notes[h].pitch)
        .collect()
}

/// The first moment the hands cannot hold, walked as the planner walks it:
/// at each slice the struck keys split by pitch (low to the left), a held key
/// staying with the hand that struck it. The slice, and which hand struck each
/// key before it; `None` when every slice is playable.
fn first_unplayable(notes: &[PlanNote]) -> Option<(usize, BTreeMap<usize, Hand>)> {
    let mut hand_of: BTreeMap<usize, Hand> = BTreeMap::new();
    let mut previous: Option<usize> = None;
    for (t, slice) in slices(notes).iter().enumerate() {
        let left = held_by(notes, &slice.held, &hand_of, Hand::Left);
        let right = held_by(notes, &slice.held, &hand_of, Hand::Right);
        let Some(p) = best_split(notes, &slice.onsets, &left, &right, previous) else {
            return Some((t, hand_of));
        };
        for (i, &o) in slice.onsets.iter().enumerate() {
            hand_of.insert(o, if i < p { Hand::Left } else { Hand::Right });
        }
        for &(d, o) in &slice.doubles {
            if let Some(&h) = hand_of.get(&o) {
                hand_of.insert(d, h);
            }
        }
        previous = Some(p);
    }
    None
}

/// The first moment of `parts` two hands cannot hold, every key held to its
/// end — the arranger's own check, for tests and the debug overlay.
pub fn first_unplayable_tick(parts: &[Part]) -> Option<u32> {
    let (notes, _) = flatten(parts);
    let (t, _) = first_unplayable(&notes)?;
    Some(slices(&notes)[t].tick)
}

/// Step 5: let held chord tones go, then leave struck chord tones out, until
/// every moment is playable. Melody, counter and bass notes are never dropped.
fn make_playable(parts: &mut [Part], chords: &[ChordMark]) {
    // Every fix removes or shortens a chord note, so this ends.
    let budget = parts.iter().map(|p| p.notes.len()).sum::<usize>() * 2 + 1;
    for _ in 0..budget {
        let (notes, at) = flatten(parts);
        let Some((t, hand_of)) = first_unplayable(&notes) else {
            return;
        };
        let slice = slices(&notes).swap_remove(t);
        let (tick, struck, held) = (slice.tick, slice.onsets, slice.held);
        // 1. Held chord tones are lifted at this moment: the stuck hand's when
        //    that is enough, else both hands'.
        let chord_held = |hand: Option<Hand>| -> Vec<usize> {
            held.iter()
                .copied()
                .filter(|&h| notes[h].part == PartKind::Chords)
                .filter(|h| {
                    hand.is_none_or(|hand| {
                        (hand_of.get(h) == Some(&Hand::Left)) == (hand == Hand::Left)
                    })
                })
                .collect()
        };
        let enough = |lift: &[usize]| {
            let kept: Vec<usize> = held.iter().copied().filter(|h| !lift.contains(h)).collect();
            let left = held_by(&notes, &kept, &hand_of, Hand::Left);
            let right = held_by(&notes, &kept, &hand_of, Hand::Right);
            best_split(&notes, &struck, &left, &right, None).is_some()
        };
        let lift = [Some(Hand::Left), Some(Hand::Right)]
            .into_iter()
            .map(chord_held)
            .find(|l| !l.is_empty() && enough(l))
            .unwrap_or_else(|| chord_held(None));
        if !lift.is_empty() {
            for h in lift {
                let (p, n) = at[h];
                let note = &mut parts[p].notes[n];
                note.len_ticks = tick.saturating_sub(note.start_tick).max(1);
            }
            continue;
        }
        // 2. A struck chord tone is left out, the least needed first.
        let root = chord_at(chords, tick).map(|c| c.root % 12);
        let sounding_pcs: Vec<u8> = struck
            .iter()
            .chain(&held)
            .filter(|&&i| notes[i].part != PartKind::Chords)
            .map(|&i| notes[i].pitch % 12)
            .collect();
        let bass_pcs: Vec<u8> = struck
            .iter()
            .chain(&held)
            .filter(|&&i| notes[i].part == PartKind::Bass)
            .map(|&i| notes[i].pitch % 12)
            .collect();
        let victim = struck
            .iter()
            .filter(|&&i| notes[i].part == PartKind::Chords)
            .min_by_key(|&&i| {
                let pc = notes[i].pitch % 12;
                let interval = root.map_or(0, |r| (pc + 12 - r) % 12);
                let order = if sounding_pcs.contains(&pc) {
                    0 // doubled
                } else if interval == 7 {
                    1 // the 5th
                } else if Some(pc) == root && bass_pcs.contains(&pc) {
                    2 // the root the bass plays
                } else if root.is_some_and(|r| rank(pc, r) == 4) {
                    3 // an extension
                } else {
                    4 + root.map_or(0, |r| 3 - rank(pc, r).min(3))
                };
                (order, std::cmp::Reverse(notes[i].pitch))
            })
            .copied();
        match victim {
            Some(i) => {
                let (p, n) = at[i];
                parts[p].notes.remove(n);
            }
            // Only melody, counter and bass are left at this moment: let a held
            // one go early, as the planner would, else leave it to the planner.
            None => {
                let held_line: Vec<At> = held.iter().map(|&h| at[h]).collect();
                if held_line.is_empty() {
                    return;
                }
                for (p, n) in held_line {
                    let note = &mut parts[p].notes[n];
                    note.len_ticks = tick.saturating_sub(note.start_tick).max(1);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(start: u32, len: u32, pitch: u8) -> PlayedNote {
        PlayedNote::new(0, start, len, pitch, 90)
    }

    #[test]
    fn a_phrase_moves_by_one_octave_and_keeps_its_contour() {
        let mut notes = vec![n(0, 480, 72), n(480, 480, 76), n(960, 480, 79)];
        fold_phrases(&mut notes, BASS_ZONE, Some(BASS_HOME));
        let pitches: Vec<u8> = notes.iter().map(|n| n.pitch).collect();
        assert_eq!(pitches, vec![36, 40, 43]);
    }

    #[test]
    fn a_counter_note_sits_within_an_octave_under_the_melody() {
        let melody = vec![n(0, 960, 76)];
        let mut counter = vec![n(0, 960, 79), n(1920, 480, 40)];
        under_melody(&mut counter, &melody);
        assert_eq!(counter[0].pitch, 67);
        assert!((60..=84).contains(&counter[1].pitch));
        assert_eq!(counter[1].pitch % 12, 40 % 12);
    }

    #[test]
    fn a_chord_keeps_root_third_seventh_before_the_fifth() {
        // C E G B D: four tones keep C E B G; with the bass on C, E B G D.
        let mut pcs = [0u8, 4, 7, 11, 2];
        pcs.sort_by_key(|&pc| (rank(pc, 0), pc));
        assert_eq!(&pcs[..4], &[0, 4, 11, 7]);
    }

    #[test]
    fn a_close_voicing_stacks_under_the_note_above_or_over_the_one_below() {
        assert_eq!(close_voicing(&[0, 4, 7], Some(72), None), vec![60, 64, 67]);
        assert_eq!(close_voicing(&[0, 4, 7], None, Some(48)), vec![48, 52, 55]);
    }

    #[test]
    fn raw_leaves_every_note_where_it_was() {
        let parts = vec![Part::new(PartKind::Melody, vec![n(0, 480, 100)])];
        assert_eq!(pianist(&parts, &[], Voicing::Raw), parts);
    }
}
