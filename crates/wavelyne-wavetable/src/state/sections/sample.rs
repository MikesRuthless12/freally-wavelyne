//! `SMPL` — each oscillator's sample data the controls cannot hold (TASK-664): its root note,
//! its slices, the non-destructive operations on it, and the instrument from MIDI Master's
//! library its multisample is rendered from, with that multisample's layout.
//!
//! ⛔ **Never the samples themselves**: a sample arrives through the oscillator's file slot, and
//! a library multisample is rendered from its instrument's id off the audio thread.
//!
//! ## The payload
//!
//! ```text
//! version: u8 (1)   then three oscillators, each:
//!   flags: u8 (bit 0 normalise, bit 1 reverse)
//!   root: f32 (a MIDI note, 0–127, fractional for a detuned recording)
//!   fade_in: f32   fade_out: f32   (seconds, 0–10)
//!   trim_start: f32   trim_end: f32   (shares of the file, 0 ≤ start < end ≤ 1)
//!   slices: u16, then each slice's start: f32 (0–1, rising)
//!   instrument: u8 length, then its id's bytes (printable ASCII)
//!   step: u8 (1–12)  low: u8  high: u8 (0–127, low ≤ high)  layers: u8 (1–4)  takes: u8 (1–4)
//!   hold: f32 (seconds a library note is held, 0.25–8)
//! ```
//!
//! ⛔ Read whole or refused: every count and length bounded before it is trusted, every number
//! finite and in range, the slices rising, nothing left over.

use super::SectionError;
use crate::OSCILLATORS;

/// The payload's own layout version.
const VERSION: u8 = 1;
/// ⛔ The most slices one sample holds.
pub const MAX_SLICES: usize = 256;
/// ⛔ The longest instrument id.
pub const MAX_INSTRUMENT: usize = 128;
/// The longest fade, in seconds.
pub const MAX_FADE: f32 = 10.0;
/// The most velocity layers and the most takes (round robins) a library multisample renders.
pub const MAX_LAYERS: u8 = 4;
/// See [`MAX_LAYERS`].
pub const MAX_TAKES: u8 = 4;
/// The shortest and the longest a library note is held for its render, in seconds.
pub const HOLD_RANGE: (f32, f32) = (0.25, 8.0);

/// ⛔ **The multisample a library instrument is rendered into**: a zone every `step` semitones
/// from `low` to `high`, `layers` velocity layers, `takes` round robins each, every note held
/// `hold` seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// Semitones between zones' roots, 1–12.
    pub step: u8,
    /// The lowest zone's root.
    pub low: u8,
    /// The highest a zone's root may be.
    pub high: u8,
    /// Velocity layers, 1–4.
    pub layers: u8,
    /// Takes of each zone, 1–4 — what a round robin alternates between.
    pub takes: u8,
    /// How long each note is held for its render, in seconds.
    pub hold: f32,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            step: 4,
            low: 24,
            high: 108,
            layers: 2,
            takes: 1,
            hold: 2.0,
        }
    }
}

impl Layout {
    /// Every zone root it renders, lowest first.
    pub fn roots(&self) -> impl Iterator<Item = u8> + '_ {
        let step = usize::from(self.step.max(1));
        (self.low..=self.high.max(self.low)).step_by(step)
    }

    /// Whether every field is in its range.
    #[must_use]
    pub fn is_sound(&self) -> bool {
        (1..=12).contains(&self.step)
            && self.low <= self.high
            && self.high <= 127
            && (1..=MAX_LAYERS).contains(&self.layers)
            && (1..=MAX_TAKES).contains(&self.takes)
            && self.hold.is_finite()
            && (HOLD_RANGE.0..=HOLD_RANGE.1).contains(&self.hold)
    }
}

/// ⛔ **The non-destructive operations** on an oscillator's sample — applied to a copy off the
/// audio thread, the file itself never touched.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Operations {
    /// Seconds faded in at the start.
    pub fade_in: f32,
    /// Seconds faded out at the end.
    pub fade_out: f32,
    /// Raised (or lowered) so its peak is full scale.
    pub normalise: bool,
    /// Played back to front.
    pub reverse: bool,
    /// ⛔ Where the file is cut to start, a share of it — "trim to the markers": the face
    /// writes the region's markers here and sets the markers back to the whole of what is left.
    pub trim_start: f32,
    /// Where it is cut to end.
    pub trim_end: f32,
}

impl Default for Operations {
    fn default() -> Self {
        Self {
            fade_in: 0.0,
            fade_out: 0.0,
            normalise: false,
            reverse: false,
            trim_start: 0.0,
            trim_end: 1.0,
        }
    }
}

impl Operations {
    /// Whether it changes nothing.
    #[must_use]
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }
}

