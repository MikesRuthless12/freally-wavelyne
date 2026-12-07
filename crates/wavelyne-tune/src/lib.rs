//! Wavelyne's Tune (from Freally Takelight, remade in Wavelyne): pitch detection, correction,
//! shifting, key.
//!
//! - [`detect`] reads the voice's period every few milliseconds through Freally
//!   MIDI Master's shared pitch tracker (`freally-extract`, pinned to a tag:
//!   consume, never fork), and says whether it is voiced.
//! - [`correct`] turns the pitch sung into the shift wanted: the key's nearest
//!   note, the retune speed, humanize and flex ([`scale`] holds the keys).
//! - [`key`] and [`sidechain`] were Auto Key and the sidechain key: ⛔ taken out 2026-12-05
//!   (no key named from audio; each file says why).
//! - [`marks`] and [`psola`] re-pitch the voice by TD-PSOLA with its formants
//!   kept — or moved, for the Shifter.
//! - [`modes`] is Mix and Tracking: the latency each reports and the grain each
//!   cuts.
//! - [`tuner`] is all of it together, sample in, sample out: [`Repitch`]
//!   (read, stepped, re-pitched: the Shifter's whole road) and [`Tuner`].
//! - [`corpus`] is the synthetic sung corpus the tests are held to.
//!
//! ⛔ Nothing here allocates once built: the audio thread calls `process`,
//! `tick`, `push` and the setters, never `new`.

pub mod corpus;
pub mod correct;
pub mod detect;
pub mod key;
pub mod marks;
pub mod modes;
pub mod psola;
pub mod ring;
pub mod scale;
pub mod sidechain;
pub mod tuner;

pub use modes::Mode;
pub use tuner::{KeyMode, Readout, Repitch, Tuner};

// ⚠ The workspace warns on unused crate dependencies, and the lib's own test build links the
// dev-dependencies only `tests/corpus.rs` reads.
#[cfg(test)]
use serde as _;
#[cfg(test)]
use serde_json as _;
