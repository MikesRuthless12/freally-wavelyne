//! ⛔⛔ **A chord is placed by fixed rules, with no difficulty measure** (2026-12-05 night, the owner's
//! *"Fixed rules until 2029"*): Apple's US 8,759,658 B2 (in force to 2029-07-20) claims a difficulty
//! rating of a chord's fingering from physical criteria and the strings' tuning, and pricing each
//! way of placing a chord by stretch, open strings and position was that. Now a chord (two notes or
//! more) is the table's shape, the first in table order; else the placement at the position the
//! hand already holds; else the lowest position — never priced. A line's single notes keep the
//! search (`docs/legal/decisions-2026-12-05.md` § 4).
//!
//! The fretting search: the song walked slice by slice, keeping the [`BEAM`] cheapest ways to
//! have played it so far — each way the hand's position, what still rings on each string and
//! the last note of a line — and every way a slice's notes can be placed tried after each.
//! A tie keeps the earlier way (the table's shapes first, then the lower string), so the plan
//! never depends on anything but the notes.
//!
//! **Legato** (PRD FR-067) is a move between two notes of a line on one string: a hammer-on
//! up or a pull-off down of 1–4 frets in one position, a shift slide of 1–7 frets as the hand
//! moves — only in a single line (nothing else ringing), the second note fast ([`FAST_MS`],
//! and no longer than a quarter) and starting within a 32nd of the first's end, and never more
//! than [`LEGATO_RUN`] in a row before a note is picked again. Each is a little cheaper than
//! picking the note, so the search finds them where a player would.

use std::collections::{HashMap, HashSet};

use super::bass::Reach;
use super::{places, Costs};
use crate::arrange::guitar::GuitarStyle;
use crate::arrange::shapes::{SHAPES, STANDARD};
use crate::hands::{slices, PlanNote, TOGETHER_TICKS};
use crate::model::{FrettedSpec, PPQ};

/// How many ways of having played the song so far the search keeps.
const BEAM: usize = 48;
/// How many ways of placing one slice's notes it tries when no shape of the table plays them.
const WAYS: usize = 64;
/// The most strings a neck has.
const STRINGS: usize = 6;
/// The longest a legato note may last: a fast line's notes, never a held one.
pub(crate) const FAST_MS: f64 = 250.0;
/// The most legato notes in a row before the next is picked (the volume kept up).
pub(crate) const LEGATO_RUN: u8 = 3;

/// How a note is sounded by the fretting hand (PRD FR-067).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tech {
    /// Picked, plucked or strummed.
    Pick,
    /// Hammered on from the note before.
    Hammer,
    /// Pulled off from the note before.
    Pull,
    /// Slid into from this fret.
    Slide(u8),
}

/// A note placed: on which string, at which fret, with which finger, under which barre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Placed {
    /// Its index in the notes searched.
    pub note: usize,
    pub string: u8,
    pub fret: u8,
    pub finger: u8,
    pub barre_to: Option<u8>,
    pub tech: Tech,
}

/// The cheapest way found: every note placed or left unplaced, the notes a finger let go of
/// while they still rang (each with the tick it lifted), and its price.
pub(super) struct Found {
    pub placed: Vec<Placed>,
    pub unplaced: Vec<usize>,
    pub lifted: Vec<(usize, u32)>,
    pub cost: f32,
}

/// One place for one note: `(string, fret, finger, barre_to)`.
type Spot = (u8, u8, u8, Option<u8>);

/// One way to play a slice's onsets.
#[derive(Clone, Debug)]
struct Way {
    /// A spot for each onset, in the slice's onset order.
    spots: Vec<Spot>,
    /// The index finger's fret; `None` when every note is an open string.
    pos: Option<u8>,
    cost: f32,
}

/// A note still ringing on its string.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ring {
    fret: u8,
    finger: u8,
    end: u32,
    /// Its index in the notes on the neck.
    note: usize,
}

/// A line's last note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Last {
    string: u8,
    fret: u8,
    finger: u8,
    tick: u32,
    end: u32,
    /// It glides (an 808 slide): its finger is still travelling as it ends.
    glides: bool,
}

