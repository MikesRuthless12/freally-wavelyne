//! `SPEC` — spectral mode's data (TASK-666): each oscillator's drawn mask, and the patch's image
//! read as a spectrum.
//!
//! ## The layout
//!
//! ```text
//! version: u8 (1)   present: u8 (bit n: oscillator n's mask; bit 7: the image)
//! each present mask, in oscillator order:  MASK_POINTS bytes
//! the image, if present:  columns: u8 (1 ..= MAX_IMAGE_COLUMNS)  then columns × IMAGE_ROWS bytes
//! ```
//!
//! ⛔ **Untrusted**, like the whole blob: read whole or refused — a version this build does not
//! write, a bit it does not know, a column count out of range, a byte short or a byte over. At
//! most `2 + 3 · 64 + 1 + 64 · 128` bytes (8,387): the image is the patch's own, at a resolution
//! a spectrum needs and no more, so it stays well inside the blob with everyone else's
//! (`crate::state::OWN_BYTES`).
//! ⚠ The image arrives here already read and reduced (`wavelyne_dsp`'s PNG reader); the blob
//! never holds a file.

use crate::OSCILLATORS;

/// Points in a drawn mask, spread over ten octaves around the spectral filter's cutoff.
pub const MASK_POINTS: usize = 64;

/// ⛔ Rows in an image: row `r` is harmonic `r + 1` of the note, bottom to top.
pub const IMAGE_ROWS: usize = 128;

/// ⛔ The most columns an image keeps: its time, left to right.
pub const MAX_IMAGE_COLUMNS: usize = 64;

/// The layout this build writes and reads.
const VERSION: u8 = 1;

/// The `present` bit that says an image follows.
const IMAGE_BIT: u8 = 0x80;

/// ⛔ **The patch's image, as a spectrum**: `columns` columns of [`IMAGE_ROWS`] brightnesses,
/// each `0 ..= 255` (0 is silence), column by column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpectralImage {
    /// How many columns, `1 ..= MAX_IMAGE_COLUMNS`.
    columns: usize,
    /// `columns × IMAGE_ROWS` brightnesses: column `c`'s rows at `c · IMAGE_ROWS ..`, harmonic 1
    /// first.
    data: Vec<u8>,
}

impl SpectralImage {
    /// ⛔ An image of `columns` columns from `data` (`columns × IMAGE_ROWS` bytes, column by
    /// column, harmonic 1 first); `None` for a count out of range or data of the wrong length.
    #[must_use]
    pub fn new(columns: usize, data: Vec<u8>) -> Option<Self> {
        ((1..=MAX_IMAGE_COLUMNS).contains(&columns) && data.len() == columns * IMAGE_ROWS)
            .then_some(Self { columns, data })
    }

    /// How many columns.
    #[must_use]
    pub const fn columns(&self) -> usize {
        self.columns
    }

    /// Column `column`'s [`IMAGE_ROWS`] brightnesses, harmonic 1 first; empty past the end.
    #[must_use]
    pub fn column(&self, column: usize) -> &[u8] {
        self.data
            .get(column * IMAGE_ROWS..(column + 1) * IMAGE_ROWS)
            .unwrap_or(&[])
    }
}

/// ⛔⛔ **Spectral mode's data.**
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spectral {
    /// Each oscillator's drawn mask: [`MASK_POINTS`] gains, `0 ..= 255` for silence to unity,
    /// low to high; `None` draws nothing (the Drawn Mask filter passes everything).
    pub masks: [Option<[u8; MASK_POINTS]>; OSCILLATORS],
    /// The patch's image, which any oscillator whose source is Image reads.
    pub image: Option<SpectralImage>,
}

impl Spectral {
    /// ⛔ **Reads its payload whole, or refuses it.** Empty is nothing drawn and no image.
    ///
    /// # Errors
    ///
    /// Anything not whole: see the module header.
    pub fn decode(bytes: &[u8]) -> Result<Self, super::SectionError> {
        if bytes.is_empty() {
            return Ok(Self::default());
        }
        let refuse = super::SectionError;
        let [version, present, rest @ ..] = bytes else {
            return Err(refuse);
        };
        if *version != VERSION || present & !(IMAGE_BIT | 0b111) != 0 {
            return Err(refuse);
        }
        let mut out = Self::default();
        let mut at = 0;
        for (oscillator, mask) in out.masks.iter_mut().enumerate() {
            if present & (1 << oscillator) != 0 {
                let points = rest.get(at..at + MASK_POINTS).ok_or(refuse)?;
                let mut drawn = [0; MASK_POINTS];
                drawn.copy_from_slice(points);
                *mask = Some(drawn);
                at += MASK_POINTS;
            }
        }
        if present & IMAGE_BIT != 0 {
            let columns = usize::from(*rest.get(at).ok_or(refuse)?);
            at += 1;
            let length = columns * IMAGE_ROWS;
            let data = rest.get(at..at + length).ok_or(refuse)?.to_vec();
            out.image = Some(SpectralImage::new(columns, data).ok_or(refuse)?);
            at += length;
        }
        if at != rest.len() || out == Self::default() {
            return Err(refuse);
        }
        Ok(out)
    }

