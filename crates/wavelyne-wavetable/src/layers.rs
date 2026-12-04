//! ⛔⛔ **Two layers, stacked or split** (TASK-672).
//!
//! ▶ Each of a voice's five sources (the three oscillators, the sub, the noise) belongs to one of
//! two layers (*Osc 1 Layer* … *Noise Layer*). With the layers on, a struck note sounds a layer's
//! sources only where the note falls in that layer's zone:
//!
//! - **Stacked**: a layer plays every note inside its own key range and velocity range — both
//!   layers on one key (a pad under a lead), or velocity layers (a soft and a hard sound), or
//!   ranges that do not overlap (a split by hand);
//! - **Split**: layer 1 below the *Split Key*, layer 2 from it up — each still inside its ranges.
//!
//! Each layer moves its sources by its own transpose and scales them by its own level, so a split
//! is a bass an octave down under a lead. A note no layer takes starts no voice at all.
//!
//! ⚠ **Off** (the default): every source sounds on every note, untransposed, at its own level —
//! the synth as it was before the layers.
//!
//! The layers' names (what the face shows) are the state blob's `LAYR` section
//! ([`crate::state::Layers`]).

use crate::params::tuning as t;

/// How many sources a voice has: three oscillators, the sub, the noise.
pub const SOURCES: usize = 5;

/// The sub's source index.
pub const SUB: usize = 3;

/// The noise's source index.
pub const NOISE: usize = 4;

/// ⛔ Every source sounding.
pub const ALL: u8 = (1 << SOURCES) - 1;

/// ⛔ **How the layers share the keyboard.** ⚠ Order is [`t::LAYER_MODES`]'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// One sound: every source on every note.
    Off,
    /// Each layer inside its own ranges.
    Stacked,
    /// Layer 1 below the split key, layer 2 from it up.
    Split,
}

impl Mode {
    /// The mode at `index`, or [`Self::Off`].
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Stacked,
            2 => Self::Split,
            _ => Self::Off,
        }
    }
}

/// A control's value.
fn value(params: &[f64], field: usize) -> f64 {
    params.get(t::index(field)).copied().unwrap_or_else(|| {
        crate::params::PARAMS
            .get(t::index(field))
            .map_or(0.0, |param| param.default)
    })
}

/// The layers' mode.
#[must_use]
pub fn mode(params: &[f64]) -> Mode {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let index = value(params, t::LAYER_MODE).round().max(0.0) as usize;
    Mode::from_index(index)
}

/// ⛔ Which layer source `source` belongs to (`0` or `1`).
#[must_use]
pub fn layer_of(params: &[f64], source: usize) -> usize {
    usize::from(value(params, t::SOURCE_LAYER + source.min(SOURCES - 1)) >= 0.5)
}

/// ⛔ **Whether layer `layer` takes `note` at `velocity`** (`0 ..= 1`).
#[must_use]
pub fn takes(params: &[f64], layer: usize, note: u8, velocity: f64) -> bool {
    let field = |f: usize| value(params, t::layer(layer, f));
    let note = f64::from(note);
    let midi = (velocity.clamp(0.0, 1.0) * 127.0).round();
    let inside = note >= field(t::LAYER_KEY_LOW)
        && note <= field(t::LAYER_KEY_HIGH)
        && midi >= field(t::LAYER_VELOCITY_LOW)
        && midi <= field(t::LAYER_VELOCITY_HIGH);
    let side = match mode(params) {
        Mode::Off | Mode::Stacked => true,
        Mode::Split => (note >= value(params, t::SPLIT_KEY)) == (layer == 1),
    };
    inside && side
}

/// ⛔⛔ **Which sources a note sounds** — a bit per source ([`ALL`] with the layers off).
#[must_use]
pub fn mask(params: &[f64], note: u8, velocity: f64) -> u8 {
    if mode(params) == Mode::Off {
        return ALL;
    }
    let zones = [
        takes(params, 0, note, velocity),
        takes(params, 1, note, velocity),
    ];
    (0..SOURCES)
        .filter(|source| zones[layer_of(params, *source)])
        .fold(0, |mask, source| mask | (1 << source))
}

/// ⛔ **How a source is moved and scaled by its layer**: semitones and a gain (none and one with
/// the layers off). Read once a tick.
#[must_use]
pub fn shape(params: &[f64], source: usize) -> (f64, f64) {
    if mode(params) == Mode::Off {
        return (0.0, 1.0);
    }
    let layer = layer_of(params, source);
    (
        value(params, t::layer(layer, t::LAYER_TRANSPOSE)),
        value(params, t::layer(layer, t::LAYER_LEVEL)) / 100.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> Vec<f64> {
        crate::params::defaults()
    }

    fn set(params: &mut [f64], field: usize, value: f64) {
        params[t::index(field)] = value;
    }

    #[test]
    fn off_every_source_sounds_unmoved() {
        let p = params();
        for note in [0, 60, 127] {
            assert_eq!(mask(&p, note, 0.5), ALL);
        }
        assert_eq!(shape(&p, 2), (0.0, 1.0));
    }

    #[test]
    fn a_split_sounds_each_layers_sources_on_its_side() {
        let mut p = params();
        set(&mut p, t::LAYER_MODE, 2.0);
        set(&mut p, t::SPLIT_KEY, 60.0);
        // Osc 3 and the sub are layer 2.
        set(&mut p, t::SOURCE_LAYER + 2, 1.0);
        set(&mut p, t::SOURCE_LAYER + SUB, 1.0);
        set(&mut p, t::layer(0, t::LAYER_TRANSPOSE), -12.0);
        set(&mut p, t::layer(1, t::LAYER_LEVEL), 50.0);
        assert_eq!(mask(&p, 59, 0.8), 0b10011);
        assert_eq!(mask(&p, 60, 0.8), 0b01100);
        assert_eq!(shape(&p, 0), (-12.0, 1.0));
        assert_eq!(shape(&p, SUB), (0.0, 0.5));
    }

    #[test]
    fn stacked_layers_keep_their_own_ranges() {
        let mut p = params();
        set(&mut p, t::LAYER_MODE, 1.0);
        set(&mut p, t::SOURCE_LAYER + 1, 1.0);
        // Layer 2 only above velocity 100: a hard-hit layer.
        set(&mut p, t::layer(1, t::LAYER_VELOCITY_LOW), 100.0);
        // Layer 1 only up to C5.
        set(&mut p, t::layer(0, t::LAYER_KEY_HIGH), 72.0);
        assert_eq!(mask(&p, 60, 0.5), 0b11101);
        assert_eq!(mask(&p, 60, 1.0), ALL);
        assert_eq!(mask(&p, 80, 1.0), 0b00010);
        assert_eq!(mask(&p, 80, 0.5), 0, "no layer takes it");
    }
}
