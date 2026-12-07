//! The bassist's fretting hand (PRD FR-058; roadmap TASK-089): the same search as the guitar's,
//! with the bass's own reach. A bass's frets are far apart, so a teacher spaces the fingers by
//! where the hand is on the neck:
//!
//! - **below the 5th fret, 1-2-4** (Simandl's spacing, from the double bass): the index, the
//!   middle and the little finger (with the ring beside it) cover a whole tone, one fret each;
//! - **from the 5th fret up, one finger a fret**, as the guitar's hand;
//! - **the upright bass, 1-2-4 everywhere** below its thumb positions ([`THUMB_POSITION`]):
//!   its scale is longer still.
//!
//! Open strings where the style plays them, octaves and fifths from the shift and crossing
//! prices — the search finds the shapes a bassist reaches for, as the guitar's finds its own.

use crate::model::InstrumentId;

/// How a hand covers a position on a neck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// One finger a fret, a stretch to a fifth at its price (the guitars).
    Guitar,
    /// 1-2-4 below the 5th fret, one finger a fret from it (the bass guitars).
    BassGuitar,
    /// 1-2-4 everywhere (the upright bass).
    Upright,
}

/// The fret from which a bass guitar's hand plays one finger a fret.
pub const FINGER_A_FRET_FROM: u8 = 5;

/// Where the upright bass's thumb positions begin — the octave, at the neck's heel, where the
/// thumb comes over to stop the string (TASK-094): its hand plays below it, a line reaching
/// higher folded down (`arrange::bass::line_range`), and only a place a lesson writes goes
/// past it.
pub const THUMB_POSITION: u8 = 12;

/// The finger at each fret above the index in 1-2-4 spacing.
const SPACED: [u8; 3] = [1, 2, 4];

impl Reach {
    /// The reach of `instrument`'s hand.
    pub fn of(instrument: InstrumentId) -> Self {
        if instrument == InstrumentId::UprightBass {
            Self::Upright
        } else if instrument.is_bass() {
            Self::BassGuitar
        } else {
            Self::Guitar
        }
    }

    /// The highest fret the hand plays a line up to, unbidden, on a neck of `frets`: the
    /// upright's thumb positions, else the neck's own.
    pub fn top(self, frets: u8) -> u8 {
        if self == Self::Upright {
            frets.min(THUMB_POSITION)
        } else {
            frets
        }
    }

    /// Whether the hand with its index at `pos` spaces its fingers 1-2-4.
    pub fn spaced(self, pos: u8) -> bool {
        match self {
            Self::Guitar => false,
            Self::BassGuitar => pos < FINGER_A_FRET_FROM,
            Self::Upright => true,
        }
    }

    /// The frets above the index a position covers without a stretch.
    pub fn span(self, pos: u8) -> u8 {
        if self.spaced(pos) {
            2
        } else {
            3
        }
    }

    /// The finger at fret `offset` above the index at `pos`, in 1-2-4 spacing (`None` past it:
    /// a bassist shifts rather than stretch a low position).
    pub fn spaced_finger(offset: u8) -> Option<u8> {
        SPACED.get(usize::from(offset)).copied()
    }

    /// How many frets above the index `finger` reaches in 1-2-4 spacing (the ring and the
    /// little finger together).
    pub fn spaced_offset(finger: u8) -> u8 {
        match finger {
            0 | 1 => 0,
            2 => 1,
            _ => 2,
        }
    }

    /// Whether the hand may stop a string at `fret` unbidden: below the upright's thumb
    /// positions, anywhere on a guitar's or a bass guitar's frets.
    pub fn reaches(self, fret: u8) -> bool {
        fret <= self.top(u8::MAX)
    }

    /// The index's fret when `finger` frets `fret`.
    pub fn index_fret(self, fret: u8, finger: u8) -> u8 {
        let one_a_fret = (fret + 1).saturating_sub(finger.max(1)).max(1);
        if self.spaced(one_a_fret) {
            fret.saturating_sub(Self::spaced_offset(finger)).max(1)
        } else {
            one_a_fret
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bass_guitar_spaces_its_fingers_below_the_5th_fret_and_the_upright_everywhere() {
        assert!(Reach::BassGuitar.spaced(1) && Reach::BassGuitar.spaced(4));
        assert!(!Reach::BassGuitar.spaced(5) && !Reach::BassGuitar.spaced(12));
        assert!(Reach::Upright.spaced(1) && Reach::Upright.spaced(12));
        assert!(!Reach::Guitar.spaced(1));
        assert_eq!(
            (0..4).map(Reach::spaced_finger).collect::<Vec<_>>(),
            [Some(1), Some(2), Some(4), None]
        );
    }

    #[test]
    fn the_index_sits_where_the_finger_says() {
        // the little finger on the 3rd fret, 1-2-4: the index on the 1st
        assert_eq!(Reach::BassGuitar.index_fret(3, 4), 1);
        // the little finger on the 10th, one finger a fret: the index on the 7th
        assert_eq!(Reach::BassGuitar.index_fret(10, 4), 7);
        assert_eq!(Reach::Guitar.index_fret(3, 4), 1);
        assert_eq!(Reach::Guitar.index_fret(8, 4), 5);
        assert_eq!(Reach::Upright.index_fret(9, 4), 7);
    }

    /// `Costs::guide` is taken off a shift's price, never more than the shift: the cheapest
    /// shift — one fret — still costs more than staying, guide finger or not.
    #[test]
    fn a_guide_finger_never_makes_a_shift_cheaper_than_staying() {
        for costs in [&crate::frets::COSTS, &crate::frets::BASS_COSTS] {
            assert!(costs.guide < costs.shift + costs.shift_fret, "{costs:?}");
        }
    }
}
