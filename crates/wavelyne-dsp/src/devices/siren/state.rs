//! ⛔⛔ **WHAT WAVELYNE SIREN'S CONTROLS CANNOT HOLD** — TASK-461: the alarm pattern's 32 steps,
//! the modulation sequencer's 16 and the matrix's 12 slots.
//!
//! ▶ A control is a number, and a step is four (gate, pitch, accent, tie): 128 of them would be 128
//! knobs nobody turns. So the three travel as the device's own block (`Device::state`, handed over
//! through [`crate::device::StockDevice::load_state`], off the audio thread), as text a person can
//! read, and the face edits them as one undo step each.
//!
//! ⛔ **Untrusted**: the block arrives from a `.wavelyne` file or a room peer. [`SirenState::parse`]
//! refuses anything it cannot read whole — a wrong version, a list of the wrong length, a value out
//! of its range — and the device keeps what it had.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How many steps the alarm pattern holds (the Steps control plays 16 to all of them).
pub const PATTERN_STEPS: usize = 32;
/// How many steps the modulation sequencer has.
pub const MOD_STEPS: usize = 16;
/// How many slots the matrix has.
pub const MATRIX_SLOTS: usize = 12;
/// The widest a step's pitch moves, in semitones either way.
pub const STEP_PITCH: i8 = 24;
/// The block's format, written into it.
pub const STATE_VERSION: u32 = 1;

/// ⛔ **One step of the alarm pattern.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SirenStep {
    /// Whether the step sounds.
    pub gate: bool,
    /// Where it sits against the held note, in semitones, `-24 ..= 24`.
    pub pitch: i8,
    /// Whether it is struck harder.
    pub accent: bool,
    /// ⚠ Whether it runs on into the NEXT step — no new strike there, the pitch glides on.
    pub tie: bool,
}

/// ⛔ **What can move something** — the matrix's sources.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum SirenSource {
    /// Nothing: the slot is empty.
    #[default]
    None,
    /// The siren's own sweep LFO, per voice.
    Lfo1,
    /// The second LFO.
    Lfo2,
    /// The third LFO.
    Lfo3,
    /// The amp envelope.
    Env1,
    /// The second envelope.
    Env2,
    /// The 16-step modulation sequencer.
    ModSeq,
    /// How hard the note was struck.
    Velocity,
    /// The mod wheel.
    ModWheel,
    /// Pressure — the note's own, or the keyboard's.
    Pressure,
    /// Where the key is against middle C, `±1` at five octaves.
    Key,
    /// A value drawn once per note from the project's seed.
    Random,
}

/// ⛔ **What can be moved** — the matrix's destinations.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum SirenDestination {
    /// Nothing.
    #[default]
    None,
    /// The pitch, `±24` semitones at full depth.
    Pitch,
    /// The sweep's range, `0 ..= 2×`.
    Range,
    /// Two-Tone's interval, `±12` semitones.
    Interval,
    /// The sweep LFO's rate, `±4` octaves.
    Lfo1Rate,
    /// The second LFO's rate, `±4` octaves.
    Lfo2Rate,
    /// The third LFO's rate, `±4` octaves.
    Lfo3Rate,
    /// The tone filter's cutoff, `±4` octaves.
    Tone,
    /// The voice's level, `0 ..= 2×`.
    Level,
    /// The rotor's spin-down time, `±2` octaves.
    SpinDown,
    /// The pitch envelope's depth, `0 ..= 2×`.
    PitchEnv,
}

/// The sources in their index order — what [`SirenSource::index`] counts.
pub const SOURCES: [SirenSource; 12] = [
    SirenSource::None,
    SirenSource::Lfo1,
    SirenSource::Lfo2,
    SirenSource::Lfo3,
    SirenSource::Env1,
    SirenSource::Env2,
    SirenSource::ModSeq,
    SirenSource::Velocity,
    SirenSource::ModWheel,
    SirenSource::Pressure,
    SirenSource::Key,
    SirenSource::Random,
];

/// The destinations in their index order.
pub const DESTINATIONS: [SirenDestination; 11] = [
    SirenDestination::None,
    SirenDestination::Pitch,
    SirenDestination::Range,
    SirenDestination::Interval,
    SirenDestination::Lfo1Rate,
    SirenDestination::Lfo2Rate,
    SirenDestination::Lfo3Rate,
    SirenDestination::Tone,
    SirenDestination::Level,
    SirenDestination::SpinDown,
    SirenDestination::PitchEnv,
];

