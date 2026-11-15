//! ⛔ **The sections each builder owns** — one file each, every one now read by its builder
//! (M14). ⚠ A section whose content its reader refuses is refused whole
//! (`StateError::BadSection`).

/// Why a section was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionError;

pub mod arpeggios;
pub mod clips;
mod envelopes;
pub mod granular;
mod layers;
mod lfos;
/// ⛔ `FXRK`: the effects racks' data — public for its modules, routes and bounds (TASK-671).
pub mod rack;
mod reader;
pub mod sample;
mod spectral;
mod tables;
mod tuning;

pub use arpeggios::{Arpeggios, Lane, Pattern, Steps};
pub use clips::{Clip, ClipNote, Clips};
pub use envelopes::{Envelopes, VOICE_ROWS};
pub use granular::Granular;
pub use layers::Layers;
pub use lfos::Lfos;
pub use rack::Rack;
pub use sample::SampleZones;
pub use spectral::{Spectral, SpectralImage, IMAGE_ROWS, MASK_POINTS, MAX_IMAGE_COLUMNS};
pub use tables::{Drawing, FormulaText, Recipe, Tables};
pub use tuning::TuningData;
