//! ⛔⛔ **The modulation matrix** — source → destination, an amount, a curve and an aux source,
//! in up to [`MAX_SLOTS`] slots (the reference's count), each shaped further ([`Shaping`]).
//!
//! - **A destination is a control by its index** in [`crate::params::PARAMS`], and only one
//!   that says it is [`crate::params::ParamDef::modulatable`]. A slot moves its destination by
//!   `amount` of the knob's own sweep at full source ([`crate::params::ParamDef::with_travel_offset`]).
//! - **Per slot, in order**: the source made two-way (**bipolar**) or one-way (**unipolar**);
//!   **rectified**; bent by **the curve** — `|v|^(2^(−3c))`, its sign kept, positive bulges up;
//!   **quantized** to steps; eased by **rise** and **fall** times (a slew, per voice); then scaled
//!   by **the aux source** (**inverted** and bent by its own curve if asked) — a velocity-scaled
//!   LFO, a macro-gated envelope, a modulation's depth modulated. A **bypassed** slot does
//!   nothing and keeps its place; a **locked** one survives a preset load ([`Matrix::keep_locked`]).
//! - **Drag-and-drop's data model**: [`Matrix::assign`] (a source dropped on a control),
//!   [`Matrix::routes_to`] (a control's depth rings), [`Matrix::remove`], [`Matrix::moved`],
//!   [`Matrix::with_slot`], [`Matrix::swap_sources`] (two macros swapped), [`Matrix::baked`] (a
//!   macro's offsets baked into the knobs), [`Matrix::sorted`]: each a pure function answering a
//!   new matrix, built off the audio thread and handed in whole.
//!
//! ⚠ The matrix is data (the state blob's `MTRX` section, [`Matrix::encode`]), built off the
//! audio thread: [`Matrix::new`] works out, once, which controls are destinations and which
//! sources are read, so the voices' per-tick pass is a walk over the slots and a sum.

use super::sources::SourceId;
use crate::params::{COUNT, PARAMS};

/// ⛔ The most slots a matrix has.
pub const MAX_SLOTS: usize = 64;

/// The bytes one slot takes in the state blob.
pub const SLOT_BYTES: usize = 28;

/// The longest rise or fall, in seconds.
pub const LONGEST_SLEW: f32 = 10.0;

/// The most steps a slot quantizes to.
pub const MOST_STEPS: u8 = 32;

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

impl Slot {
    /// ⛔ A plain routing: `source` to `destination` by `amount`, nothing else.
    #[must_use]
    pub const fn new(source: SourceId, destination: u16, amount: f32) -> Self {
        Self {
            source,
            destination,
            amount,
            curve: 0.0,
            aux: SourceId::NONE,
            bipolar: false,
        }
    }
}

/// ⛔ **How a slot shapes its source further** (TASK-669) — kept beside [`Slot`], so a slot
/// written before them still reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shaping {
    /// Whether a two-way source is made one-way first (`(v + 1) / 2`).
    pub unipolar: bool,
    /// Whether the source's sign is dropped.
    pub rectify: bool,
    /// Steps the source is rounded to (0: none), up to [`MOST_STEPS`].
    pub quantize: u8,
    /// Seconds it takes to ease up to a higher value, `0 ..= LONGEST_SLEW`.
    pub rise: f32,
    /// Seconds it takes to ease down.
    pub fall: f32,
    /// The aux source's own curve, `-1 ..= 1`.
    pub aux_curve: f32,
    /// Whether the aux source is turned over first (`1 − v`, or `−v` for a two-way one).
    pub aux_invert: bool,
    /// Whether the slot is off, keeping its place.
    pub bypass: bool,
    /// Whether the slot stays when a preset is loaded.
    pub locked: bool,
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

/// ⛔ **The sources a matrix reads** — a set of ids `0 ..= 191`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Uses([u64; 3]);

impl Uses {
    /// Add `source`.
    pub fn add(&mut self, source: SourceId) {
        let id = usize::from(source.0);
        if let Some(word) = self.0.get_mut(id / 64) {
            *word |= 1 << (id % 64);
        }
    }

    /// Whether `source` is in it.
    #[inline]
    #[must_use]
    pub fn has(&self, source: SourceId) -> bool {
        let id = usize::from(source.0);
        self.0
            .get(id / 64)
            .is_some_and(|word| word & (1 << (id % 64)) != 0)
    }

