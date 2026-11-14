//! `TUNE` — a Scala scale and its keyboard map (TASK-672).
//!
//! ▶ The parsed scale and map, not the files' text: a scale's degrees in cents and its
//! description, and the map's seven fields and pattern. A patch with neither writes nothing and
//! plays equal temperament.
//!
//! ```text
//! flags: u8                  bit 0: a scale, bit 1: a map
//! scale: description length u8, description, degrees u16, degrees × f64 cents
//! map:   first u8, last u8, middle u8, reference u8, frequency f64, octave degree u16,
//!        entries u16, entries × u16 (0xFFFF: the key does not play)
//! ```
//!
//! ⛔ Read through the same checks as the text files ([`Scale::new`], [`KeyboardMap::new`]), and
//! the tuning they make is built before the section is accepted, so a section that decodes is
//! one the synth can play.

use super::reader::Reader;
use super::SectionError;
use crate::tuning::scala::{KeyboardMap, Scale, MAX_DEGREES, MAX_MAP};
use crate::tuning::Tuning;

/// An unmapped key in the encoded pattern.
const UNMAPPED: u16 = u16::MAX;

/// ⛔ **The patch's tuning files, parsed.**
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TuningData {
    /// The scale, or none (twelve equal steps).
    pub scale: Option<Scale>,
    /// The keyboard map, or none (the standard map: the unison on middle C).
    pub map: Option<KeyboardMap>,
}

impl TuningData {
    /// ⛔ **The tuning it makes**, or `None` for equal temperament. Off the audio thread.
    ///
    /// # Errors
    ///
    /// When the map leaves its reference key unplayed, or a frequency comes out as no number.
    pub fn tuning(&self) -> Result<Option<Tuning>, SectionError> {
        if self.scale.is_none() && self.map.is_none() {
            return Ok(None);
        }
        let scale = self.scale.clone().unwrap_or_default();
        let map = self.map.clone().unwrap_or_default();
        Tuning::from_scale(&scale, &map)
            .map(Some)
            .map_err(|_| SectionError)
    }

    /// ⛔ Reads its payload whole, or refuses it.
    ///
    /// # Errors
    ///
    /// Anything not whole: a length past the end, a count past its bound, a scale or map its own
    /// checks refuse, a tuning that cannot be played, bytes left over.
    pub fn decode(bytes: &[u8]) -> Result<Self, SectionError> {
        if bytes.is_empty() {
            return Ok(Self::default());
        }
        let mut read = Reader::new(bytes);
        let flags = read.u8()?;
        if flags & !0b11 != 0 || flags == 0 {
            return Err(SectionError);
        }
        let mut data = Self::default();
        if flags & 1 != 0 {
            let length = usize::from(read.u8()?);
            let description = std::str::from_utf8(read.take(length)?).map_err(|_| SectionError)?;
            let count = usize::from(read.u16()?);
            if count == 0 || count > MAX_DEGREES {
                return Err(SectionError);
            }
            let mut cents = Vec::with_capacity(count);
            for _ in 0..count {
                cents.push(read.f64()?);
            }
            data.scale = Some(Scale::new(description, cents).map_err(|_| SectionError)?);
        }
        if flags & 2 != 0 {
            let keys = (
                u32::from(read.u8()?),
                u32::from(read.u8()?),
                u32::from(read.u8()?),
                u32::from(read.u8()?),
            );
            let frequency = read.f64()?;
            let octave = u32::from(read.u16()?);
            let count = usize::from(read.u16()?);
            if count > MAX_MAP {
                return Err(SectionError);
            }
            let mut entries = Vec::with_capacity(count);
            for _ in 0..count {
                let entry = read.u16()?;
                entries.push((entry != UNMAPPED).then_some(entry));
            }
            data.map =
                Some(KeyboardMap::new(keys, frequency, octave, entries).map_err(|_| SectionError)?);
        }
        if !read.finished() {
            return Err(SectionError);
        }
        // ⛔ A section the synth could not play is not whole.
        data.tuning()?;
        Ok(data)
    }

