//! ⛔ **The voice engine's controls** — [`super::BlockId::Core`] (TASK-661).
//!
//! ⚠ No bend range: Wavelyne's instruments are handed the wheel already in semitones, scaled
//! once at the MIDI door (`wavelyne_dsp::device::Expression::Bend`), so a range here would be a
//! second opinion about the same wheel.

use super::{ParamDef, Taper, Unit};

/// Poly, Mono or Legato. ⚠ Legato is mono with no retrigger on overlapping notes.
pub const VOICE_MODES: &[&str] = &["Poly", "Mono", "Legato"];

/// The quality tiers: the oscillators run at 1×, 2× or 4× (the sync warp at least 2×).
pub const OVERSAMPLINGS: &[&str] = &["1x", "2x", "4x"];

/// Poly, Mono or Legato.
pub const VOICE_MODE: usize = 0;
/// The voice limit, 1 to 32.
pub const VOICES: usize = 1;
/// The glide's time, in milliseconds.
pub const GLIDE: usize = 2;
/// The glide's curve: negative starts slow, positive starts fast.
pub const GLIDE_CURVE: usize = 3;
/// Whether the glide happens only between overlapping notes.
pub const GLIDE_LEGATO: usize = 4;
/// Whether the glide's time is per octave of the interval rather than per glide.
pub const GLIDE_SCALED: usize = 5;
/// 1×, 2× or 4×.
pub const OVERSAMPLING: usize = 6;
/// How far velocity moves the level, in percent.
pub const VELOCITY: usize = 7;
/// The output, in decibels.
pub const LEVEL: usize = 8;
/// How many.
pub const FIELDS: usize = LEVEL + 1;

/// ⛔ The block, in panel order.
pub const PARAMS: &[ParamDef] = &[
    ParamDef::choice("voice_mode", "Voice Mode", VOICE_MODES, 0.0),
    ParamDef::new(
        "voices",
        "Voices",
        Unit::Count,
        1.0,
        crate::MAX_VOICES as f64,
        16.0,
        Taper::Stepped,
        0,
    ),
    ParamDef::new(
        "glide",
        "Glide",
        Unit::Milliseconds,
        0.0,
        5_000.0,
        0.0,
        Taper::Squared,
        0,
    )
    .fixed(),
    ParamDef::percent("glide_curve", "Glide Curve", -100.0, 100.0, 0.0).fixed(),
    ParamDef::switch("glide_legato", "Legato Glide", false),
    ParamDef::switch("glide_scaled", "Scaled Glide", false),
    ParamDef::choice("oversampling", "Oversampling", OVERSAMPLINGS, 0.0),
    ParamDef::percent("velocity", "Velocity", 0.0, 100.0, 100.0).fixed(),
    ParamDef::new(
        "level",
        "Level",
        Unit::Decibels,
        -48.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    )
    .fixed(),
];

/// The factor each [`OVERSAMPLINGS`] tier runs at.
pub const FACTORS: [usize; 3] = [1, 2, 4];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_indices_name_the_controls_they_say() {
        let at = |index: usize| PARAMS[index].id;
        assert_eq!(at(VOICE_MODE), "voice_mode");
        assert_eq!(at(VOICES), "voices");
        assert_eq!(at(GLIDE), "glide");
        assert_eq!(at(GLIDE_CURVE), "glide_curve");
        assert_eq!(at(GLIDE_LEGATO), "glide_legato");
        assert_eq!(at(GLIDE_SCALED), "glide_scaled");
        assert_eq!(at(OVERSAMPLING), "oversampling");
        assert_eq!(at(VELOCITY), "velocity");
        assert_eq!(at(LEVEL), "level");
        assert_eq!(PARAMS.len(), FIELDS);
        assert_eq!(FACTORS.len(), OVERSAMPLINGS.len());
    }
}
