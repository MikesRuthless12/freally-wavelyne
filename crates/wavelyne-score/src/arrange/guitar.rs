//! The guitarist's arranger (PRD FR-057; roadmap TASK-074): the part a guitar plays, written
//! the way a guitarist plays it — "playable by construction" on six strings.
//!
//! - **The Chords:** each chord of the harmonic plan becomes a shape from the table
//!   ([`super::shapes`]) — open chords, CAGED barres, power chords, shells or triads, as the
//!   style's guitarist reaches for them — the one nearest the shape before it on the neck. A
//!   shape sounds only the chord's own tones (⛔ a chord never gains a pitch class), one note
//!   a string, within four frets. Its rhythm is the Chords part's own: a strum at each onset,
//!   or — fingerstyle — a pattern of the bass on the thumb and the top three strings on
//!   *i*, *m* and *a* through the chord's length.
//! - **The Melody or the Counter:** moved by octaves only, phrase by phrase, onto the neck.
//!
//! The planner ([`crate::frets`]) frets the notes this writes; it finds the same shapes again
//! from the notes, so nothing but the notes passes between them. Rule-based and deterministic.

use std::collections::HashMap;

use super::shapes::{Placed, ShapeKind, SHAPES, STANDARD};
use crate::hands::slices;
use crate::hands::PlanNote;
use crate::model::{
    chord_at, Arrangement, ChordMark, FrettedSpec, InstrumentId, PartAssignment, PartKind,
    PlayedNote, Voicing, PPQ,
};

/// What a style asks of its guitarist's left hand: which shapes come first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GuitarStyle {
    /// Open chords, then barres: pop, country, folk and most hip-hop and electronic styles.
    Open,
    /// Power chords, then barres: rock and metal.
    Rock,
    /// Shells, then barres: jazz and lo-fi.
    Jazz,
    /// Triads up the neck, then shells: funk, R&B, soul and the West African and Caribbean
    /// guitar styles.
    Funk,
}

impl GuitarStyle {
    /// The shape kinds, most wanted first.
    pub fn kinds(self) -> [ShapeKind; 5] {
        use ShapeKind::{Barre, Open, Power, Shell, Triad};
        match self {
            Self::Open => [Open, Barre, Triad, Power, Shell],
            Self::Rock => [Power, Barre, Open, Triad, Shell],
            Self::Jazz => [Shell, Barre, Triad, Open, Power],
            Self::Funk => [Triad, Shell, Barre, Open, Power],
        }
    }
}

/// Whether `genre`'s id names any of `words` (its words split at `-` and `_`).
fn genre_has(genre: &str, words: &[&str]) -> bool {
    genre.split(['-', '_']).any(|w| words.contains(&w))
}

/// The guitarist a style asks for, from its genre's id (an artist's or producer's base
/// genre), as [`crate::drums::kit::kit_style`] reads it for the drummer.
pub fn guitar_style(genre: &str) -> GuitarStyle {
    if genre_has(genre, &["rock", "metal", "punk", "grunge"]) {
        GuitarStyle::Rock
    } else if genre_has(genre, &["jazz", "lofi", "bossa", "swing"]) {
        GuitarStyle::Jazz
    } else if genre_has(
        genre,
        &[
            "funk",
            "disco",
            "soul",
            "rnb",
            "afrobeats",
            "afroswing",
            "amapiano",
            "dancehall",
            "reggaeton",
            "dembow",
            "highlife",
        ],
    ) {
        GuitarStyle::Funk
    } else {
        GuitarStyle::Open
    }
}

/// The guitarist `instrument` asks for in `genre`: a rock guitar's power chords whatever the
/// style (owner instruction 126: through an amp a full chord turns to mud), else the style's own.
pub fn style_for(instrument: InstrumentId, genre: &str) -> GuitarStyle {
    if instrument.amped() {
        GuitarStyle::Rock
    } else {
        guitar_style(genre)
    }
}