/// ⛔ **One oscillator's sample data.**
#[derive(Clone, Debug, PartialEq)]
pub struct OscSample {
    /// The note the sample sounds at its own speed (a MIDI note; fractional for a recording
    /// that is a little sharp or flat).
    pub root: f32,
    /// Where each slice starts, a share of the sample, rising.
    pub slices: Vec<f32>,
    /// The operations on it.
    pub operations: Operations,
    /// ⛔ The library instrument its multisample is rendered from — a factory type id, or
    /// empty for none.
    pub instrument: String,
    /// How that multisample is laid out.
    pub layout: Layout,
}

impl Default for OscSample {
    fn default() -> Self {
        Self {
            root: 60.0,
            slices: Vec::new(),
            operations: Operations::default(),
            instrument: String::new(),
            layout: Layout::default(),
        }
    }
}

/// ⛔ **Every oscillator's sample data** — the `SMPL` section.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SampleZones {
    /// One per main oscillator.
    pub oscillators: [OscSample; OSCILLATORS],
}

/// A cursor over a payload that refuses to read past its end.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], SectionError> {
        let end = self.at.checked_add(count).ok_or(SectionError)?;
        let taken = self.bytes.get(self.at..end).ok_or(SectionError)?;
        self.at = end;
        Ok(taken)
    }

    fn u8(&mut self) -> Result<u8, SectionError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, SectionError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn f32(&mut self) -> Result<f32, SectionError> {
        let b = self.take(4)?;
        let value = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        if value.is_finite() {
            Ok(value)
        } else {
            Err(SectionError)
        }
    }
}

/// Whether `text` is a type id this section may carry: printable ASCII, no spaces.
fn sound_id(text: &[u8]) -> bool {
    text.iter().all(|byte| byte.is_ascii_graphic())
}

impl OscSample {
    fn read(reader: &mut Reader<'_>) -> Result<Self, SectionError> {
        let flags = reader.u8()?;
        if flags & !0b11 != 0 {
            return Err(SectionError);
        }
        let root = reader.f32()?;
        let fade_in = reader.f32()?;
        let fade_out = reader.f32()?;
        let trim_start = reader.f32()?;
        let trim_end = reader.f32()?;
        if !(0.0..=127.0).contains(&root)
            || !(0.0..=MAX_FADE).contains(&fade_in)
            || !(0.0..=MAX_FADE).contains(&fade_out)
            || !(0.0..=1.0).contains(&trim_start)
            || !(0.0..=1.0).contains(&trim_end)
            || trim_start >= trim_end
        {
            return Err(SectionError);
        }
        let count = usize::from(reader.u16()?);
        if count > MAX_SLICES {
            return Err(SectionError);
        }
        let mut slices = Vec::with_capacity(count);
        for _ in 0..count {
            let start = reader.f32()?;
            if !(0.0..=1.0).contains(&start) || slices.last().is_some_and(|last| *last >= start) {
                return Err(SectionError);
            }
            slices.push(start);
        }
        let length = usize::from(reader.u8()?);
        if length > MAX_INSTRUMENT {
            return Err(SectionError);
        }
        let text = reader.take(length)?;
        if !sound_id(text) {
            return Err(SectionError);
        }
        let instrument = String::from_utf8(text.to_vec()).map_err(|_| SectionError)?;
        let layout = Layout {
            step: reader.u8()?,
            low: reader.u8()?,
            high: reader.u8()?,
            layers: reader.u8()?,
            takes: reader.u8()?,
            hold: reader.f32()?,
        };
        if !layout.is_sound() {
            return Err(SectionError);
        }
        Ok(Self {
            root,
            slices,
            operations: Operations {
                fade_in,
                fade_out,
                normalise: flags & 1 != 0,
                reverse: flags & 2 != 0,
                trim_start,
                trim_end,
            },
            instrument,
            layout,
        })
    }

    fn write(&self, out: &mut Vec<u8>) {
        let ops = &self.operations;
        let flags = u8::from(ops.normalise) | (u8::from(ops.reverse) << 1);
        out.push(flags);
        out.extend_from_slice(&self.root.to_le_bytes());
        out.extend_from_slice(&ops.fade_in.to_le_bytes());
        out.extend_from_slice(&ops.fade_out.to_le_bytes());
        out.extend_from_slice(&ops.trim_start.to_le_bytes());
        out.extend_from_slice(&ops.trim_end.to_le_bytes());
        let slices = &self.slices[..self.slices.len().min(MAX_SLICES)];
        out.extend_from_slice(&u16::try_from(slices.len()).unwrap_or(0).to_le_bytes());
        for start in slices {
            out.extend_from_slice(&start.to_le_bytes());
        }
        let id = &self.instrument.as_bytes()[..self.instrument.len().min(MAX_INSTRUMENT)];
        out.push(u8::try_from(id.len()).unwrap_or(0));
        out.extend_from_slice(id);
        let layout = &self.layout;
        out.extend_from_slice(&[
            layout.step,
            layout.low,
            layout.high,
            layout.layers,
            layout.takes,
        ]);
        out.extend_from_slice(&layout.hold.to_le_bytes());
    }
}

