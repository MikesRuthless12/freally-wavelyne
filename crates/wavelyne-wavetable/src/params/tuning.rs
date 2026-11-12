//! ⛔ **Tuning, layers and expression's controls** — [`super::BlockId::Tuning`] (TASK-672's
//! builder) — and **the appendix**, [`super::BlockId::Appendix`].
//!
//! ⚠ Both empty. ⛔ The appendix stays empty until `v0.20.0` ships; from then, every control any
//! builder adds goes at its end, so no saved project's positions move.

use super::ParamDef;

/// Tunings, layers and expression (TASK-672).
pub const PARAMS: &[ParamDef] = &[];

/// ⛔ Every control added after `v0.20.0`, in the order it came.
pub const APPENDIX_PARAMS: &[ParamDef] = &[];
