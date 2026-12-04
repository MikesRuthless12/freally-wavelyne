//! ⛔ **The oscillators' controls** — [`super::BlockId::Oscillators`], [`super::BlockId::Sub`]
//! and [`super::BlockId::Noise`] (TASK-661, TASK-662, TASK-667).
//!
//! Each of the three main oscillators has the same [`FIELDS`] controls, written once by
//! [`oscillator_block!`] and laid out oscillator after oscillator: oscillator `n`'s field `f` is
//! [`index`]`(n, f)`. ⛔ `the_indices_name_the_controls_they_say` holds the two together.

use super::{ParamDef, Taper, Unit};

/// The five kinds an oscillator can be. ⚠ Order is [`crate::osc::KindId`]'s.
pub const KINDS: &[&str] = &["Wavetable", "Sample", "Multisample", "Granular", "Spectral"];

/// Where an oscillator's table comes from: its own file slot, then the factory tables
/// ([`crate::table::factory::NAMES`]). ⛔ "From File" is FIRST so the factory list can grow at
/// its end for ever without moving any index a project saved.
pub const TABLES: &[&str] = &[
    "From File",
    "Saw",
    "Basic Shapes",
    "Square",
    "Pulse Sweep",
    "Vowel Sweep",
    "Formant Sweep",
    "Additive Morph",
    "Sync Sweep",
    "Odd Harmonics",
    "Drawbars",
    "Harmonic Ladder",
    "Hollow Square",
    "Sine Fold",
    "Drive Sweep",
    "FM Unison",
    "FM Octave",
    "FM Twelfth",
    "FM Metal",
    "Resonant Saw",
    "Resonant Pulse",
    "Talk Sweep",
    "Choir Vowels",
    "Grit Sweep",
    "Bit Steps",
    "Glass Partials",
    "Reed",
    "Brass Bloom",
    "Tine",
    "Pluck Comb",
    "Comb Sweep",
    "Digital Spectra",
    "Sub Octaves",
    "Folded Saw",
];

/// Where a warp that takes another source takes it from. ⚠ Order is
/// [`crate::warp::Source`]'s.
pub const WARP_SOURCES: &[&str] = &[
    "Osc 1", "Osc 2", "Osc 3", "Sub", "Noise", "Filter 1", "Filter 2", "Self",
];

/// The five ways unison copies spread their detune. ⚠ Order is [`crate::unison::Spread`]'s.
pub const SPREADS: &[&str] = &["Even", "Dense", "Exponential", "Inverted", "Random"];

/// The five ways unison copies stack. ⚠ Order is [`crate::unison::Stack`]'s.
pub const STACKS: &[&str] = &[
    "Off",
    "Octaves",
    "Octave and Fifth",
    "Centre Down One",
    "Centre Down Two",
];

/// What a voice's start does to an oscillator's phase.
pub const PHASE_MODES: &[&str] = &["Retrigger", "Free"];

/// How the octave and semitone controls are read. ⚠ "Scale Steps" (TASK-672): the semitone
/// control counts steps of the patch's tuning ([`crate::tuning::Tuning::steps`]); in equal
/// temperament a step is a semitone.
pub const PITCH_MODES: &[&str] = &["Semitones", "Harmonics", "Scale Steps"];

/// Where a source goes. ⚠ Order is [`crate::mixer::Route`]'s.
pub const ROUTES: &[&str] = &["Filter 1", "Filter 2", "Both Filters", "Main", "Direct"];

/// The sub oscillator's six shapes. ⚠ Order is the sub table's frames
/// ([`crate::table::factory::SUB_SHAPES`]).
pub const SUB_SHAPES: &[&str] = &[
    "Sine",
    "Rounded Square",
    "Triangle",
    "Saw",
    "Square",
    "Pulse",
];

/// The noise colours, every one made in code ([`crate::noise`]). ⚠ Order is
/// [`crate::noise::Colour`]'s.
pub const NOISE_TYPES: &[&str] = &["White", "Pink", "Brown", "Blue", "Digital", "Crackle"];

/// Whether the noise plays once or loops.
pub const NOISE_LOOPS: &[&str] = &["One Shot", "Loop"];

// ── One oscillator's fields ─────────────────────────────────────────────────────────