    /// Whether any of `count` sources from `first` is in it.
    #[must_use]
    pub fn any(&self, first: SourceId, count: u16) -> bool {
        (0..count).any(|n| self.has(SourceId(first.0 + n)))
    }
}

/// ⛔ **The matrix, ready to run.**
#[derive(Clone, Debug, PartialEq)]
pub struct Matrix {
    /// The slots, in order.
    slots: Vec<Slot>,
    /// Each slot's shaping.
    shaping: Vec<Shaping>,
    /// The distinct destinations, in first-use order.
    destinations: Vec<u16>,
    /// Each slot's destination, as an index into `destinations`.
    targets: Vec<usize>,
    /// For each control, its index into `destinations`, or `u16::MAX`.
    dense: Vec<u16>,
    /// The sources it reads (bypassed slots' left out).
    uses: Uses,
}

impl Default for Matrix {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            shaping: Vec::new(),
            destinations: Vec::new(),
            targets: Vec::new(),
            dense: vec![u16::MAX; COUNT],
            uses: Uses::default(),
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

/// Whether `value` is a number in `low ..= high`.
fn within(value: f32, low: f32, high: f32) -> bool {
    value.is_finite() && (low..=high).contains(&value)
}

impl Matrix {
    /// ⛔ **A matrix of `slots`**, each checked: refused whole if any is not sound.
    ///
    /// # Errors
    ///
    /// The first slot that is not: too many, an unknown source, a destination that is not a
    /// modulatable control, or an amount or curve out of range.
    pub fn new(slots: Vec<Slot>) -> Result<Self, MatrixError> {
        let shaping = vec![Shaping::default(); slots.len()];
        Self::with_shaping(slots, shaping)
    }