impl SirenSource {
    /// Where it sits in [`SOURCES`].
    #[must_use]
    pub fn index(self) -> usize {
        SOURCES.iter().position(|each| *each == self).unwrap_or(0)
    }
}

impl SirenDestination {
    /// Where it sits in [`DESTINATIONS`].
    #[must_use]
    pub fn index(self) -> usize {
        DESTINATIONS
            .iter()
            .position(|each| *each == self)
            .unwrap_or(0)
    }
}

/// ⛔ **One slot of the matrix**: a source, what it moves and how far, `-1.0 ..= 1.0`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SirenSlot {
    /// What moves it.
    pub source: SirenSource,
    /// What it moves.
    pub destination: SirenDestination,
    /// How far, `-1.0 ..= 1.0` — the panel's `±100 %`.
    pub depth: f32,
}

/// ⛔⛔ **The whole block** — what the face reads and writes and the device plays.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SirenState {
    /// [`STATE_VERSION`].
    pub version: u32,
    /// Exactly [`PATTERN_STEPS`] steps.
    pub pattern: Vec<SirenStep>,
    /// Exactly [`MOD_STEPS`] values, each `-1.0 ..= 1.0`.
    pub mod_seq: Vec<f32>,
    /// Exactly [`MATRIX_SLOTS`] slots.
    pub matrix: Vec<SirenSlot>,
}

impl Default for SirenState {
    /// ⚠ **A plain alarm**: every step sounds, at the held pitch; the sequencer a rising ramp; the
    /// matrix empty — so nothing moves until the producer routes it.
    fn default() -> Self {
        Self {
            version: STATE_VERSION,
            pattern: vec![
                SirenStep {
                    gate: true,
                    ..SirenStep::default()
                };
                PATTERN_STEPS
            ],
            #[allow(clippy::cast_precision_loss)]
            mod_seq: (0..MOD_STEPS)
                .map(|step| (step as f32 / (MOD_STEPS - 1) as f32).mul_add(2.0, -1.0))
                .collect(),
            matrix: vec![SirenSlot::default(); MATRIX_SLOTS],
        }
    }
}

/// Why a block was refused.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SirenStateError {
    /// It is not the format at all.
    #[error("the siren's block does not read: {0}")]
    Unreadable(String),
    /// A version this build does not know.
    #[error("the siren's block is version {0}, and this build reads {STATE_VERSION}")]
    Version(u32),
    /// A list of the wrong length.
    #[error("the siren's {what} has {got} entries, not {wanted}")]
    Length {
        /// Which list.
        what: &'static str,
        /// How many it had.
        got: usize,
        /// How many it must have.
        wanted: usize,
    },
    /// A value out of its range.
    #[error("the siren's {0} is out of its range")]
    Range(&'static str),
}

impl SirenState {
    /// ⛔ **Read a block whole, or refuse it.** ⚠ Allocates — off the audio thread.
    ///
    /// # Errors
    ///
    /// [`SirenStateError`], naming what was wrong.
    pub fn parse(bytes: &[u8]) -> Result<Self, SirenStateError> {
        let state: Self = serde_json::from_slice(bytes)
            .map_err(|error| SirenStateError::Unreadable(error.to_string()))?;
        state.check()?;
        Ok(state)
    }

    /// ⛔ **Every rule a block must keep** — the lengths, the ranges, the version.
    ///
    /// # Errors
    ///
    /// [`SirenStateError`], naming the first rule broken.
    pub fn check(&self) -> Result<(), SirenStateError> {
        if self.version != STATE_VERSION {
            return Err(SirenStateError::Version(self.version));
        }
        for (what, got, wanted) in [
            ("pattern", self.pattern.len(), PATTERN_STEPS),
            ("modulation sequence", self.mod_seq.len(), MOD_STEPS),
            ("matrix", self.matrix.len(), MATRIX_SLOTS),
        ] {
            if got != wanted {
                return Err(SirenStateError::Length { what, got, wanted });
            }
        }
        if self
            .pattern
            .iter()
            .any(|step| !(-STEP_PITCH..=STEP_PITCH).contains(&step.pitch))
        {
            return Err(SirenStateError::Range("step pitch"));
        }
        if self
            .mod_seq
            .iter()
            .any(|value| !value.is_finite() || value.abs() > 1.0)
        {
            return Err(SirenStateError::Range("sequencer value"));
        }
        if self
            .matrix
            .iter()
            .any(|slot| !slot.depth.is_finite() || slot.depth.abs() > 1.0)
        {
            return Err(SirenStateError::Range("matrix depth"));
        }
        Ok(())
    }

