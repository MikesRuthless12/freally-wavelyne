//! `CLIP` — the clip sequencer's bank of twelve note clips (TASK-670).
//!
//! ▶ A clip is a short piece of notes inside the synth: its length and its notes, each a start
//! and a length in clip ticks ([`TICKS_PER_BEAT`] to a beat), a pitch and a velocity. A clip is
//! played by a key, moved by that key's distance from the *Clip Root*
//! ([`crate::note_stage::clips`]).
//!
//! ⛔ The editing a piano roll offers — conform to a scale, quantise, scale time, transpose — is
//! here as pure functions on a [`Clip`] ([`Clip::conformed`], [`Clip::quantised`],
//! [`Clip::scaled`], [`Clip::transposed`]), so the face edits through the same checks the blob is
//! read with. (Folding to a scale is a view: [`crate::note_stage::keyboard::in_scale`].)
//!
//! ```text
//! clips u8; per clip: index u8, length u16 (ticks), notes u16,
//!                     notes × (start u16, length u16, pitch u8, velocity u8)
//! ```
//!
//! Only clips that are not empty-and-four-beats are written.

use super::reader::Reader;
use super::SectionError;
use crate::note_stage::keyboard;

/// How many clips a bank holds.
pub const CLIPS: usize = 12;

/// ⛔ Clip ticks in a beat: a sixteenth is 24, a sixteenth triplet 16.
pub const TICKS_PER_BEAT: u16 = 96;

/// ⛔ The longest clip, in beats (sixteen bars of four).
pub const MAX_BEATS: u16 = 64;

/// The longest clip, in ticks.
pub const MAX_TICKS: u16 = MAX_BEATS * TICKS_PER_BEAT;

/// ⛔ The most notes a clip may hold.
pub const MAX_NOTES: usize = 128;

/// A new clip's length: one bar of four.
pub const DEFAULT_TICKS: u16 = 4 * TICKS_PER_BEAT;

/// ⛔ **One note of a clip.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipNote {
    /// Where it starts, in ticks from the clip's start.
    pub start: u16,
    /// How long it sounds, in ticks (at least one).
    pub length: u16,
    /// Its MIDI pitch, as written (played at the root, moved by the key's distance from it).
    pub pitch: u8,
    /// Its velocity, `1 ..= 127`.
    pub velocity: u8,
}

/// ⛔ **One clip**: its length and its notes, in start order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clip {
    /// Its length, in ticks.
    length: u16,
    /// Its notes, by start.
    notes: Vec<ClipNote>,
}

impl Default for Clip {
    fn default() -> Self {
        Self {
            length: DEFAULT_TICKS,
            notes: Vec::new(),
        }
    }
}

impl Clip {
    /// ⛔ **A clip, checked**: a length of one tick to [`MAX_TICKS`], at most [`MAX_NOTES`]
    /// notes, each starting inside the clip, at least a tick long and no longer than
    /// [`MAX_TICKS`], a pitch inside 0–127 and a velocity of 1–127. The notes are put in start
    /// order (ties keep theirs).
    #[must_use]
    pub fn new(length: u16, mut notes: Vec<ClipNote>) -> Option<Self> {
        let sound = (1..=MAX_TICKS).contains(&length)
            && notes.len() <= MAX_NOTES
            && notes.iter().all(|note| {
                note.start < length
                    && (1..=MAX_TICKS).contains(&note.length)
                    && note.pitch <= 127
                    && (1..=127).contains(&note.velocity)
            });
        if !sound {
            return None;
        }
        notes.sort_by_key(|note| note.start);
        Some(Self { length, notes })
    }

    /// Its length, in ticks.
    #[must_use]
    pub const fn length(&self) -> u16 {
        self.length
    }

    /// Its length, in beats.
    #[must_use]
    pub fn beats(&self) -> f64 {
        f64::from(self.length) / f64::from(TICKS_PER_BEAT)
    }

    /// Its notes, by start.
    #[must_use]
    pub fn notes(&self) -> &[ClipNote] {
        &self.notes
    }

    /// ⛔ **Every pitch moved into the scale** (`root` 0–11, `scale` an index of
    /// [`keyboard::SCALES`]), ties upward.
    #[must_use]
    pub fn conformed(&self, root: usize, scale: usize) -> Self {
        let notes = self
            .notes
            .iter()
            .map(|note| ClipNote {
                pitch: keyboard::snap(note.pitch, root, scale),
                ..*note
            })
            .collect();
        Self {
            length: self.length,
            notes,
        }
    }

