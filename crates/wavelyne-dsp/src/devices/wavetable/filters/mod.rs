//! ⛔ **Wavelyne Wavetable's filter models that need this crate** (TASK-668), installed into
//! the engine with `Engine::set_filter_model` — today one: the frequency-shifting types on
//! [`crate::freqshift`], the product's one shifter.
//!
//! ⚠ The engine holds each one's place with a pass-through
//! ([`wavelyne_wavetable::filter::Wire`]) at its model index
//! ([`wavelyne_wavetable::filter::MODEL_SHIFT`]), so the selector's types exist in the engine's
//! own tests too; [`install`] replaces it, off the audio thread.

pub mod shift;

use wavelyne_wavetable::filter::{FilterModel, MODELS, MODEL_SHIFT};
use wavelyne_wavetable::Engine;

/// ⛔ **Install every model of this folder into `engine`.** Off the audio thread (from
/// `Wavetable::new`); `Engine::prepare` sizes them again at the host's rate.
pub fn install(engine: &mut Engine) {
    engine.set_filter_model(MODEL_SHIFT, &|| Box::new(shift::ShiftFilter::default()));
}

/// ⛔ **The model at `index`, as the device plays it**: this folder's own where it installs one
/// (the frequency shifter), the engine's [`MODELS`] otherwise; `None` past the list. For a
/// filter outside the voices — the effects rack's synth filter (TASK-671) — so every type sounds
/// there as it does in a voice, never as the engine's placeholder. Off the audio thread.
#[must_use]
pub fn model(index: usize) -> Option<Box<dyn FilterModel>> {
    if index == MODEL_SHIFT {
        return Some(Box::new(shift::ShiftFilter::default()));
    }
    MODELS.get(index).map(|make| make())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_outside_the_voices_is_the_one_the_voices_play() {
        // ⛔ The effects rack's synth filter builds its model here: the shifting types are this
        // crate's shifter, never the engine's pass-through placeholder.
        let mut shifter = model(MODEL_SHIFT).expect("the shifter");
        assert!(shifter
            .as_any_mut()
            .downcast_mut::<shift::ShiftFilter>()
            .is_some());
        assert!(model(0).is_some());
        assert!(model(MODELS.len()).is_none());
    }
}
