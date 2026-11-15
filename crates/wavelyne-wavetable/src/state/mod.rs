//! ⛔⛔ **The patch's own data — one versioned, bounds-checked blob** (`StockDevice::load_state`).
//!
//! ▶ What a control cannot hold — the modulation matrix, drawn shapes, patterns, clips, a rack, a
//! tuning — rides beside the controls in the project's `Device::state`. ⛔ **It is untrusted**
//! (a `.wavelyne` file, a room peer): [`PatchState::decode`] reads the whole blob or refuses it,
//! and the device keeps what it had.
//!
//! ## The layout
//!
//! ```text
//! "OSWT"  version: u16 LE  sections: u16 LE
//! then, per section:  tag: [u8; 4]  length: u32 LE  payload: length bytes
//! ```
//!
//! - **One section per builder**, each its own type in its own file here, so eight builders never
//!   edit the same lines ([`SECTIONS`] is the map). A section with nothing in it is not written.
//! - ⛔ **Refused whole**: a blob past [`MAX_BYTES`] (this device's own bound; the project's,
//!   `wavelyne_project::chain::MAX_DEVICE_STATE`, is only the edge's and is larger), a wrong
//!   magic, a version newer than [`VERSION`], a section length past the end, a tag this build
//!   does not know, a tag twice, bytes after the last section, or any section its own decoder
//!   refuses.
//! - ⚠ **Not for a table's samples**: 64 KiB is two frames. A table arrives as a file through a
//!   sample slot (`StockDevice::load_sample`), never in here.
//!
//! ## Adding to a section (each builder)
//!
//! Your section's file defines its type, its `decode` (refusing anything not whole, every count
//! and length bounded before it is trusted) and `encode`. Raise [`VERSION`] only if a blob your
//! build writes could be misread by an older one; an older blob must still read.

mod sections;

/// ⛔ The effects racks' data: [`Rack`]'s chains, modules and routes (TASK-671).
pub use sections::rack;
pub use sections::{
    Arpeggios, Clip, ClipNote, Clips, Drawing, Envelopes, FormulaText, Granular, Lane, Layers,
    Lfos, Pattern, Rack, Recipe, SampleZones, SectionError, Spectral, SpectralImage, Steps, Tables,
    TuningData, IMAGE_ROWS, MASK_POINTS, MAX_IMAGE_COLUMNS, VOICE_ROWS,
};

/// ⛔ The arpeggiator's and the clip sequencer's sections, with their bounds (TASK-670).
pub use sections::{arpeggios, clips};

/// ⛔ `SMPL`'s own types (TASK-664): an oscillator's root, slices, operations and library
/// multisample layout.
pub use sections::sample;

/// ⛔ `GRAN`'s own types (TASK-665).
pub use sections::granular;

use crate::modulation::Matrix;

/// The four bytes a blob starts with.
pub const MAGIC: [u8; 4] = *b"OSWT";

/// ⛔ The newest layout this build writes and reads.
pub const VERSION: u16 = 1;

/// ⛔ The most bytes a blob may be — this device's own reader's bound. ⚠ Not the project's:
/// `wavelyne_project::chain::MAX_DEVICE_STATE` is the edge's bound against a file claiming
/// megabytes (512 KiB since 2026-11-15, for Wavelyne Shaper), and a block between the two is
/// refused here, never trusted.
pub const MAX_BYTES: usize = 64 * 1024;

/// Why a blob was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateError {
    /// Past [`MAX_BYTES`].
    TooLarge,
    /// Not this device's data.
    BadMagic,
    /// Written by a newer build.
    NewerVersion(u16),
    /// Shorter than its own lengths say.
    Truncated,
    /// A section this build does not know.
    UnknownSection([u8; 4]),
    /// A section twice.
    Duplicate([u8; 4]),
    /// Bytes after the last section.
    Trailing,
    /// A section that its own reader refused.
    BadSection([u8; 4]),
}

/// ⛔ The sections, by tag, and who owns each.
pub const SECTIONS: [([u8; 4], &str); 12] = [
    (*b"MTRX", "the modulation matrix (core; TASK-669 grows it)"),
    (*b"TBLS", "the wavetable editor's data (TASK-663)"),
    (*b"LFOS", "drawn LFO shapes and paths (TASK-669)"),
    (
        *b"ENVS",
        "envelope curves, the multi-segment envelope (TASK-669), the Curve Maps (TASK-674)",
    ),
    (
        *b"SMPL",
        "sample and multisample zones and loops (TASK-664)",
    ),
    (*b"GRAN", "granular mode's data (TASK-665)"),
    (
        *b"SPEC",
        "spectral mode's data: masks, an image's spectrum (TASK-666)",
    ),
    (*b"ARPS", "the arpeggiator's patterns (TASK-670)"),
    (*b"CLIP", "the clip sequencer's clips (TASK-670)"),
    (
        *b"FXRK",
        "the effects racks: devices, their controls and data (TASK-671)",
    ),
    (*b"TUNE", "a Scala scale and KBM map (TASK-672)"),
    (*b"LAYR", "the two layers' split and stack (TASK-672)"),
];