    /// ⛔ **Every start moved toward the nearest line of a `grid`-tick grid** by `strength`
    /// (`0 ..= 1`); a start pulled onto the clip's end wraps to its start.
    #[must_use]
    pub fn quantised(&self, grid: u16, strength: f64) -> Self {
        let grid = f64::from(grid.max(1));
        let strength = if strength.is_finite() {
            strength.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let notes = self
            .notes
            .iter()
            .map(|note| {
                let start = f64::from(note.start);
                let line = (start / grid).round() * grid;
                let moved = (line - start).mul_add(strength, start).round();
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let moved = (moved.max(0.0) as u16) % self.length;
                ClipNote {
                    start: moved,
                    ..*note
                }
            })
            .collect();
        Self::new(self.length, notes).unwrap_or_else(|| self.clone())
    }

    /// ⛔ **The clip stretched in time by `factor`** — every start, length and the clip's own
    /// length, each kept inside its bounds. `None` when the clip would pass [`MAX_TICKS`].
    #[must_use]
    pub fn scaled(&self, factor: f64) -> Option<Self> {
        if !factor.is_finite() || factor <= 0.0 {
            return None;
        }
        let scale = |ticks: u16| (f64::from(ticks) * factor).round();
        let length = scale(self.length);
        if length > f64::from(MAX_TICKS) {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let length = (length.max(1.0) as u16).max(1);
        let notes = self
            .notes
            .iter()
            .map(|note| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let (start, span) = (
                    (scale(note.start) as u16).min(length - 1),
                    (scale(note.length).clamp(1.0, f64::from(MAX_TICKS))) as u16,
                );
                ClipNote {
                    start,
                    length: span,
                    ..*note
                }
            })
            .collect();
        Self::new(length, notes)
    }

    /// ⛔ **Every pitch moved by `semitones`**; a note pushed off the keyboard is dropped.
    #[must_use]
    pub fn transposed(&self, semitones: i16) -> Self {
        let notes = self
            .notes
            .iter()
            .filter_map(|note| {
                let pitch = i16::from(note.pitch) + semitones;
                u8::try_from(pitch)
                    .ok()
                    .filter(|pitch| *pitch <= 127)
                    .map(|pitch| ClipNote { pitch, ..*note })
            })
            .collect();
        Self {
            length: self.length,
            notes,
        }
    }
}

/// ⛔ **The bank of twelve clips.**
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clips {
    /// Each clip.
    pub clips: [Clip; CLIPS],
}

impl Default for Clips {
    fn default() -> Self {
        Self {
            clips: std::array::from_fn(|_| Clip::default()),
        }
    }
}

impl Clips {
    /// ⛔ Reads its payload whole, or refuses it.
    ///
    /// # Errors
    ///
    /// A clip index past the bank or twice; a clip or note [`Clip::new`] refuses; a length past
    /// the end; bytes left over.
    pub fn decode(bytes: &[u8]) -> Result<Self, SectionError> {
        if bytes.is_empty() {
            return Ok(Self::default());
        }
        let mut read = Reader::new(bytes);
        let count = usize::from(read.u8()?);
        if count == 0 || count > CLIPS {
            return Err(SectionError);
        }
        let mut bank = Self::default();
        let mut seen = [false; CLIPS];
        for _ in 0..count {
            let index = usize::from(read.u8()?);
            if index >= CLIPS || seen[index] {
                return Err(SectionError);
            }
            seen[index] = true;
            let length = read.u16()?;
            let notes = usize::from(read.u16()?);
            if notes > MAX_NOTES {
                return Err(SectionError);
            }
            let mut list = Vec::with_capacity(notes);
            for _ in 0..notes {
                list.push(ClipNote {
                    start: read.u16()?,
                    length: read.u16()?,
                    pitch: read.u8()?,
                    velocity: read.u8()?,
                });
            }
            bank.clips[index] = Clip::new(length, list).ok_or(SectionError)?;
        }
        if !read.finished() {
            return Err(SectionError);
        }
        Ok(bank)
    }

