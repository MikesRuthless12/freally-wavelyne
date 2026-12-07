//! ⛔ **Sample and Multisample modes' controls** — [`super::BlockId::Sample`] (TASK-664).
//!
//! Each of the three main oscillators has the same [`FIELDS`] controls, written once by
//! [`sample_block!`] and laid out oscillator after oscillator: oscillator `n`'s field `f` is
//! [`index`]`(n, f)`. ⚠ **Granular mode reads them too** (TASK-665): the region, the loop and
//! the speed are where its grains read from (`super::kinds::blocks_of`).
//!
//! ## What the controls mean
//!
//! - **The region** is [`START`] to [`END`], each a share of the sample (or of a multisample's
//!   zone). The oscillator's own *Position* is where in the region a note starts.
//! - **The loop** is [`LOOP_START`] to [`LOOP_END`], a share of the region — of the span from
//!   the note's start to the region's end when [`LOOP_RELATIVE`] is on — played as
//!   [`LOOP_MODE`] says, its seam crossfaded by [`CROSSFADE`]. With [`LOOP_LINK`] on, the loop
//!   end control is the loop's **length**, so moving its start keeps its length.
//! - **The speed** is [`SPEED`] (a share of [`SPEED_RANGE`]'s multiple, negative backwards) on
//!   top of the note's own pitch — or, with [`TEMPO_LOCK`] on, of the rate that plays the
//!   region in [`BEATS`] beats of the song.
//! - **Slices** (data, in the state blob's `SMPL` section) are played as [`SLICE_MODE`] says;
//!   [`SLICE`] picks one, and any modulation source can move it.
//! - **A multisample** picks its zone by key and velocity; [`TIMBRE_SHIFT`] plays a neighbouring
//!   zone transposed to the note (a darker or brighter take of it) and [`ROUND_ROBIN`] says how
//!   its takes alternate.
//!
//! ⛔ Every name here is our own plain English, never a reference's.

use super::{ParamDef, Taper, Unit};

/// The loop's modes. ⚠ Order is the device's `kinds::player::LoopMode`.
pub const LOOP_MODES: &[&str] = &[
    "Off",
    "Forward",
    "Back and Forth",
    "Reverse",
    "Until Release",
    "Back and Forth Tail",
];

/// The speed control's ranges, as their multiples ([`SPEED_FACTORS`]).
pub const SPEED_RANGES: &[&str] = &["1x", "2x", "4x", "8x"];

/// Each of [`SPEED_RANGES`]' multiples: the speed control at its top plays this many times as
/// fast.
pub const SPEED_FACTORS: [f64; 4] = [1.0, 2.0, 4.0, 8.0];

/// How slices are played. ⚠ Order is the device's `kinds::player::SliceMode`.
pub const SLICE_MODES: &[&str] = &["Off", "Play to End", "One Slice", "By Key"];

/// How a multisample's takes alternate.
pub const ROUND_ROBINS: &[&str] = &["Cycle", "Random", "First Only"];

// ── One oscillator's fields ─────────────────────────────────────────────────────────

/// Where the region starts, a share of the sample, 0–100 %.
pub const START: usize = 0;
/// Where it ends.
pub const END: usize = 1;
/// The loop's mode ([`LOOP_MODES`]).
pub const LOOP_MODE: usize = 2;
/// Where the loop starts, a share of the region.
pub const LOOP_START: usize = 3;
/// Where it ends (its length, with [`LOOP_LINK`] on).
pub const LOOP_END: usize = 4;
/// The loop seam's crossfade, a share of the most the loop allows.
pub const CROSSFADE: usize = 5;
/// Whether the loop is placed from the note's start rather than the region's.
pub const LOOP_RELATIVE: usize = 6;
/// Whether [`LOOP_END`] is the loop's length.
pub const LOOP_LINK: usize = 7;
/// The speed, a share of [`SPEED_RANGE`]'s multiple; negative plays backwards.
pub const SPEED: usize = 8;
/// The speed's range ([`SPEED_RANGES`]).
pub const SPEED_RANGE: usize = 9;
/// Whether the region plays backwards.
pub const REVERSE: usize = 10;
/// Whether the speed is locked to the song's tempo.
pub const TEMPO_LOCK: usize = 11;
/// How many beats the region lasts, tempo-locked.
pub const BEATS: usize = 12;
/// How much of a note's start is random.
pub const RANDOM_START: usize = 13;
/// How slices are played ([`SLICE_MODES`]).
pub const SLICE_MODE: usize = 14;
/// Which slice, a share of the slices.
pub const SLICE: usize = 15;
/// A multisample's zone shift, in semitones.
pub const TIMBRE_SHIFT: usize = 16;
/// How a multisample's takes alternate ([`ROUND_ROBINS`]).
pub const ROUND_ROBIN: usize = 17;
/// How many fields an oscillator has.
pub const FIELDS: usize = ROUND_ROBIN + 1;

/// ⛔ **Oscillator `oscillator` (0, 1 or 2)'s field `field`**, as an index into
/// [`super::PARAMS`].
#[must_use]
pub const fn index(oscillator: usize, field: usize) -> usize {
    super::base(super::BlockId::Sample) + oscillator * FIELDS + field
}