    /// ⛔ **A matrix of `slots`, each shaped by its `shaping`**, refused whole if anything is
    /// not sound.
    ///
    /// # Errors
    ///
    /// As [`Self::new`]; [`MatrixError::BadValue`] for a shaping out of range or one that is
    /// both bipolar and unipolar, [`MatrixError::Truncated`] for two lists of different lengths.
    pub fn with_shaping(slots: Vec<Slot>, shaping: Vec<Shaping>) -> Result<Self, MatrixError> {
        if slots.len() > MAX_SLOTS {
            return Err(MatrixError::TooMany);
        }
        if shaping.len() != slots.len() {
            return Err(MatrixError::Truncated);
        }
        let mut matrix = Self::default();
        for (slot, shape) in slots.iter().zip(&shaping) {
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
            if !within(slot.amount, -1.0, 1.0)
                || !within(slot.curve, -1.0, 1.0)
                || !within(shape.aux_curve, -1.0, 1.0)
                || !within(shape.rise, 0.0, LONGEST_SLEW)
                || !within(shape.fall, 0.0, LONGEST_SLEW)
                || shape.quantize > MOST_STEPS
                || (slot.bipolar && shape.unipolar)
            {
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
            if !shape.bypass {
                matrix.uses.add(slot.source);
                if slot.aux != SourceId::NONE {
                    matrix.uses.add(slot.aux);
                }
            }
        }
        matrix.slots = slots;
        matrix.shaping = shaping;
        Ok(matrix)
    }

    /// The slots.
    #[must_use]
    pub fn slots(&self) -> &[Slot] {
        &self.slots
    }

    /// Each slot's shaping, at the same place.
    #[must_use]
    pub fn shaping(&self) -> &[Shaping] {
        &self.shaping
    }

    /// ⛔ The sources it reads.
    #[must_use]
    pub const fn uses(&self) -> &Uses {
        &self.uses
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
    /// from `value` — what each source reads now — with no slew (a preview). The audio thread:
    /// no allocation.
    pub fn evaluate(&self, offsets: &mut [f64], value: impl Fn(SourceId) -> f64) {
        self.pass(offsets, None, 0.0, value);
    }

    /// ⛔⛔ **The voice's pass**: as [`Self::evaluate`], each slot's rise and fall eased in
    /// `slew` (one per slot, the voice's own) over `dt` seconds since the last; `first` on the
    /// note's first tick (no easing from nothing). The audio thread: no allocation.
    pub fn run(
        &self,
        offsets: &mut [f64],
        slew: &mut [f64; MAX_SLOTS],
        first: bool,
        dt: f64,
        value: impl Fn(SourceId) -> f64,
    ) {
        self.pass(offsets, Some((slew, first)), dt, value);
    }

    /// The pass itself.
    fn pass(
        &self,
        offsets: &mut [f64],
        mut slew: Option<(&mut [f64; MAX_SLOTS], bool)>,
        dt: f64,
        value: impl Fn(SourceId) -> f64,
    ) {
        for offset in offsets.iter_mut().take(self.destinations.len()) {
            *offset = 0.0;
        }
        for (index, ((slot, shape), target)) in self
            .slots
            .iter()
            .zip(&self.shaping)
            .zip(&self.targets)
            .enumerate()
        {
            if shape.bypass {
                continue;
            }
            let mut v = value(slot.source);
            if slot.bipolar && !slot.source.bipolar() {
                v = 2.0 * v - 1.0;
            } else if shape.unipolar && slot.source.bipolar() {
                v = 0.5 * (v + 1.0);
            }
            if shape.rectify {
                v = v.abs();
            }
            v = bend(v, f64::from(slot.curve));
            if shape.quantize > 0 {
                let steps = f64::from(shape.quantize);
                v = (v * steps).round() / steps;
            }
            if let Some((state, first)) = slew.as_mut() {
                let (rise, fall) = (f64::from(shape.rise), f64::from(shape.fall));
                if rise > 0.0 || fall > 0.0 {
                    let last = &mut state[index];
                    if *first {
                        *last = v;
                    } else {
                        let time = if v > *last { rise } else { fall };
                        *last = if time > 0.0 {
                            (*last - v) * (-dt / time).exp() + v
                        } else {
                            v
                        };
                    }
                    v = *last;
                }
            }
            if slot.aux != SourceId::NONE {
                let mut aux = value(slot.aux);
                if shape.aux_invert {
                    aux = if slot.aux.bipolar() { -aux } else { 1.0 - aux };
                }
                v *= bend(aux, f64::from(shape.aux_curve));
            }
            if let Some(offset) = offsets.get_mut(*target) {
                *offset += v * f64::from(slot.amount);
            }
        }
    }

    // ── Drag-and-drop's data model ──────────────────────────────────────────────────────

    /// ⛔ **`source` dropped on control `destination`**: the slot that already routes them
    /// takes `amount`, or a new slot is added at the end.
    ///
    /// # Errors
    ///
    /// As [`Self::with_shaping`] — a full matrix, a control that is not a destination.
    pub fn assign(
        &self,
        source: SourceId,
        destination: u16,
        amount: f32,
    ) -> Result<Self, MatrixError> {
        let mut slots = self.slots.clone();
        let mut shaping = self.shaping.clone();
        match slots
            .iter_mut()
            .find(|slot| slot.source == source && slot.destination == destination)
        {
            Some(slot) => slot.amount = amount,
            None => {
                slots.push(Slot::new(source, destination, amount));
                shaping.push(Shaping::default());
            }
        }
        Self::with_shaping(slots, shaping)
    }

    /// ⛔ The slots that move control `destination`, by place — what its depth rings draw.
    #[must_use]
    pub fn routes_to(&self, destination: u16) -> Vec<usize> {
        self.slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.destination == destination)
            .map(|(at, _)| at)
            .collect()
    }

    /// ⛔ Slot `index` taken out (a slot that is not there: the same matrix).
    #[must_use]
    pub fn remove(&self, index: usize) -> Self {
        let mut slots = self.slots.clone();
        let mut shaping = self.shaping.clone();
        if index < slots.len() {
            slots.remove(index);
            shaping.remove(index);
        }
        Self::with_shaping(slots, shaping).unwrap_or_else(|_| self.clone())
    }

    /// ⛔ Slot `from` moved to place `to` (the others close up behind it).
    #[must_use]
    pub fn moved(&self, from: usize, to: usize) -> Self {
        if from >= self.slots.len() {
            return self.clone();
        }
        let mut slots = self.slots.clone();
        let mut shaping = self.shaping.clone();
        let slot = slots.remove(from);
        let shape = shaping.remove(from);
        let to = to.min(slots.len());
        slots.insert(to, slot);
        shaping.insert(to, shape);
        Self::with_shaping(slots, shaping).unwrap_or_else(|_| self.clone())
    }

    /// ⛔ Slot `index` edited.
    ///
    /// # Errors
    ///
    /// As [`Self::with_shaping`]; a slot that is not there is [`MatrixError::Truncated`].
    pub fn with_slot(&self, index: usize, slot: Slot, shape: Shaping) -> Result<Self, MatrixError> {
        let mut slots = self.slots.clone();
        let mut shaping = self.shaping.clone();
        match (slots.get_mut(index), shaping.get_mut(index)) {
            (Some(old), Some(old_shape)) => {
                *old = slot;
                *old_shape = shape;
            }
            _ => return Err(MatrixError::Truncated),
        }
        Self::with_shaping(slots, shaping)
    }

    /// ⛔ Every use of `a` made `b` and of `b` made `a`, as source and as aux — two macros
    /// swapped by dragging one onto the other.
    #[must_use]
    pub fn swap_sources(&self, a: SourceId, b: SourceId) -> Self {
        let swap = |id: SourceId| {
            if id == a {
                b
            } else if id == b {
                a
            } else {
                id
            }
        };
        let slots = self
            .slots
            .iter()
            .map(|slot| Slot {
                source: swap(slot.source),
                aux: swap(slot.aux),
                ..*slot
            })
            .collect();
        Self::with_shaping(slots, self.shaping.clone()).unwrap_or_else(|_| self.clone())
    }

    /// ⛔ **`source`'s routes baked in at `value`**: every slot of it with no aux taken out,
    /// and each of their destinations' travel (from `travels`, every control's) moved by what
    /// the slot gave at `value` — a macro's offsets made the knobs' own. Answers the new matrix
    /// and each moved control's new travel.
    #[must_use]
    pub fn baked(&self, source: SourceId, value: f64, travels: &[f64]) -> (Self, Vec<(u16, f64)>) {
        let mut moved: Vec<(u16, f64)> = Vec::new();
        let mut slots = Vec::with_capacity(self.slots.len());
        let mut shaping = Vec::with_capacity(self.slots.len());
        for (slot, shape) in self.slots.iter().zip(&self.shaping) {
            if slot.source == source && slot.aux == SourceId::NONE && !shape.bypass {
                let single = Self::with_shaping(vec![*slot], vec![*shape]).unwrap_or_default();
                let mut offset = [0.0];
                single.evaluate(&mut offset, |_| value);
                let at = if let Some(at) = moved
                    .iter()
                    .position(|(control, _)| *control == slot.destination)
                {
                    at
                } else {
                    let start = travels
                        .get(usize::from(slot.destination))
                        .copied()
                        .unwrap_or(0.0);
                    moved.push((slot.destination, start));
                    moved.len() - 1
                };
                moved[at].1 = (moved[at].1 + offset[0]).clamp(0.0, 1.0);
            } else {
                slots.push(*slot);
                shaping.push(*shape);
            }
        }
        let matrix = Self::with_shaping(slots, shaping).unwrap_or_else(|_| self.clone());
        (matrix, moved)
    }

    /// ⛔ **`incoming` (a preset's matrix) with this one's locked slots kept**: each locked slot
    /// not already in it by source and destination is added at its end.
    ///
    /// # Errors
    ///
    /// [`MatrixError::TooMany`] if they do not fit together.
    pub fn keep_locked(&self, incoming: &Self) -> Result<Self, MatrixError> {
        let mut slots = incoming.slots.clone();
        let mut shaping = incoming.shaping.clone();
        for (slot, shape) in self.slots.iter().zip(&self.shaping) {
            let there = slots
                .iter()
                .any(|kept| kept.source == slot.source && kept.destination == slot.destination);
            if shape.locked && !there {
                slots.push(*slot);
                shaping.push(*shape);
            }
        }
        Self::with_shaping(slots, shaping)
    }

    /// ⛔ The slots sorted by source, then destination (ties keep their order).
    #[must_use]
    pub fn sorted(&self) -> Self {
        let mut pairs: Vec<(Slot, Shaping)> = self
            .slots
            .iter()
            .copied()
            .zip(self.shaping.iter().copied())
            .collect();
        pairs.sort_by_key(|(slot, _)| (slot.source, slot.destination));
        let (slots, shaping) = pairs.into_iter().unzip();
        Self::with_shaping(slots, shaping).unwrap_or_else(|_| self.clone())
    }

    // ── Bytes ───────────────────────────────────────────────────────────────────────────

    /// ⛔ The matrix as bytes, for its state section.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.slots.len() * SLOT_BYTES);
        for (slot, shape) in self.slots.iter().zip(&self.shaping) {
            out.extend_from_slice(&slot.source.0.to_le_bytes());
            out.extend_from_slice(&slot.destination.to_le_bytes());
            out.extend_from_slice(&slot.amount.to_le_bytes());
            out.extend_from_slice(&slot.curve.to_le_bytes());
            out.extend_from_slice(&slot.aux.0.to_le_bytes());
            let flags = u8::from(slot.bipolar)
                | u8::from(shape.unipolar) << 1
                | u8::from(shape.aux_invert) << 2
                | u8::from(shape.rectify) << 3
                | u8::from(shape.bypass) << 4
                | u8::from(shape.locked) << 5;
            out.push(flags);
            out.extend_from_slice(&shape.aux_curve.to_le_bytes());
            out.extend_from_slice(&shape.rise.to_le_bytes());
            out.extend_from_slice(&shape.fall.to_le_bytes());
            out.push(shape.quantize);
        }
        out
    }