#[derive(Clone)]
struct Path {
    cost: f32,
    pos: Option<u8>,
    ringing: [Option<Ring>; STRINGS],
    last: Option<Last>,
    /// Legato notes since the last one picked.
    run: u8,
    /// The arena node with this path's last choice.
    node: Option<usize>,
}

/// One choice on a path: the way taken at a slice, after the choice before, how its note was
/// sounded, and the ringing notes its fingers let go of.
struct Node {
    parent: Option<usize>,
    way: usize,
    tech: Tech,
    lifted: Vec<usize>,
}

fn closed(style: GuitarStyle) -> bool {
    style != GuitarStyle::Open
}

/// Fingers for `spots` with the index at `pos`, one finger a fret, rising with the fret (a
/// lower string first at one fret) — or, where `reach` spaces them, 1-2-4 over a whole tone;
/// with `barre`, the index across every note at `pos`. `None` when four fingers can't, or an
/// open string lies under the barre.
fn fingered(spots: &[(u8, u8)], pos: u8, barre: bool, reach: Reach) -> Option<Vec<Spot>> {
    let mut order: Vec<usize> = (0..spots.len()).filter(|&i| spots[i].1 > 0).collect();
    order.sort_by_key(|&i| (spots[i].1, spots[i].0));
    let mut out: Vec<Spot> = spots.iter().map(|&(s, f)| (s, f, 0, None)).collect();
    let mut last = 0u8;
    if reach.spaced(pos) {
        if barre {
            return None;
        }
        for &i in &order {
            let fret = spots[i].1;
            if fret < pos {
                return None;
            }
            let mut finger = Reach::spaced_finger(fret - pos)?;
            // Two notes at one fret: the next finger up takes the higher string.
            if finger <= last {
                finger = Reach::spaced_finger(Reach::spaced_offset(last) + 1)?;
            }
            out[i].2 = finger;
            last = finger;
        }
        return Some(out);
    }
    if barre {
        let under: Vec<u8> = order
            .iter()
            .filter(|&&i| spots[i].1 == pos)
            .map(|&i| spots[i].0)
            .collect();
        if under.len() < 3 {
            return None;
        }
        // Lowest string first: `order` runs by fret, then string.
        let (from, to) = (under[0], under[under.len() - 1]);
        let open_under = spots
            .iter()
            .any(|&(s, f)| f == 0 && (from..=to).contains(&s));
        if open_under {
            return None;
        }
        for &i in &order {
            if spots[i].1 == pos {
                out[i].2 = 1;
                out[i].3 = Some(to);
            }
        }
        last = 1;
        order.retain(|&i| spots[i].1 != pos);
    }
    for (k, &i) in order.iter().enumerate() {
        let fret = spots[i].1;
        if fret < pos {
            return None;
        }
        // One finger a fret, leaving a finger for each note above (a stretch, at its price).
        let room = 4u8.saturating_sub((order.len() - k - 1) as u8);
        let ideal = (fret - pos + 1).min(room);
        let finger = ideal.max(last + 1);
        if finger > 4 {
            return None;
        }
        out[i].2 = finger;
        last = finger;
    }
    Some(out)
}

/// What a way costs wherever the hand comes from: open strings or fretted notes by the style,
/// and fingers reaching past their position.
fn price(spots: &[Spot], pos: Option<u8>, style: GuitarStyle, costs: &Costs, reach: Reach) -> f32 {
    let mut cost = 0.0;
    for &(_, fret, _, _) in spots {
        if fret == 0 {
            if closed(style) {
                cost += costs.open_closed;
            }
        } else {
            if !closed(style) {
                cost += costs.fretted_open;
            }
            if let Some(p) = pos {
                cost += costs.stretch * f32::from(fret.saturating_sub(p + reach.span(p)));
            }
        }
    }
    cost + costs.little * spots.iter().filter(|s| s.1 > 0 && s.2 == 4).count() as f32
}

