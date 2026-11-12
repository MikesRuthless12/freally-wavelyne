//! ⛔ **The arpeggiator's, the clip sequencer's and the effects rack's controls** —
//! [`super::BlockId::Sequencing`] (TASK-670's builder) and [`super::BlockId::Effects`]
//! (TASK-671's builder).
//!
//! ⚠ **Empty.** The patterns, clips and the rack's chain are data, in the state blob's sections
//! ([`crate::state`]); what a producer turns and automates goes here, in its owner's list.
//! ⚠ A hosted device's own controls are that device's (its `DeviceSpec`), carried in the rack's
//! section — never copied into this list.

use super::ParamDef;

/// The arpeggiator's and the clip sequencer's controls (TASK-670).
pub const PARAMS: &[ParamDef] = &[];

/// The effects rack's own controls (TASK-671).
pub const EFFECTS_PARAMS: &[ParamDef] = &[];
