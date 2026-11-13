//! ⛔⛔ **Wavelyne Wavetable's controls** — the engine's table
//! (`wavelyne_wavetable::params::PARAMS`) as the roster's [`ParamSpec`]s, converted once at
//! compile time, so the panel and the DSP read one description.
//!
//! ▶ **The index map the face reads is the engine's**: `wavelyne_wavetable::params`, a block per
//! builder ([`BlockId`]), each block's first index [`base`], and each block's fields
//! (`params::osc::index(oscillator, osc::LEVEL)`, `params::filter::index(unit, filter::CUTOFF)`,
//! …). ⚠ The ids follow the same blocks (`osc2_warp1_amount`, `filter1_cutoff`, `env1_attack`),
//! so a face may also find a control by its id.
//!
//! ⛔ `the_table_is_the_engines_control_for_control` holds the conversion to the engine's
//! table, field by field, and the two travel laws to each other across every control.

use crate::device::{ParamSpec, Taper, Unit};
use wavelyne_wavetable::params as engine;

pub use engine::{base, BlockId, COUNT};

/// The engine's unit as the roster's. ⚠ Exhaustive: a unit added on either side stops this
/// compiling.
const fn unit(unit: engine::Unit) -> Unit {
    match unit {
        engine::Unit::None => Unit::None,
        engine::Unit::Decibels => Unit::Decibels,
        engine::Unit::Hertz => Unit::Hertz,
        engine::Unit::Milliseconds => Unit::Milliseconds,
        engine::Unit::Seconds => Unit::Seconds,
        engine::Unit::Percent => Unit::Percent,
        engine::Unit::Semitones => Unit::Semitones,
        engine::Unit::Cents => Unit::Cents,
        engine::Unit::Degrees => Unit::Degrees,
        engine::Unit::Octaves => Unit::Octaves,
        engine::Unit::Count => Unit::Count,
        engine::Unit::Choice => Unit::Choice,
    }
}

/// The engine's taper as the roster's.
const fn taper(taper: engine::Taper) -> Taper {
    match taper {
        engine::Taper::Linear => Taper::Linear,
        engine::Taper::Logarithmic => Taper::Logarithmic,
        engine::Taper::Squared => Taper::Squared,
        engine::Taper::Stepped => Taper::Stepped,
    }
}

/// One control, converted.
const fn spec(definition: &engine::ParamDef) -> ParamSpec {
    ParamSpec {
        id: definition.id,
        name: definition.name,
        unit: unit(definition.unit),
        min: definition.min,
        max: definition.max,
        default: definition.default,
        taper: taper(definition.taper),
        decimals: definition.decimals,
        choices: definition.choices,
    }
}

/// Every control, converted, in the engine's order. ⚠ Only ever borrowed (as [`PARAMS`]), so the
/// one static copy is all there is: clippy's `large_const_arrays` is allowed, as the engine's own
/// table's is.
#[allow(clippy::large_const_arrays)]
const TABLE: [ParamSpec; COUNT] = {
    let mut out = [ParamSpec::new("", "", Unit::None, 0.0, 1.0, 0.0, Taper::Linear, 0); COUNT];
    let mut at = 0;
    while at < COUNT {
        out[at] = spec(&engine::PARAMS[at]);
        at += 1;
    }
    out
};

/// ⛔ **The roster's view of every control** — `DeviceSpec::params` for `wavetable`.
pub const PARAMS: &[ParamSpec] = &TABLE;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_the_engines_control_for_control() {
        assert_eq!(PARAMS.len(), engine::COUNT);
        for (ours, theirs) in PARAMS.iter().zip(engine::PARAMS.iter()) {
            assert_eq!(ours.id, theirs.id);
            assert_eq!(ours.name, theirs.name);
            assert_eq!(ours.choices, theirs.choices);
            assert_eq!(ours.decimals, theirs.decimals);
            assert_eq!(
                (ours.min, ours.max, ours.default),
                (theirs.min, theirs.max, theirs.default)
            );
            // ⛔ Gate 8 across the seam: the two travel laws and the two clamps agree.
            for step in 0..=32 {
                let travel = f64::from(step) / 32.0;
                assert_eq!(
                    ours.from_travel(travel).to_bits(),
                    theirs.value_at(travel).to_bits(),
                    "{}",
                    ours.id
                );
                let value = theirs.value_at(travel);
                assert_eq!(
                    ours.to_travel(value).to_bits(),
                    theirs.travel_of(value).to_bits(),
                    "{}",
                    ours.id
                );
            }
            for value in [f64::NAN, -1e9, 1e9, ours.default] {
                assert_eq!(ours.clamp(value).to_bits(), theirs.clamp(value).to_bits());
            }
        }
        // ⚠ The project's own bound on a device's controls holds the whole table.
        assert!(PARAMS.len() <= 1_024);
    }
}
