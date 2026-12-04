//! A cursor over a section's payload that refuses to read past its end — the note stage's and
//! the tuning's sections share it (TASK-670, TASK-672).

use super::SectionError;

/// ⛔ Reads little-endian numbers from a payload; every read past the end is a refusal.
pub(super) struct Reader<'a> {
    /// The payload.
    bytes: &'a [u8],
    /// Where the next read starts.
    at: usize,
}

impl<'a> Reader<'a> {
    /// A reader at the payload's start.
    pub(super) const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    /// The next `count` bytes.
    pub(super) fn take(&mut self, count: usize) -> Result<&'a [u8], SectionError> {
        let end = self.at.checked_add(count).ok_or(SectionError)?;
        let slice = self.bytes.get(self.at..end).ok_or(SectionError)?;
        self.at = end;
        Ok(slice)
    }

    /// One byte.
    pub(super) fn u8(&mut self) -> Result<u8, SectionError> {
        Ok(self.take(1)?[0])
    }

    /// A `u16`.
    pub(super) fn u16(&mut self) -> Result<u16, SectionError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    /// An `i16`.
    pub(super) fn i16(&mut self) -> Result<i16, SectionError> {
        let b = self.take(2)?;
        Ok(i16::from_le_bytes([b[0], b[1]]))
    }

    /// An `f64`.
    pub(super) fn f64(&mut self) -> Result<f64, SectionError> {
        let b = self.take(8)?;
        let mut raw = [0; 8];
        raw.copy_from_slice(b);
        Ok(f64::from_le_bytes(raw))
    }

    /// ⛔ Whether every byte was read — a section with bytes left over is not whole.
    pub(super) const fn finished(&self) -> bool {
        self.at == self.bytes.len()
    }
}