/// How the picking hand plays the Chords (PRD FR-059).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Picking {
    /// A pick or the hand strums every string of the shape.
    Strum,
    /// Thumb and fingers: the bass on *p*, the top strings on *i*, *m* and *a*.
    Fingers,
    /// The pick's single strokes (a single line).
    Pick,
    /// The picking hand's edge on the bridge (the muted guitar).
    PalmMute,
    /// A bass's index and middle taking turns, rest strokes and rakes (the Pluck Bass).
    FingerBass,
    /// A bass's thumb slapping the low strings, the fingers popping the top two (the Slap
    /// Bass).
    Slap,
    /// The upright's pizzicato: the side of the index pulling each string across.
    Pizzicato,
}

/// How `instrument` plays `part` in `genre`, by its own way of playing (`FrettedSpec`): a
/// guitar played with the fingers always so (the classical), a palm-muted one palm-muted, one
/// that can be fingerpicked with the fingers in the jazz and soul styles (the steel-string);
/// strummed chords and picked lines otherwise.
pub fn picking(instrument: InstrumentId, part: PartKind, genre: &str) -> Picking {
    let Some(fretted) = instrument.spec().fretted else {
        return Picking::Strum;
    };
    let can = |technique: &str| fretted.techniques.iter().any(|t| t == technique);
    match fretted.default_technique.as_str() {
        "fingerstyle" => Picking::Fingers,
        "palmMute" => Picking::PalmMute,
        "fingerBass" => Picking::FingerBass,
        "slap" => Picking::Slap,
        "pizzicato" => Picking::Pizzicato,
        _ if part != PartKind::Chords => Picking::Pick,
        // The high-gain guitar chugs its power chords, palm-muted (owner instruction 126).
        _ if instrument == InstrumentId::DistortionGuitar => Picking::PalmMute,
        _ if can("fingerstyle") && genre_has(genre, &["jazz", "lofi", "soul", "rnb", "bossa"]) => {
            Picking::Fingers
        }
        _ => Picking::Strum,
    }
}

/// The genre an arrangement's style names, or none (a classic, an import).
pub fn genre_of(arrangement: &Arrangement) -> &str {
    match &arrangement.origin {
        crate::model::Origin::Generated { style_id, base, .. } => {
            base.as_deref().unwrap_or(style_id)
        }
        _ => "",
    }
}

/// `arrangement` as the guitar `assignment` puts on stage plays it: the part it plays
/// written for the guitar (unless it is in `keep`, the producer's own edits), every note
/// numbered again. A keyboard on stage, or Raw voicing, leaves it as it is.
pub fn stage(
    arrangement: &mut Arrangement,
    chords: &[ChordMark],
    assignment: &PartAssignment,
    keep: &[PartKind],
) {
    let Some(fretted) = assignment.spec().fretted else {
        return;
    };
    if arrangement.voicing == Voicing::Raw {
        return;
    }
    let genre = genre_of(arrangement).to_owned();
    let style = style_for(assignment.instrument, &genre);
    for part in &mut arrangement.parts {
        if !assignment.plays(part.kind) || keep.contains(&part.kind) {
            continue;
        }
        part.notes = match part.kind {
            PartKind::Chords => {
                let picking = picking(assignment.instrument, part.kind, &genre);
                let own;
                let chords = if chords.is_empty() {
                    own = crate::song::chords_of(&part.notes);
                    &own
                } else {
                    chords
                };
                chord_part(&part.notes, chords, &fretted, style, picking)
            }
            _ => line(&part.notes, &fretted),
        };
    }
    crate::parts::number(arrangement);
}

/// Where a line is played: up to the top fret of the second string, so two notes at once
/// always have two strings (above it only the top string plays).
pub fn line_range(fretted: &FrettedSpec) -> (u8, u8) {
    let n = fretted.tuning.len();
    (
        fretted.tuning[0],
        fretted.tuning[n.saturating_sub(2)] + fretted.frets,
    )
}

/// A single line on the neck: moved by octaves only, a phrase at a time, never a note lost.
pub fn line(notes: &[PlayedNote], fretted: &FrettedSpec) -> Vec<PlayedNote> {
    let mut out = notes.to_vec();
    out.sort_by_key(|n| (n.start_tick, n.pitch));
    super::fold_phrases(&mut out, line_range(fretted), None);
    out.sort_by_key(|n| (n.start_tick, n.pitch));
    out
}

/// Where a chord no shape plays is voiced: C3–E5, a string for each note.
const CHORD_ZONE: (u8, u8) = (48, 76);