    /// ⛔ **The block as the project keeps it** — compact JSON, its keys always in one order, so
    /// the same state is the same bytes (and the rack's fingerprint of it the same number).
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }
}

/// ⛔ **The block, laid out for the audio thread** — fixed arrays, `Copy`, nothing to free.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Laid {
    /// The pattern.
    pub(crate) pattern: [SirenStep; PATTERN_STEPS],
    /// The sequencer.
    pub(crate) mod_seq: [f32; MOD_STEPS],
    /// The matrix.
    pub(crate) matrix: [SirenSlot; MATRIX_SLOTS],
    /// Whether any slot routes anything — so a voice with an empty matrix skips it.
    pub(crate) routed: bool,
}

impl Laid {
    /// A checked block, laid out. ⚠ The lengths were checked by [`SirenState::check`].
    pub(crate) fn from_state(state: &SirenState) -> Self {
        let mut laid = Self {
            pattern: [SirenStep::default(); PATTERN_STEPS],
            mod_seq: [0.0; MOD_STEPS],
            matrix: [SirenSlot::default(); MATRIX_SLOTS],
            routed: false,
        };
        for (slot, step) in laid.pattern.iter_mut().zip(&state.pattern) {
            *slot = *step;
        }
        for (slot, value) in laid.mod_seq.iter_mut().zip(&state.mod_seq) {
            *slot = *value;
        }
        for (slot, routed) in laid.matrix.iter_mut().zip(&state.matrix) {
            *slot = *routed;
        }
        laid.routed = laid.matrix.iter().any(|slot| {
            slot.source != SirenSource::None
                && slot.destination != SirenDestination::None
                && slot.depth != 0.0
        });
        laid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_round_trips_to_the_same_bytes() {
        let mut state = SirenState::default();
        state.pattern[3] = SirenStep {
            gate: true,
            pitch: -7,
            accent: true,
            tie: true,
        };
        state.matrix[0] = SirenSlot {
            source: SirenSource::Lfo2,
            destination: SirenDestination::Tone,
            depth: -0.5,
        };
        let bytes = state.encode();
        let back = SirenState::parse(&bytes).expect("it reads");
        assert_eq!(back, state);
        assert_eq!(back.encode(), bytes, "the same state is the same bytes");
    }

    #[test]
    fn a_block_it_cannot_read_whole_is_refused() {
        let good = SirenState::default();
        let mut short = good.clone();
        short.pattern.pop();
        let mut loud = good.clone();
        loud.mod_seq[0] = 1.5;
        let mut far = good.clone();
        far.pattern[0].pitch = 25;
        let mut deep = good.clone();
        deep.matrix[0].depth = f32::NAN;
        let mut newer = good;
        newer.version = 2;
        for (bad, why) in [
            (short.encode(), "a short pattern"),
            (loud.encode(), "a sequencer value past 1"),
            (far.encode(), "a step past two octaves"),
            (
                b"{\"version\":1,\"pattern\":[],\"modSeq\":[],\"matrix\":[]}".to_vec(),
                "empty lists",
            ),
            (b"not json".to_vec(), "garbage"),
            (newer.encode(), "a newer version"),
        ] {
            assert!(SirenState::parse(&bad).is_err(), "{why} was taken");
        }
        // ⚠ A NaN does not survive JSON — it writes `null` — so it is refused as unreadable.
        assert!(SirenState::parse(&deep.encode()).is_err());
    }

    #[test]
    fn the_index_tables_name_every_variant_once() {
        for (at, source) in SOURCES.iter().enumerate() {
            assert_eq!(source.index(), at);
        }
        for (at, destination) in DESTINATIONS.iter().enumerate() {
            assert_eq!(destination.index(), at);
        }
    }
}