/// The index finger's fret for `spots`: where it frets, else where the lowest finger puts it.
fn position(spots: &[Spot], reach: Reach) -> Option<u8> {
    spots
        .iter()
        .find(|s| s.1 > 0 && s.2 == 1)
        .map(|s| s.1)
        .or_else(|| {
            spots
                .iter()
                .filter(|s| s.1 > 0)
                .map(|s| reach.index_fret(s.1, s.2))
                .min()
        })
}

/// Every way to play `pitches` (one slice's onsets, low to high): the table's shapes that
/// sound exactly these notes at the places `pins` gives, with the fingers `fingers` writes,
/// when there are any; else the cheapest [`WAYS`] placements, each fingered from each position
/// it allows — a finger written being that note's finger.
// ⚠ A shape is offered only when it sounds every pitch of its chord, so each pitch finds a
// string.
#[allow(clippy::expect_used)]
#[allow(clippy::too_many_arguments)]
fn ways(
    pitches: &[u8],
    pins: &[Option<(u8, u8)>],
    fingers: &[Option<u8>],
    glides: &[Option<i8>],
    fretted: &FrettedSpec,
    style: GuitarStyle,
    costs: &Costs,
    reach: Reach,
) -> Vec<Way> {
    // A slice a lesson writes whole — each note's place and each fretted note's finger — is
    // played as written, the index lying across the strings it holds at one fret.
    let whole = pins
        .iter()
        .zip(fingers)
        .map(|(pin, f)| pin.map(|(s, fret)| (s, fret, if fret == 0 { Some(0) } else { *f })))
        .map(|spot| spot.and_then(|(s, fret, f)| f.map(|f| (s, fret, f, None))))
        .collect::<Option<Vec<Spot>>>();
    if let Some(mut spots) = whole {
        let index: Vec<(u8, u8)> = spots
            .iter()
            .filter(|s| s.2 == 1)
            .map(|s| (s.0, s.1))
            .collect();
        if index.len() > 1 && index.iter().all(|i| i.1 == index[0].1) {
            let to = index.iter().map(|i| i.0).max();
            for spot in spots.iter_mut().filter(|s| s.2 == 1) {
                spot.3 = to;
            }
        }
        let pos = position(&spots, reach);
        // ⛔ A chord is never priced (Apple US 8,759,658 B2): only a single note is.
        let cost = if spots.len() >= 2 {
            0.0
        } else {
            price(&spots, pos, style, costs, reach)
        };
        return vec![Way { spots, pos, cost }];
    }
    let mut out: Vec<Way> = Vec::new();
    let standard = fretted.tuning == STANDARD;
    if pitches.len() >= 3 && standard {
        let mut want = pitches.to_vec();
        want.sort_unstable();
        for shape in SHAPES {
            for root in 0..12 {
                let Some(p) = shape.place(root, fretted.frets) else {
                    continue;
                };
                let sounded = p.pitches(&STANDARD);
                let mut have: Vec<u8> = sounded.iter().map(|&(_, q)| q).collect();
                have.sort_unstable();
                if have != want {
                    continue;
                }
                let mut used = [false; STRINGS];
                let spots: Vec<Spot> = pitches
                    .iter()
                    .map(|&pitch| {
                        let (s, _) = *sounded
                            .iter()
                            .find(|&&(s, q)| q == pitch && !used[s as usize])
                            .expect("the shape sounds every note");
                        used[s as usize] = true;
                        let fret = p.frets[s as usize].unwrap_or(0);
                        let finger = shape.fingers[s as usize];
                        let barre = shape
                            .barre
                            .filter(|&(from, to)| finger == 1 && (from..=to).contains(&s))
                            .map(|(_, to)| to);
                        (s, fret, finger, barre)
                    })
                    .collect();
                // A lesson's chord written at the shape's own places, with its fingers.
                let as_written = spots.iter().zip(pins).zip(fingers).all(|((spot, pin), f)| {
                    pin.is_none_or(|at| at == (spot.0, spot.1))
                        && f.is_none_or(|f| spot.1 == 0 || spot.2 == f)
                });
                if !as_written {
                    continue;
                }
                let pos = position(&spots, reach);
                // ⛔ No price for a chord (Apple US 8,759,658 B2): the first shape in table order.
                let cost = 0.0;
                if !out.iter().any(|w| w.spots == spots) {
                    out.push(Way { spots, pos, cost });
                }
            }
        }
    }
    // ⛔ A chord that is a shape of the table is played as that shape (PRD FR-057, FR-058):
    // the shape the arranger wrote it from, never the same notes fretted another way — unless
    // a lesson writes other fingers.
    if !out.is_empty() {
        out.truncate(1);
        return out;
    }
    // Every placement on distinct strings, each fingered from each position it allows.
    // A note written at its place (a lesson's TAB) is played there; a note that glides (an
    // 808 slide, PRD FR-067) where its target lies on the same string — fretted at both ends
    // where it can be, so the finger slides rather than hammers from or pulls to the open
    // string.
    let options: Vec<Vec<(u8, u8)>> = pitches
        .iter()
        .zip(pins)
        .zip(glides)
        .map(|((&p, pin), glide)| {
            let all: Vec<(u8, u8)> = match pin {
                Some(at) => places(p, fretted).filter(|q| q == at).collect(),
                // Below the upright's thumb positions where the note lies there.
                None => prefer(places(p, fretted).collect(), |q| reach.reaches(q.1)),
            };
            let Some(by) = *glide else {
                return all;
            };
            let to = |f: u8| i16::from(f) + i16::from(by);
            let reaches = |f: u8, low: i16| (low..=i16::from(fretted.frets)).contains(&to(f));
            let near = prefer(all, |&(_, f)| reaches(f, 0));
            prefer(near, |&(_, f)| f > 0 && reaches(f, 1))
        })
        .collect();
    let mut chosen: Vec<(u8, u8)> = Vec::with_capacity(pitches.len());
    let mut generic: Vec<Way> = Vec::new();
    combine(&options, &mut chosen, &mut |spots: &[(u8, u8)]| {
        let fretted_frets: Vec<u8> = spots.iter().map(|s| s.1).filter(|&f| f > 0).collect();
        if fretted_frets.is_empty() {
            let spots: Vec<Spot> = spots.iter().map(|&(s, f)| (s, f, 0, None)).collect();
            let cost = price(&spots, None, style, costs, reach);
            generic.push(Way {
                spots,
                pos: None,
                cost,
            });
            return;
        }
        let lo = *fretted_frets.iter().min().unwrap_or(&1);
        let hi = *fretted_frets.iter().max().unwrap_or(&1);
        // One finger a fret over four, a stretch to a fifth at its price.
        for pos in hi.saturating_sub(4).max(1)..=lo {
            // A bassist never barres: a bass's lines are one note a moment.
            let barres: &[bool] = if reach == Reach::Guitar {
                &[false, true]
            } else {
                &[false]
            };
            for &barre in barres {
                if let Some(mut spots) = fingered(spots, pos, barre, reach) {
                    // A finger written is the note's (a barre is the index's alone).
                    for (spot, f) in spots.iter_mut().zip(fingers) {
                        if let Some(f) = f.filter(|_| spot.1 > 0) {
                            spot.3 = spot.3.filter(|_| f == 1);
                            spot.2 = f;
                        }
                    }
                    // A note alone may take a finger above its fret's, the hand where it is
                    // (the little on a G's top string while the ring holds its bass) — a
                    // guitar's hand; a bassist's fingers keep their frets.
                    if let ([(s, f, finger, None)], [None], Reach::Guitar) =
                        (&spots[..], fingers, reach)
                    {
                        let (s, f, finger) = (*s, *f, *finger);
                        for higher in finger + 1..=4 {
                            let spots = vec![(s, f, higher, None)];
                            let cost = price(&spots, Some(pos), style, costs, reach)
                                + costs.contract * f32::from(higher - finger);
                            generic.push(Way {
                                spots,
                                pos: Some(pos),
                                cost,
                            });
                        }
                    }
                    let cost = price(&spots, Some(pos), style, costs, reach);
                    generic.push(Way {
                        spots,
                        pos: Some(pos),
                        cost,
                    });
                }
            }
        }
    });
    if pitches.len() >= 2 {
        // ⛔ A chord: no price (Apple US 8,759,658 B2) — the lowest position first, open strings
        // lowest of all, in the order they were found on a tie.
        for way in &mut generic {
            way.cost = 0.0;
        }
        generic.sort_by_key(|way| way.pos.map_or(0, |p| u16::from(p) + 1));
    } else {
        generic.sort_by(|a, b| a.cost.total_cmp(&b.cost));
    }
    for way in generic {
        if out.len() >= WAYS {
            break;
        }
        if !out.iter().any(|w| w.spots == way.spots && w.pos == way.pos) {
            out.push(way);
        }
    }
    out
}