/// What the chord at a strum is: its root and its tones (pitch classes).
fn chord_tones(chords: &[ChordMark], tick: u32, struck: &[&PlayedNote]) -> (u8, Vec<u8>) {
    if let Some(c) = chord_at(chords, tick) {
        if !c.tones.is_empty() {
            return (c.root % 12, c.tones.iter().map(|t| t % 12).collect());
        }
    }
    let mut tones: Vec<u8> = struck.iter().map(|n| n.pitch % 12).collect();
    tones.dedup();
    (tones.first().copied().unwrap_or(0), tones)
}

/// The cost of playing `p` for the chord `(root, tones)` after the shape at `previous` (its
/// position): how far the hand moves, the tones it leaves out, and how far down the style's
/// list its kind is. `None` when it sounds a tone the chord does not have.
fn price(
    p: &Placed,
    root: u8,
    tones: &[u8],
    style: GuitarStyle,
    previous: Option<u8>,
) -> Option<f32> {
    let sounded: Vec<u8> = p.pitches(&STANDARD).iter().map(|&(_, q)| q % 12).collect();
    if sounded.iter().any(|pc| !tones.contains(pc)) {
        return None;
    }
    let interval = |pc: u8| (pc + 12 - root) % 12;
    let has = |want: &[u8]| sounded.iter().any(|&pc| want.contains(&interval(pc)));
    let in_chord = |want: &[u8]| tones.iter().any(|&pc| want.contains(&interval(pc)));
    let mut cost = 0.0;
    // The third makes the chord, unless it has none (a sus or power chord) or the style
    // plays power chords for its triads.
    if in_chord(&[3, 4]) && !has(&[3, 4]) && style != GuitarStyle::Rock {
        cost += 10.0;
    }
    if in_chord(&[10, 11]) && !has(&[10, 11]) {
        cost += 4.0;
    }
    if in_chord(&[7]) && !has(&[6, 7, 8]) {
        cost += 1.0;
    }
    // Extensions left out cost a little each.
    cost += 0.5
        * tones
            .iter()
            .filter(|&&pc| ![0, 3, 4, 7, 10, 11].contains(&interval(pc)) && !sounded.contains(&pc))
            .count() as f32;
    // The bass on the root, else an inversion.
    let shape_root = (STANDARD[p.shape.root_string as usize]
        + p.frets[p.shape.root_string as usize].unwrap_or(0))
        % 12;
    if shape_root != root {
        cost += 6.0;
    }
    let rank = style
        .kinds()
        .iter()
        .position(|&k| k == p.shape.kind)
        .unwrap_or(5);
    cost += 3.0 * rank as f32;
    cost += 0.3 * f32::from(p.span());
    cost += match previous {
        Some(at) => 0.5 * f32::from(at.abs_diff(p.position)),
        // The first chord sits low on the neck.
        None => 0.2 * f32::from(p.position),
    };
    Some(cost)
}

/// The shape a guitarist plays `(root, tones)` with after `previous`: the cheapest by
/// [`price`], the table's order breaking a tie; the shape's own root first, then the chord's
/// other tones as its bass. `None` when no shape sounds only the chord's tones.
pub fn shape_for(
    root: u8,
    tones: &[u8],
    fretted: &FrettedSpec,
    style: GuitarStyle,
    previous: Option<u8>,
) -> Option<Placed> {
    let mut best: Option<(f32, Placed)> = None;
    let mut roots = vec![root];
    roots.extend(tones.iter().copied().filter(|&t| t != root));
    for r in roots {
        for shape in SHAPES {
            if !style.kinds().contains(&shape.kind) {
                continue;
            }
            let Some(p) = shape.place(r, fretted.frets) else {
                continue;
            };
            let Some(cost) = price(&p, root, tones, style, previous) else {
                continue;
            };
            if best.as_ref().is_none_or(|(b, _)| cost < *b) {
                best = Some((cost, p));
            }
        }
    }
    best.map(|(_, p)| p)
}

