//! ⛔ **The modulation sources' controls** — [`super::BlockId::Modulation`].
//!
//! ⚠ **TASK-669's builder owns this file.** Seeded here with what the matrix needs to work: the
//! first envelope (the amp's), one LFO, and the eight macros. The builder appends the other
//! three envelopes, nine LFOs, the multi-segment envelope and the rest after [`MACRO8`], each
//! with its own index constant, and their sources in [`crate::modulation::sources`].

use super::{ParamDef, Taper, Unit};

/// The first LFO's shapes. ⚠ Order is [`crate::modulation::LfoShape`]'s.
pub const LFO_SHAPES: &[&str] = &[
    "Sine",
    "Triangle",
    "Saw Up",
    "Saw Down",
    "Square",
    "Random Steps",
];

/// How the first LFO runs: one phase for every voice, restarted per note, or once per note.
pub const LFO_MODES: &[&str] = &["Free", "Retrigger", "One Shot"];

/// The first LFO's tempo lock: Free, or one cycle per this many beats ([`LFO_SYNC_BEATS`]).
pub const LFO_SYNCS: &[&str] = &[
    "Free", "4 Bars", "2 Bars", "1 Bar", "1/2", "1/4", "1/8", "1/16", "1/32", "1/4T", "1/8T",
    "1/16T", "1/4D", "1/8D", "1/16D",
];

/// One cycle's length in beats for each of [`LFO_SYNCS`] (index 0, Free, is unused).
pub const LFO_SYNC_BEATS: [f64; 15] = [
    0.0,
    16.0,
    8.0,
    4.0,
    2.0,
    1.0,
    0.5,
    0.25,
    0.125,
    2.0 / 3.0,
    1.0 / 3.0,
    1.0 / 6.0,
    1.5,
    0.75,
    0.375,
];

/// Envelope 1's attack, in milliseconds.
pub const ENV1_ATTACK: usize = 0;
/// Its hold.
pub const ENV1_HOLD: usize = 1;
/// Its decay.
pub const ENV1_DECAY: usize = 2;
/// Its sustain, in percent.
pub const ENV1_SUSTAIN: usize = 3;
/// Its release.
pub const ENV1_RELEASE: usize = 4;
/// LFO 1's shape.
pub const LFO1_SHAPE: usize = 5;
/// Its rate, free, in hertz.
pub const LFO1_RATE: usize = 6;
/// Its tempo lock.
pub const LFO1_SYNC: usize = 7;
/// Free, Retrigger or One Shot.
pub const LFO1_MODE: usize = 8;
/// Its start phase, in degrees.
pub const LFO1_PHASE: usize = 9;
/// How long it takes to rise to full depth after its delay, in milliseconds.
pub const LFO1_RISE: usize = 10;
/// How long it waits after a note before rising, in milliseconds.
pub const LFO1_DELAY: usize = 11;
/// Macro 1, 0–100 %.
pub const MACRO1: usize = 12;
/// The last macro.
pub const MACRO8: usize = MACRO1 + MACROS - 1;
/// How many macros.
pub const MACROS: usize = 8;
/// How many fields the block has so far.
pub const FIELDS: usize = MACRO8 + 1;

/// The block's field `field`, as an index into [`super::PARAMS`].
#[must_use]
pub const fn index(field: usize) -> usize {
    super::base(super::BlockId::Modulation) + field
}

/// An envelope time, in milliseconds.
const fn time(id: &'static str, name: &'static str, max: f64, default: f64) -> ParamDef {
    ParamDef::new(
        id,
        name,
        Unit::Milliseconds,
        0.0,
        max,
        default,
        Taper::Squared,
        1,
    )
}

/// One macro.
const fn macro_knob(id: &'static str, name: &'static str) -> ParamDef {
    ParamDef::percent(id, name, 0.0, 100.0, 0.0).fixed()
}

/// ⛔ The block.
pub const PARAMS: &[ParamDef] = &[
    time("env1_attack", "Envelope 1 Attack", 20_000.0, 1.0),
    time("env1_hold", "Envelope 1 Hold", 20_000.0, 0.0),
    time("env1_decay", "Envelope 1 Decay", 20_000.0, 500.0),
    ParamDef::percent("env1_sustain", "Envelope 1 Sustain", 0.0, 100.0, 100.0),
    time("env1_release", "Envelope 1 Release", 20_000.0, 20.0),
    ParamDef::choice("lfo1_shape", "LFO 1 Shape", LFO_SHAPES, 0.0),
    ParamDef::new(
        "lfo1_rate",
        "LFO 1 Rate",
        Unit::Hertz,
        0.01,
        100.0,
        2.0,
        Taper::Logarithmic,
        2,
    ),
    ParamDef::choice("lfo1_sync", "LFO 1 Sync", LFO_SYNCS, 0.0),
    ParamDef::choice("lfo1_mode", "LFO 1 Mode", LFO_MODES, 0.0),
    ParamDef::new(
        "lfo1_phase",
        "LFO 1 Phase",
        Unit::Degrees,
        0.0,
        360.0,
        0.0,
        Taper::Linear,
        0,
    )
    .fixed(),
    time("lfo1_rise", "LFO 1 Rise", 10_000.0, 0.0).fixed(),
    time("lfo1_delay", "LFO 1 Delay", 10_000.0, 0.0).fixed(),
    macro_knob("macro1", "Macro 1"),
    macro_knob("macro2", "Macro 2"),
    macro_knob("macro3", "Macro 3"),
    macro_knob("macro4", "Macro 4"),
    macro_knob("macro5", "Macro 5"),
    macro_knob("macro6", "Macro 6"),
    macro_knob("macro7", "Macro 7"),
    macro_knob("macro8", "Macro 8"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::PARAMS as ALL;

    #[test]
    fn the_indices_name_the_controls_they_say() {
        let fields = [
            (ENV1_ATTACK, "env1_attack"),
            (ENV1_HOLD, "env1_hold"),
            (ENV1_DECAY, "env1_decay"),
            (ENV1_SUSTAIN, "env1_sustain"),
            (ENV1_RELEASE, "env1_release"),
            (LFO1_SHAPE, "lfo1_shape"),
            (LFO1_RATE, "lfo1_rate"),
            (LFO1_SYNC, "lfo1_sync"),
            (LFO1_MODE, "lfo1_mode"),
            (LFO1_PHASE, "lfo1_phase"),
            (LFO1_RISE, "lfo1_rise"),
            (LFO1_DELAY, "lfo1_delay"),
        ];
        for (field, id) in fields {
            assert_eq!(ALL[index(field)].id, id);
        }
        for knob in 0..MACROS {
            assert_eq!(ALL[index(MACRO1 + knob)].id, format!("macro{}", knob + 1));
        }
        assert_eq!(PARAMS.len(), FIELDS);
        assert_eq!(LFO_SYNC_BEATS.len(), LFO_SYNCS.len());
    }
}
