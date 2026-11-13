//! `ENVS` — the multi-segment envelopes, the trackers' response curves and the voice table
//! (TASK-669).
//!
//! ```text
//! entries: u8
//! per entry:  tag: u8
//!   0–3  multi-segment envelope n:  its bytes (`Mseg::encode`)
//!   4–7  tracker n−4's curve:       its bytes (`Shape::encode`)
//!   8    the voice table:           rows: u8 (1–32), then rows × two f32 (−1 to 1)
//! ```
//!
//! ⛔ Refused whole: a tag past 8, one twice, a part its own reader refuses, a value out of
//! range, bytes left over. What is not written is the default: the envelope shape of
//! `Mseg::default`, a straight-line tracker, no voice table.

use super::SectionError;
use crate::modulation::mseg::Mseg;
use crate::modulation::shape::Shape;
use crate::params::modulation::UNITS;

/// The most rows the voice table has.
pub const VOICE_ROWS: usize = 32;

/// ⛔ The envelopes' and trackers' drawings, and the voice table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Envelopes {
    /// Each multi-segment envelope as drawn (`None`: the default shape).
    pub msegs: [Option<Mseg>; UNITS],
    /// Each tracker's curve (empty: a straight line).
    pub trackers: [Shape; UNITS],
    /// The voice table: each row's two values, `-1 ..= 1`.
    pub voice_table: Vec<[f32; 2]>,
}

impl Envelopes {
    /// ⛔ Reads its payload whole, or refuses it.
    ///
    /// # Errors
    ///
    /// Anything not whole and sound.
    pub fn decode(bytes: &[u8]) -> Result<Self, SectionError> {
        let mut out = Self::default();
        let Some((&count, mut rest)) = bytes.split_first() else {
            return Ok(out);
        };
        let mut seen = [false; 2 * UNITS + 1];
        for _ in 0..count {
            let (&tag, body) = rest.split_first().ok_or(SectionError)?;
            let tag = usize::from(tag);
            let first = seen.get_mut(tag).ok_or(SectionError)?;
            if *first {
                return Err(SectionError);
            }
            *first = true;
            let used = if tag < UNITS {
                let (envelope, used) = Mseg::decode(body).map_err(|_| SectionError)?;
                out.msegs[tag] = Some(envelope);
                used
            } else if tag < 2 * UNITS {
                let (curve, used) = Shape::decode(body).map_err(|_| SectionError)?;
                out.trackers[tag - UNITS] = curve;
                used
            } else {
                let rows = usize::from(*body.first().ok_or(SectionError)?);
                if rows == 0 || rows > VOICE_ROWS {
                    return Err(SectionError);
                }
                let values = body.get(1..1 + rows * 8).ok_or(SectionError)?;
                for row in values.chunks_exact(8) {
                    let f = |at: usize| {
                        f32::from_le_bytes([row[at], row[at + 1], row[at + 2], row[at + 3]])
                    };
                    let pair = [f(0), f(4)];
                    if pair
                        .iter()
                        .any(|value| !value.is_finite() || !(-1.0..=1.0).contains(value))
                    {
                        return Err(SectionError);
                    }
                    out.voice_table.push(pair);
                }
                1 + rows * 8
            };
            rest = &body[used..];
        }
        if rest.is_empty() {
            Ok(out)
        } else {
            Err(SectionError)
        }
    }

    /// Its payload: nothing when everything is its default.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut entries: Vec<Vec<u8>> = Vec::new();
        for (n, envelope) in self.msegs.iter().enumerate() {
            if let Some(envelope) = envelope {
                let mut entry = vec![u8::try_from(n).unwrap_or(0)];
                entry.extend_from_slice(&envelope.encode());
                entries.push(entry);
            }
        }
        for (n, curve) in self.trackers.iter().enumerate() {
            if !curve.is_empty() {
                let mut entry = vec![u8::try_from(UNITS + n).unwrap_or(0)];
                entry.extend_from_slice(&curve.encode());
                entries.push(entry);
            }
        }
        if !self.voice_table.is_empty() {
            let rows = &self.voice_table[..self.voice_table.len().min(VOICE_ROWS)];
            let mut entry = vec![u8::try_from(2 * UNITS).unwrap_or(0)];
            entry.push(u8::try_from(rows.len()).unwrap_or(0));
            for row in rows {
                entry.extend_from_slice(&row[0].to_le_bytes());
                entry.extend_from_slice(&row[1].to_le_bytes());
            }
            entries.push(entry);
        }
        if entries.is_empty() {
            return Vec::new();
        }
        let mut out = vec![u8::try_from(entries.len()).unwrap_or(0)];
        for entry in entries {
            out.extend_from_slice(&entry);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modulation::mseg::{Node, SegmentKind};
    use crate::modulation::shape::Point;

    fn drawn() -> Envelopes {
        let mut envelopes = Envelopes::default();
        envelopes.msegs[2] = Some(
            Mseg::new(
                0.25,
                vec![
                    Node {
                        duration: 0.5,
                        level: -1.0,
                        kind: SegmentKind::Stairs,
                        curve: 0.1,
                        setting: 0.4,
                    },
                    Node {
                        duration: 2.0,
                        level: 0.75,
                        kind: SegmentKind::Random,
                        curve: -0.5,
                        setting: 1.0,
                    },
                ],
                1,
                1,
            )
            .expect("sound"),
        );
        envelopes.trackers[0] =
            Shape::new(vec![Point::at(0.0, 0.0), Point::at(1.0, 1.0)]).expect("sound");
        envelopes.voice_table = vec![[0.5, -0.5], [1.0, 0.0], [-1.0, 0.25]];
        envelopes
    }

    #[test]
    fn the_drawings_and_the_table_round_trip() {
        assert!(Envelopes::default().encode().is_empty());
        assert_eq!(Envelopes::decode(&[]), Ok(Envelopes::default()));
        let envelopes = drawn();
        assert_eq!(Envelopes::decode(&envelopes.encode()), Ok(envelopes));
    }

    #[test]
    fn every_truncation_and_a_hostile_part_are_refused() {
        let bytes = drawn().encode();
        for cut in 1..bytes.len() {
            assert!(Envelopes::decode(&bytes[..cut]).is_err(), "cut at {cut}");
        }
        let mut long = bytes.clone();
        long.push(1);
        assert!(Envelopes::decode(&long).is_err());
        let mut tag = bytes.clone();
        tag[1] = 9;
        assert!(Envelopes::decode(&tag).is_err());
        // A voice table value out of range.
        let table = Envelopes {
            voice_table: vec![[0.0, 0.0]],
            ..Envelopes::default()
        };
        let mut wild = table.encode();
        let last = wild.len() - 1;
        wild[last] = 0x7F;
        assert!(Envelopes::decode(&wild).is_err());
        // A table of no rows.
        assert!(Envelopes::decode(&[1, 8, 0]).is_err());
    }
}