    /// ⛔ Its payload; nothing at all for nothing drawn and no image.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        if *self == Self::default() {
            return Vec::new();
        }
        let mut present = 0_u8;
        for (oscillator, mask) in self.masks.iter().enumerate() {
            if mask.is_some() {
                present |= 1 << oscillator;
            }
        }
        if self.image.is_some() {
            present |= IMAGE_BIT;
        }
        let mut out = vec![VERSION, present];
        for mask in self.masks.iter().flatten() {
            out.extend_from_slice(mask);
        }
        if let Some(image) = &self.image {
            out.push(u8::try_from(image.columns).unwrap_or(0));
            out.extend_from_slice(&image.data);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> Spectral {
        let mut mask = [0_u8; MASK_POINTS];
        for (point, value) in mask.iter_mut().enumerate() {
            *value = u8::try_from(point * 4).expect("small");
        }
        let data: Vec<u8> = (0..3 * IMAGE_ROWS)
            .map(|n| u8::try_from(n % 251).expect("small"))
            .collect();
        Spectral {
            masks: [Some(mask), None, Some([255; MASK_POINTS])],
            image: SpectralImage::new(3, data),
        }
    }

    #[test]
    fn spectral_data_round_trips_and_nothing_writes_nothing() {
        let state = full();
        let bytes = state.encode();
        assert_eq!(bytes.len(), 2 + 2 * MASK_POINTS + 1 + 3 * IMAGE_ROWS);
        assert_eq!(Spectral::decode(&bytes), Ok(state));
        assert!(Spectral::default().encode().is_empty());
        assert_eq!(Spectral::decode(&[]), Ok(Spectral::default()));
        // Only a mask; only an image.
        let mask = Spectral {
            masks: [None, Some([7; MASK_POINTS]), None],
            image: None,
        };
        assert_eq!(Spectral::decode(&mask.encode()), Ok(mask));
        let image = Spectral {
            image: SpectralImage::new(MAX_IMAGE_COLUMNS, vec![9; MAX_IMAGE_COLUMNS * IMAGE_ROWS]),
            ..Spectral::default()
        };
        let bytes = image.encode();
        assert_eq!(Spectral::decode(&bytes), Ok(image));
        // ⚠ The largest it can be stays far inside the blob.
        assert!(2 + 3 * MASK_POINTS + bytes.len() < crate::state::MAX_BYTES / 7);
    }

    #[test]
    fn a_hostile_spectral_section_is_refused_whole() {
        let good = full().encode();
        for cut in 1..good.len() {
            assert!(Spectral::decode(&good[..cut]).is_err(), "cut at {cut}");
        }
        let mut long = good.clone();
        long.push(0);
        assert!(Spectral::decode(&long).is_err());
        let mut version = good.clone();
        version[0] = 2;
        assert!(Spectral::decode(&version).is_err());
        let mut unknown = good.clone();
        unknown[1] |= 0x10;
        assert!(Spectral::decode(&unknown).is_err());
        // A column count of zero, and one past the most.
        let at = 2 + 2 * MASK_POINTS;
        for columns in [0_u8, 65, 255] {
            let mut bad = good.clone();
            bad[at] = columns;
            assert!(Spectral::decode(&bad).is_err(), "{columns} columns");
        }
        // A header saying nothing is there: refused, since nothing is written as nothing.
        assert!(Spectral::decode(&[VERSION, 0]).is_err());
        // An image of the wrong length is not an image.
        assert!(SpectralImage::new(2, vec![0; IMAGE_ROWS]).is_none());
        assert!(SpectralImage::new(0, Vec::new()).is_none());
        let image = SpectralImage::new(2, vec![1; 2 * IMAGE_ROWS]).expect("whole");
        assert_eq!(image.column(1).len(), IMAGE_ROWS);
        assert!(image.column(2).is_empty());
    }
}