    /// Its payload: nothing for equal temperament.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        if self.scale.is_none() && self.map.is_none() {
            return Vec::new();
        }
        let mut out = Vec::new();
        out.push(u8::from(self.scale.is_some()) | (u8::from(self.map.is_some()) << 1));
        if let Some(scale) = &self.scale {
            // ⚠ `Scale::new` keeps a description to 255 bytes and a scale to 512 degrees.
            let description = scale.description().as_bytes();
            let length = u8::try_from(description.len()).unwrap_or(u8::MAX);
            out.push(length);
            out.extend_from_slice(&description[..usize::from(length)]);
            out.extend_from_slice(&u16::try_from(scale.len()).unwrap_or(0).to_le_bytes());
            for cents in scale.cents() {
                out.extend_from_slice(&cents.to_le_bytes());
            }
        }
        if let Some(map) = &self.map {
            out.extend_from_slice(&[map.first, map.last, map.middle, map.reference]);
            out.extend_from_slice(&map.frequency.to_le_bytes());
            out.extend_from_slice(&map.octave_degree.to_le_bytes());
            out.extend_from_slice(&u16::try_from(map.entries.len()).unwrap_or(0).to_le_bytes());
            for entry in &map.entries {
                out.extend_from_slice(&entry.unwrap_or(UNMAPPED).to_le_bytes());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> TuningData {
        TuningData {
            scale: Some(
                Scale::parse(
                    "Seven of eleven\n7\n200.0\n300.0\n500.0\n700.0\n900.0\n1000.0\n2/1\n",
                )
                .expect("a scale"),
            ),
            map: Some(
                KeyboardMap::parse("7\n12\n115\n60\n62\n300.0\n7\n0\n1\n2\nx\n4\n5\n6\n")
                    .expect("a map"),
            ),
        }
    }

    #[test]
    fn a_tuning_round_trips_and_every_truncation_is_refused() {
        let data = sample();
        let bytes = data.encode();
        assert_eq!(TuningData::decode(&bytes), Ok(data.clone()));
        for cut in 0..bytes.len() {
            if cut == 0 {
                assert_eq!(TuningData::decode(&[]), Ok(TuningData::default()));
                continue;
            }
            assert!(TuningData::decode(&bytes[..cut]).is_err(), "cut at {cut}");
        }
        let mut long = bytes.clone();
        long.push(0);
        assert!(TuningData::decode(&long).is_err());
        assert!(TuningData::default().encode().is_empty());
        // Only a scale, only a map.
        for half in [
            TuningData {
                map: None,
                ..data.clone()
            },
            TuningData {
                scale: None,
                ..data
            },
        ] {
            assert_eq!(TuningData::decode(&half.encode()), Ok(half.clone()));
        }
    }

    #[test]
    fn a_hostile_tuning_section_is_refused() {
        let good = sample().encode();
        // Unknown flags, no flags.
        for flags in [0, 4, 0xFF] {
            let mut bad = good.clone();
            bad[0] = flags;
            assert!(TuningData::decode(&bad).is_err(), "{flags}");
        }
        // A degree that is no number.
        let mut nan = good.clone();
        let first_degree = 1 + 1 + usize::from(good[1]) + 2;
        nan[first_degree..first_degree + 8].copy_from_slice(&f64::NAN.to_le_bytes());
        assert!(TuningData::decode(&nan).is_err());
        // A degree count of zero.
        let mut none = good.clone();
        none[first_degree - 2] = 0;
        none[first_degree - 1] = 0;
        assert!(TuningData::decode(&none).is_err());
        // The reference key on an unmapped entry: decodes as bytes, refused as a tuning.
        let mut lost = sample();
        if let Some(map) = &mut lost.map {
            map.reference = 63;
        }
        assert!(TuningData::decode(&lost.encode()).is_err());
        // Bad UTF-8 in the description.
        let mut text = good;
        text[2] = 0xFF;
        assert!(TuningData::decode(&text).is_err());
    }
}
