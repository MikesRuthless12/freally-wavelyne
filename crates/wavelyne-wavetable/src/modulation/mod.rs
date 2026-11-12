//! ⛔⛔ **Modulation: sources, and the matrix that routes them** (TASK-669's seam).
//!
//! ## Applied at the control rate, sample-accurately at block edges
//!
//! Each voice re-reads its modulation every [`crate::TICK`] of **its own** samples — counted from
//! its first, never from the host's block — and every modulated value moves in a straight line
//! from one tick's reading to the next. So a block boundary is invisible to the sound: a voice
//! rendered one frame a block and 512 frames a block gives the same samples
//! (`wavelyne_dsp`'s `instruments_hold_their_shape`, and `modulation_is_the_same_at_every_block_size`
//! in the engine's tests).
//!
//! ## The parts
//!
//! - [`sources`]: every source by a stable id ([`sources::SourceId`]), with the ranges each later
//!   source family is reserved.
//! - [`envelope`]: the AHDSR (the first envelope drives the amp).
//! - [`lfo`]: the first LFO.
//! - [`matrix`]: up to [`matrix::MAX_SLOTS`] slots of source → destination, amount, a curve and
//!   an aux source; destinations are the modulatable controls by index
//!   ([`crate::params::ParamDef::modulatable`]).
//!
//! ## Adding a source (TASK-669)
//!
//! Give it an id in its family's reserved range in [`sources`], say whether it is per voice or
//! global and its polarity there, and compute its value where the engine asks
//! (`Voice::source_value` for a per-voice source, `Globals` for a global one). A matrix slot
//! naming an id that [`sources::SourceId::is_known`] does not know is refused when the state is
//! read, so nothing half-built can be routed.

pub mod envelope;
pub mod lfo;
pub mod matrix;
pub mod sources;

pub use envelope::{Envelope, EnvelopeTimes};
pub use lfo::{Lfo, LfoShape};
pub use matrix::{Matrix, Slot, MAX_SLOTS};
pub use sources::SourceId;