/// The Chords part as the guitar plays it: a shape at each onset of `source` (the part as
/// written), strummed or picked through its length.
pub fn chord_part(
    source: &[PlayedNote],
    chords: &[ChordMark],
    fretted: &FrettedSpec,
    style: GuitarStyle,
    picking: Picking,
) -> Vec<PlayedNote> {
    let mut sorted = source.to_vec();
    sorted.sort_by_key(|n| (n.start_tick, n.pitch));
    let plan: Vec<PlanNote> = sorted
        .iter()
        .map(|n| PlanNote {
            id: n.id,
            part: PartKind::Chords,
            start: n.start_tick,
            len: n.len_ticks.max(1),
            pitch: n.pitch,
            vel: n.vel,
        })
        .collect();
    let groups = slices(&plan);
    let tuning: [u8; 6] = fretted.tuning.clone().try_into().unwrap_or(STANDARD);
    let mut out: Vec<PlayedNote> = Vec::new();
    let mut previous: Option<u8> = None;
    // Each chord's shape found once from each position (a song strums its chords again and
    // again).
    let mut solved: HashMap<(u8, Vec<u8>, Option<u8>), Option<Placed>> = HashMap::new();
    for (g, slice) in groups.iter().enumerate() {
        let struck: Vec<&PlayedNote> = slice.onsets.iter().map(|&i| &sorted[i]).collect();
        let at = slice.tick;
        let longest = struck.iter().map(|n| n.len_ticks).max().unwrap_or(1);
        let next = groups.get(g + 1).map_or(u32::MAX, |s| s.tick);
        let len = longest.min(next.saturating_sub(at)).max(1);
        let vel = struck.iter().map(|n| n.vel).max().unwrap_or(90);
        let (root, tones) = chord_tones(chords, at, &struck);
        let shape = solved
            .entry((root, tones, previous))
            .or_insert_with_key(|(root, tones, previous)| {
                shape_for(*root, tones, fretted, style, *previous)
            })
            .clone();
        let Some(shape) = shape else {
            // No shape sounds only these tones (a cluster, a two-note chord read from a part):
            // its own notes, each moved by octaves into the chord zone, where each has a
            // string of its own.
            let mut pitches: Vec<u8> = struck
                .iter()
                .map(|n| super::octave_near(n.pitch, i32::from(CHORD_ZONE.0), CHORD_ZONE))
                .collect();
            pitches.sort_unstable();
            pitches.dedup();
            pitches.truncate(fretted.tuning.len());
            out.extend(
                pitches
                    .into_iter()
                    .map(|p| PlayedNote::new(0, at, len, p, vel)),
            );
            continue;
        };
        previous = Some(shape.position);
        let strings: Vec<(u8, u8)> = shape.pitches(&tuning);
        match picking {
            Picking::Fingers => out.extend(fingerpicked(&strings, at, len, vel)),
            _ => out.extend(
                strings
                    .iter()
                    .map(|&(_, pitch)| PlayedNote::new(0, at, len, pitch, vel)),
            ),
        }
    }
    out.sort_by_key(|n| (n.start_tick, n.pitch));
    out
}

