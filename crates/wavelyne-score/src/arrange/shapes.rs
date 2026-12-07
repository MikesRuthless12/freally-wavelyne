//! The guitar's chord shapes (PRD FR-057; roadmap TASK-074): the open chords, the CAGED barre
//! shapes, power chords, the jazz guitarist's shells and the funk player's triads on the top
//! three strings — the shapes a guitar teacher teaches, each with the fingers that fret it.
//!
//! ⛔ **Our own table**, written from the standard chord charts by us — never copied from a
//! product. Every shape is held by a test to its chord: each string it sounds is one of the
//! chord's tones, its root is on its root string, and one finger frets one place unless it
//! lies across a barre.
//!
//! A shape is **open** (fixed: its frets are where they are, its root a pitch class) or
//! **movable** (its frets relative to its root's fret on its root string, slid to any key).

use crate::listen::chords::Quality;

/// The family a shape belongs to, as a style chooses among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShapeKind {
    /// First-position chords with open strings: a folk or pop guitarist's.
    Open,
    /// The E-, A- and C-shape barres (CAGED), slid up the neck.
    Barre,
    /// The root and its fifth (and octave), for rock and metal.
    Power,
    /// Root, third and seventh on three strings: the jazz guitarist's comping.
    Shell,
    /// Three notes on the top three strings, up the neck: funk and R&B.
    Triad,
}

/// One shape: where each string is fretted, low E to high E, and with which finger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub kind: ShapeKind,
    pub quality: Quality,
    /// An open shape's root (a pitch class, 0 = C); `None` for a movable one.
    pub open_root: Option<u8>,
    /// The string its root is on (0 = the low E).
    pub root_string: u8,
    /// Each string's fret, low → high, `None` not played; a movable shape's relative to its
    /// root's fret.
    pub frets: [Option<i8>; 6],
    /// Each string's fretting finger, 1 index … 4 little; 0 open or not played.
    pub fingers: [u8; 6],
    /// The index finger laid across strings `from..=to` at the shape's lowest fret.
    pub barre: Option<(u8, u8)>,
}

/// Standard tuning, low → high: E2 A2 D3 G3 B3 E4.
pub const STANDARD: [u8; 6] = [40, 45, 50, 55, 59, 64];

const X: Option<i8> = None;

const fn open(
    quality: Quality,
    root: u8,
    root_string: u8,
    frets: [Option<i8>; 6],
    fingers: [u8; 6],
    barre: Option<(u8, u8)>,
) -> Shape {
    Shape {
        kind: ShapeKind::Open,
        quality,
        open_root: Some(root),
        root_string,
        frets,
        fingers,
        barre,
    }
}

const fn movable(
    kind: ShapeKind,
    quality: Quality,
    root_string: u8,
    frets: [Option<i8>; 6],
    fingers: [u8; 6],
    barre: Option<(u8, u8)>,
) -> Shape {
    Shape {
        kind,
        quality,
        open_root: None,
        root_string,
        frets,
        fingers,
        barre,
    }
}

const fn f(n: i8) -> Option<i8> {
    Some(n)
}

use Quality::{
    Augmented, Diminished, Major, MajorSeventh, Minor, MinorSeventh, Power, Seventh, Sus2, Sus4,
};
use ShapeKind::{Barre, Shell, Triad};

