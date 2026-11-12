//! ⛔⛔ **The modulation matrix** — source → destination, an amount, a curve and an aux source,
//! in up to [`MAX_SLOTS`] slots.
//!
//! - **A destination is a control by its index** in [`crate::params::PARAMS`], and only one
//!   that says it is [`crate::params::ParamDef::modulatable`]. A slot moves its destination by
//!   `amount` of the knob's own sweep at full source ([`crate::params::ParamDef::with_travel_offset`]).
//! - **The curve** bends the source before it is used: `|v|^(2^(−3c))`, its sign kept — positive
//!   bulges up, negative sags.
//! - **The aux source** scales the slot: a velocity-scaled LFO, a macro-gated envelope.
//! - **Bipolar** turns a `0 ..= 1` source into `-1 ..= 1` before the curve.
//!
//! ⚠ The matrix is data (the state blob's `MTRX` section, [`Matrix::encode`]), built off the
//! audio thread: [`Matrix::new`] works out, once, which controls are destinations, so the voices'
//! per-tick pass is a walk over the slots and a sum.

use super::sources::SourceId;
use crate::params::{COUNT, PARAMS};

/// ⛔ The most slots a matrix has.
pub const MAX_SLOTS: usize = 64;

/// The bytes one slot takes in the state blob.
pub const SLOT_BYTES: usize = 15;

/// ⛔ One routing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    /// Where it comes from.
    pub source: SourceId,
    /// Which control it moves, by index.
    pub destination: u16,
    /// How far, `-1 ..= 1` of the control's sweep.
    pub amount: f32,
    /// The curve, `-1 ..= 1`.
    pub curve: f32,
    /// What scales it ([`SourceId::NONE`] for nothing).
    pub aux: SourceId,
    /// Whether a one-way source is made two-way first.
    pub bipolar: bool,
}

/// Why a matrix was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatrixError {
    /// More than [`MAX_SLOTS`] slots.
    TooMany,
    /// A source or aux this build does not have.
    UnknownSource(u16),
    /// A destination that is not a modulatable control.
    NotADestination(u16),
    /// An amount or curve that is not a number in range.
    BadValue,
    /// The bytes do not divide into slots.
    Truncated,
}

/// ⛔ **The matrix, ready to run.**
#[derive(Clone, Debug, PartialEq)]
pub struct Matrix {
    /// The slots, in order.
    slots: Vec<Slot>,
    /// The distinct destinations, in first-use order.
    destinations: Vec<u16>,
    /// Each slot's destination, as an index into `destinations`.
    targets: Vec<usize>,
    /// For each control, its index into `destinations`, or `u16::MAX`.
    dense: Vec<u16>,
}

impl Default for Matrix {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            destinations: Vec::new(),
            targets: Vec::new(),
            dense: vec![u16::MAX; COUNT],
        }
    }
}

/// ⛔ A source's value bent by `curve` (`-1 ..= 1`).
#[must_use]
pub fn bend(value: f64, curve: f64) -> f64 {
    if curve == 0.0 || value == 0.0 {
        return value;
    }
    let exponent = (-3.0 * curve.clamp(-1.0, 1.0)).exp2();
    value.abs().powf(exponent).copysign(value)
}

