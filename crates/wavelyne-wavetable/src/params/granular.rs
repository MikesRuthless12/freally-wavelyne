//! ⛔ **Granular mode's controls** — [`super::BlockId::Granular`] (TASK-665).
//!
//! Each of the three main oscillators has the same [`FIELDS`] controls, written once by
//! [`granular_block!`]: oscillator `n`'s field `f` is [`index`]`(n, f)`. ⚠ Granular mode also
//! reads the oscillator's **sample** controls (`super::sample`): its region and its loop (with
//! [`LOOP`] on, the grains stay inside it).
//!
//! ## What the controls mean
//!
//! - **The cloud**: grains of [`SIZE`] milliseconds, [`DENSITY`] of them overlapping (or one
//!   every [`SYNC`] note value of the song), read from the oscillator's *Position*, which moves
//!   at [`SCAN`] (100 % is the sample's own pace, 0 stands still, negative goes back) unless
//!   [`FREEZE`] holds it.
//! - **Pitch and time apart**: a grain's pitch is the note's; the read position's pace is
//!   [`SCAN`]'s. Neither moves the other.
//! - **The spray**, each per grain, drawn from the voice's seed: position, timing, pitch, pan,
//!   level, length and the window's amount and skew.
//! - **The window**: one of nine [`WINDOWS`], [`WINDOW_AMOUNT`] of it (none is a plain gate),
//!   its peak leaned by [`WINDOW_SKEW`].
//! - **Forwards and backwards**: [`REVERSE`] is the chance a grain reads backwards.
//! - **A chord** ([`CHORD`]): each grain takes the next note of the chord across
//!   [`CHORD_RANGE`] octaves, in [`CHORD_PATTERN`]'s order.
//! - [`ALIGN`] starts each grain on a whole period of the note, so a pitched sound stays one
//!   pitch; [`WARM_START`] begins a note with its cloud already full.
//!
//! ⛔ Every name here is our own plain English, never a reference's.

use super::modulation::LFO_SYNCS;
use super::{ParamDef, Taper, Unit};

/// ⛔ The grain sync's note values — the first LFO's list (`super::modulation::LFO_SYNCS`), so
/// one beat table serves both (`LFO_SYNC_BEATS`); "Free" is the density's own rate.
pub const SYNCS: &[&str] = LFO_SYNCS;

/// The nine grain windows. ⚠ Order is the device's `kinds::granular::window`.
pub const WINDOWS: &[&str] = &[
    "Hann",
    "Sine",
    "Triangle",
    "Tukey",
    "Gaussian",
    "Trapezoid",
    "Blackman",
    "Decay",
    "Swell",
];

/// The chords a cloud can spread its grains across. ⚠ Order is [`CHORD_STEPS`]'.
pub const CHORDS: &[&str] = &[
    "Off",
    "Octaves",
    "Fifths",
    "Major",
    "Minor",
    "Suspended",
    "Major Seventh",
    "Minor Seventh",
    "Dominant Seventh",
];

/// Each of [`CHORDS`]' notes above its root, in semitones, inside one octave.
pub const CHORD_STEPS: [&[f64]; 9] = [
    &[0.0],
    &[0.0],
    &[0.0, 7.0],
    &[0.0, 4.0, 7.0],
    &[0.0, 3.0, 7.0],
    &[0.0, 5.0, 7.0],
    &[0.0, 4.0, 7.0, 11.0],
    &[0.0, 3.0, 7.0, 10.0],
    &[0.0, 4.0, 7.0, 10.0],
];

/// The order a chord's notes are taken in.
pub const CHORD_PATTERNS: &[&str] = &["Up", "Down", "Up and Down", "Random"];

// ── One oscillator's fields ─────────────────────────────────────────────────────────