/// Every shape, the open chords first.
pub const SHAPES: &[Shape] = &[
    // ── Open chords (first position) ──
    open(
        Major,
        0,
        1,
        [X, f(3), f(2), f(0), f(1), f(0)],
        [0, 3, 2, 0, 1, 0],
        None,
    ), // C
    open(
        Major,
        9,
        1,
        [X, f(0), f(2), f(2), f(2), f(0)],
        [0, 0, 1, 2, 3, 0],
        None,
    ), // A
    open(
        Major,
        7,
        0,
        [f(3), f(2), f(0), f(0), f(0), f(3)],
        [2, 1, 0, 0, 0, 3],
        None,
    ), // G
    open(
        Major,
        4,
        0,
        [f(0), f(2), f(2), f(1), f(0), f(0)],
        [0, 2, 3, 1, 0, 0],
        None,
    ), // E
    open(
        Major,
        2,
        2,
        [X, X, f(0), f(2), f(3), f(2)],
        [0, 0, 0, 1, 3, 2],
        None,
    ), // D
    open(
        Major,
        5,
        2,
        [X, X, f(3), f(2), f(1), f(1)],
        [0, 0, 3, 2, 1, 1],
        Some((4, 5)),
    ), // F (small)
    open(
        Minor,
        9,
        1,
        [X, f(0), f(2), f(2), f(1), f(0)],
        [0, 0, 2, 3, 1, 0],
        None,
    ), // Am
    open(
        Minor,
        4,
        0,
        [f(0), f(2), f(2), f(0), f(0), f(0)],
        [0, 2, 3, 0, 0, 0],
        None,
    ), // Em
    open(
        Minor,
        2,
        2,
        [X, X, f(0), f(2), f(3), f(1)],
        [0, 0, 0, 2, 3, 1],
        None,
    ), // Dm
    open(
        Seventh,
        9,
        1,
        [X, f(0), f(2), f(0), f(2), f(0)],
        [0, 0, 2, 0, 3, 0],
        None,
    ), // A7
    open(
        Seventh,
        4,
        0,
        [f(0), f(2), f(0), f(1), f(0), f(0)],
        [0, 2, 0, 1, 0, 0],
        None,
    ), // E7
    open(
        Seventh,
        2,
        2,
        [X, X, f(0), f(2), f(1), f(2)],
        [0, 0, 0, 2, 1, 3],
        None,
    ), // D7
    open(
        Seventh,
        7,
        0,
        [f(3), f(2), f(0), f(0), f(0), f(1)],
        [3, 2, 0, 0, 0, 1],
        None,
    ), // G7
    open(
        Seventh,
        0,
        1,
        [X, f(3), f(2), f(3), f(1), f(0)],
        [0, 3, 2, 4, 1, 0],
        None,
    ), // C7
    open(
        Seventh,
        11,
        1,
        [X, f(2), f(1), f(2), f(0), f(2)],
        [0, 2, 1, 3, 0, 4],
        None,
    ), // B7
    open(
        MinorSeventh,
        9,
        1,
        [X, f(0), f(2), f(0), f(1), f(0)],
        [0, 0, 2, 0, 1, 0],
        None,
    ), // Am7
    open(
        MinorSeventh,
        4,
        0,
        [f(0), f(2), f(0), f(0), f(0), f(0)],
        [0, 2, 0, 0, 0, 0],
        None,
    ), // Em7
    open(
        MinorSeventh,
        2,
        2,
        [X, X, f(0), f(2), f(1), f(1)],
        [0, 0, 0, 2, 1, 1],
        Some((4, 5)),
    ), // Dm7
    open(
        MajorSeventh,
        0,
        1,
        [X, f(3), f(2), f(0), f(0), f(0)],
        [0, 3, 2, 0, 0, 0],
        None,
    ), // Cmaj7
    open(
        MajorSeventh,
        5,
        2,
        [X, X, f(3), f(2), f(1), f(0)],
        [0, 0, 3, 2, 1, 0],
        None,
    ), // Fmaj7
    open(
        MajorSeventh,
        9,
        1,
        [X, f(0), f(2), f(1), f(2), f(0)],
        [0, 0, 2, 1, 3, 0],
        None,
    ), // Amaj7
    open(
        MajorSeventh,
        2,
        2,
        [X, X, f(0), f(2), f(2), f(2)],
        [0, 0, 0, 1, 1, 1],
        Some((3, 5)),
    ), // Dmaj7
    open(
        MajorSeventh,
        7,
        0,
        [f(3), f(2), f(0), f(0), f(0), f(2)],
        [3, 2, 0, 0, 0, 1],
        None,
    ), // Gmaj7
    open(
        MajorSeventh,
        4,
        0,
        [f(0), f(2), f(1), f(1), f(0), f(0)],
        [0, 3, 1, 2, 0, 0],
        None,
    ), // Emaj7
    open(
        Sus2,
        9,
        1,
        [X, f(0), f(2), f(2), f(0), f(0)],
        [0, 0, 1, 2, 0, 0],
        None,
    ), // Asus2
    open(
        Sus4,
        9,
        1,
        [X, f(0), f(2), f(2), f(3), f(0)],
        [0, 0, 1, 2, 3, 0],
        None,
    ), // Asus4
    open(
        Sus2,
        2,
        2,
        [X, X, f(0), f(2), f(3), f(0)],
        [0, 0, 0, 1, 3, 0],
        None,
    ), // Dsus2
    open(
        Sus4,
        2,
        2,
        [X, X, f(0), f(2), f(3), f(3)],
        [0, 0, 0, 1, 3, 4],
        None,
    ), // Dsus4
    open(
        Sus4,
        4,
        0,
        [f(0), f(2), f(2), f(2), f(0), f(0)],
        [0, 2, 3, 4, 0, 0],
        None,
    ), // Esus4
    open(
        Power,
        4,
        0,
        [f(0), f(2), f(2), X, X, X],
        [0, 1, 2, 0, 0, 0],
        None,
    ), // E5
    open(
        Power,
        9,
        1,
        [X, f(0), f(2), f(2), X, X],
        [0, 0, 1, 2, 0, 0],
        None,
    ), // A5
    open(
        Power,
        2,
        2,
        [X, X, f(0), f(2), f(3), X],
        [0, 0, 0, 1, 3, 0],
        None,
    ), // D5
    // ── Barre shapes (CAGED: the E shape on the low E, the A shape on the A string) ──
    movable(
        Barre,
        Major,
        0,
        [f(0), f(2), f(2), f(1), f(0), f(0)],
        [1, 3, 4, 2, 1, 1],
        Some((0, 5)),
    ),
    movable(
        Barre,
        Minor,
        0,
        [f(0), f(2), f(2), f(0), f(0), f(0)],
        [1, 3, 4, 1, 1, 1],
        Some((0, 5)),
    ),
    movable(
        Barre,
        Seventh,
        0,
        [f(0), f(2), f(0), f(1), f(0), f(0)],
        [1, 3, 1, 2, 1, 1],
        Some((0, 5)),
    ),
    movable(
        Barre,
        MinorSeventh,
        0,
        [f(0), f(2), f(0), f(0), f(0), f(0)],
        [1, 3, 1, 1, 1, 1],
        Some((0, 5)),
    ),
    movable(
        Barre,
        MajorSeventh,
        0,
        [f(0), X, f(1), f(1), f(0), X],
        [1, 0, 3, 4, 2, 0],
        None,
    ),
    movable(
        Barre,
        Sus4,
        0,
        [f(0), f(2), f(2), f(2), f(0), f(0)],
        [1, 2, 3, 4, 1, 1],
        Some((0, 5)),
    ),
    movable(
        Barre,
        Major,
        1,
        [X, f(0), f(2), f(2), f(2), f(0)],
        [0, 1, 3, 3, 3, 1],
        Some((1, 5)),
    ),
    movable(
        Barre,
        Minor,
        1,
        [X, f(0), f(2), f(2), f(1), f(0)],
        [0, 1, 3, 4, 2, 1],
        Some((1, 5)),
    ),
    movable(
        Barre,
        Seventh,
        1,
        [X, f(0), f(2), f(0), f(2), f(0)],
        [0, 1, 3, 1, 4, 1],
        Some((1, 5)),
    ),
    movable(
        Barre,
        MinorSeventh,
        1,
        [X, f(0), f(2), f(0), f(1), f(0)],
        [0, 1, 3, 1, 2, 1],
        Some((1, 5)),
    ),
    movable(
        Barre,
        MajorSeventh,
        1,
        [X, f(0), f(2), f(1), f(2), f(0)],
        [0, 1, 3, 2, 4, 1],
        Some((1, 5)),
    ),
    movable(
        Barre,
        Sus2,
        1,
        [X, f(0), f(2), f(2), f(0), f(0)],
        [0, 1, 3, 4, 1, 1],
        Some((1, 5)),
    ),
    movable(
        Barre,
        Sus4,
        1,
        [X, f(0), f(2), f(2), f(3), f(0)],
        [0, 1, 2, 3, 4, 1],
        Some((1, 5)),
    ),
    movable(
        Barre,
        Diminished,
        1,
        [X, f(0), f(1), f(2), f(1), X],
        [0, 1, 2, 4, 3, 0],
        None,
    ),
    movable(
        Barre,
        Augmented,
        1,
        [X, f(0), f(-1), f(-2), f(-2), X],
        [0, 4, 3, 1, 1, 0],
        Some((3, 4)),
    ),
    // ── Power chords: root, fifth and octave ──
    movable(
        ShapeKind::Power,
        Power,
        0,
        [f(0), f(2), f(2), X, X, X],
        [1, 3, 4, 0, 0, 0],
        None,
    ),
    movable(
        ShapeKind::Power,
        Power,
        1,
        [X, f(0), f(2), f(2), X, X],
        [0, 1, 3, 4, 0, 0],
        None,
    ),
    // ── Shells: root, third and seventh ──
    movable(
        Shell,
        MajorSeventh,
        0,
        [f(0), X, f(1), f(1), X, X],
        [1, 0, 3, 4, 0, 0],
        None,
    ),
    movable(
        Shell,
        Seventh,
        0,
        [f(0), X, f(0), f(1), X, X],
        [2, 0, 3, 4, 0, 0],
        None,
    ),
    movable(
        Shell,
        MinorSeventh,
        0,
        [f(0), X, f(0), f(0), X, X],
        [2, 0, 3, 4, 0, 0],
        None,
    ),
    movable(
        Shell,
        MajorSeventh,
        1,
        [X, f(0), X, f(1), f(2), X],
        [0, 1, 0, 2, 4, 0],
        None,
    ),
    movable(
        Shell,
        Seventh,
        1,
        [X, f(0), X, f(0), f(2), X],
        [0, 1, 0, 2, 4, 0],
        None,
    ),
    movable(
        Shell,
        MinorSeventh,
        1,
        [X, f(0), X, f(0), f(1), X],
        [0, 2, 0, 3, 4, 0],
        None,
    ),
    // ── Triads on the top three strings ──
    movable(
        Triad,
        Major,
        3,
        [X, X, X, f(0), f(0), f(-2)],
        [0, 0, 0, 2, 3, 1],
        None,
    ),
    movable(
        Triad,
        Major,
        5,
        [X, X, X, f(1), f(0), f(0)],
        [0, 0, 0, 2, 1, 1],
        Some((4, 5)),
    ),
    movable(
        Triad,
        Major,
        4,
        [X, X, X, f(-1), f(0), f(-1)],
        [0, 0, 0, 1, 2, 1],
        Some((3, 5)),
    ),
    movable(
        Triad,
        Minor,
        3,
        [X, X, X, f(0), f(-1), f(-2)],
        [0, 0, 0, 3, 2, 1],
        None,
    ),
    movable(
        Triad,
        Minor,
        5,
        [X, X, X, f(0), f(0), f(0)],
        [0, 0, 0, 1, 1, 1],
        Some((3, 5)),
    ),
    movable(
        Triad,
        Minor,
        4,
        [X, X, X, f(-1), f(0), f(-2)],
        [0, 0, 0, 2, 3, 1],
        None,
    ),
];