impl Matrix {
    /// ⛔ **A matrix of `slots`**, each checked: refused whole if any is not sound.
    ///
    /// # Errors
    ///
    /// The first slot that is not: too many, an unknown source, a destination that is not a
    /// modulatable control, or an amount or curve out of range.
    pub fn new(slots: Vec<Slot>) -> Result<Self, MatrixError> {
        if slots.len() > MAX_SLOTS {
            return Err(MatrixError::TooMany);
        }
        let mut matrix = Self::default();
        for slot in &slots {
            if !slot.source.is_known() || slot.source == SourceId::NONE {
                return Err(MatrixError::UnknownSource(slot.source.0));
            }
            if !slot.aux.is_known() {
                return Err(MatrixError::UnknownSource(slot.aux.0));
            }
            let destination = usize::from(slot.destination);
            if !PARAMS
                .get(destination)
                .is_some_and(|param| param.modulatable)
            {
                return Err(MatrixError::NotADestination(slot.destination));
            }
            let good = |value: f32| value.is_finite() && (-1.0..=1.0).contains(&value);
            if !good(slot.amount) || !good(slot.curve) {
                return Err(MatrixError::BadValue);
            }
            let target = if matrix.dense[destination] == u16::MAX {
                let at = matrix.destinations.len();
                matrix.destinations.push(slot.destination);
                matrix.dense[destination] = u16::try_from(at).unwrap_or(u16::MAX);
                at
            } else {
                usize::from(matrix.dense[destination])
            };
            matrix.targets.push(target);
        }
        matrix.slots = slots;
        Ok(matrix)
    }

    /// The slots.
    #[must_use]
    pub fn slots(&self) -> &[Slot] {
        &self.slots
    }

    /// The distinct destinations, in the order [`Self::evaluate`] fills them.
    #[must_use]
    pub fn destinations(&self) -> &[u16] {
        &self.destinations
    }

    /// ⛔ Control `index`'s place among the destinations, or `None` if nothing moves it.
    #[inline]
    #[must_use]
    pub fn target_of(&self, index: usize) -> Option<usize> {
        match self.dense.get(index) {
            Some(&at) if at != u16::MAX => Some(usize::from(at)),
            _ => None,
        }
    }

    /// Whether nothing is routed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// ⛔⛔ **Every destination's offset**, in sweeps, into `offsets` (one per destination),
    /// from `value` — what each source reads now. The audio thread: no allocation.
    pub fn evaluate(&self, offsets: &mut [f64], value: impl Fn(SourceId) -> f64) {
        for offset in offsets.iter_mut().take(self.destinations.len()) {
            *offset = 0.0;
        }
        for (slot, target) in self.slots.iter().zip(&self.targets) {
            let mut v = value(slot.source);
            if slot.bipolar && !slot.source.bipolar() {
                v = 2.0f64.mul_add(v, -1.0);
            }
            v = bend(v, f64::from(slot.curve));
            if slot.aux != SourceId::NONE {
                v *= value(slot.aux);
            }
            if let Some(offset) = offsets.get_mut(*target) {
                *offset = v.mul_add(f64::from(slot.amount), *offset);
            }
        }
    }

