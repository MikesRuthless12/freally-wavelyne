//! The pad controller's layouts (PRD FR-138; roadmap TASK-253): which General MIDI drum note
//! each of the sixteen pads plays, from the bottom-left pad row by row away from the player.
//!
//! - [`Layout::Default`], the common one: notes 36–51 in order from the bottom-left.
//! - [`Layout::Performance`], Handscore's: the kick under both thumbs, the snare under both
//!   index fingers and the hats above them, mirrored, the crash and the ride on the top corners.
//!
//! A note a layout has no pad for plays on its piece's pad by a fixed fold — the second snare
//! on the snare, a pedal hat on the closed hat, a ride bell on the ride, hand percussion on the
//! clap or the side stick — and a note with no piece at all (the generator's effects) is not
//! on the pads: [`Layout::fold`] says `None`, never a pad chosen at random.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The pads: four rows of four.
pub const PADS: usize = 16;
/// The note a controller's bottom-left pad sends by the common default; the others follow.
pub const DEFAULT_FIRST: u8 = 36;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Layout {
    #[default]
    Default,
    Performance,
}

impl Layout {
    /// The note each pad plays, from the bottom-left, row by row away from the player.
    pub const fn notes(self) -> [u8; PADS] {
        match self {
            Self::Default => [
                36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51,
            ],
            Self::Performance => [
                45, 36, 36, 41, // the low tom, the kick twice, the floor tom
                39, 38, 38, 37, // the clap, the snare twice, the side stick
                46, 42, 42, 46, // the open hat, the closed hat twice, the open hat
                49, 50, 47, 51, // the crash, two toms, the ride
            ],
        }
    }

    /// The note this layout plays `note` as: the note itself where a pad has it, else the
    /// nearest of its piece's that a pad has; `None` for a note with no piece on the pads.
    pub fn fold(self, note: u8) -> Option<u8> {
        let held = |n: &u8| self.notes().contains(n);
        if held(&note) {
            return Some(note);
        }
        let next: &[u8] = match note {
            34 => &[38],                          // the ghost snare
            35 => &[36],                          // the second kick
            40 => &[38],                          // the second snare
            43 => &[41],                          // the high floor tom
            44 => &[42],                          // the pedal hat
            48 => &[47, 50],                      // the high-mid tom
            52 | 55 | 57 => &[49],                // a china, a splash, the second crash
            53 | 59 => &[51],                     // the ride bell, the second ride
            54 | 69 | 70 | 81 | 82 => &[39],      // the shaken and the jingled: the clap's pad
            56 | 58 | 60..=68 | 71..=80 => &[37], // the struck: wood, bells and skins
            _ => &[],
        };
        next.iter().copied().find(|n| held(n))
    }

    /// The pads that play `note` (its fold), from the bottom-left: two for a mirrored pair.
    pub fn pads_of(self, note: u8) -> Vec<usize> {
        let Some(note) = self.fold(note) else {
            return Vec::new();
        };
        let notes = self.notes();
        (0..PADS).filter(|&i| notes[i] == note).collect()
    }
}

/// The pad a controller's `note` is: by its learned map (the note each pad sends, from the
/// bottom-left), else by the common default (36 the bottom-left pad, up to 51).
pub fn device_pad(learned: Option<&[u8; PADS]>, note: u8) -> Option<usize> {
    match learned {
        Some(map) => map.iter().position(|&n| n == note),
        None => note
            .checked_sub(DEFAULT_FIRST)
            .map(usize::from)
            .filter(|&i| i < PADS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drums::{gm_drum_note, LANES};
    use engine::pattern::Lane;

    #[test]
    fn every_note_the_generator_writes_lands_on_a_pad_but_the_effects() {
        for layout in [Layout::Default, Layout::Performance] {
            for lane in LANES {
                let note = gm_drum_note(lane);
                let fx = matches!(lane, Lane::Riser | Lane::Impact | Lane::Reverse);
                assert_eq!(
                    layout.pads_of(note).is_empty(),
                    fx,
                    "{lane:?} ({note}) in {layout:?}"
                );
            }
        }
    }

    #[test]
    fn a_note_a_pad_has_is_played_as_itself() {
        for layout in [Layout::Default, Layout::Performance] {
            for (i, note) in layout.notes().into_iter().enumerate() {
                assert_eq!(layout.fold(note), Some(note));
                assert!(layout.pads_of(note).contains(&i));
            }
        }
    }

    #[test]
    fn the_performance_layout_mirrors_kick_snare_and_hats_and_folds_the_rest_to_their_piece() {
        let p = Layout::Performance;
        assert_eq!(p.pads_of(36), vec![1, 2]);
        assert_eq!(p.pads_of(38), vec![5, 6]);
        assert_eq!(p.pads_of(42), vec![9, 10]);
        assert_eq!(p.fold(40), Some(38));
        assert_eq!(p.fold(44), Some(42));
        assert_eq!(p.fold(43), Some(41));
        assert_eq!(p.fold(48), Some(47));
        assert_eq!(Layout::Default.fold(53), Some(51));
        assert_eq!(Layout::Default.fold(82), Some(39));
        assert_eq!(Layout::Default.fold(56), Some(37));
        assert_eq!(Layout::Default.fold(27), None);
    }

    #[test]
    fn a_controller_s_pad_is_its_learned_one_or_the_common_default() {
        assert_eq!(device_pad(None, 36), Some(0));
        assert_eq!(device_pad(None, 51), Some(15));
        assert_eq!(device_pad(None, 35), None);
        assert_eq!(device_pad(None, 52), None);
        let mut map = [0u8; PADS];
        for (i, n) in map.iter_mut().enumerate() {
            *n = 60 + u8::try_from(i).unwrap();
        }
        assert_eq!(device_pad(Some(&map), 60), Some(0));
        assert_eq!(device_pad(Some(&map), 36), None);
    }
}