/// One chord fingerpicked over `[at, at + len)` (PRD FR-059): the thumb on the bass string on
/// the beat and its neighbour between, the fingers *i*, *m* and *a* on the top three strings
/// in the eighths between — a note on a string ringing until that string is played again. A
/// chord shorter than an eighth is pinched: the bass and the top together.
fn fingerpicked(strings: &[(u8, u8)], at: u32, len: u32, vel: u8) -> Vec<PlayedNote> {
    let eighth = PPQ / 2;
    let bass = strings[0];
    let top: Vec<(u8, u8)> = strings.iter().rev().take(3).rev().copied().collect();
    if len < eighth || strings.len() < 4 {
        let mut pinch = vec![bass];
        pinch.extend(top.last().copied().filter(|&t| t != bass));
        return pinch
            .into_iter()
            .map(|(_, p)| PlayedNote::new(0, at, len, p, vel))
            .collect();
    }
    // The thumb's other string: the next one up below the fingers', if the shape has one.
    let alternate = strings
        .iter()
        .copied()
        .find(|s| s.0 > bass.0 && !top.contains(s))
        .unwrap_or(bass);
    // p i m a p' a m i, an eighth each: i, m, a the lowest, middle and highest of the top three.
    let (i, m, a) = (top[0], top[1], top[2]);
    let pattern = [bass, i, m, a, alternate, a, m, i];
    let mut plucks: Vec<(u32, (u8, u8))> = Vec::new();
    let mut k = 0usize;
    while (k as u32) * eighth < len {
        plucks.push((at + k as u32 * eighth, pattern[k % pattern.len()]));
        k += 1;
    }
    let end = at + len;
    plucks
        .iter()
        .enumerate()
        .map(|(n, &(t, (string, pitch)))| {
            // Rings to the chord's end, or until its string is plucked again.
            let until = plucks[n + 1..]
                .iter()
                .find(|(_, s)| s.0 == string)
                .map_or(end, |&(u, _)| u);
            let accent = if (t - at).is_multiple_of(PPQ) {
                vel
            } else {
                vel.saturating_sub(12).max(1)
            };
            PlayedNote::new(0, t, (until - t).max(1), pitch, accent)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::InstrumentId;

    fn guitar() -> FrettedSpec {
        InstrumentId::Guitar.spec().fretted.unwrap()
    }

    fn mark(root: u8, tones: &[u8], start: u32, len: u32) -> ChordMark {
        ChordMark {
            roman: String::new(),
            root,
            tones: tones.to_vec(),
            start_tick: start,
            len_ticks: len,
        }
    }

    #[test]
    fn a_style_chooses_its_guitarist() {
        assert_eq!(guitar_style("rock"), GuitarStyle::Rock);
        assert_eq!(guitar_style("prog-rock"), GuitarStyle::Rock);
        assert_eq!(guitar_style("metal"), GuitarStyle::Rock);
        assert_eq!(guitar_style("jazz"), GuitarStyle::Jazz);
        assert_eq!(guitar_style("lofi-hiphop"), GuitarStyle::Jazz);
        assert_eq!(guitar_style("neo-soul"), GuitarStyle::Funk);
        assert_eq!(guitar_style("afrobeats"), GuitarStyle::Funk);
        assert_eq!(guitar_style("country-pop"), GuitarStyle::Open);
        assert_eq!(guitar_style("trap"), GuitarStyle::Open);
        assert_eq!(
            picking(InstrumentId::NylonGuitar, PartKind::Chords, "trap"),
            Picking::Fingers
        );
        assert_eq!(
            picking(InstrumentId::MutedGuitar, PartKind::Chords, "rock"),
            Picking::PalmMute
        );
        assert_eq!(
            picking(InstrumentId::ElectricGuitar, PartKind::Melody, "rock"),
            Picking::Pick
        );
        assert_eq!(
            picking(InstrumentId::Guitar, PartKind::Chords, "jazz"),
            Picking::Fingers
        );
        assert_eq!(
            picking(InstrumentId::Guitar, PartKind::Chords, "pop-2020s"),
            Picking::Strum
        );
    }

    /// Owner instruction 126: the rock guitars play power chords whatever the style, the
    /// high-gain one chugging them palm-muted, the crunch one strumming; a line is picked.
    #[test]
    fn the_rock_guitars_play_power_chords_the_distortion_chugging_them() {
        for id in [
            InstrumentId::OverdrivenGuitar,
            InstrumentId::DistortionGuitar,
        ] {
            assert_eq!(style_for(id, "country-pop"), GuitarStyle::Rock);
            assert_eq!(picking(id, PartKind::Melody, "trap"), Picking::Pick);
        }
        assert_eq!(
            style_for(InstrumentId::ElectricGuitar, "country-pop"),
            GuitarStyle::Open
        );
        assert_eq!(
            picking(
                InstrumentId::DistortionGuitar,
                PartKind::Chords,
                "pop-2020s"
            ),
            Picking::PalmMute
        );
        assert_eq!(
            picking(
                InstrumentId::OverdrivenGuitar,
                PartKind::Chords,
                "pop-2020s"
            ),
            Picking::Strum
        );
    }

    /// An open-chord player's I–vi–IV–V in C: the open C, Am and G chords — and F as the
    /// small F or the barre, never a chord tone it has not got.
    #[test]
    fn a_pop_progression_is_played_in_open_chords() {
        let fretted = guitar();
        let c = shape_for(0, &[0, 4, 7], &fretted, GuitarStyle::Open, None).unwrap();
        assert_eq!(c.frets, [None, Some(3), Some(2), Some(0), Some(1), Some(0)]);
        let am = shape_for(9, &[9, 0, 4], &fretted, GuitarStyle::Open, Some(c.position)).unwrap();
        assert_eq!(
            am.frets,
            [None, Some(0), Some(2), Some(2), Some(1), Some(0)]
        );
        let g = shape_for(
            7,
            &[7, 11, 2],
            &fretted,
            GuitarStyle::Open,
            Some(am.position),
        )
        .unwrap();
        assert_eq!(
            g.frets,
            [Some(3), Some(2), Some(0), Some(0), Some(0), Some(3)]
        );
        let f = shape_for(5, &[5, 9, 0], &fretted, GuitarStyle::Open, Some(g.position)).unwrap();
        assert_eq!(f.position, 1);
    }

    #[test]
    fn rock_plays_power_chords_and_jazz_shells() {
        let fretted = guitar();
        let a = shape_for(9, &[9, 1, 4], &fretted, GuitarStyle::Rock, None).unwrap();
        assert_eq!(a.shape.kind, ShapeKind::Power);
        let g7 = shape_for(7, &[7, 11, 2, 5], &fretted, GuitarStyle::Jazz, None).unwrap();
        assert_eq!(g7.shape.kind, ShapeKind::Shell);
    }

    /// ⛔ A strummed chord sounds only its chord's tones, one note a string; every onset of
    /// the part is a strum; a fingerpicked chord fills its length an eighth at a time.
    #[test]
    fn the_chords_part_is_strummed_or_picked_on_its_own_onsets() {
        let fretted = guitar();
        let bar = PPQ * 4;
        let source = vec![
            PlayedNote::new(0, 0, bar, 60, 90),
            PlayedNote::new(1, 0, bar, 64, 90),
            PlayedNote::new(2, 0, bar, 67, 90),
            PlayedNote::new(3, bar, bar, 57, 90),
            PlayedNote::new(4, bar, bar, 60, 90),
            PlayedNote::new(5, bar, bar, 64, 90),
        ];
        let chords = [mark(0, &[0, 4, 7], 0, bar), mark(9, &[9, 0, 4], bar, bar)];
        let strum = chord_part(
            &source,
            &chords,
            &fretted,
            GuitarStyle::Open,
            Picking::Strum,
        );
        let at: Vec<u32> = strum.iter().map(|n| n.start_tick).collect();
        assert!(at.iter().all(|&t| t == 0 || t == bar));
        assert_eq!(
            strum.iter().filter(|n| n.start_tick == 0).count(),
            5,
            "open C: five strings"
        );
        for n in &strum {
            let tones = if n.start_tick == 0 {
                [0, 4, 7]
            } else {
                [9, 0, 4]
            };
            assert!(tones.contains(&(n.pitch % 12)), "{n:?}");
        }
        let picked = chord_part(
            &source,
            &chords,
            &fretted,
            GuitarStyle::Open,
            Picking::Fingers,
        );
        assert_eq!(picked.len(), 16, "eight eighths a bar");
        assert!(picked.windows(2).all(|w| w[0].start_tick < w[1].start_tick));
        assert_eq!(picked[0].pitch, 48, "the thumb on C");
    }

    #[test]
    fn a_line_moves_by_octaves_onto_the_neck_and_keeps_every_note() {
        let fretted = guitar();
        let notes: Vec<PlayedNote> = [96u8, 98, 100, 101]
            .iter()
            .enumerate()
            .map(|(i, &p)| PlayedNote::new(i as u32, i as u32 * 480, 480, p, 90))
            .collect();
        let out = line(&notes, &fretted);
        assert_eq!(out.len(), 4);
        let (lo, hi) = line_range(&fretted);
        for (a, b) in notes.iter().zip(&out) {
            assert_eq!(a.pitch % 12, b.pitch % 12);
            assert!((lo..=hi).contains(&b.pitch));
            assert_eq!(a.start_tick, b.start_tick);
        }
        assert_eq!(
            line(&out, &fretted),
            out,
            "a line on the neck stays where it is"
        );
    }
}
