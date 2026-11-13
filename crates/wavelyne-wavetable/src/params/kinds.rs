//! ⛔ **The oscillator kinds' and the editor's controls** — [`super::BlockId::Sample`],
//! [`super::BlockId::Granular`], [`super::BlockId::Spectral`] and [`super::BlockId::Editor`].
//!
//! ⚠ **Each list is one builder's**: TASK-664 (sample and multisample, [`super::sample`]),
//! TASK-665 (granular, [`super::granular`]), TASK-666 (spectral), TASK-663 (the editor, if it
//! needs a control at all). A builder fills their own list, with their own index constants and
//! an `index(oscillator, field)` like [`super::osc::index`] if their controls are per oscillator
//! (three copies, by a macro, as the oscillators' are). Nothing else moves.
//!
//! ⛔ **A kind's per-oscillator controls reach it through the voice** ([`blocks_of`]): resolved
//! per voice and per tick, the matrix included, as [`crate::osc::OscFrame::controls`]. A kind
//! adds its block to [`blocks_of`] and reads its field at the block's offset there.

use super::ParamDef;

/// Sample and Multisample modes' controls (TASK-664): [`super::sample`], per oscillator.
pub const SAMPLE_PARAMS: &[ParamDef] = &super::sample::PARAMS;

/// Granular mode's controls (TASK-665): [`super::granular`], per oscillator.
pub const GRANULAR_PARAMS: &[ParamDef] = &super::granular::PARAMS;

/// ⛔⛔ **The per-oscillator blocks a kind reads**, in the order the voice hands their controls to
/// it (`crate::osc::OscFrame::controls`): each block's fields for the kind's own oscillator, one
/// block after another. ⚠ Each block named here is laid out oscillator after oscillator
/// (`OSCILLATORS` copies of the same fields). A kind with none reads only the frame's own
/// fields.
#[must_use]
pub const fn blocks_of(kind: crate::osc::KindId) -> &'static [super::BlockId] {
    match kind {
        crate::osc::KindId::Sample | crate::osc::KindId::Multisample => &[super::BlockId::Sample],
        crate::osc::KindId::Granular => &[super::BlockId::Sample, super::BlockId::Granular],
        _ => &[],
    }
}

/// ⛔ The most controls a kind is handed: what the voice keeps room for, per oscillator.
pub const MAX_CONTROLS: usize = 48;

/// ⛔ Where Granular mode's own fields start among its controls (after the sample block's).
pub const GRANULAR_AT: usize = super::sample::FIELDS;

const _: () = assert!(super::sample::FIELDS + super::granular::FIELDS <= MAX_CONTROLS);

/// Spectral mode's controls (TASK-666).
pub const SPECTRAL_PARAMS: &[ParamDef] = &[];

/// The wavetable editor's controls (TASK-663).
pub const EDITOR_PARAMS: &[ParamDef] = &[];