/// ⛔ **One oscillator's sample controls**, its number `$n` written into every id and label.
macro_rules! sample_block {
    ($n:literal) => {
        [
            ParamDef::percent(
                concat!("osc", $n, "_sample_start"),
                concat!("Osc ", $n, " Sample Start"),
                0.0,
                100.0,
                0.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_sample_end"),
                concat!("Osc ", $n, " Sample End"),
                0.0,
                100.0,
                100.0,
            ),
            ParamDef::choice(
                concat!("osc", $n, "_loop_mode"),
                concat!("Osc ", $n, " Loop Mode"),
                LOOP_MODES,
                0.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_loop_start"),
                concat!("Osc ", $n, " Loop Start"),
                0.0,
                100.0,
                0.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_loop_end"),
                concat!("Osc ", $n, " Loop End"),
                0.0,
                100.0,
                100.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_loop_crossfade"),
                concat!("Osc ", $n, " Loop Crossfade"),
                0.0,
                100.0,
                0.0,
            ),
            ParamDef::switch(
                concat!("osc", $n, "_loop_relative"),
                concat!("Osc ", $n, " Loop From Start"),
                false,
            ),
            ParamDef::switch(
                concat!("osc", $n, "_loop_link"),
                concat!("Osc ", $n, " Loop Length Lock"),
                false,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_sample_speed"),
                concat!("Osc ", $n, " Speed"),
                -100.0,
                100.0,
                100.0,
            ),
            ParamDef::choice(
                concat!("osc", $n, "_speed_range"),
                concat!("Osc ", $n, " Speed Range"),
                SPEED_RANGES,
                0.0,
            ),
            ParamDef::switch(
                concat!("osc", $n, "_sample_reverse"),
                concat!("Osc ", $n, " Reverse"),
                false,
            ),
            ParamDef::switch(
                concat!("osc", $n, "_tempo_lock"),
                concat!("Osc ", $n, " Tempo Lock"),
                false,
            ),
            ParamDef::new(
                concat!("osc", $n, "_sample_beats"),
                concat!("Osc ", $n, " Sample Beats"),
                Unit::Count,
                1.0,
                64.0,
                4.0,
                Taper::Stepped,
                0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_random_start"),
                concat!("Osc ", $n, " Random Start"),
                0.0,
                100.0,
                0.0,
            ),
            ParamDef::choice(
                concat!("osc", $n, "_slice_mode"),
                concat!("Osc ", $n, " Slice Mode"),
                SLICE_MODES,
                0.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_slice"),
                concat!("Osc ", $n, " Slice"),
                0.0,
                100.0,
                0.0,
            ),
            ParamDef::new(
                concat!("osc", $n, "_timbre_shift"),
                concat!("Osc ", $n, " Timbre Shift"),
                Unit::Semitones,
                -24.0,
                24.0,
                0.0,
                Taper::Linear,
                1,
            ),
            ParamDef::choice(
                concat!("osc", $n, "_round_robin"),
                concat!("Osc ", $n, " Round Robin"),
                ROUND_ROBINS,
                0.0,
            ),
        ]
    };
}

/// The three oscillators' blocks, end to end.
const fn three(
    first: [ParamDef; FIELDS],
    second: [ParamDef; FIELDS],
    third: [ParamDef; FIELDS],
) -> [ParamDef; 3 * FIELDS] {
    let mut out = [first[0]; 3 * FIELDS];
    let mut field = 0;
    while field < FIELDS {
        out[field] = first[field];
        out[FIELDS + field] = second[field];
        out[2 * FIELDS + field] = third[field];
        field += 1;
    }
    out
}

/// ⛔ The block: the three oscillators' sample controls.
pub const PARAMS: [ParamDef; 3 * FIELDS] =
    three(sample_block!("1"), sample_block!("2"), sample_block!("3"));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::PARAMS as ALL;

    #[test]
    fn the_indices_name_the_controls_they_say() {
        let fields = [
            (START, "sample_start"),
            (END, "sample_end"),
            (LOOP_MODE, "loop_mode"),
            (LOOP_START, "loop_start"),
            (LOOP_END, "loop_end"),
            (CROSSFADE, "loop_crossfade"),
            (LOOP_RELATIVE, "loop_relative"),
            (LOOP_LINK, "loop_link"),
            (SPEED, "sample_speed"),
            (SPEED_RANGE, "speed_range"),
            (REVERSE, "sample_reverse"),
            (TEMPO_LOCK, "tempo_lock"),
            (BEATS, "sample_beats"),
            (RANDOM_START, "random_start"),
            (SLICE_MODE, "slice_mode"),
            (SLICE, "slice"),
            (TIMBRE_SHIFT, "timbre_shift"),
            (ROUND_ROBIN, "round_robin"),
        ];
        assert_eq!(fields.len(), FIELDS);
        for oscillator in 0..crate::OSCILLATORS {
            for (field, id) in fields {
                assert_eq!(
                    ALL[index(oscillator, field)].id,
                    format!("osc{}_{id}", oscillator + 1)
                );
            }
        }
        assert_eq!(SPEED_FACTORS.len(), SPEED_RANGES.len());
    }

    #[test]
    fn the_defaults_play_a_sample_as_it_was_recorded() {
        // ⚠ The whole sample, once, forwards, at the note's own pitch: nothing a producer did not
        // ask for.
        let at = |field: usize| ALL[index(0, field)].default;
        assert_eq!((at(START), at(END)), (0.0, 100.0));
        assert_eq!(at(LOOP_MODE), 0.0);
        assert_eq!(at(SPEED), 100.0);
        assert_eq!(SPEED_FACTORS[at(SPEED_RANGE) as usize], 1.0);
        assert_eq!(at(REVERSE), 0.0);
        assert_eq!(at(TEMPO_LOCK), 0.0);
        assert_eq!(at(RANDOM_START), 0.0);
        assert_eq!(at(SLICE_MODE), 0.0);
        assert_eq!(at(TIMBRE_SHIFT), 0.0);
    }
}