/// A grain's length, in milliseconds.
pub const SIZE: usize = 0;
/// How many grains overlap.
pub const DENSITY: usize = 1;
/// Grains on the song's grid ([`SYNCS`]); "Free" is [`DENSITY`]'s rate.
pub const SYNC: usize = 2;
/// How fast the read position moves, a share of the sample's own pace.
pub const SCAN: usize = 3;
/// Whether the read position stands still.
pub const FREEZE: usize = 4;
/// How far a grain's start is scattered, a share of the region.
pub const SPRAY: usize = 5;
/// How much a grain's moment is scattered.
pub const TIMING_SPRAY: usize = 6;
/// How far a grain's pitch is scattered, in semitones.
pub const PITCH_SPRAY: usize = 7;
/// How far a grain's pan is scattered.
pub const PAN_SPRAY: usize = 8;
/// How much a grain's level is scattered.
pub const LEVEL_SPRAY: usize = 9;
/// How much a grain's length is scattered.
pub const SIZE_SPRAY: usize = 10;
/// The window's shape ([`WINDOWS`]).
pub const WINDOW: usize = 11;
/// How much of the window a grain wears.
pub const WINDOW_AMOUNT: usize = 12;
/// Where the window's peak leans, −100 (early) to 100 (late).
pub const WINDOW_SKEW: usize = 13;
/// How much the window's amount and skew are scattered per grain.
pub const WINDOW_SPRAY: usize = 14;
/// The chance a grain reads backwards.
pub const REVERSE: usize = 15;
/// How far a grain's length follows the key (100 %: an octave up halves it).
pub const SIZE_TRACK: usize = 16;
/// Whether the grains stay inside the loop.
pub const LOOP: usize = 17;
/// The chord ([`CHORDS`]).
pub const CHORD: usize = 18;
/// How many octaves it spans.
pub const CHORD_RANGE: usize = 19;
/// The order its notes are taken in ([`CHORD_PATTERNS`]).
pub const CHORD_PATTERN: usize = 20;
/// Whether each grain starts on a whole period of the note.
pub const ALIGN: usize = 21;
/// Whether a note begins with its cloud full.
pub const WARM_START: usize = 22;
/// How many fields an oscillator has.
pub const FIELDS: usize = WARM_START + 1;

/// ⛔ **Oscillator `oscillator` (0, 1 or 2)'s field `field`**, as an index into
/// [`super::PARAMS`].
#[must_use]
pub const fn index(oscillator: usize, field: usize) -> usize {
    super::base(super::BlockId::Granular) + oscillator * FIELDS + field
}

/// A spray, 0–100 %, with its resolution at the bottom.
const fn spray(id: &'static str, name: &'static str) -> ParamDef {
    ParamDef::new(id, name, Unit::Percent, 0.0, 100.0, 0.0, Taper::Squared, 0)
}

