//! ⛔ **The two filter units' controls** — [`super::BlockId::Filters`] (TASK-668).
//!
//! Per unit: on, type (111 of them, [`crate::filter::CATALOGUE`]), cutoff, resonance, drive,
//! key tracking and mix (the core's seed), then the shape (the type-dependent control,
//! [`crate::filter::ShapeRole`]), the stereo offset (a cutoff a channel), clean drive, and the
//! morph: a second type and how far into it. Add a unit's control by adding a field after
//! [`MORPH`] (and to [`filter_block!`]); add a type by appending to
//! [`crate::filter::CATALOGUE`], never between. ⛔ From `v0.20.0` the layout freezes
//! (SEAMS.md): a later control goes in the Appendix block.

use super::{ParamDef, Taper, Unit};

/// On or off. ⚠ Off is a wire: a source routed to it passes untouched.
pub const ON: usize = 0;
/// Which type ([`crate::filter::TYPE_NAMES`]).
pub const TYPE: usize = 1;
/// The cutoff, in hertz.
pub const CUTOFF: usize = 2;
/// The resonance.
pub const RESONANCE: usize = 3;
/// How hard the input is driven into it.
pub const DRIVE: usize = 4;
/// How far the cutoff follows the key, in percent (100 % is one octave an octave).
pub const KEY_TRACK: usize = 5;
/// Dry against filtered.
pub const MIX: usize = 6;
/// ⛔ The type-dependent control, −100 % to +100 % ([`crate::filter::ShapeRole`] says what it
/// does for each type; zero is each type's own centre).
pub const SHAPE: usize = 7;
/// ⛔ The stereo offset, in semitones: the left channel's cutoff half of it below, the right's
/// half above.
pub const STEREO: usize = 8;
/// Clean drive: the input pushed, never clipped.
pub const CLEAN: usize = 9;
/// ⛔ The type the unit morphs into ([`crate::filter::TYPE_NAMES`]).
pub const MORPH_TYPE: usize = 10;
/// ⛔ How far into it: 0 % is the unit's own type alone, 100 % the morph type alone.
pub const MORPH: usize = 11;
/// How many fields a unit has.
pub const FIELDS: usize = MORPH + 1;

/// How many filter units.
pub const UNITS: usize = 2;

/// ⛔ **Unit `unit` (0 or 1)'s field `field`**, as an index into [`super::PARAMS`].
#[must_use]
pub const fn index(unit: usize, field: usize) -> usize {
    super::base(super::BlockId::Filters) + unit * FIELDS + field
}

/// One unit's controls, its number written into every id and label.
macro_rules! filter_block {
    ($n:literal) => {
        [
            ParamDef::switch(
                concat!("filter", $n, "_on"),
                concat!("Filter ", $n, " On"),
                false,
            ),
            ParamDef::choice(
                concat!("filter", $n, "_type"),
                concat!("Filter ", $n, " Type"),
                crate::filter::TYPE_NAMES,
                0.0,
            ),
            ParamDef::new(
                concat!("filter", $n, "_cutoff"),
                concat!("Filter ", $n, " Cutoff"),
                Unit::Hertz,
                20.0,
                20_000.0,
                2_000.0,
                Taper::Logarithmic,
                0,
            ),
            ParamDef::percent(
                concat!("filter", $n, "_resonance"),
                concat!("Filter ", $n, " Resonance"),
                0.0,
                100.0,
                10.0,
            ),
            ParamDef::percent(
                concat!("filter", $n, "_drive"),
                concat!("Filter ", $n, " Drive"),
                0.0,
                100.0,
                0.0,
            ),
            ParamDef::percent(
                concat!("filter", $n, "_key_track"),
                concat!("Filter ", $n, " Key Track"),
                0.0,
                100.0,
                0.0,
            ),
            ParamDef::percent(
                concat!("filter", $n, "_mix"),
                concat!("Filter ", $n, " Mix"),
                0.0,
                100.0,
                100.0,
            ),
            ParamDef::percent(
                concat!("filter", $n, "_shape"),
                concat!("Filter ", $n, " Shape"),
                -100.0,
                100.0,
                0.0,
            ),
            ParamDef::new(
                concat!("filter", $n, "_stereo"),
                concat!("Filter ", $n, " Stereo"),
                Unit::Semitones,
                -24.0,
                24.0,
                0.0,
                Taper::Linear,
                1,
            ),
            ParamDef::switch(
                concat!("filter", $n, "_clean"),
                concat!("Filter ", $n, " Clean Drive"),
                false,
            ),
            ParamDef::choice(
                concat!("filter", $n, "_morph_type"),
                concat!("Filter ", $n, " Morph Type"),
                crate::filter::TYPE_NAMES,
                0.0,
            ),
            ParamDef::percent(
                concat!("filter", $n, "_morph"),
                concat!("Filter ", $n, " Morph"),
                0.0,
                100.0,
                0.0,
            ),
        ]
    };
}

/// The two units end to end.
const fn two(first: [ParamDef; FIELDS], second: [ParamDef; FIELDS]) -> [ParamDef; 2 * FIELDS] {
    let mut out = [first[0]; 2 * FIELDS];
    let mut field = 0;
    while field < FIELDS {
        out[field] = first[field];
        out[FIELDS + field] = second[field];
        field += 1;
    }
    out
}

/// ⛔ The block.
pub const PARAMS: [ParamDef; UNITS * FIELDS] = two(filter_block!("1"), filter_block!("2"));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::PARAMS as ALL;

    #[test]
    fn the_indices_name_the_controls_they_say() {
        let fields = [
            (ON, "on"),
            (TYPE, "type"),
            (CUTOFF, "cutoff"),
            (RESONANCE, "resonance"),
            (DRIVE, "drive"),
            (KEY_TRACK, "key_track"),
            (MIX, "mix"),
            (SHAPE, "shape"),
            (STEREO, "stereo"),
            (CLEAN, "clean"),
            (MORPH_TYPE, "morph_type"),
            (MORPH, "morph"),
        ];
        assert_eq!(fields.len(), FIELDS);
        for unit in 0..UNITS {
            for (field, id) in fields {
                assert_eq!(
                    ALL[index(unit, field)].id,
                    format!("filter{}_{id}", unit + 1)
                );
            }
        }
    }
}