    /// ⛔ A matrix from its section's bytes, refused whole if anything is not sound.
    ///
    /// # Errors
    ///
    /// [`MatrixError::Truncated`] for a length that is not whole slots, otherwise as
    /// [`Self::with_shaping`].
    pub fn decode(bytes: &[u8]) -> Result<Self, MatrixError> {
        if !bytes.len().is_multiple_of(SLOT_BYTES) {
            return Err(MatrixError::Truncated);
        }
        if bytes.len() / SLOT_BYTES > MAX_SLOTS {
            return Err(MatrixError::TooMany);
        }
        let mut slots = Vec::with_capacity(bytes.len() / SLOT_BYTES);
        let mut shaping = Vec::with_capacity(bytes.len() / SLOT_BYTES);
        for chunk in bytes.chunks_exact(SLOT_BYTES) {
            let u16_at = |at: usize| u16::from_le_bytes([chunk[at], chunk[at + 1]]);
            let f32_at = |at: usize| {
                f32::from_le_bytes([chunk[at], chunk[at + 1], chunk[at + 2], chunk[at + 3]])
            };
            let flags = chunk[14];
            if flags >= 1 << 6 {
                return Err(MatrixError::BadValue);
            }
            let bit = |n: u8| flags & (1 << n) != 0;
            slots.push(Slot {
                source: SourceId(u16_at(0)),
                destination: u16_at(2),
                amount: f32_at(4),
                curve: f32_at(8),
                aux: SourceId(u16_at(12)),
                bipolar: bit(0),
            });
            shaping.push(Shaping {
                unipolar: bit(1),
                aux_invert: bit(2),
                rectify: bit(3),
                bypass: bit(4),
                locked: bit(5),
                aux_curve: f32_at(15),
                rise: f32_at(19),
                fall: f32_at(23),
                quantize: chunk[27],
            });
        }
        Self::with_shaping(slots, shaping)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::{filter, osc};

    fn cutoff() -> u16 {
        u16::try_from(filter::index(0, filter::CUTOFF)).expect("small")
    }

    fn level() -> u16 {
        u16::try_from(osc::index(0, osc::LEVEL)).expect("small")
    }

    fn slot(source: SourceId, destination: u16, amount: f32) -> Slot {
        Slot::new(source, destination, amount)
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
        assert!(matrix.uses().has(SourceId::ENV1) && matrix.uses().has(SourceId::VELOCITY));
        assert!(!matrix.uses().has(SourceId::LFO1));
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
    fn every_shaping_does_what_it_says() {
        let one = |shape: Shaping, aux: SourceId, source_value: f64, aux_value: f64| {
            let routed = Slot {
                aux,
                ..slot(SourceId::LFO1, cutoff(), 1.0)
            };
            let matrix = Matrix::with_shaping(vec![routed], vec![shape]).expect("sound");
            let mut offsets = [0.0; 1];
            matrix.evaluate(&mut offsets, |source| {
                if source == SourceId::LFO1 {
                    source_value
                } else {
                    aux_value
                }
            });
            offsets[0]
        };
        let plain = Shaping::default();
        assert_eq!(
            one(
                Shaping {
                    unipolar: true,
                    ..plain
                },
                SourceId::NONE,
                -1.0,
                0.0
            ),
            0.0
        );
        assert_eq!(
            one(
                Shaping {
                    rectify: true,
                    ..plain
                },
                SourceId::NONE,
                -0.5,
                0.0
            ),
            0.5
        );
        assert_eq!(
            one(
                Shaping {
                    quantize: 4,
                    ..plain
                },
                SourceId::NONE,
                0.3,
                0.0
            ),
            0.25
        );
        assert_eq!(
            one(
                Shaping {
                    bypass: true,
                    ..plain
                },
                SourceId::NONE,
                0.9,
                0.0
            ),
            0.0
        );
        // An inverted one-way aux: one minus it; a two-way one: turned over.
        assert_eq!(
            one(
                Shaping {
                    aux_invert: true,
                    ..plain
                },
                SourceId::VELOCITY,
                0.5,
                0.25
            ),
            0.375
        );
        assert_eq!(
            one(
                Shaping {
                    aux_invert: true,
                    ..plain
                },
                SourceId(9),
                0.5,
                0.25
            ),
            -0.125
        );
        let curved = one(
            Shaping {
                aux_curve: 1.0 / 3.0,
                ..plain
            },
            SourceId::VELOCITY,
            1.0,
            0.25,
        );
        assert!((curved - 0.5).abs() < 1e-6);
        // A bypassed slot reads nothing.
        let bypassed = Matrix::with_shaping(
            vec![slot(SourceId(10), cutoff(), 1.0)],
            vec![Shaping {
                bypass: true,
                ..plain
            }],
        )
        .expect("sound");
        assert!(!bypassed.uses().has(SourceId(10)));
    }

    #[test]
    fn rise_and_fall_ease_per_voice() {
        let matrix = Matrix::with_shaping(
            vec![slot(SourceId::GATE, cutoff(), 1.0)],
            vec![Shaping {
                rise: 0.1,
                fall: 0.0,
                ..Shaping::default()
            }],
        )
        .expect("sound");
        let mut slew = [0.0; MAX_SLOTS];
        let mut offsets = [0.0; 1];
        matrix.run(&mut offsets, &mut slew, true, 0.01, |_| 0.0);
        assert_eq!(offsets[0], 0.0);
        matrix.run(&mut offsets, &mut slew, false, 0.01, |_| 1.0);
        // ⚠ The rise is an f32: a tenth to seven places.
        assert!((offsets[0] - (1.0 - (-0.1_f64).exp())).abs() < 1e-7);
        // No fall time: down at once.
        matrix.run(&mut offsets, &mut slew, false, 0.01, |_| 0.0);
        assert_eq!(offsets[0], 0.0);
    }

    #[test]
    fn a_hostile_matrix_is_refused_whole() {
        let route = u16::try_from(osc::index(0, osc::ROUTE)).expect("small");
        assert!(Matrix::new(vec![slot(SourceId(5), level(), 0.1)]).is_err());
        assert_eq!(
            Matrix::new(vec![slot(SourceId::ENV1, route, 0.1)]),
            Err(MatrixError::NotADestination(route))
        );
        assert_eq!(
            Matrix::new(vec![slot(SourceId::ENV1, 60_000, 0.1)]),
            Err(MatrixError::NotADestination(60_000))
        );
        assert_eq!(
            Matrix::new(vec![slot(SourceId::ENV1, level(), f32::NAN)]),
            Err(MatrixError::BadValue)
        );
        assert_eq!(
            Matrix::new(vec![slot(SourceId::ENV1, level(), 0.1); MAX_SLOTS + 1]),
            Err(MatrixError::TooMany)
        );
        let both = Slot {
            bipolar: true,
            ..slot(SourceId::ENV1, level(), 0.1)
        };
        let unipolar = Shaping {
            unipolar: true,
            ..Shaping::default()
        };
        assert_eq!(
            Matrix::with_shaping(vec![both], vec![unipolar]),
            Err(MatrixError::BadValue)
        );
        let slow = Shaping {
            rise: 11.0,
            ..Shaping::default()
        };
        let plain = slot(SourceId::ENV1, level(), 0.1);
        assert_eq!(
            Matrix::with_shaping(vec![plain], vec![slow]),
            Err(MatrixError::BadValue)
        );
        assert_eq!(
            Matrix::with_shaping(vec![plain], vec![]),
            Err(MatrixError::Truncated)
        );
        assert_eq!(Matrix::decode(&[0; 14]), Err(MatrixError::Truncated));
        let mut flags = Matrix::new(vec![plain]).expect("sound").encode();
        flags[14] = 0x80;
        assert_eq!(Matrix::decode(&flags), Err(MatrixError::BadValue));
    }

    #[test]
    fn a_matrix_round_trips_through_its_bytes() {
        let mut second = slot(SourceId::LFO1, cutoff(), -0.3);
        second.aux = SourceId::MACRO1;
        second.curve = 0.2;
        second.bipolar = true;
        let shaped = Shaping {
            unipolar: false,
            rectify: true,
            quantize: 7,
            rise: 0.25,
            fall: 1.5,
            aux_curve: -0.4,
            aux_invert: true,
            bypass: true,
            locked: true,
        };
        let matrix = Matrix::with_shaping(
            vec![slot(SourceId::ENV1, cutoff(), 0.5), second],
            vec![Shaping::default(), shaped],
        )
        .expect("sound");
        let back = Matrix::decode(&matrix.encode()).expect("whole");
        assert_eq!(back, matrix);
    }

    #[test]
    fn drag_and_drop_assigns_moves_swaps_bakes_and_keeps_what_is_locked() {
        let empty = Matrix::default();
        // A source dropped on a control: a new slot; dropped again: its amount.
        let one = empty.assign(SourceId(9), cutoff(), 0.4).expect("sound");
        let again = one.assign(SourceId(9), cutoff(), -0.2).expect("sound");
        assert_eq!(again.slots().len(), 1);
        assert_eq!(again.slots()[0].amount, -0.2);
        let two = again.assign(SourceId::MACRO1, level(), 0.5).expect("sound");
        assert_eq!(two.routes_to(cutoff()), vec![0]);
        assert_eq!(two.routes_to(level()), vec![1]);
        // Moved and removed.
        let moved = two.moved(1, 0);
        assert_eq!(moved.slots()[0].source, SourceId::MACRO1);
        assert_eq!(moved.remove(0).slots(), &two.slots()[..1]);
        assert_eq!(two.remove(9), two);
        // Two macros swapped.
        let swapped = two.swap_sources(SourceId::MACRO1, SourceId(25));
        assert_eq!(swapped.slots()[1].source, SourceId(25));
        assert!(swapped.uses().has(SourceId(25)) && !swapped.uses().has(SourceId::MACRO1));
        // Baked: macro 1 at 60 % moving the level half a sweep → +0.3 of travel, slot gone.
        let mut travels = vec![0.0; COUNT];
        travels[usize::from(level())] = 0.5;
        let (baked, moves) = two.baked(SourceId::MACRO1, 0.6, &travels);
        assert_eq!(baked.slots().len(), 1);
        assert_eq!(moves.len(), 1);
        assert_eq!(moves[0].0, level());
        assert!((moves[0].1 - 0.8).abs() < 1e-6);
        // Locked slots survive a preset load.
        let locked = two
            .with_slot(
                1,
                two.slots()[1],
                Shaping {
                    locked: true,
                    ..Shaping::default()
                },
            )
            .expect("sound");
        let preset = Matrix::new(vec![slot(SourceId::ENV1, cutoff(), 0.1)]).expect("sound");
        let loaded = locked.keep_locked(&preset).expect("fits");
        assert_eq!(loaded.slots().len(), 2);
        assert_eq!(loaded.slots()[1].source, SourceId::MACRO1);
        // Sorted by source.
        let sorted = moved.sorted();
        assert_eq!(sorted.slots()[0].source, SourceId(9));
        // A control that is not a destination refuses the drop.
        let route = u16::try_from(osc::index(0, osc::ROUTE)).expect("small");
        assert!(empty.assign(SourceId::LFO1, route, 0.5).is_err());
    }
}
