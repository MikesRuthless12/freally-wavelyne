//! ⛔ **The sections each later builder owns** — one file each, every one empty until its
//! builder writes its reader. ⚠ Until then a section is accepted only empty: a blob that carries
//! content for a section this build cannot read is refused whole (`StateError::BadSection`).

/// Why a section was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionError;

/// ⛔ **A section not built yet**: accepts nothing, writes nothing. Its builder replaces the
/// `reserved_section!` line in their file with their own type, `decode` and `encode`.
macro_rules! reserved_section {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct $name;

        impl $name {
            /// ⛔ Reads its payload whole, or refuses it. Not built yet: only empty is whole.
            ///
            /// # Errors
            ///
            /// Any content at all.
            pub fn decode(bytes: &[u8]) -> Result<Self, super::SectionError> {
                if bytes.is_empty() {
                    Ok(Self)
                } else {
                    Err(super::SectionError)
                }
            }

            /// Its payload. Not built yet: nothing.
            #[must_use]
            pub fn encode(&self) -> Vec<u8> {
                Vec::new()
            }
        }
    };
}

pub(crate) use reserved_section;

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
pub use envelopes::Envelopes;
pub use granular::Granular;
pub use layers::Layers;
pub use lfos::Lfos;
pub use rack::Rack;
pub use sample::SampleZones;
pub use spectral::Spectral;
pub use tables::{Drawing, FormulaText, Recipe, Tables};
pub use tuning::TuningData;