    /// ⛔ The matrix as bytes, for its state section.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.slots.len() * SLOT_BYTES);
        for slot in &self.slots {
            out.extend_from_slice(&slot.source.0.to_le_bytes());
            out.extend_from_slice(&slot.destination.to_le_bytes());
            out.extend_from_slice(&slot.amount.to_le_bytes());
            out.extend_from_slice(&slot.curve.to_le_bytes());
            out.extend_from_slice(&slot.aux.0.to_le_bytes());
            out.push(u8::from(slot.bipolar));
        }
        out
    }

    /// ⛔ A matrix from its section's bytes, refused whole if anything is not sound.
    ///
    /// # Errors
    ///
    /// [`MatrixError::Truncated`] for a length that is not whole slots, otherwise as
    /// [`Self::new`].
    pub fn decode(bytes: &[u8]) -> Result<Self, MatrixError> {
        if !bytes.len().is_multiple_of(SLOT_BYTES) {
            return Err(MatrixError::Truncated);
        }
        if bytes.len() / SLOT_BYTES > MAX_SLOTS {
            return Err(MatrixError::TooMany);
        }
        let u16_at = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        let f32_at = |at: usize| {
            f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
        };
        let mut slots = Vec::with_capacity(bytes.len() / SLOT_BYTES);
        for at in (0..bytes.len()).step_by(SLOT_BYTES) {
            let flags = bytes[at + 14];
            if flags > 1 {
                return Err(MatrixError::BadValue);
            }
            slots.push(Slot {
                source: SourceId(u16_at(at)),
                destination: u16_at(at + 2),
                amount: f32_at(at + 4),
                curve: f32_at(at + 8),
                aux: SourceId(u16_at(at + 12)),
                bipolar: flags == 1,
            });
        }
        Self::new(slots)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::{filter, osc};

    fn cutoff() -> u16 {
        u16::try_from(filter::index(0, filter::CUTOFF)).expect("small")
    }

    fn slot(source: SourceId, destination: u16, amount: f32) -> Slot {
        Slot {
            source,
            destination,
            amount,
            curve: 0.0,
            aux: SourceId::NONE,
            bipolar: false,
        }
    }

    #[test]
    fn two_slots_on_one_destination_add() {
        let matrix = Matrix::new(vec![
            slot(SourceId::ENV1, cutoff(), 0.5),
            slot(SourceId::VELOCITY, cutoff(), 0.25),
        ])
        .expect("sound");
        assert_eq!(matrix.destinations(), &[cutoff()]);
        let mut offsets = [0.0; MAX_SLOTS];
        matrix.evaluate(&mut offsets, |source| match source {
            SourceId::ENV1 => 1.0,
            SourceId::VELOCITY => 0.5,
            _ => 0.0,
        });
        assert!((offsets[0] - 0.625).abs() < 1e-12);
        assert_eq!(matrix.target_of(usize::from(cutoff())), Some(0));
        assert_eq!(matrix.target_of(0), None);
    }

    #[test]
    fn the_aux_scales_the_curve_bends_and_bipolar_centres() {
        let mut routed = slot(SourceId::VELOCITY, cutoff(), 1.0);
        routed.aux = SourceId::MOD_WHEEL;
        routed.curve = 1.0 / 3.0;
        routed.bipolar = true;
        let matrix = Matrix::new(vec![routed]).expect("sound");
        let mut offsets = [0.0; MAX_SLOTS];
        matrix.evaluate(&mut offsets, |source| match source {
            SourceId::VELOCITY => 0.75,
            SourceId::MOD_WHEEL => 0.5,
            _ => 0.0,
        });
        // 0.75 → +0.5 bipolar → 0.5^(1/2) → × 0.5.
        assert!((offsets[0] - 0.5_f64.sqrt() * 0.5).abs() < 1e-6);
        assert!((bend(-0.25, -1.0 / 3.0) + 0.0625).abs() < 1e-12);
    }

    #[test]
    fn a_hostile_matrix_is_refused_whole() {
        let level = u16::try_from(osc::index(0, osc::LEVEL)).expect("small");
        let route = u16::try_from(osc::index(0, osc::ROUTE)).expect("small");
        assert!(Matrix::new(vec![slot(SourceId(2), level, 0.1)]).is_err());
        assert_eq!(
            Matrix::new(vec![slot(SourceId::ENV1, route, 0.1)]),
            Err(MatrixError::NotADestination(route))
        );
        assert_eq!(
            Matrix::new(vec![slot(SourceId::ENV1, 60_000, 0.1)]),
            Err(MatrixError::NotADestination(60_000))
        );
        assert_eq!(
            Matrix::new(vec![slot(SourceId::ENV1, level, f32::NAN)]),
            Err(MatrixError::BadValue)
        );
        assert_eq!(
            Matrix::new(vec![slot(SourceId::ENV1, level, 0.1); MAX_SLOTS + 1]),
            Err(MatrixError::TooMany)
        );
        assert_eq!(Matrix::decode(&[0; 14]), Err(MatrixError::Truncated));
    }

    #[test]
    fn a_matrix_round_trips_through_its_bytes() {
        let mut second = slot(SourceId::LFO1, cutoff(), -0.3);
        second.aux = SourceId::MACRO1;
        second.curve = 0.2;
        second.bipolar = true;
        let matrix = Matrix::new(vec![slot(SourceId::ENV1, cutoff(), 0.5), second]).expect("sound");
        let back = Matrix::decode(&matrix.encode()).expect("whole");
        assert_eq!(back, matrix);
    }
}
