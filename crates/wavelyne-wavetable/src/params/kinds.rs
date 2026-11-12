//! ⛔ **The oscillator kinds' and the editor's controls** — [`super::BlockId::Sample`],
//! [`super::BlockId::Granular`], [`super::BlockId::Spectral`] and [`super::BlockId::Editor`].
//!
//! ⚠ **Empty, and each list is one builder's**: TASK-664 (sample and multisample), TASK-665
//! (granular), TASK-666 (spectral), TASK-663 (the editor, if it needs a control at all). A
//! builder fills their own list here, in this file, with their own index constants and an
//! `index(oscillator, field)` like [`super::osc::index`] if their controls are per oscillator
//! (three copies, by a macro, as the oscillators' are). Nothing else moves.

use super::ParamDef;

/// Sample and Multisample modes' controls (TASK-664).
pub const SAMPLE_PARAMS: &[ParamDef] = &[];

/// Granular mode's controls (TASK-665).
pub const GRANULAR_PARAMS: &[ParamDef] = &[];

/// Spectral mode's controls (TASK-666).
pub const SPECTRAL_PARAMS: &[ParamDef] = &[];

/// The wavetable editor's controls (TASK-663).
pub const EDITOR_PARAMS: &[ParamDef] = &[];