/// A shape placed on the neck: each string's absolute fret (`None` not played), its fingers
/// and barre, and the pitches it sounds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub shape: &'static Shape,
    pub frets: [Option<u8>; 6],
    /// The fret the index finger sits at: the lowest fretted fret (0 for an open shape
    /// with nothing fretted).
    pub position: u8,
}

impl Placed {
    /// The pitch each sounding string plays, low → high, on `tuning`.
    pub fn pitches(&self, tuning: &[u8; 6]) -> Vec<(u8, u8)> {
        self.frets
            .iter()
            .enumerate()
            .filter_map(|(s, fret)| fret.map(|fret| (s as u8, tuning[s] + fret)))
            .collect()
    }

    /// The fretted span, lowest to highest fret (open strings not counted).
    pub fn span(&self) -> u8 {
        let fretted = self.frets.iter().flatten().filter(|&&f| f > 0);
        let (lo, hi) = fretted.fold((u8::MAX, 0), |(lo, hi), &f| (lo.min(f), hi.max(f)));
        hi.saturating_sub(lo.min(hi))
    }
}

impl Shape {
    /// The shape placed for `root` (a pitch class) on a neck of `frets` frets in standard
    /// tuning: an open shape only in its own key; a movable shape at the fret that puts
    /// `root` on its root string — the lowest such fret from 1 that keeps every string on
    /// the neck, or none.
    pub fn place(&'static self, root: u8, frets: u8) -> Option<Placed> {
        let root = root % 12;
        let base: i8 = match self.open_root {
            Some(r) if r == root => 0,
            Some(_) => return None,
            None => {
                let open = STANDARD[self.root_string as usize] % 12;
                let mut at = ((root + 12 - open) % 12) as i8;
                // A movable shape at fret 0 is an open one (the table has those): start at 1,
                // and high enough that no string falls below the nut.
                let lowest = self.frets.iter().flatten().copied().min().unwrap_or(0);
                while at < 1 || at + lowest < 1 {
                    at += 12;
                }
                at
            }
        };
        let mut placed = [None; 6];
        for (s, fret) in self.frets.iter().enumerate() {
            if let Some(fret) = fret {
                let at = base + fret;
                if at < 0 || at > frets as i8 {
                    return None;
                }
                placed[s] = Some(at as u8);
            }
        }
        let position = placed
            .iter()
            .flatten()
            .copied()
            .filter(|&f| f > 0)
            .min()
            .unwrap_or(0);
        Some(Placed {
            shape: self,
            frets: placed,
            position,
        })
    }
}