    /// Its payload: only the clips that are not new; nothing when none is.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let fresh = Clip::default();
        let changed: Vec<usize> = (0..CLIPS)
            .filter(|index| self.clips[*index] != fresh)
            .collect();
        if changed.is_empty() {
            return Vec::new();
        }
        let mut out = vec![u8::try_from(changed.len()).unwrap_or(0)];
        for index in changed {
            let clip = &self.clips[index];
            out.push(u8::try_from(index).unwrap_or(0));
            out.extend_from_slice(&clip.length.to_le_bytes());
            out.extend_from_slice(&u16::try_from(clip.notes.len()).unwrap_or(0).to_le_bytes());
            for note in &clip.notes {
                out.extend_from_slice(&note.start.to_le_bytes());
                out.extend_from_slice(&note.length.to_le_bytes());
                out.push(note.pitch);
                out.push(note.velocity);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(start: u16, length: u16, pitch: u8) -> ClipNote {
        ClipNote {
            start,
            length,
            pitch,
            velocity: 100,
        }
    }

    fn sample() -> Clips {
        let mut bank = Clips::default();
        bank.clips[2] = Clip::new(
            8 * TICKS_PER_BEAT,
            vec![note(96, 48, 64), note(0, 24, 60), note(200, 10, 67)],
        )
        .expect("a sound clip");
        bank.clips[11] = Clip::new(1, vec![note(0, 1, 0)]).expect("the smallest clip");
        bank
    }

    #[test]
    fn a_bank_round_trips_and_every_truncation_is_refused() {
        let bank = sample();
        // The notes were put in start order.
        let starts: Vec<u16> = bank.clips[2].notes().iter().map(|n| n.start).collect();
        assert_eq!(starts, [0, 96, 200]);
        let bytes = bank.encode();
        assert_eq!(Clips::decode(&bytes), Ok(bank));
        for cut in 1..bytes.len() {
            assert!(Clips::decode(&bytes[..cut]).is_err(), "cut at {cut}");
        }
        let mut long = bytes;
        long.push(0);
        assert!(Clips::decode(&long).is_err());
        assert!(Clips::default().encode().is_empty());
    }

    #[test]
    fn a_hostile_bank_is_refused() {
        let good = sample().encode();
        let mut past = good.clone();
        past[1] = 12;
        assert!(Clips::decode(&past).is_err());
        let mut empty = good.clone();
        empty[2] = 0;
        empty[3] = 0; // a clip of no length
        assert!(Clips::decode(&empty).is_err());
        let mut many = good;
        many[4] = 0xFF;
        many[5] = 0xFF; // more notes than a clip may hold
        assert!(Clips::decode(&many).is_err());
        assert!(Clip::new(0, vec![]).is_none());
        assert!(Clip::new(MAX_TICKS + 1, vec![]).is_none());
        assert!(
            Clip::new(96, vec![note(96, 1, 60)]).is_none(),
            "starts at the end"
        );
        assert!(Clip::new(96, vec![note(0, 0, 60)]).is_none(), "no length");
        assert!(
            Clip::new(96, vec![note(0, 1, 128)]).is_none(),
            "off the keyboard"
        );
        let silent = ClipNote {
            velocity: 0,
            ..note(0, 1, 60)
        };
        assert!(Clip::new(96, vec![silent]).is_none());
        assert!(Clip::new(96, vec![note(0, 1, 60); MAX_NOTES + 1]).is_none());
    }

    #[test]
    fn the_piano_roll_edits_are_pure_and_bounded() {
        let clip = Clip::new(
            4 * TICKS_PER_BEAT,
            vec![note(5, 20, 61), note(50, 24, 66), note(380, 30, 70)],
        )
        .expect("a clip");
        // Conform to C major: C# up to D (ties upward), F# up to G, A# up to B.
        let pitches: Vec<u8> = clip
            .conformed(0, 0)
            .notes()
            .iter()
            .map(|n| n.pitch)
            .collect();
        assert_eq!(pitches, [62, 67, 71]);
        // Quantise to sixteenths in full; the last start is pulled onto the end and wraps.
        let starts: Vec<u16> = clip
            .quantised(24, 1.0)
            .notes()
            .iter()
            .map(|n| n.start)
            .collect();
        assert_eq!(starts, [0, 0, 48]);
        // Half strength: halfway.
        let half: Vec<u16> = clip
            .quantised(24, 0.5)
            .notes()
            .iter()
            .map(|n| n.start)
            .collect();
        assert_eq!(half, [3, 49, 382]);
        // Twice as long; past the bound refused.
        let long = clip.scaled(2.0).expect("eight beats");
        assert_eq!(long.length(), 8 * TICKS_PER_BEAT);
        assert_eq!(long.notes()[1].start, 100);
        assert_eq!(long.notes()[1].length, 48);
        assert!(clip.scaled(17.0).is_none());
        assert!(clip.scaled(f64::NAN).is_none());
        assert!(clip.scaled(0.0).is_none());
        // Transposed; a note pushed off the keyboard is dropped.
        assert_eq!(clip.transposed(12).notes()[0].pitch, 73);
        assert_eq!(clip.transposed(60).notes().len(), 2);
        assert_eq!(clip.transposed(67).notes().len(), 0);
        assert_eq!(clip.transposed(-62).notes().len(), 2);
    }
}
