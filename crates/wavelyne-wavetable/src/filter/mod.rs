//! ⛔⛔ **The filter seam: [`FilterModel`]** (TASK-668's builder fills it).
//!
//! A voice has two filter units. Each unit runs one **type** at a time ([`TYPE_NAMES`], the
//! `filter1_type` selector); a type is a **model** (a [`FilterModel`] implementation, one per
//! file of this module) and a **mode** of it. Seeded here with one model, [`svf::Svf`], a clean
//! 12 dB state-variable filter in four modes, so the synth is playable.
//!
//! ## Adding a model (TASK-668)
//!
//! 1. Write it in its own file here (`filter/ladder.rs`), implementing [`FilterModel`]: its
//!    state sized for [`crate::SLOTS`] voices in `prepare`, `process` one voice's segment in
//!    place. ⚠ If it needs `wavelyne_dsp`'s shared DSP (its oversamplers, biquads), write it in
//!    `wavelyne_dsp::devices::wavetable::filters` instead and hand it in through
//!    `Engine::set_filter_model` — this crate cannot name `wavelyne_dsp`.
//! 2. Add a constructor to [`MODELS`] (at the end).
//! 3. Append its types to [`TYPE_NAMES`] and [`TYPES`] (each a model index and a mode), at the
//!    end — ⛔ never between: a project stores the selector's index.
//!
//! The engine builds one instance of every model per unit at construction, so changing the type
//! on the audio thread allocates nothing.

pub mod svf;

/// ⛔ **What a filter is told for one segment of one voice.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilterSettings {
    /// The mode within the model ([`Type::mode`]).
    pub mode: usize,
    /// The cutoff, in hertz, already key-tracked and modulated.
    pub cutoff: f64,
    /// The resonance, `0 ..= 1`.
    pub resonance: f64,
    /// The drive, `0 ..= 1`.
    pub drive: f64,
    /// Dry against filtered, `0 ..= 1`.
    pub mix: f64,
    /// The sample rate.
    pub rate: f64,
}

/// ⛔⛔ **One filter model, for every voice of one unit.**
pub trait FilterModel: Send {
    /// ⛔ Size its state for `voices` voices at `rate`. Off the audio thread; may allocate.
    fn prepare(&mut self, rate: f64, voices: usize);
    /// Empty every voice's state.
    fn reset(&mut self);
    /// Empty one voice's state — called when a voice starts.
    fn reset_voice(&mut self, voice: usize);
    /// ⛔ **One voice's segment, in place.** The audio thread: no allocation, no panic.
    fn process(
        &mut self,
        voice: usize,
        settings: &FilterSettings,
        left: &mut [f64],
        right: &mut [f64],
    );
    /// ⛔ The magnitude response at `freq` hertz, in decibels — what the face draws and the
    /// tests measure against.
    fn response_db(&self, settings: &FilterSettings, freq: f64) -> f64;
    /// ⛔ For delivering a model's own data off the audio thread (a drawn response): the device
    /// downcasts to its own type. `self`.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;
}

/// ⛔ One selectable type: which model, and which of its modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Type {
    /// An index into [`MODELS`].
    pub model: usize,
    /// The model's own mode.
    pub mode: usize,
}

/// ⛔ The types, in the selector's order. ⚠ Append, never insert.
pub const TYPE_NAMES: &[&str] = &["Low Pass 12", "High Pass 12", "Band Pass 12", "Notch 12"];

/// ⛔ What each of [`TYPE_NAMES`] is.
pub const TYPES: &[Type] = &[
    Type { model: 0, mode: 0 },
    Type { model: 0, mode: 1 },
    Type { model: 0, mode: 2 },
    Type { model: 0, mode: 3 },
];

/// ⛔ Every model's constructor, in model-index order. ⚠ Append, never insert.
pub const MODELS: &[fn() -> Box<dyn FilterModel>] = &[|| Box::new(svf::Svf::default())];

/// The type at a selector's index; past the end is the first.
#[must_use]
pub fn type_at(index: usize) -> Type {
    TYPES.get(index).copied().unwrap_or(TYPES[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_type_has_a_name_and_a_model() {
        assert_eq!(TYPE_NAMES.len(), TYPES.len());
        for kind in TYPES {
            assert!(kind.model < MODELS.len());
        }
        assert_eq!(type_at(999), TYPES[0]);
    }
}