/// On or off.
pub const ON: usize = 0;
/// Which of the five kinds.
pub const KIND: usize = 1;
/// Which table.
pub const TABLE: usize = 2;
/// Where in the table, 0–100 %.
pub const POSITION: usize = 3;
/// Octaves, −4 to +4.
pub const OCTAVE: usize = 4;
/// Semitones (or harmonics), −12 to +12.
pub const SEMI: usize = 5;
/// Cents.
pub const FINE: usize = 6;
/// A continuous transpose, in semitones — the pitch modulation destination.
pub const COARSE: usize = 7;
/// Semitones or harmonics.
pub const PITCH_MODE: usize = 8;
/// The first warp slot's warp.
pub const WARP1: usize = 9;
/// Its amount.
pub const WARP1_AMOUNT: usize = 10;
/// Its source, for a warp that takes one.
pub const WARP1_SOURCE: usize = 11;
/// The second warp slot's warp.
pub const WARP2: usize = 12;
/// Its amount.
pub const WARP2_AMOUNT: usize = 13;
/// Its source.
pub const WARP2_SOURCE: usize = 14;
/// Level, 0–100 %.
pub const LEVEL: usize = 15;
/// Pan.
pub const PAN: usize = 16;
/// Unison copies, 1–16.
pub const UNISON: usize = 17;
/// Unison detune.
pub const DETUNE: usize = 18;
/// Unison blend: the side copies against the centre.
pub const BLEND: usize = 19;
/// Unison stereo width.
pub const WIDTH: usize = 20;
/// The detune's spread.
pub const SPREAD: usize = 21;
/// The stacking.
pub const STACK: usize = 22;
/// How far the copies spread across the table.
pub const POSITION_SPREAD: usize = 23;
/// How far the copies spread the warp amounts.
pub const WARP_SPREAD: usize = 24;
/// The start phase, in degrees.
pub const PHASE: usize = 25;
/// How much of the start phase is random per note.
pub const RANDOM_PHASE: usize = 26;
/// Retrigger or Free.
pub const PHASE_MODE: usize = 27;
/// Whether it follows the key.
pub const KEY_TRACK: usize = 28;
/// Whether it follows the pitch wheel.
pub const BEND_TRACK: usize = 29;
/// Where it goes.
pub const ROUTE: usize = 30;
/// Its send to bus 1.
pub const BUS1: usize = 31;
/// Its send to bus 2.
pub const BUS2: usize = 32;
/// How many fields an oscillator has.
pub const FIELDS: usize = BUS2 + 1;

/// ⛔ **Oscillator `oscillator` (0, 1 or 2)'s field `field`**, as an index into
/// [`super::PARAMS`].
#[must_use]
pub const fn index(oscillator: usize, field: usize) -> usize {
    super::base(super::BlockId::Oscillators) + oscillator * FIELDS + field
}