/// Every shape of `quality` placed for `root` on a neck of `frets` frets, the open shapes
/// first.
pub fn placements(root: u8, quality: Quality, frets: u8) -> Vec<Placed> {
    SHAPES
        .iter()
        .filter(|s| s.quality == quality)
        .filter_map(|s| s.place(root, frets))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pcs(root: u8, quality: Quality) -> Vec<u8> {
        quality
            .intervals()
            .iter()
            .map(|i| (root + i) % 12)
            .collect()
    }

    /// ⛔ Every shape, in every key it can be played in, sounds only its chord's tones, has
    /// its root on its root string, and is fretted with one finger a place unless barred.
    #[test]
    fn every_shape_sounds_its_chord_and_is_fingered_as_a_hand_can() {
        let mut placed_any = 0;
        for shape in SHAPES {
            for root in 0..12 {
                let Some(p) = shape.place(root, 22) else {
                    continue;
                };
                placed_any += 1;
                let tones = pcs(root, shape.quality);
                for (s, pitch) in p.pitches(&STANDARD) {
                    assert!(
                        tones.contains(&(pitch % 12)),
                        "{shape:?} in {root}: string {s} sounds {pitch}"
                    );
                }
                let rs = shape.root_string as usize;
                assert_eq!(
                    (STANDARD[rs] + p.frets[rs].expect("its root string is played")) % 12,
                    root,
                    "{shape:?}: its root on its root string"
                );
                assert!(p.span() <= 4, "{shape:?} in {root}: a span of {}", p.span());
                // A finger on two places only along its barre, at one fret.
                for finger in 1..=4u8 {
                    let at: Vec<usize> = (0..6).filter(|&s| shape.fingers[s] == finger).collect();
                    if at.len() > 1 {
                        let (from, to) = shape.barre.unwrap_or((9, 9));
                        assert!(
                            at.iter()
                                .all(|&s| (from as usize..=to as usize).contains(&s)),
                            "{shape:?}: finger {finger} on {at:?} with no barre there"
                        );
                        let frets: Vec<_> = at.iter().map(|&s| p.frets[s]).collect();
                        assert!(frets.windows(2).all(|w| w[0] == w[1]), "{shape:?}");
                    }
                }
                // A fretted string has a finger; an open or silent one has none.
                for s in 0..6 {
                    let fretted = p.frets[s].is_some_and(|f| f > 0);
                    assert_eq!(
                        fretted,
                        shape.fingers[s] > 0,
                        "{shape:?} string {s} in {root}"
                    );
                }
            }
        }
        assert!(placed_any > 300, "{placed_any}");
    }

    /// The table covers every quality the chord templates name, in every key.
    #[test]
    fn every_chord_in_every_key_has_a_shape() {
        for quality in Quality::ALL {
            for root in 0..12 {
                assert!(
                    !placements(root, quality, 20).is_empty(),
                    "{root} {quality:?}"
                );
            }
        }
    }

    #[test]
    fn the_e_shape_barre_slides_to_f_at_the_first_fret_and_open_c_stays_in_c() {
        let f = SHAPES
            .iter()
            .find(|s| s.kind == Barre && s.quality == Major && s.root_string == 0)
            .unwrap()
            .place(5, 20)
            .unwrap();
        assert_eq!(
            f.frets,
            [Some(1), Some(3), Some(3), Some(2), Some(1), Some(1)]
        );
        assert_eq!(f.position, 1);
        assert!(SHAPES[0].place(0, 20).is_some() && SHAPES[0].place(2, 20).is_none());
    }
}
