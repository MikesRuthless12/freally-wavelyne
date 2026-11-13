//! `GRAN` — granular mode's data the controls cannot hold (TASK-665): which control each
//! oscillator's X/Y point drives on its second axis.
//!
//! ▶ The point itself is two controls a producer (or a modulation source) moves: across, the
//! oscillator's *Position*; up, the control named here — any modulatable control of the synth
//! (by default none: the point moves across only). The face draws the pad from this.
//!
//! ## The payload
//!
//! ```text
//! version: u8 (1)   then three oscillators, each:  target: u16 (a control's index, or 0xFFFF)
//! ```
//!
//! ⛔ Read whole or refused: a target must be a modulatable control of the synth.

use super::SectionError;
use crate::params;
use crate::OSCILLATORS;

/// The payload's own layout version.
const VERSION: u8 = 1;
/// No second axis.
pub const NO_TARGET: u16 = u16::MAX;

/// ⛔ **Every oscillator's granular data** — the `GRAN` section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Granular {
    /// ⛔ The control each oscillator's X/Y point drives up its second axis, or [`NO_TARGET`].
    pub xy_targets: [u16; OSCILLATORS],
}

impl Default for Granular {
    fn default() -> Self {
        Self {
            xy_targets: [NO_TARGET; OSCILLATORS],
        }
    }
}

/// Whether `target` is none, or a control the matrix may move.
fn sound_target(target: u16) -> bool {
    target == NO_TARGET
        || params::PARAMS
            .get(usize::from(target))
            .is_some_and(|param| param.modulatable)
}

impl Granular {
    /// ⛔ Reads its payload whole, or refuses it. Empty is the default.
    ///
    /// # Errors
    ///
    /// A wrong version or length, or a target that is not a modulatable control.
    pub fn decode(bytes: &[u8]) -> Result<Self, SectionError> {
        if bytes.is_empty() {
            return Ok(Self::default());
        }
        if bytes.len() != 1 + 2 * OSCILLATORS || bytes[0] != VERSION {
            return Err(SectionError);
        }
        let mut granular = Self::default();
        for (oscillator, target) in granular.xy_targets.iter_mut().enumerate() {
            let at = 1 + 2 * oscillator;
            let read = u16::from_le_bytes([bytes[at], bytes[at + 1]]);
            if !sound_target(read) {
                return Err(SectionError);
            }
            *target = read;
        }
        Ok(granular)
    }

    /// Its payload; nothing at its default.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        if *self == Self::default() {
            return Vec::new();
        }
        let mut out = vec![VERSION];
        for target in self.xy_targets {
            out.extend_from_slice(&target.to_le_bytes());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::{granular, osc};

    #[test]
    fn a_granular_section_round_trips_and_refuses_what_is_not_whole() {
        let size = u16::try_from(granular::index(1, granular::SIZE)).expect("small");
        let state = Granular {
            xy_targets: [NO_TARGET, size, NO_TARGET],
        };
        let bytes = state.encode();
        assert_eq!(Granular::decode(&bytes), Ok(state));
        assert!(Granular::default().encode().is_empty());
        for cut in 1..bytes.len() {
            assert!(Granular::decode(&bytes[..cut]).is_err(), "cut at {cut}");
        }
        let mut long = bytes.clone();
        long.push(0);
        assert!(Granular::decode(&long).is_err());
        // ⚠ A selector cannot be a second axis, nor a control the synth does not have.
        let kind = u16::try_from(osc::index(0, osc::KIND)).expect("small");
        for bad in [kind, 9_999] {
            let mut hostile = bytes.clone();
            hostile[1..3].copy_from_slice(&bad.to_le_bytes());
            assert!(Granular::decode(&hostile).is_err(), "{bad}");
        }
    }
}