/// ⛔⛔ **Everything the blob carries.**
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PatchState {
    /// The modulation matrix.
    pub matrix: Matrix,
    /// The editor's data.
    pub tables: Tables,
    /// Drawn LFO shapes.
    pub lfos: Lfos,
    /// Envelope curves.
    pub envelopes: Envelopes,
    /// Sample zones.
    pub samples: SampleZones,
    /// Granular data.
    pub granular: Granular,
    /// Spectral data.
    pub spectral: Spectral,
    /// Arpeggio patterns.
    pub arpeggios: Arpeggios,
    /// Clips.
    pub clips: Clips,
    /// The racks.
    pub rack: Rack,
    /// A tuning.
    pub tuning: TuningData,
    /// The layers.
    pub layers: Layers,
}

/// Read a little-endian `u16` at `at`, or refuse.
fn u16_at(bytes: &[u8], at: usize) -> Result<u16, StateError> {
    bytes
        .get(at..at + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .ok_or(StateError::Truncated)
}

/// Read a little-endian `u32` at `at`, or refuse.
fn u32_at(bytes: &[u8], at: usize) -> Result<u32, StateError> {
    bytes
        .get(at..at + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or(StateError::Truncated)
}

impl PatchState {
    /// ⛔⛔ **Read a blob whole, or refuse it.** An empty blob is the default patch.
    ///
    /// # Errors
    ///
    /// The first thing that is not whole — see [`StateError`].
    pub fn decode(bytes: &[u8]) -> Result<Self, StateError> {
        if bytes.is_empty() {
            return Ok(Self::default());
        }
        if bytes.len() > MAX_BYTES {
            return Err(StateError::TooLarge);
        }
        if bytes.get(..4) != Some(&MAGIC[..]) {
            return Err(StateError::BadMagic);
        }
        let version = u16_at(bytes, 4)?;
        if version == 0 || version > VERSION {
            return Err(StateError::NewerVersion(version));
        }
        let count = usize::from(u16_at(bytes, 6)?);
        if count > SECTIONS.len() {
            return Err(StateError::Truncated);
        }
        let mut state = Self::default();
        let mut seen = [false; SECTIONS.len()];
        let mut at = 8;
        for _ in 0..count {
            let tag: [u8; 4] = bytes
                .get(at..at + 4)
                .and_then(|b| b.try_into().ok())
                .ok_or(StateError::Truncated)?;
            let length =
                usize::try_from(u32_at(bytes, at + 4)?).map_err(|_| StateError::Truncated)?;
            let start = at + 8;
            let end = start.checked_add(length).ok_or(StateError::Truncated)?;
            let payload = bytes.get(start..end).ok_or(StateError::Truncated)?;
            let which = SECTIONS
                .iter()
                .position(|(known, _)| *known == tag)
                .ok_or(StateError::UnknownSection(tag))?;
            if seen[which] {
                return Err(StateError::Duplicate(tag));
            }
            seen[which] = true;
            let bad = |_| StateError::BadSection(tag);
            match &tag {
                b"MTRX" => {
                    state.matrix =
                        Matrix::decode(payload).map_err(|_| StateError::BadSection(tag))?
                }
                b"TBLS" => state.tables = Tables::decode(payload).map_err(bad)?,
                b"LFOS" => state.lfos = Lfos::decode(payload).map_err(bad)?,
                b"ENVS" => state.envelopes = Envelopes::decode(payload).map_err(bad)?,
                b"SMPL" => state.samples = SampleZones::decode(payload).map_err(bad)?,
                b"GRAN" => state.granular = Granular::decode(payload).map_err(bad)?,
                b"SPEC" => state.spectral = Spectral::decode(payload).map_err(bad)?,
                b"ARPS" => state.arpeggios = Arpeggios::decode(payload).map_err(bad)?,
                b"CLIP" => state.clips = Clips::decode(payload).map_err(bad)?,
                b"FXRK" => state.rack = Rack::decode(payload).map_err(bad)?,
                b"TUNE" => state.tuning = TuningData::decode(payload).map_err(bad)?,
                b"LAYR" => state.layers = Layers::decode(payload).map_err(bad)?,
                _ => return Err(StateError::UnknownSection(tag)),
            }
            at = end;
        }
        if at != bytes.len() {
            return Err(StateError::Trailing);
        }
        Ok(state)
    }

    /// ⛔ **The blob.** Only the sections with something in them are written.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut sections: Vec<([u8; 4], Vec<u8>)> = Vec::new();
        let mut push = |tag: &[u8; 4], payload: Vec<u8>| {
            if !payload.is_empty() {
                sections.push((*tag, payload));
            }
        };
        push(b"MTRX", self.matrix.encode());
        push(b"TBLS", self.tables.encode());
        push(b"LFOS", self.lfos.encode());
        push(b"ENVS", self.envelopes.encode());
        push(b"SMPL", self.samples.encode());
        push(b"GRAN", self.granular.encode());
        push(b"SPEC", self.spectral.encode());
        push(b"ARPS", self.arpeggios.encode());
        push(b"CLIP", self.clips.encode());
        push(b"FXRK", self.rack.encode());
        push(b"TUNE", self.tuning.encode());
        push(b"LAYR", self.layers.encode());
        let mut out = Vec::new();
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&u16::try_from(sections.len()).unwrap_or(0).to_le_bytes());
        for (tag, payload) in sections {
            out.extend_from_slice(&tag);
            out.extend_from_slice(&u32::try_from(payload.len()).unwrap_or(0).to_le_bytes());
            out.extend_from_slice(&payload);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modulation::{Slot, SourceId};
    use crate::params::filter;

    fn with_matrix() -> PatchState {
        let cutoff = u16::try_from(filter::index(0, filter::CUTOFF)).expect("small");
        PatchState {
            matrix: Matrix::new(vec![Slot {
                source: SourceId::ENV1,
                destination: cutoff,
                amount: 0.5,
                curve: 0.0,
                aux: SourceId::NONE,
                bipolar: false,
            }])
            .expect("sound"),
            ..PatchState::default()
        }
    }

    #[test]
    fn a_patch_round_trips_through_its_blob() {
        let state = with_matrix();
        let bytes = state.encode();
        assert_eq!(&bytes[..4], b"OSWT");
        assert_eq!(PatchState::decode(&bytes), Ok(state));
        assert_eq!(PatchState::decode(&[]), Ok(PatchState::default()));
        // The default writes no sections.
        assert_eq!(PatchState::default().encode().len(), 8);
    }

    #[test]
    fn a_hostile_blob_is_refused_whole() {
        let good = with_matrix().encode();
        // Every truncation.
        for cut in 1..good.len() {
            assert!(PatchState::decode(&good[..cut]).is_err(), "cut at {cut}");
        }
        // Trailing bytes.
        let mut long = good.clone();
        long.push(0);
        assert_eq!(PatchState::decode(&long), Err(StateError::Trailing));
        // A wrong magic, a newer version, version zero.
        let mut magic = good.clone();
        magic[0] = b'X';
        assert_eq!(PatchState::decode(&magic), Err(StateError::BadMagic));
        let mut newer = good.clone();
        newer[4] = 2;
        assert_eq!(PatchState::decode(&newer), Err(StateError::NewerVersion(2)));
        let mut zero = good.clone();
        zero[4] = 0;
        assert!(PatchState::decode(&zero).is_err());
        // A length past the end.
        let mut length = good.clone();
        length[12] = 0xFF;
        length[13] = 0xFF;
        assert_eq!(PatchState::decode(&length), Err(StateError::Truncated));
        // An unknown tag.
        let mut tag = good.clone();
        tag[8] = b'Z';
        assert!(matches!(
            PatchState::decode(&tag),
            Err(StateError::UnknownSection(_))
        ));
        // A section twice.
        let section = good[8..].to_vec();
        let mut twice = good[..8].to_vec();
        twice[6] = 2;
        twice.extend_from_slice(&section);
        twice.extend_from_slice(&section);
        assert_eq!(
            PatchState::decode(&twice),
            Err(StateError::Duplicate(*b"MTRX"))
        );
        // A section its own reader refuses: a matrix slot routed nowhere.
        let mut bad = good.clone();
        bad[18] = 0xFF;
        bad[19] = 0xFF;
        assert_eq!(
            PatchState::decode(&bad),
            Err(StateError::BadSection(*b"MTRX"))
        );
        // Past the size bound.
        assert_eq!(
            PatchState::decode(&vec![0; MAX_BYTES + 1]),
            Err(StateError::TooLarge)
        );
        // A count beyond the sections there are.
        let mut count = good;
        count[6] = 200;
        assert!(PatchState::decode(&count).is_err());
    }

    #[test]
    fn a_reserved_section_with_content_is_refused_until_its_builder_reads_it() {
        let mut bytes = PatchState::default().encode();
        bytes[6] = 1;
        bytes.extend_from_slice(b"TUNE");
        bytes.extend_from_slice(&3_u32.to_le_bytes());
        bytes.extend_from_slice(&[1, 2, 3]);
        assert_eq!(
            PatchState::decode(&bytes),
            Err(StateError::BadSection(*b"TUNE"))
        );
    }
}
