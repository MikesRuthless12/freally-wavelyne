//! ⛔ **Wavelyne Wavetable's filter models that need this crate** (TASK-668), installed into
//! the engine with `Engine::set_filter_model` — today one: the frequency-shifting types on
//! [`crate::freqshift`], the product's one shifter.
//!
//! ⚠ The engine holds each one's place with a pass-through
//! ([`wavelyne_wavetable::filter::Wire`]) at its model index
//! ([`wavelyne_wavetable::filter::MODEL_SHIFT`]), so the selector's types exist in the engine's
//! own tests too; [`install`] replaces it, off the audio thread.

pub mod shift;

use wavelyne_wavetable::filter::MODEL_SHIFT;
use wavelyne_wavetable::Engine;

/// ⛔ **Install every model of this folder into `engine`.** Off the audio thread (from
/// `Wavetable::new`); `Engine::prepare` sizes them again at the host's rate.
pub fn install(engine: &mut Engine) {
    engine.set_filter_model(MODEL_SHIFT, &|| Box::new(shift::ShiftFilter::default()));
}
