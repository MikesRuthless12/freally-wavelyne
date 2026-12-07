//! ⛔⛔ **Modulation: sources, and the matrix that routes them** (TASK-669).
//!
//! ## Applied at the control rate, sample-accurately at block edges
//!
//! Each voice re-reads its modulation every [`crate::TICK`] of **its own** samples — counted from
//! its first, never from the host's block — and every modulated value moves in a straight line
//! from one tick's reading to the next. So a block boundary is invisible to the sound: a voice
//! rendered one frame a block and 512 frames a block gives the same samples
//! (`wavelyne_dsp`'s `instruments_hold_their_shape`, and `modulation_is_the_same_at_every_block_size`
//! and `every_source_is_the_same_at_every_block_size` in the engine's tests). ⛔ So every source
//! is either advanced per sample by the voice (the four envelopes) or **a pure function of
//! time** — the LFOs (the chaotic ones too, [`chaos`]), the multi-segment envelopes, the random
//! sources — or kept per voice from tick to tick (a slot's slew, a math unit's lag, a tracker's
//! glide, a sample-and-hold), never from the host's block.
//!
//! ## The parts
//!
//! - [`sources`]: every source by a stable id ([`sources::SourceId`]), the ranges each family is
//!   reserved, and the names a source selector offers.
//! - [`envelope`]: the DAHDSR with curves and modes (four of them; the first drives the amp).
//! - [`lfo`]: ten LFOs — fixed, drawn, path, chaotic and random-step shapes.
//! - [`shape`]: a drawn shape (an LFO's, a path, a tracker's curve).
//! - [`mseg`]: four multi-segment envelopes.
//! - [`random`]: four random sources.
//! - [`math`]: four math units and four trackers.
//! - [`matrix`]: up to [`matrix::MAX_SLOTS`] slots of source → destination, amount, a curve, an
//!   aux source and their shaping; destinations are the modulatable controls by index
//!   ([`crate::params::ParamDef::modulatable`]); drag-and-drop's data model.
//! - [`ModData`]: the drawings (the patch's `LFOS` and `ENVS`), handed to the engine whole.
//!
//! ## Adding a source
//!
//! Give it an id in its family's reserved range in [`sources`], say whether it is per voice or
//! global and its polarity there, and compute its value in the voice's bank (`bank.rs`). A
//! matrix slot naming an id that [`sources::SourceId::is_known`] does not know is refused when
//! the state is read, so nothing half-built can be routed.

pub(crate) mod bank;
pub mod chaos;
pub mod envelope;
pub mod lfo;
pub mod math;
pub mod matrix;
pub mod mseg;
pub mod random;
pub mod shape;
pub mod sources;

pub use envelope::{Envelope, EnvelopeTimes};
pub use lfo::{Lfo, LfoShape};
pub use matrix::{Matrix, Shaping, Slot, MAX_SLOTS};
pub use sources::SourceId;

use crate::params::modulation::{LFO_COUNT, UNITS};
use crate::state::{Envelopes, Lfos};
use crate::warp::CurveTable;
use crate::OSCILLATORS;
use mseg::Mseg;
use shape::Shape;

/// ⛔ **The release velocity a note-off carries when nobody said** — MIDI's 64 of 127, what
/// `wavelyne_dsp::device::NoteMessage::DEFAULT_RELEASE` is (pinned by the device's tests). A
/// release's stretch is `2^(2 (this − velocity))`, so the voice reads the velocity back from it.
pub const RELEASE_NEUTRAL: f64 = 64.0 / 127.0;

/// ⛔⛔ **The patch's drawings, ready to read**: the LFOs' shapes and paths, the multi-segment
/// envelopes, the trackers' curves, the voice table, and each oscillator's drawn Curve Map warps
/// (TASK-674, as the tables the audio thread reads). Built off the audio thread from the state
/// blob's `LFOS` and `ENVS` and handed to the engine whole (`Engine::set_modulation`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModData {
    /// Each LFO's drawn shape (empty: a sine).
    pub drawn: [Shape; LFO_COUNT],
    /// Each LFO's path (empty: a circle).
    pub paths: [Shape; LFO_COUNT],
    /// Each multi-segment envelope.
    pub msegs: [Mseg; UNITS],
    /// Each tracker's curve (empty: a straight line).
    pub trackers: [Shape; UNITS],
    /// The voice table's rows.
    pub voice_table: Vec<[f32; 2]>,
    /// ⛔ Each oscillator's two warp slots' drawn Curve Map, as its table (`None`: the
    /// fixed S-curve). Built here, off the audio thread, so a voice only reads it.
    pub warp_curves: [[Option<CurveTable>; 2]; OSCILLATORS],
}

impl ModData {
    /// ⛔ The drawings a patch's two sections carry. Off the audio thread.
    #[must_use]
    pub fn from_state(lfos: &Lfos, envelopes: &Envelopes) -> Self {
        Self {
            drawn: lfos.drawn.clone(),
            paths: lfos.paths.clone(),
            msegs: core::array::from_fn(|n| envelopes.msegs[n].clone().unwrap_or_default()),
            trackers: envelopes.trackers.clone(),
            voice_table: envelopes.voice_table.clone(),
            warp_curves: core::array::from_fn(|oscillator| {
                core::array::from_fn(|slot| {
                    CurveTable::from_shape(&envelopes.warp_curves[oscillator][slot])
                })
            }),
        }
    }
}