/// ⛔ **One oscillator's granular controls**, its number `$n` written into every id and label.
macro_rules! granular_block {
    ($n:literal) => {
        [
            ParamDef::new(
                concat!("osc", $n, "_grain_size"),
                concat!("Osc ", $n, " Grain Size"),
                Unit::Milliseconds,
                2.0,
                2_000.0,
                100.0,
                Taper::Logarithmic,
                1,
            ),
            ParamDef::new(
                concat!("osc", $n, "_grain_density"),
                concat!("Osc ", $n, " Grain Density"),
                Unit::None,
                0.25,
                64.0,
                4.0,
                Taper::Logarithmic,
                2,
            ),
            ParamDef::choice(
                concat!("osc", $n, "_grain_sync"),
                concat!("Osc ", $n, " Grain Sync"),
                SYNCS,
                0.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_grain_scan"),
                concat!("Osc ", $n, " Grain Scan"),
                -400.0,
                400.0,
                100.0,
            ),
            ParamDef::switch(
                concat!("osc", $n, "_grain_freeze"),
                concat!("Osc ", $n, " Grain Freeze"),
                false,
            ),
            spray(
                concat!("osc", $n, "_grain_spray"),
                concat!("Osc ", $n, " Grain Spray"),
            ),
            spray(
                concat!("osc", $n, "_grain_timing_spray"),
                concat!("Osc ", $n, " Grain Timing Spray"),
            ),
            ParamDef::new(
                concat!("osc", $n, "_grain_pitch_spray"),
                concat!("Osc ", $n, " Grain Pitch Spray"),
                Unit::Semitones,
                0.0,
                24.0,
                0.0,
                Taper::Squared,
                2,
            ),
            spray(
                concat!("osc", $n, "_grain_pan_spray"),
                concat!("Osc ", $n, " Grain Pan Spray"),
            ),
            spray(
                concat!("osc", $n, "_grain_level_spray"),
                concat!("Osc ", $n, " Grain Level Spray"),
            ),
            spray(
                concat!("osc", $n, "_grain_size_spray"),
                concat!("Osc ", $n, " Grain Size Spray"),
            ),
            ParamDef::choice(
                concat!("osc", $n, "_grain_window"),
                concat!("Osc ", $n, " Grain Window"),
                WINDOWS,
                0.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_grain_window_amount"),
                concat!("Osc ", $n, " Window Amount"),
                0.0,
                100.0,
                100.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_grain_window_skew"),
                concat!("Osc ", $n, " Window Skew"),
                -100.0,
                100.0,
                0.0,
            ),
            spray(
                concat!("osc", $n, "_grain_window_spray"),
                concat!("Osc ", $n, " Window Spray"),
            ),
            ParamDef::percent(
                concat!("osc", $n, "_grain_reverse"),
                concat!("Osc ", $n, " Grain Reverse"),
                0.0,
                100.0,
                0.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_grain_size_track"),
                concat!("Osc ", $n, " Grain Size Track"),
                0.0,
                100.0,
                0.0,
            ),
            ParamDef::switch(
                concat!("osc", $n, "_grain_loop"),
                concat!("Osc ", $n, " Grain Loop"),
                false,
            ),
            ParamDef::choice(
                concat!("osc", $n, "_grain_chord"),
                concat!("Osc ", $n, " Grain Chord"),
                CHORDS,
                0.0,
            ),
            ParamDef::new(
                concat!("osc", $n, "_grain_chord_range"),
                concat!("Osc ", $n, " Chord Range"),
                Unit::Octaves,
                1.0,
                4.0,
                1.0,
                Taper::Stepped,
                0,
            ),
            ParamDef::choice(
                concat!("osc", $n, "_grain_chord_pattern"),
                concat!("Osc ", $n, " Chord Pattern"),
                CHORD_PATTERNS,
                0.0,
            ),
            ParamDef::switch(
                concat!("osc", $n, "_grain_align"),
                concat!("Osc ", $n, " Grain Align"),
                false,
            ),
            ParamDef::switch(
                concat!("osc", $n, "_grain_warm_start"),
                concat!("Osc ", $n, " Warm Start"),
                true,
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

/// ⛔ The block: the three oscillators' granular controls.
pub const PARAMS: [ParamDef; 3 * FIELDS] = three(
    granular_block!("1"),
    granular_block!("2"),
    granular_block!("3"),
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::PARAMS as ALL;

    #[test]
    fn the_indices_name_the_controls_they_say() {
        let fields = [
            (SIZE, "grain_size"),
            (DENSITY, "grain_density"),
            (SYNC, "grain_sync"),
            (SCAN, "grain_scan"),
            (FREEZE, "grain_freeze"),
            (SPRAY, "grain_spray"),
            (TIMING_SPRAY, "grain_timing_spray"),
            (PITCH_SPRAY, "grain_pitch_spray"),
            (PAN_SPRAY, "grain_pan_spray"),
            (LEVEL_SPRAY, "grain_level_spray"),
            (SIZE_SPRAY, "grain_size_spray"),
            (WINDOW, "grain_window"),
            (WINDOW_AMOUNT, "grain_window_amount"),
            (WINDOW_SKEW, "grain_window_skew"),
            (WINDOW_SPRAY, "grain_window_spray"),
            (REVERSE, "grain_reverse"),
            (SIZE_TRACK, "grain_size_track"),
            (LOOP, "grain_loop"),
            (CHORD, "grain_chord"),
            (CHORD_RANGE, "grain_chord_range"),
            (CHORD_PATTERN, "grain_chord_pattern"),
            (ALIGN, "grain_align"),
            (WARM_START, "grain_warm_start"),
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
        assert_eq!(CHORD_STEPS.len(), CHORDS.len());
        assert_eq!(WINDOWS.len(), 9, "the reference's nine windows");
    }
}
