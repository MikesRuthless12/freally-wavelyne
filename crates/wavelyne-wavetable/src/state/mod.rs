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
//! - ⛔ **Refused whole**: a blob past [`MAX_BYTES`] (this device's own bound, the same number
//!   as the project's for any stock device's data, `wavelyne_project::chain::MAX_DEVICE_STATE`),
//!   a wrong magic, a version newer than [`VERSION`], a section length past the end, a tag this build
//!   does not know, a tag twice, bytes after the last section, or any section its own decoder
//!   refuses.
//! - ⚠ **Not for a table's samples**: a table of 256 frames is megabytes. It arrives as a file
//!   through a sample slot (`StockDevice::load_sample`), never in here.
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

/// ⛔ **The most bytes a blob may be** — this device's own reader's bound, and the same number
/// as the project's for any stock device's data (`wavelyne_project::chain::MAX_DEVICE_STATE`;
/// `wavelyne-app`'s `the_projects_bound_covers_every_readers_limit` holds the project's at or
/// above this one).
///
/// ▶ **64 KiB until 2026-11-16** (the gates of M12–M14). Nothing had added the sections up:
/// every editor of the synth's own at its fullest is 84,122 bytes ([`OWN_BYTES`]), and three
/// racks of sixteen Wavelyne EQs another 200,260, so a patch every editor allowed was turned
/// away as full. ⚠ Still a bound: every count and length inside is checked by its own section before it
/// is trusted, and a rack whose splitters' bands are filled with the widest devices passes this
/// and is refused in words (`wavelyne-app`'s
/// `a_patch_that_is_full_says_so_and_one_that_fits_is_written`).
///
/// ⚠ **A room carries less.** A device's data crosses a room as a JSON number array, three to
/// four characters a byte, in a message of at most 256 KiB
/// (`wavelyne_project::sync::MAX_MESSAGE_BYTES`): a patch past about 70 KiB is applied on the
/// machine that made it and is not sent, as a busy Wavelyne Shaper drawing already is.
pub const MAX_BYTES: usize = 512 * 1024;

/// ⛔ **The most the synth's own sections take together** — every section but the racks'
/// (`FXRK`), each editor as full as its own rules allow: 84,122 bytes today, held under this by
/// `every_editor_of_its_own_at_its_fullest_fits_with_the_racks_room_left`. ⚠ What is left of
/// [`MAX_BYTES`] is the racks', which host other devices and are full when the blob is.
pub const OWN_BYTES: usize = 96 * 1024;