/// ⛔ **One oscillator's controls**, its number `$n` written into every id and label.
macro_rules! oscillator_block {
    ($n:literal, $on:expr, $source:expr) => {
        [
            ParamDef::switch(concat!("osc", $n, "_on"), concat!("Osc ", $n), $on),
            ParamDef::choice(
                concat!("osc", $n, "_kind"),
                concat!("Osc ", $n, " Kind"),
                KINDS,
                0.0,
            ),
            ParamDef::choice(
                concat!("osc", $n, "_table"),
                concat!("Osc ", $n, " Table"),
                TABLES,
                1.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_position"),
                concat!("Osc ", $n, " Position"),
                0.0,
                100.0,
                0.0,
            ),
            ParamDef::new(
                concat!("osc", $n, "_octave"),
                concat!("Osc ", $n, " Octave"),
                Unit::Octaves,
                -4.0,
                4.0,
                0.0,
                Taper::Stepped,
                0,
            ),
            ParamDef::new(
                concat!("osc", $n, "_semi"),
                concat!("Osc ", $n, " Semi"),
                Unit::Semitones,
                -12.0,
                12.0,
                0.0,
                Taper::Stepped,
                0,
            ),
            ParamDef::new(
                concat!("osc", $n, "_fine"),
                concat!("Osc ", $n, " Fine"),
                Unit::Cents,
                -100.0,
                100.0,
                0.0,
                Taper::Linear,
                0,
            ),
            ParamDef::new(
                concat!("osc", $n, "_coarse"),
                concat!("Osc ", $n, " Coarse"),
                Unit::Semitones,
                -48.0,
                48.0,
                0.0,
                Taper::Linear,
                2,
            ),
            ParamDef::choice(
                concat!("osc", $n, "_pitch_mode"),
                concat!("Osc ", $n, " Pitch Mode"),
                PITCH_MODES,
                0.0,
            ),
            ParamDef::choice(
                concat!("osc", $n, "_warp1"),
                concat!("Osc ", $n, " Warp 1"),
                crate::warp::NAMES,
                0.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_warp1_amount"),
                concat!("Osc ", $n, " Warp 1 Amount"),
                0.0,
                100.0,
                0.0,
            ),
            ParamDef::choice(
                concat!("osc", $n, "_warp1_source"),
                concat!("Osc ", $n, " Warp 1 Source"),
                WARP_SOURCES,
                $source,
            ),
            ParamDef::choice(
                concat!("osc", $n, "_warp2"),
                concat!("Osc ", $n, " Warp 2"),
                crate::warp::NAMES,
                0.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_warp2_amount"),
                concat!("Osc ", $n, " Warp 2 Amount"),
                0.0,
                100.0,
                0.0,
            ),
            ParamDef::choice(
                concat!("osc", $n, "_warp2_source"),
                concat!("Osc ", $n, " Warp 2 Source"),
                WARP_SOURCES,
                $source,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_level"),
                concat!("Osc ", $n, " Level"),
                0.0,
                100.0,
                75.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_pan"),
                concat!("Osc ", $n, " Pan"),
                -100.0,
                100.0,
                0.0,
            ),
            ParamDef::new(
                concat!("osc", $n, "_unison"),
                concat!("Osc ", $n, " Unison"),
                Unit::Count,
                1.0,
                crate::MAX_UNISON as f64,
                1.0,
                Taper::Stepped,
                0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_detune"),
                concat!("Osc ", $n, " Detune"),
                0.0,
                100.0,
                25.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_blend"),
                concat!("Osc ", $n, " Blend"),
                0.0,
                100.0,
                75.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_width"),
                concat!("Osc ", $n, " Width"),
                0.0,
                100.0,
                100.0,
            ),
            ParamDef::choice(
                concat!("osc", $n, "_spread"),
                concat!("Osc ", $n, " Spread"),
                SPREADS,
                0.0,
            ),
            ParamDef::choice(
                concat!("osc", $n, "_stack"),
                concat!("Osc ", $n, " Stack"),
                STACKS,
                0.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_position_spread"),
                concat!("Osc ", $n, " Position Spread"),
                0.0,
                100.0,
                0.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_warp_spread"),
                concat!("Osc ", $n, " Warp Spread"),
                0.0,
                100.0,
                0.0,
            ),
            ParamDef::new(
                concat!("osc", $n, "_phase"),
                concat!("Osc ", $n, " Phase"),
                Unit::Degrees,
                0.0,
                360.0,
                0.0,
                Taper::Linear,
                0,
            )
            .fixed(),
            ParamDef::percent(
                concat!("osc", $n, "_random_phase"),
                concat!("Osc ", $n, " Random Phase"),
                0.0,
                100.0,
                100.0,
            )
            .fixed(),
            ParamDef::choice(
                concat!("osc", $n, "_phase_mode"),
                concat!("Osc ", $n, " Phase Mode"),
                PHASE_MODES,
                0.0,
            ),
            ParamDef::switch(
                concat!("osc", $n, "_key_track"),
                concat!("Osc ", $n, " Key Track"),
                true,
            ),
            ParamDef::switch(
                concat!("osc", $n, "_bend_track"),
                concat!("Osc ", $n, " Bend Track"),
                true,
            ),
            ParamDef::choice(
                concat!("osc", $n, "_route"),
                concat!("Osc ", $n, " Output"),
                ROUTES,
                0.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_bus1"),
                concat!("Osc ", $n, " Bus 1"),
                0.0,
                100.0,
                0.0,
            ),
            ParamDef::percent(
                concat!("osc", $n, "_bus2"),
                concat!("Osc ", $n, " Bus 2"),
                0.0,
                100.0,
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

/// ⛔ The block: oscillator 1 (on), 2 and 3 (off).
pub const PARAMS: [ParamDef; 3 * FIELDS] = three(
    oscillator_block!("1", true, 1.0),
    oscillator_block!("2", false, 0.0),
    oscillator_block!("3", false, 0.0),
);

// ── The sub ──────────────────────────────────────────────────────────────────────────

/// On or off.
pub const SUB_ON: usize = 0;
/// Which of the six shapes.
pub const SUB_SHAPE: usize = 1;
/// Octaves from the note.
pub const SUB_OCTAVE: usize = 2;
/// A continuous transpose.
pub const SUB_COARSE: usize = 3;
/// The start phase.
pub const SUB_PHASE: usize = 4;
/// Level.
pub const SUB_LEVEL: usize = 5;
/// Pan.
pub const SUB_PAN: usize = 6;
/// Where it goes.
pub const SUB_ROUTE: usize = 7;
/// Its send to bus 1.
pub const SUB_BUS1: usize = 8;
/// Its send to bus 2.
pub const SUB_BUS2: usize = 9;
/// How many.
pub const SUB_FIELDS: usize = SUB_BUS2 + 1;

/// The sub's field `field`, as an index into [`super::PARAMS`].
#[must_use]
pub const fn sub(field: usize) -> usize {
    super::base(super::BlockId::Sub) + field
}

/// ⛔ The sub's block.
pub const SUB_PARAMS: &[ParamDef] = &[
    ParamDef::switch("sub_on", "Sub Osc", false),
    ParamDef::choice("sub_shape", "Sub Shape", SUB_SHAPES, 0.0),
    ParamDef::new(
        "sub_octave",
        "Sub Octave",
        Unit::Octaves,
        -4.0,
        4.0,
        -1.0,
        Taper::Stepped,
        0,
    ),
    ParamDef::new(
        "sub_coarse",
        "Sub Coarse",
        Unit::Semitones,
        -12.0,
        12.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamDef::new(
        "sub_phase",
        "Sub Phase",
        Unit::Degrees,
        0.0,
        360.0,
        0.0,
        Taper::Linear,
        0,
    )
    .fixed(),
    ParamDef::percent("sub_level", "Sub Level", 0.0, 100.0, 75.0),
    ParamDef::percent("sub_pan", "Sub Pan", -100.0, 100.0, 0.0),
    ParamDef::choice("sub_route", "Sub Output", ROUTES, 0.0),
    ParamDef::percent("sub_bus1", "Sub Bus 1", 0.0, 100.0, 0.0),
    ParamDef::percent("sub_bus2", "Sub Bus 2", 0.0, 100.0, 0.0),
];

// ── The noise ────────────────────────────────────────────────────────────────────────

/// On or off.
pub const NOISE_ON: usize = 0;
/// Which colour.
pub const NOISE_TYPE: usize = 1;
/// Its playback pitch, in semitones.
pub const NOISE_PITCH: usize = 2;
/// Whether its rate follows the key.
pub const NOISE_KEY_TRACK: usize = 3;
/// Where in its buffer it starts.
pub const NOISE_START: usize = 4;
/// How much of the start is random per note.
pub const NOISE_RANDOM_START: usize = 5;
/// One shot or loop.
pub const NOISE_LOOP: usize = 6;
/// Level.
pub const NOISE_LEVEL: usize = 7;
/// Pan.
pub const NOISE_PAN: usize = 8;
/// Where it goes.
pub const NOISE_ROUTE: usize = 9;
/// Its send to bus 1.
pub const NOISE_BUS1: usize = 10;
/// Its send to bus 2.
pub const NOISE_BUS2: usize = 11;
/// How many.
pub const NOISE_FIELDS: usize = NOISE_BUS2 + 1;

/// The noise's field `field`, as an index into [`super::PARAMS`].
#[must_use]
pub const fn noise(field: usize) -> usize {
    super::base(super::BlockId::Noise) + field
}

/// ⛔ The noise's block.
pub const NOISE_PARAMS: &[ParamDef] = &[
    ParamDef::switch("noise_on", "Noise On", false),
    ParamDef::choice("noise_type", "Noise Type", NOISE_TYPES, 0.0),
    ParamDef::new(
        "noise_pitch",
        "Noise Pitch",
        Unit::Semitones,
        -48.0,
        48.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamDef::switch("noise_key_track", "Noise Key Track", false),
    ParamDef::percent("noise_start", "Noise Start", 0.0, 100.0, 0.0).fixed(),
    ParamDef::percent(
        "noise_random_start",
        "Noise Random Start",
        0.0,
        100.0,
        100.0,
    )
    .fixed(),
    ParamDef::choice("noise_loop", "Noise Loop", NOISE_LOOPS, 1.0),
    ParamDef::percent("noise_level", "Noise Level", 0.0, 100.0, 50.0),
    ParamDef::percent("noise_pan", "Noise Pan", -100.0, 100.0, 0.0),
    ParamDef::choice("noise_route", "Noise Output", ROUTES, 0.0),
    ParamDef::percent("noise_bus1", "Noise Bus 1", 0.0, 100.0, 0.0),
    ParamDef::percent("noise_bus2", "Noise Bus 2", 0.0, 100.0, 0.0),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::PARAMS as ALL;

    #[test]
    fn the_indices_name_the_controls_they_say() {
        let fields = [
            (ON, "on"),
            (KIND, "kind"),
            (TABLE, "table"),
            (POSITION, "position"),
            (OCTAVE, "octave"),
            (SEMI, "semi"),
            (FINE, "fine"),
            (COARSE, "coarse"),
            (PITCH_MODE, "pitch_mode"),
            (WARP1, "warp1"),
            (WARP1_AMOUNT, "warp1_amount"),
            (WARP1_SOURCE, "warp1_source"),
            (WARP2, "warp2"),
            (WARP2_AMOUNT, "warp2_amount"),
            (WARP2_SOURCE, "warp2_source"),
            (LEVEL, "level"),
            (PAN, "pan"),
            (UNISON, "unison"),
            (DETUNE, "detune"),
            (BLEND, "blend"),
            (WIDTH, "width"),
            (SPREAD, "spread"),
            (STACK, "stack"),
            (POSITION_SPREAD, "position_spread"),
            (WARP_SPREAD, "warp_spread"),
            (PHASE, "phase"),
            (RANDOM_PHASE, "random_phase"),
            (PHASE_MODE, "phase_mode"),
            (KEY_TRACK, "key_track"),
            (BEND_TRACK, "bend_track"),
            (ROUTE, "route"),
            (BUS1, "bus1"),
            (BUS2, "bus2"),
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
        let subs = [
            (SUB_ON, "sub_on"),
            (SUB_SHAPE, "sub_shape"),
            (SUB_OCTAVE, "sub_octave"),
            (SUB_COARSE, "sub_coarse"),
            (SUB_PHASE, "sub_phase"),
            (SUB_LEVEL, "sub_level"),
            (SUB_PAN, "sub_pan"),
            (SUB_ROUTE, "sub_route"),
            (SUB_BUS1, "sub_bus1"),
            (SUB_BUS2, "sub_bus2"),
        ];
        assert_eq!(subs.len(), SUB_FIELDS);
        for (field, id) in subs {
            assert_eq!(ALL[sub(field)].id, id);
        }
        let noises = [
            (NOISE_ON, "noise_on"),
            (NOISE_TYPE, "noise_type"),
            (NOISE_PITCH, "noise_pitch"),
            (NOISE_KEY_TRACK, "noise_key_track"),
            (NOISE_START, "noise_start"),
            (NOISE_RANDOM_START, "noise_random_start"),
            (NOISE_LOOP, "noise_loop"),
            (NOISE_LEVEL, "noise_level"),
            (NOISE_PAN, "noise_pan"),
            (NOISE_ROUTE, "noise_route"),
            (NOISE_BUS1, "noise_bus1"),
            (NOISE_BUS2, "noise_bus2"),
        ];
        assert_eq!(noises.len(), NOISE_FIELDS);
        for (field, id) in noises {
            assert_eq!(ALL[noise(field)].id, id);
        }
    }

    #[test]
    fn the_factory_list_matches_the_tables_the_engine_makes() {
        assert_eq!(TABLES[0], "From File");
        assert_eq!(&TABLES[1..], crate::table::factory::NAMES);
    }
}