/// What [`ways`] is asked: a slice's pitches, their places and their fingers as written, and
/// how far each glides.
type Asked = (
    Vec<u8>,
    Vec<Option<(u8, u8)>>,
    Vec<Option<u8>>,
    Vec<Option<i8>>,
);

/// A place on the neck: `(string, fret)`.
type Place = (u8, u8);

/// Calls `each` with every choice of one option per note on distinct strings.
fn combine(options: &[Vec<Place>], chosen: &mut Vec<Place>, each: &mut dyn FnMut(&[Place])) {
    let Some(here) = options.get(chosen.len()) else {
        each(chosen);
        return;
    };
    for &(s, f) in here {
        if chosen.iter().any(|c| c.0 == s) {
            continue;
        }
        chosen.push((s, f));
        combine(options, chosen, each);
        chosen.pop();
    }
}

/// The search over `notes` (sorted by start, then pitch) on `fretted` at `bpm`, the hand's
/// `reach` its own; a note with a place in `pins` (by its index) is played there, with its
/// finger in `fingers` where it can; a note with a glide in `glides` (semitones to its 808
/// slide's target) slides there on its string, the hand travelling with it.
// ⚠ The search chose one way for every slice with onsets, in order, so the ways never run
// short.
#[allow(clippy::expect_used)]
#[allow(clippy::too_many_arguments)]
pub(super) fn search(
    notes: &[PlanNote],
    pins: &[Option<(u8, u8)>],
    fingers: &[Option<u8>],
    glides: &[Option<i8>],
    fretted: &FrettedSpec,
    style: GuitarStyle,
    costs: &Costs,
    reach: Reach,
    bpm: f32,
) -> Found {
    // A note the neck has no place for is played by no finger.
    let (playable, mut unplaced): (Vec<usize>, Vec<usize>) =
        (0..notes.len()).partition(|&i| places(notes[i].pitch, fretted).next().is_some());
    let on: Vec<PlanNote> = playable.iter().map(|&i| notes[i]).collect();
    let pin = |i: usize| pins.get(playable[i]).copied().flatten();
    let finger = |i: usize| fingers.get(playable[i]).copied().flatten();
    let glide = |i: usize| glides.get(playable[i]).copied().flatten();
    let sl = slices(&on);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fast = (FAST_MS / crate::model::ms_per_tick(bpm)) as u32;
    // Each slice's onsets (indices into `on`) and its ways — found once for each slice asking
    // the same (a song plays its chords and its notes again and again).
    let mut catalog: Vec<Vec<Way>> = Vec::new();
    let mut asked: HashMap<Asked, usize> = HashMap::new();
    let mut plans: Vec<(Vec<usize>, usize)> = Vec::with_capacity(sl.len());
    for slice in &sl {
        let mut onsets = slice.onsets.clone();
        // More notes than strings: the inner ones go first, the bass and the top kept.
        while onsets.len() > fretted.tuning.len() {
            let gone = onsets.remove(onsets.len() / 2);
            unplaced.push(playable[gone]);
        }
        loop {
            let pitches: Vec<u8> = onsets.iter().map(|&i| on[i].pitch).collect();
            let at: Vec<Option<(u8, u8)>> = onsets.iter().map(|&i| pin(i)).collect();
            let with: Vec<Option<u8>> = onsets.iter().map(|&i| finger(i)).collect();
            let by: Vec<Option<i8>> = onsets.iter().map(|&i| glide(i)).collect();
            let index = *asked
                .entry((pitches, at, with, by))
                .or_insert_with_key(|(p, a, w, g)| {
                    catalog.push(ways(p, a, w, g, fretted, style, costs, reach));
                    catalog.len() - 1
                });
            if !catalog[index].is_empty() || onsets.is_empty() {
                plans.push((onsets, index));
                break;
            }
            let gone = onsets.remove(onsets.len() / 2);
            unplaced.push(playable[gone]);
        }
    }
    let mut arena: Vec<Node> = Vec::new();
    let mut paths = vec![Path {
        cost: 0.0,
        pos: None,
        ringing: [None; STRINGS],
        last: None,
        run: 0,
        node: None,
    }];
    for (k, (onsets, index)) in plans.iter().enumerate() {
        if onsets.is_empty() {
            continue;
        }
        let found = &catalog[*index];
        let tick = sl[k].tick;
        let mut next: Vec<(f32, usize, usize, Tech, Vec<usize>, Path)> = Vec::new();
        for (pi, path) in paths.iter().enumerate() {
            let mut ringing = path.ringing;
            for r in &mut ringing {
                if r.is_some_and(|r| r.end <= tick + TOGETHER_TICKS) {
                    *r = None;
                }
            }
            // ⛔ A chord takes ONE way, by rule (Apple US 8,759,658 B2): the placement at the
            // position this path's hand holds, else the first (the table's shape, else the lowest).
            let chord = found.first().is_some_and(|way| way.spots.len() >= 2);
            let held_at = if chord {
                found
                    .iter()
                    .position(|way| way.pos.is_some() && way.pos == path.pos)
                    .unwrap_or(0)
            } else {
                0
            };
            for (wi, way) in found.iter().enumerate() {
                if chord && wi != held_at {
                    continue;
                }
                let mut cost = path.cost + way.cost;
                let mut rings = ringing;
                let mut lifted: Vec<usize> = Vec::new();
                // A line's note alone, nothing else ringing but the note before on its string.
                let single = match way.spots[..] {
                    [(s, ..)] => rings
                        .iter()
                        .enumerate()
                        .all(|(r, ring)| ring.is_none() || r == usize::from(s)),
                    _ => false,
                };
                // A string played again while its note rings cuts the note short.
                for &(s, fret, _, _) in &way.spots {
                    if let Some(r) = rings[usize::from(s)] {
                        if r.fret != fret {
                            cost += costs.cut;
                        }
                        rings[usize::from(s)] = None;
                    }
                }
                let shifted = matches!((way.pos, path.pos), (Some(p), Some(q)) if p != q);
                let pos = match way.pos {
                    Some(p) => {
                        match path.pos {
                            Some(q) if q != p => {
                                cost += costs.shift
                                    + costs.shift_fret * f32::from(q.abs_diff(p))
                                    + costs.height * f32::from(p);
                            }
                            None => cost += costs.height * f32::from(p),
                            _ => {}
                        }
                        // A finger still holding a ringing note out of the position, or wanted
                        // elsewhere — at another fret, or across an open string sounding between
                        // (no barre lies over a string that rings open) — lets it go.
                        // The strings sounding open, a bit each.
                        let open: u8 = (0..STRINGS)
                            .filter(|&s| {
                                rings[s].is_some_and(|r| r.fret == 0)
                                    || way
                                        .spots
                                        .iter()
                                        .any(|sp| usize::from(sp.0) == s && sp.1 == 0)
                            })
                            .fold(0, |bits, s| bits | 1 << s);
                        for (held, r) in rings.iter_mut().enumerate() {
                            let Some(ring) = *r else { continue };
                            if ring.fret == 0 {
                                continue;
                            }
                            let out = ring.fret < p || ring.fret > p + reach.span(p);
                            let held = held as u8;
                            let taken = way.spots.iter().any(|&(s, f, finger, _)| {
                                // The strings strictly between the two.
                                let between = (1u8 << s.max(held)) - (2u8 << s.min(held));
                                let across = open & between != 0;
                                finger == ring.finger
                                    && finger > 0
                                    && s != held
                                    && (f != ring.fret || across)
                            });
                            if out || taken {
                                cost += costs.lift;
                                lifted.push(ring.note);
                                *r = None;
                            }
                        }
                        Some(p)
                    }
                    None => path.pos,
                };
                let mut last = None;
                let mut tech = Tech::Pick;
                if let [(s, fret, finger, _)] = way.spots[..] {
                    let note = &on[onsets[0]];
                    let glides = glide(onsets[0]).is_some();
                    if let Some(l) = path.last {
                        cost += costs.crossing * f32::from(s.abs_diff(l.string));
                        // Legato (FR-067): the same string, the next note fast and close —
                        // never into or out of an 808 glide, which is plucked and travels on
                        // its own.
                        let close = note.start.abs_diff(l.end) <= super::LEGATO_GAP;
                        let quick = note.len <= PPQ.min(fast);
                        let apart = fret.abs_diff(l.fret);
                        if single
                            && !glides
                            && !l.glides
                            && s == l.string
                            && close
                            && quick
                            && path.run < LEGATO_RUN
                            && apart > 0
                        {
                            if !shifted && apart <= 4 {
                                tech = if fret > l.fret {
                                    Tech::Hammer
                                } else {
                                    Tech::Pull
                                };
                                cost += costs.legato;
                            } else if shifted
                                && apart <= 7
                                && fret > 0
                                && l.fret > 0
                                // A slide is for a note the hand has to move to reach.
                                && path.pos.is_some_and(|q| fret < q || fret > q + 3)
                            {
                                tech = Tech::Slide(l.fret);
                                cost += costs.slide;
                            }
                        }
                        // A bassist's octave (two strings and two frets up) or fifth (a string
                        // and two frets up), the hand framing it (TASK-089): the index on the
                        // lower note and the ring or little finger on the upper, in one position
                        // — or the lower an open string, the shape every slap octave starts from.
                        if reach != Reach::Guitar && !shifted && s != l.string {
                            let pitch = |s: u8, f: u8| fretted.tuning[usize::from(s)] + f;
                            let here = (s, fret, finger);
                            let there = (l.string, l.fret, l.finger);
                            let (low, high) = if pitch(s, fret) < pitch(l.string, l.fret) {
                                (here, there)
                            } else {
                                (there, here)
                            };
                            let up = high.0.checked_sub(low.0);
                            let shaped = high.1 == low.1 + 2 && matches!(up, Some(1 | 2));
                            let framed = if low.1 == 0 {
                                high.1 > 0
                            } else {
                                low.2 == 1 && high.2 >= 3
                            };
                            if shaped && framed {
                                cost += costs.shape;
                            }
                        }
                        // A shift on a guide finger: the same finger on the same string either
                        // side of it (a bassist's way of moving position).
                        if shifted
                            && s == l.string
                            && finger > 0
                            && finger == l.finger
                            && fret != l.fret
                            && l.fret > 0
                        {
                            cost -= costs.guide;
                        }
                        // The same finger fretting again elsewhere, fast — but a slide's finger
                        // is meant to travel.
                        let slides = matches!(tech, Tech::Slide(_));
                        if finger > 0
                            && finger == l.finger
                            && fret != l.fret
                            && tick - l.tick < PPQ / 2
                            && !slides
                        {
                            cost += costs.repeat;
                        }
                    }
                    last = Some(Last {
                        string: s,
                        fret,
                        finger,
                        tick,
                        end: note.end(),
                        glides,
                    });
                }
                let mut pos = pos;
                for (&i, &(s, fret, finger, _)) in onsets.iter().zip(&way.spots) {
                    // A glide ends at its target: the finger, the hand and the ringing string
                    // travel there (PRD FR-067).
                    let to = glided(fret, glide(i), fretted.frets);
                    if to != fret {
                        let finger = finger.max(1);
                        pos = Some(reach.index_fret(to, finger));
                        if let Some(l) = last.as_mut().filter(|l| l.string == s) {
                            l.fret = to;
                            l.finger = finger;
                            l.glides = true;
                        }
                    }
                    rings[usize::from(s)] = Some(Ring {
                        fret: to,
                        finger,
                        end: on[i].end(),
                        note: i,
                    });
                }
                let run = if tech == Tech::Pick { 0 } else { path.run + 1 };
                next.push((
                    cost,
                    pi,
                    wi,
                    tech,
                    lifted,
                    Path {
                        cost,
                        pos,
                        ringing: rings,
                        last,
                        run,
                        node: path.node,
                    },
                ));
            }
        }
        // The cheapest first, a tie to the earlier path and way (each pair once, so the order
        // is total); one path a state.
        next.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let mut kept: Vec<Path> = Vec::with_capacity(BEAM);
        let mut seen: HashSet<State> = HashSet::new();
        for (_, _, wi, tech, lifted, mut path) in next {
            let state = (
                path.pos,
                path.last.map(|l| (l.string, l.fret, l.finger)),
                path.run,
                path.ringing.map(|r| r.map(|r| r.fret)),
            );
            if !seen.insert(state) {
                continue;
            }
            arena.push(Node {
                parent: path.node,
                way: wi,
                tech,
                lifted,
            });
            path.node = Some(arena.len() - 1);
            kept.push(path);
            if kept.len() == BEAM {
                break;
            }
        }
        paths = kept;
    }
    let best = &paths[0];
    // The best path's choices, slice by slice, read back from its last.
    let mut chosen: Vec<&Node> = Vec::new();
    let mut node = best.node;
    while let Some(n) = node {
        chosen.push(&arena[n]);
        node = arena[n].parent;
    }
    chosen.reverse();
    let mut placed: Vec<Placed> = Vec::new();
    let mut lifted: Vec<(usize, u32)> = Vec::new();
    let mut taken = chosen.into_iter();
    for (k, (onsets, index)) in plans.iter().enumerate() {
        if onsets.is_empty() {
            continue;
        }
        let found = &catalog[*index];
        let node = taken.next().expect("a way for every slice");
        let (wi, tech) = (node.way, node.tech);
        lifted.extend(node.lifted.iter().map(|&i| (playable[i], sl[k].tick)));
        let way = &found[wi];
        for (&i, &(string, fret, finger, barre_to)) in onsets.iter().zip(&way.spots) {
            placed.push(Placed {
                note: playable[i],
                string,
                fret,
                finger,
                barre_to,
                tech,
            });
        }
        // A unison rides on the note it doubles.
        for &(i, with) in &sl[k].doubles {
            if let Some(p) = placed
                .iter()
                .rev()
                .find(|p| p.note == playable[with])
                .copied()
            {
                placed.push(Placed {
                    note: playable[i],
                    ..p
                });
            }
        }
    }
    unplaced.sort_unstable();
    Found {
        placed,
        unplaced,
        lifted,
        cost: best.cost,
    }
}

/// The `places` `keep` keeps — or all of them, where it keeps none.
fn prefer(places: Vec<(u8, u8)>, keep: impl Fn(&(u8, u8)) -> bool) -> Vec<(u8, u8)> {
    let kept: Vec<(u8, u8)> = places.iter().copied().filter(|q| keep(q)).collect();
    if kept.is_empty() {
        places
    } else {
        kept
    }
}

/// The fret a note at `fret` ends on after its `glide` (semitones), on a neck of `frets`:
/// where it started when it does not glide or its target is off the string.
pub(super) fn glided(fret: u8, glide: Option<i8>, frets: u8) -> u8 {
    glide
        .and_then(|by| u8::try_from(i16::from(fret) + i16::from(by)).ok())
        .filter(|&to| to <= frets)
        .unwrap_or(fret)
}

/// What a path is, for keeping one path a state: the hand's position, the line's last note,
/// the legato run and each string's ringing fret.
type State = (Option<u8>, Option<(u8, u8, u8)>, u8, [Option<u8>; STRINGS]);