// ⛔ The racks are left at least half of the blob, held as the constants are compiled.
const _: () = assert!(OWN_BYTES <= MAX_BYTES / 2);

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

    // ── The fullest patch ───────────────────────────────────────────────────

    use crate::modulation::matrix::{Shaping, MAX_SLOTS};
    use crate::modulation::mseg::{Mseg, Node as MsegNode, MAX_NODES as MSEG_NODES};
    use crate::modulation::shape::{Point, Shape, MAX_POINTS};
    use crate::params::PARAMS;
    use crate::table::edit::draw::{Mirror, Node as DrawNode, Path, MAX_NODES as DRAW_NODES};
    use crate::table::edit::formula::{Domain, MAX_TEXT};
    use crate::table::edit::morph::Morph;
    use crate::tuning::scala::{KeyboardMap, Scale, MAX_DEGREES, MAX_MAP};

    /// A drawn shape at its most points, nothing in it a default.
    fn fullest_shape() -> Shape {
        #[allow(clippy::cast_precision_loss)]
        let points = (0..MAX_POINTS)
            .map(|n| Point {
                t: n as f32 / (MAX_POINTS - 1) as f32,
                x: 0.5,
                y: -0.5,
                curve: 0.25,
                step: n % 2 == 0,
                bus: 1,
                bus_time: true,
            })
            .collect();
        Shape::new(points).expect("a sound shape")
    }

    /// ⛔ **Every editor of the synth's own, as full as its own rules allow** — the matrix's 64
    /// slots each shaped, all ten LFOs drawn and pathed, four multi-segment envelopes at their
    /// most nodes, every tracker and Curve Map drawn, the voice table, three recipes, twelve
    /// arpeggio patterns and twelve clips, each oscillator's slices and library layout, the three
    /// masks and a picture, a 512-degree scale under a 128-key map, both layers named. ⚠ The
    /// racks are empty: a rack hosts other devices, and its share is what [`OWN_BYTES`] leaves
    /// (`wavelyne-app`'s `three_racks_of_sixteen_of_the_heaviest_device_fit_in_what_is_left`).
    fn fullest_of_its_own() -> PatchState {
        let destinations: Vec<u16> = PARAMS
            .iter()
            .enumerate()
            .filter(|(_, param)| param.modulatable)
            .map(|(index, _)| u16::try_from(index).expect("small"))
            .collect();
        let slots: Vec<Slot> = (0..MAX_SLOTS)
            .map(|n| Slot {
                source: SourceId(8 + u16::try_from(n % 10).expect("small")),
                destination: destinations[n % destinations.len()],
                amount: 0.5,
                curve: -0.5,
                aux: SourceId::MACRO1,
                bipolar: false,
            })
            .collect();
        let shaping = vec![
            Shaping {
                unipolar: true,
                rectify: true,
                quantize: 4,
                rise: 1.0,
                fall: 2.0,
                aux_curve: 0.5,
                aux_invert: true,
                bypass: true,
                locked: true,
            };
            MAX_SLOTS
        ];
        let mseg = Mseg::new(
            0.5,
            vec![
                MsegNode {
                    duration: 0.1,
                    level: 0.5,
                    curve: 0.3,
                    setting: 0.5,
                    ..MsegNode::default()
                };
                MSEG_NODES
            ],
            0,
            u8::try_from(MSEG_NODES - 1).expect("small"),
        )
        .expect("a sound envelope");
        let recipe = Recipe {
            frames: 256,
            keys: (0..256).collect(),
            morph: Morph::Harmonic,
            formula: Some(FormulaText {
                domain: Domain::Samples,
                text: "x".repeat(MAX_TEXT),
            }),
            drawing: Some(Drawing {
                path: Path {
                    nodes: vec![DrawNode::at(0.5, 0.5); DRAW_NODES],
                },
                mirror: Mirror::Mirrored,
            }),
        };
        let pattern = Lane::ALL.iter().fold(Pattern::default(), |pattern, lane| {
            let values = vec![lane.range().1; arpeggios::MAX_STEPS];
            pattern.with(*lane, Steps::new(*lane, &values).expect("in range"))
        });
        let clip = Clip::new(
            clips::MAX_TICKS,
            (0..clips::MAX_NOTES)
                .map(|n| ClipNote {
                    start: u16::try_from(n * 40).expect("small"),
                    length: 24,
                    pitch: 36 + u8::try_from(n % 60).expect("small"),
                    velocity: 100,
                })
                .collect(),
        )
        .expect("a sound clip");
        let zone = sample::OscSample {
            root: 61.5,
            #[allow(clippy::cast_precision_loss)]
            slices: (1..=sample::MAX_SLICES)
                .map(|n| n as f32 / (sample::MAX_SLICES + 1) as f32)
                .collect(),
            operations: sample::Operations {
                fade_in: 0.1,
                fade_out: 0.1,
                normalise: true,
                reverse: true,
                trim_start: 0.1,
                trim_end: 0.9,
            },
            instrument: "i".repeat(sample::MAX_INSTRUMENT),
            layout: sample::Layout {
                step: 1,
                low: 0,
                high: 127,
                layers: sample::MAX_LAYERS,
                takes: sample::MAX_TAKES,
                hold: 8.0,
            },
        };
        #[allow(clippy::cast_precision_loss)]
        let scale = Scale::new(
            "a scale of the most degrees",
            (1..=MAX_DEGREES).map(|n| n as f64 * 2.5).collect(),
        )
        .expect("a sound scale");
        let map = KeyboardMap::new(
            (0, 127, 60, 69),
            440.0,
            u32::try_from(MAX_DEGREES).expect("small"),
            (0..MAX_MAP)
                .map(|n| Some(u16::try_from(n).expect("small")))
                .collect(),
        )
        .expect("a sound map");
        PatchState {
            matrix: Matrix::with_shaping(slots, shaping).expect("a sound matrix"),
            tables: Tables {
                recipes: [Some(recipe.clone()), Some(recipe.clone()), Some(recipe)],
            },
            lfos: Lfos {
                drawn: core::array::from_fn(|_| fullest_shape()),
                paths: core::array::from_fn(|_| fullest_shape()),
            },
            envelopes: Envelopes {
                msegs: core::array::from_fn(|_| Some(mseg.clone())),
                trackers: core::array::from_fn(|_| fullest_shape()),
                voice_table: vec![[0.5, -0.5]; VOICE_ROWS],
                warp_curves: core::array::from_fn(|_| core::array::from_fn(|_| fullest_shape())),
            },
            samples: SampleZones {
                oscillators: core::array::from_fn(|_| zone.clone()),
            },
            granular: Granular {
                xy_targets: core::array::from_fn(|n| destinations[n]),
            },
            spectral: Spectral {
                masks: [Some([255; MASK_POINTS]); 3],
                image: SpectralImage::new(
                    MAX_IMAGE_COLUMNS,
                    vec![9; MAX_IMAGE_COLUMNS * IMAGE_ROWS],
                ),
            },
            arpeggios: Arpeggios {
                patterns: [pattern; arpeggios::PATTERNS],
            },
            clips: Clips {
                clips: core::array::from_fn(|_| clip.clone()),
            },
            rack: Rack::default(),
            tuning: TuningData {
                scale: Some(scale),
                map: Some(map),
            },
            layers: Layers::new(&"a".repeat(32), &"b".repeat(32)).expect("two names"),
        }
    }

    /// ⛔⛔ **EVERYTHING THAT IS THE SYNTH'S OWN, AT ITS FULLEST, IS ONE PATCH THE SYNTH READS —
    /// WITH THE RACKS' ROOM LEFT** (the gates of M12–M14, 2026-11-16).
    ///
    /// ▶ Each section's own test held it to a share of the blob (a quarter, a seventh), and
    /// nothing added the shares up. Added up, every editor at its own limit came to 84,122
    /// bytes against a blob held to 65,536: ten LFOs drawn and pathed are 21,801 by themselves,
    /// the envelopes' section 19,895. So a patch every editor allowed was turned away whole as
    /// *"the synth's patch data is full"*, with nothing in the racks at all.
    ///
    /// ⚠ **A new section joins `fullest_of_its_own`**: this counts the sections written, so one
    /// added to [`SECTIONS`] and not filled here fails until it is.
    #[test]
    fn every_editor_of_its_own_at_its_fullest_fits_with_the_racks_room_left() {
        let patch = fullest_of_its_own();
        let blob = patch.encode();
        let written = usize::from(u16::from_le_bytes([blob[6], blob[7]]));
        assert_eq!(
            written,
            SECTIONS.len() - 1,
            "every section but the racks' is filled"
        );
        assert!(
            blob.len() <= OWN_BYTES,
            "the synth's own sections are {} bytes, past the {OWN_BYTES} they are held to",
            blob.len()
        );
        assert_eq!(
            PatchState::decode(&blob).map(|read| read == patch),
            Ok(true),
            "{} bytes of {MAX_BYTES}",
            blob.len()
        );
        // ⚠ And its scale and map build a tuning: the device refuses a patch whose do not.
        assert!(matches!(patch.tuning.tuning(), Ok(Some(_))));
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