impl SampleZones {
    /// ⛔ Reads its payload whole, or refuses it. Empty is every oscillator at its default.
    ///
    /// # Errors
    ///
    /// Anything not whole: a wrong version, a count or length past its bound, a number not
    /// finite or out of its range, slices not rising, an id not printable ASCII, bytes left
    /// over.
    pub fn decode(bytes: &[u8]) -> Result<Self, SectionError> {
        if bytes.is_empty() {
            return Ok(Self::default());
        }
        let mut reader = Reader { bytes, at: 0 };
        if reader.u8()? != VERSION {
            return Err(SectionError);
        }
        let mut zones = Self::default();
        for oscillator in &mut zones.oscillators {
            *oscillator = OscSample::read(&mut reader)?;
        }
        if reader.at != bytes.len() {
            return Err(SectionError);
        }
        Ok(zones)
    }

    /// Its payload; nothing when every oscillator is at its default.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        if *self == Self::default() {
            return Vec::new();
        }
        let mut out = vec![VERSION];
        for oscillator in &self.oscillators {
            oscillator.write(&mut out);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn busy() -> SampleZones {
        let mut zones = SampleZones::default();
        zones.oscillators[0] = OscSample {
            root: 57.5,
            slices: vec![0.0, 0.25, 0.5, 0.875],
            operations: Operations {
                fade_in: 0.01,
                fade_out: 0.2,
                normalise: true,
                reverse: false,
                trim_start: 0.125,
                trim_end: 0.75,
            },
            instrument: "factory.cello".to_owned(),
            layout: Layout {
                step: 4,
                low: 36,
                high: 96,
                layers: 3,
                takes: 2,
                hold: 1.5,
            },
        };
        zones.oscillators[2].root = 48.0;
        zones
    }

    #[test]
    fn a_sample_section_round_trips_and_the_default_writes_nothing() {
        let zones = busy();
        assert_eq!(SampleZones::decode(&zones.encode()), Ok(zones));
        assert!(SampleZones::default().encode().is_empty());
        assert_eq!(SampleZones::decode(&[]), Ok(SampleZones::default()));
    }

    #[test]
    fn every_truncation_and_every_hostile_field_is_refused() {
        let good = busy().encode();
        for cut in 1..good.len() {
            assert!(SampleZones::decode(&good[..cut]).is_err(), "cut at {cut}");
        }
        let mut long = good.clone();
        long.push(0);
        assert!(SampleZones::decode(&long).is_err(), "bytes left over");
        let mut version = good.clone();
        version[0] = 9;
        assert!(SampleZones::decode(&version).is_err(), "a newer layout");
        let mut flags = good.clone();
        flags[1] = 0x80;
        assert!(SampleZones::decode(&flags).is_err(), "an unknown flag");
        // The root (bytes 2..6) not a number, then past the keyboard.
        let mut root = good.clone();
        root[2..6].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(SampleZones::decode(&root).is_err());
        root[2..6].copy_from_slice(&200.0_f32.to_le_bytes());
        assert!(SampleZones::decode(&root).is_err());
        // A trim that ends before it starts.
        let mut trim = busy();
        trim.oscillators[0].operations.trim_start = 0.8;
        assert!(SampleZones::decode(&trim.encode()).is_err());
        // A slice count past the bound.
        let mut count = good.clone();
        count[22..24].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(SampleZones::decode(&count).is_err());
        // Slices that do not rise.
        let mut falling = busy();
        falling.oscillators[0].slices = vec![0.5, 0.25];
        assert!(SampleZones::decode(&falling.encode()).is_err());
        // An id that is not printable ASCII.
        let mut id = busy();
        id.oscillators[0].instrument = "factory.cel\u{7}lo".to_owned();
        assert!(SampleZones::decode(&id.encode()).is_err());
        // A layout out of range.
        let mut layout = busy();
        layout.oscillators[0].layout.layers = 9;
        assert!(SampleZones::decode(&layout.encode()).is_err());
        layout.oscillators[0].layout = Layout {
            low: 90,
            high: 30,
            ..Layout::default()
        };
        assert!(SampleZones::decode(&layout.encode()).is_err());
    }

    #[test]
    fn a_layout_names_its_roots() {
        let layout = Layout {
            step: 12,
            low: 36,
            high: 72,
            ..Layout::default()
        };
        assert_eq!(layout.roots().collect::<Vec<_>>(), vec![36, 48, 60, 72]);
        assert!(Layout::default().is_sound());
    }
}
