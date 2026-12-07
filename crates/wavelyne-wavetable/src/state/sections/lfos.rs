//! `LFOS` — the LFOs' drawn shapes and two-dimensional paths (TASK-669).
//!
//! ```text
//! entries: u8
//! per entry:  which: u8 (0–9 LFO n's drawn shape, 10–19 LFO n's path)  then the shape's bytes
//! ```
//!
//! ⛔ Refused whole: an entry past 19, one twice, a shape its own reader refuses, bytes left
//! over. An LFO with nothing drawn is not written.

use super::SectionError;
use crate::modulation::shape::Shape;
use crate::params::modulation::LFO_COUNT;

/// ⛔ The LFOs' drawings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lfos {
    /// Each LFO's drawn shape (empty: nothing drawn, a sine).
    pub drawn: [Shape; LFO_COUNT],
    /// Each LFO's path (empty: nothing drawn, a circle).
    pub paths: [Shape; LFO_COUNT],
}

impl Lfos {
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
        let mut seen = [false; 2 * LFO_COUNT];
        for _ in 0..count {
            let (&which, body) = rest.split_first().ok_or(SectionError)?;
            let which = usize::from(which);
            let first = seen.get_mut(which).ok_or(SectionError)?;
            if *first {
                return Err(SectionError);
            }
            *first = true;
            let (shape, used) = Shape::decode(body).map_err(|_| SectionError)?;
            if which < LFO_COUNT {
                out.drawn[which] = shape;
            } else {
                out.paths[which - LFO_COUNT] = shape;
            }
            rest = &body[used..];
        }
        if rest.is_empty() {
            Ok(out)
        } else {
            Err(SectionError)
        }
    }

    /// Its payload: nothing when nothing is drawn.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let entries: Vec<(usize, &Shape)> = self
            .drawn
            .iter()
            .chain(self.paths.iter())
            .enumerate()
            .filter(|(_, shape)| !shape.is_empty())
            .collect();
        if entries.is_empty() {
            return Vec::new();
        }
        let mut out = vec![u8::try_from(entries.len()).unwrap_or(0)];
        for (which, shape) in entries {
            out.push(u8::try_from(which).unwrap_or(u8::MAX));
            out.extend_from_slice(&shape.encode());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modulation::shape::Point;

    fn drawn() -> Lfos {
        let mut lfos = Lfos::default();
        lfos.drawn[3] = Shape::new(vec![
            Point::at(0.0, 0.5),
            Point {
                curve: -0.4,
                ..Point::at(0.3, -1.0)
            },
        ])
        .expect("sound");
        lfos.paths[9] = Shape::new(vec![
            Point {
                x: -0.5,
                ..Point::at(0.0, 0.25)
            },
            Point {
                x: 0.5,
                step: true,
                ..Point::at(0.5, -0.25)
            },
        ])
        .expect("sound");
        lfos
    }

    #[test]
    fn the_drawings_round_trip_and_nothing_drawn_writes_nothing() {
        assert!(Lfos::default().encode().is_empty());
        assert_eq!(Lfos::decode(&[]), Ok(Lfos::default()));
        let lfos = drawn();
        assert_eq!(Lfos::decode(&lfos.encode()), Ok(lfos));
    }

    #[test]
    fn every_truncation_and_a_hostile_entry_are_refused() {
        let bytes = drawn().encode();
        for cut in 1..bytes.len() {
            assert!(Lfos::decode(&bytes[..cut]).is_err(), "cut at {cut}");
        }
        let mut long = bytes.clone();
        long.push(0);
        assert!(Lfos::decode(&long).is_err());
        let mut past = bytes.clone();
        past[1] = 20;
        assert!(Lfos::decode(&past).is_err());
        // The same LFO twice.
        let one = {
            let mut lfos = Lfos::default();
            lfos.drawn[0] = drawn().drawn[3].clone();
            lfos.encode()
        };
        let mut twice = vec![2];
        twice.extend_from_slice(&one[1..]);
        twice.extend_from_slice(&one[1..]);
        assert!(Lfos::decode(&twice).is_err());
    }
}
