//! ⛔ **The modulation sources' controls** — [`super::BlockId::Modulation`] (TASK-669).
//!
//! ▶ **The layout.** The core seeded the first twenty: envelope 1's five times, LFO 1's seven
//! controls and the eight macros (`ENV1_ATTACK …`, `LFO1_SHAPE …`, `MACRO1 …`), and they stay
//! where they are. Everything after is appended behind them, in this order:
//!
//! | fields | what |
//! |---|---|
//! | [`ENV1_EXTRAS`] | envelope 1's delay, curves, mode, retrigger, tempo and velocity |
//! | [`ENVELOPES`] | envelopes 2–4, [`env::FIELDS`] each |
//! | [`LFO1_EXTRAS`] | LFO 1's smooth, direction, voices, swing and loop start |
//! | [`LFOS`] | LFOs 2–10, [`lfo::FIELDS`] each |
//! | [`MSEGS`] | the four multi-segment envelopes' speed, tempo and loop |
//! | [`RANDOMS`] | the four random sources |
//! | [`MATHS`] | the four math units |
//! | [`TRACKERS`] | the four trackers |
//! | [`ENVELOPE_SCALE`] … | the global time scales and the per-voice variation |
//!
//! **Read a control through the uniform maps**, never by hand: [`envelope`]`(n, env::DECAY)`
//! (envelope 1 is `n = 0`, its seeded five where the core put them), [`lfo`]`(n, lfo::RATE)`,
//! [`mseg`], [`random`], [`math`], [`tracker`]. Each answers an index into [`super::PARAMS`].
//!
//! ⚠ The macros are modulation destinations (the reference's), and every continuous control
//! here is, but for the LFOs' phase, rise, delay and loop start (read at the trigger).

use super::{ParamDef, Taper, Unit};
use crate::modulation::sources::SOURCE_NAMES;

/// The LFOs' shapes. ⚠ Order is [`crate::modulation::LfoShape`]'s.
pub const LFO_SHAPES: &[&str] = &[
    "Sine",
    "Triangle",
    "Saw Up",
    "Saw Down",
    "Square",
    "Random Steps",
    "Drawn",
    "Path",
    "Butterfly",
    "Spiral",
];

/// How an LFO runs. ⚠ Order is [`crate::modulation::lfo::LfoMode`]'s.
pub const LFO_MODES: &[&str] = &[
    "Free",
    "Retrigger",
    "One Shot",
    "Sustain Loop",
    "Loop Point",
    "Song Position",
];

/// An LFO's tempo lock: Free, one cycle per this many beats ([`LFO_SYNC_BEATS`]), or Key Track
/// (its rate follows the note, an octave up doubling it).
pub const LFO_SYNCS: &[&str] = &[
    "Free",
    "4 Bars",
    "2 Bars",
    "1 Bar",
    "1/2",
    "1/4",
    "1/8",
    "1/16",
    "1/32",
    "1/4T",
    "1/8T",
    "1/16T",
    "1/4D",
    "1/8D",
    "1/16D",
    "8 Bars",
    "16 Bars",
    "1/64",
    "Key Track",
];

/// One cycle's length in beats for each of [`LFO_SYNCS`] (0 for Free and Key Track).
pub const LFO_SYNC_BEATS: [f64; 19] = [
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
    32.0,
    64.0,
    0.0625,
    0.0,
];

/// [`LFO_SYNCS`]' Key Track.
pub const KEY_TRACK: usize = 18;

/// Which way an LFO runs. ⚠ Order is [`crate::modulation::lfo::Direction`]'s.
pub const LFO_DIRECTIONS: &[&str] = &["Forward", "Reverse", "Ping-Pong"];

/// Whose time an LFO (or a random source) counts: the voice's own note, the last note for every
/// voice, or the first note of a phrase for every voice.
pub const LFO_VOICES: &[&str] = &["Poly", "Mono", "Mono Legato"];

/// How an envelope runs. ⚠ Order is [`crate::modulation::envelope::EnvelopeMode`]'s.
pub const ENVELOPE_MODES: &[&str] = &["Gated", "One Shot", "Looping"];

/// Whether an envelope restarts on a note played over a held one: as the voice mode says, always,
/// or never.
pub const ENVELOPE_RETRIGGERS: &[&str] = &["With Voice", "Always", "Never"];

/// How a multi-segment envelope loops. ⚠ Order is [`crate::modulation::mseg::LoopMode`]'s.
pub const MSEG_LOOPS: &[&str] = &["Off", "Always", "While Held"];

/// The random sources' kinds. ⚠ Order is [`crate::modulation::random::RandomKind`]'s.
pub const RANDOM_KINDS: &[&str] = &[
    "Held Steps",
    "Gliding",
    "Curved",
    "Drift",
    "Binary",
    "Changing Pattern",
    "Jitter",
    "Sample and Hold",
];

/// The math units' operations. ⚠ Order is [`crate::modulation::math::Operation`]'s.
pub const MATH_OPERATIONS: &[&str] = &[
    "Sum",
    "Difference",
    "Multiply",
    "Divide",
    "Minimum",
    "Maximum",
    "Crossfade",
    "Lag",
    "Threshold",
    "Offset",
    "Scale",
    "Clamp",
    "Rectify",
    "Quantize",
    "Invert",
    "Sample and Hold",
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
/// How it runs.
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
/// How many fields the core seeded.
pub const SEEDED_FIELDS: usize = MACRO8 + 1;

/// ⛔ **An envelope's fields**, the same for all four (envelope 1's first five are the seeded
/// ones).
pub mod env {
    /// Attack, ms.
    pub const ATTACK: usize = 0;
    /// Hold, ms.
    pub const HOLD: usize = 1;
    /// Decay, ms.
    pub const DECAY: usize = 2;
    /// Sustain, %.
    pub const SUSTAIN: usize = 3;
    /// Release, ms.
    pub const RELEASE: usize = 4;
    /// The wait before the attack, ms.
    pub const DELAY: usize = 5;
    /// The attack's curve, −100 to 100 %.
    pub const ATTACK_CURVE: usize = 6;
    /// The decay's curve (50 % is the classic exponential).
    pub const DECAY_CURVE: usize = 7;
    /// The release's curve.
    pub const RELEASE_CURVE: usize = 8;
    /// Gated, One Shot or Looping.
    pub const MODE: usize = 9;
    /// With Voice, Always or Never.
    pub const RETRIGGER: usize = 10;
    /// Times read at 120 BPM and scaled to the tempo.
    pub const TEMPO: usize = 11;
    /// How far velocity scales it as a source, %.
    pub const VELOCITY: usize = 12;
    /// How many.
    pub const FIELDS: usize = 13;
    /// How many envelope 1 has among the seeded.
    pub const SEEDED: usize = 5;
}

/// ⛔ **An LFO's fields**, the same for all ten (LFO 1's first seven are the seeded ones).
pub mod lfo {
    /// Its shape.
    pub const SHAPE: usize = 0;
    /// Its rate, Hz.
    pub const RATE: usize = 1;
    /// Its tempo lock.
    pub const SYNC: usize = 2;
    /// How it runs.
    pub const MODE: usize = 3;
    /// Its start phase, degrees.
    pub const PHASE: usize = 4;
    /// Its rise, ms.
    pub const RISE: usize = 5;
    /// Its delay, ms.
    pub const DELAY: usize = 6;
    /// How much its corners are rounded, %.
    pub const SMOOTH: usize = 7;
    /// Forward, Reverse or Ping-Pong.
    pub const DIRECTION: usize = 8;
    /// Poly, Mono or Mono Legato.
    pub const VOICES: usize = 9;
    /// Every second cycle pushed late, %.
    pub const SWING: usize = 10;
    /// Where its loop starts, % of its cycle.
    pub const LOOP_START: usize = 11;
    /// How many.
    pub const FIELDS: usize = 12;
    /// How many LFO 1 has among the seeded.
    pub const SEEDED: usize = 7;
}

/// ⛔ A multi-segment envelope's fields.
pub mod mseg {
    /// How fast it runs, %.
    pub const SPEED: usize = 0;
    /// Its segments' lengths read as beats.
    pub const TEMPO: usize = 1;
    /// Off, Always or While Held.
    pub const LOOP: usize = 2;
    /// How many.
    pub const FIELDS: usize = 3;
}

/// ⛔ A random source's fields.
pub mod random {
    /// Its kind.
    pub const KIND: usize = 0;
    /// Its rate, Hz.
    pub const RATE: usize = 1;
    /// Its tempo lock.
    pub const SYNC: usize = 2;
    /// Poly, Mono or Mono Legato.
    pub const VOICES: usize = 3;
    /// What Sample and Hold takes.
    pub const INPUT: usize = 4;
    /// Its kind's own setting, %.
    pub const CHARACTER: usize = 5;
    /// How many.
    pub const FIELDS: usize = 6;
}

/// ⛔ A math unit's fields.
pub mod math {
    /// Its operation.
    pub const OPERATION: usize = 0;
    /// Its first input.
    pub const INPUT_A: usize = 1;
    /// Its second.
    pub const INPUT_B: usize = 2;
    /// Its amount, %.
    pub const AMOUNT: usize = 3;
    /// How many.
    pub const FIELDS: usize = 4;
}

/// ⛔ A tracker's fields.
pub mod tracker {
    /// What it reads.
    pub const INPUT: usize = 0;
    /// How long it takes to ease to a new reading, ms.
    pub const GLIDE: usize = 1;
    /// How many.
    pub const FIELDS: usize = 2;
}

/// How many envelopes, LFOs, multi-segment envelopes, random sources, math units and trackers.
pub const ENVELOPE_COUNT: usize = 4;
/// How many LFOs.
pub const LFO_COUNT: usize = 10;
/// How many of each of the four-unit families.
pub const UNITS: usize = 4;

/// Envelope 1's extra fields start here.
pub const ENV1_EXTRAS: usize = SEEDED_FIELDS;
/// Envelopes 2–4 start here.
pub const ENVELOPES: usize = ENV1_EXTRAS + env::FIELDS - env::SEEDED;
/// LFO 1's extra fields start here.
pub const LFO1_EXTRAS: usize = ENVELOPES + (ENVELOPE_COUNT - 1) * env::FIELDS;
/// LFOs 2–10 start here.
pub const LFOS: usize = LFO1_EXTRAS + lfo::FIELDS - lfo::SEEDED;
/// The multi-segment envelopes start here.
pub const MSEGS: usize = LFOS + (LFO_COUNT - 1) * lfo::FIELDS;
/// The random sources start here.
pub const RANDOMS: usize = MSEGS + UNITS * mseg::FIELDS;
/// The math units start here.
pub const MATHS: usize = RANDOMS + UNITS * random::FIELDS;
/// The trackers start here.
pub const TRACKERS: usize = MATHS + UNITS * math::FIELDS;
/// Every envelope's (and multi-segment envelope's) times scaled, %.
pub const ENVELOPE_SCALE: usize = TRACKERS + UNITS * tracker::FIELDS;
/// Every LFO's (and random source's) rate scaled, %.
pub const LFO_SCALE: usize = ENVELOPE_SCALE + 1;
/// How far each voice's pan is placed at random, %.
pub const VOICE_PAN: usize = LFO_SCALE + 1;
/// How far each voice is detuned at random, cents.
pub const VOICE_DETUNE: usize = VOICE_PAN + 1;
/// How far each voice's filter cutoffs move at random, % of two octaves.
pub const VOICE_CUTOFF: usize = VOICE_DETUNE + 1;
/// How far each voice's envelope times stretch at random, % of an octave of time.
pub const VOICE_ENVELOPE: usize = VOICE_CUTOFF + 1;
/// ⛔ Shape bus 1, −100 to 100 % — what moves the drawn LFO points that ride it (a modulation
/// destination; buses 2–4 follow it).
pub const SHAPE_BUS1: usize = VOICE_ENVELOPE + 1;
/// How many fields the block has.
pub const FIELDS: usize = SHAPE_BUS1 + crate::modulation::shape::BUSES;

/// The block's field `field`, as an index into [`super::PARAMS`].
#[must_use]
pub const fn index(field: usize) -> usize {
    super::base(super::BlockId::Modulation) + field
}

/// ⛔ **Envelope `n`'s (0–3) field `field`** ([`env`]), as an index into [`super::PARAMS`].
#[must_use]
pub const fn envelope(n: usize, field: usize) -> usize {
    if n == 0 {
        if field < env::SEEDED {
            index(ENV1_ATTACK + field)
        } else {
            index(ENV1_EXTRAS + field - env::SEEDED)
        }
    } else {
        index(ENVELOPES + (n - 1) * env::FIELDS + field)
    }
}

/// ⛔ **LFO `n`'s (0–9) field `field`** ([`lfo`]).
#[must_use]
pub const fn lfo(n: usize, field: usize) -> usize {
    if n == 0 {
        if field < lfo::SEEDED {
            index(LFO1_SHAPE + field)
        } else {
            index(LFO1_EXTRAS + field - lfo::SEEDED)
        }
    } else {
        index(LFOS + (n - 1) * lfo::FIELDS + field)
    }
}

/// ⛔ Multi-segment envelope `n`'s (0–3) field `field` ([`mseg`]).
#[must_use]
pub const fn mseg(n: usize, field: usize) -> usize {
    index(MSEGS + n * mseg::FIELDS + field)
}

/// ⛔ Random source `n`'s (0–3) field `field` ([`random`]).
#[must_use]
pub const fn random(n: usize, field: usize) -> usize {
    index(RANDOMS + n * random::FIELDS + field)
}

/// ⛔ Math unit `n`'s (0–3) field `field` ([`math`]).
#[must_use]
pub const fn math(n: usize, field: usize) -> usize {
    index(MATHS + n * math::FIELDS + field)
}

/// ⛔ Tracker `n`'s (0–3) field `field` ([`tracker`]).
#[must_use]
pub const fn tracker(n: usize, field: usize) -> usize {
    index(TRACKERS + n * tracker::FIELDS + field)
}

/// A time, in milliseconds.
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

/// A curve, −100 to 100 %.
const fn curve(id: &'static str, name: &'static str, default: f64) -> ParamDef {
    ParamDef::percent(id, name, -100.0, 100.0, default)
}

/// A rate, 0.01 to 100 Hz.
const fn rate(id: &'static str, name: &'static str, default: f64) -> ParamDef {
    ParamDef::new(
        id,
        name,
        Unit::Hertz,
        0.01,
        100.0,
        default,
        Taper::Logarithmic,
        2,
    )
}

/// One macro — a modulation destination itself.
const fn macro_knob(id: &'static str, name: &'static str) -> ParamDef {
    ParamDef::percent(id, name, 0.0, 100.0, 0.0)
}

/// `a` then `b`.
const fn join<const A: usize, const B: usize, const C: usize>(
    a: [ParamDef; A],
    b: [ParamDef; B],
) -> [ParamDef; C] {
    let mut out = [ParamDef::percent("", "", 0.0, 1.0, 0.0); C];
    let mut at = 0;
    while at < A {
        out[at] = a[at];
        at += 1;
    }
    while at < A + B {
        out[at] = b[at - A];
        at += 1;
    }
    out
}

/// An envelope's fields after its five times, its number in every id and label.
macro_rules! envelope_extras {
    ($n:literal) => {
        [
            time(
                concat!("env", $n, "_delay"),
                concat!("Envelope ", $n, " Delay"),
                10_000.0,
                0.0,
            ),
            curve(
                concat!("env", $n, "_attack_curve"),
                concat!("Envelope ", $n, " Attack Curve"),
                0.0,
            ),
            curve(
                concat!("env", $n, "_decay_curve"),
                concat!("Envelope ", $n, " Decay Curve"),
                50.0,
            ),
            curve(
                concat!("env", $n, "_release_curve"),
                concat!("Envelope ", $n, " Release Curve"),
                50.0,
            ),
            ParamDef::choice(
                concat!("env", $n, "_mode"),
                concat!("Envelope ", $n, " Mode"),
                ENVELOPE_MODES,
                0.0,
            ),
            ParamDef::choice(
                concat!("env", $n, "_retrigger"),
                concat!("Envelope ", $n, " Retrigger"),
                ENVELOPE_RETRIGGERS,
                0.0,
            ),
            ParamDef::switch(
                concat!("env", $n, "_tempo"),
                concat!("Envelope ", $n, " Tempo"),
                false,
            ),
            ParamDef::percent(
                concat!("env", $n, "_velocity"),
                concat!("Envelope ", $n, " Velocity"),
                0.0,
                100.0,
                0.0,
            ),
        ]
    };
}

/// A modulation envelope (2–4), whole: a pluck until it is set.
macro_rules! envelope_block {
    ($n:literal) => {
        join::<{ env::SEEDED }, { env::FIELDS - env::SEEDED }, { env::FIELDS }>(
            [
                time(
                    concat!("env", $n, "_attack"),
                    concat!("Envelope ", $n, " Attack"),
                    20_000.0,
                    1.0,
                ),
                time(
                    concat!("env", $n, "_hold"),
                    concat!("Envelope ", $n, " Hold"),
                    20_000.0,
                    0.0,
                ),
                time(
                    concat!("env", $n, "_decay"),
                    concat!("Envelope ", $n, " Decay"),
                    20_000.0,
                    1_000.0,
                ),
                ParamDef::percent(
                    concat!("env", $n, "_sustain"),
                    concat!("Envelope ", $n, " Sustain"),
                    0.0,
                    100.0,
                    0.0,
                ),
                time(
                    concat!("env", $n, "_release"),
                    concat!("Envelope ", $n, " Release"),
                    20_000.0,
                    200.0,
                ),
            ],
            envelope_extras!($n),
        )
    };
}

/// An LFO's fields after its seven first ones.
macro_rules! lfo_extras {
    ($n:literal) => {
        [
            ParamDef::percent(
                concat!("lfo", $n, "_smooth"),
                concat!("LFO ", $n, " Smooth"),
                0.0,
                100.0,
                0.0,
            ),
            ParamDef::choice(
                concat!("lfo", $n, "_direction"),
                concat!("LFO ", $n, " Direction"),
                LFO_DIRECTIONS,
                0.0,
            ),
            ParamDef::choice(
                concat!("lfo", $n, "_voices"),
                concat!("LFO ", $n, " Voices"),
                LFO_VOICES,
                0.0,
            ),
            ParamDef::percent(
                concat!("lfo", $n, "_swing"),
                concat!("LFO ", $n, " Swing"),
                0.0,
                100.0,
                0.0,
            ),
            ParamDef::percent(
                concat!("lfo", $n, "_loop_start"),
                concat!("LFO ", $n, " Loop Start"),
                0.0,
                100.0,
                0.0,
            )
            .fixed(),
        ]
    };
}

/// An LFO (2–10), whole.
macro_rules! lfo_block {
    ($n:literal) => {
        join::<{ lfo::SEEDED }, { lfo::FIELDS - lfo::SEEDED }, { lfo::FIELDS }>(
            [
                ParamDef::choice(
                    concat!("lfo", $n, "_shape"),
                    concat!("LFO ", $n, " Shape"),
                    LFO_SHAPES,
                    0.0,
                ),
                rate(
                    concat!("lfo", $n, "_rate"),
                    concat!("LFO ", $n, " Rate"),
                    2.0,
                ),
                ParamDef::choice(
                    concat!("lfo", $n, "_sync"),
                    concat!("LFO ", $n, " Sync"),
                    LFO_SYNCS,
                    0.0,
                ),
                ParamDef::choice(
                    concat!("lfo", $n, "_mode"),
                    concat!("LFO ", $n, " Mode"),
                    LFO_MODES,
                    0.0,
                ),
                ParamDef::new(
                    concat!("lfo", $n, "_phase"),
                    concat!("LFO ", $n, " Phase"),
                    Unit::Degrees,
                    0.0,
                    360.0,
                    0.0,
                    Taper::Linear,
                    0,
                )
                .fixed(),
                time(
                    concat!("lfo", $n, "_rise"),
                    concat!("LFO ", $n, " Rise"),
                    10_000.0,
                    0.0,
                )
                .fixed(),
                time(
                    concat!("lfo", $n, "_delay"),
                    concat!("LFO ", $n, " Delay"),
                    10_000.0,
                    0.0,
                )
                .fixed(),
            ],
            lfo_extras!($n),
        )
    };
}

/// A multi-segment envelope's controls.
macro_rules! mseg_block {
    ($n:literal) => {
        [
            ParamDef::new(
                concat!("mseg", $n, "_speed"),
                concat!("Multi-Segment ", $n, " Speed"),
                Unit::Percent,
                10.0,
                1_000.0,
                100.0,
                Taper::Logarithmic,
                0,
            ),
            ParamDef::switch(
                concat!("mseg", $n, "_tempo"),
                concat!("Multi-Segment ", $n, " Tempo"),
                false,
            ),
            ParamDef::choice(
                concat!("mseg", $n, "_loop"),
                concat!("Multi-Segment ", $n, " Loop"),
                MSEG_LOOPS,
                2.0,
            ),
        ]
    };
}

/// A random source's controls.
macro_rules! random_block {
    ($n:literal) => {
        [
            ParamDef::choice(
                concat!("random", $n, "_kind"),
                concat!("Random ", $n, " Kind"),
                RANDOM_KINDS,
                0.0,
            ),
            rate(
                concat!("random", $n, "_rate"),
                concat!("Random ", $n, " Rate"),
                4.0,
            ),
            ParamDef::choice(
                concat!("random", $n, "_sync"),
                concat!("Random ", $n, " Sync"),
                LFO_SYNCS,
                0.0,
            ),
            ParamDef::choice(
                concat!("random", $n, "_voices"),
                concat!("Random ", $n, " Voices"),
                LFO_VOICES,
                0.0,
            ),
            ParamDef::choice(
                concat!("random", $n, "_input"),
                concat!("Random ", $n, " Input"),
                SOURCE_NAMES,
                0.0,
            ),
            ParamDef::percent(
                concat!("random", $n, "_character"),
                concat!("Random ", $n, " Character"),
                0.0,
                100.0,
                50.0,
            ),
        ]
    };
}

/// A math unit's controls.
macro_rules! math_block {
    ($n:literal) => {
        [
            ParamDef::choice(
                concat!("math", $n, "_operation"),
                concat!("Math ", $n, " Operation"),
                MATH_OPERATIONS,
                0.0,
            ),
            ParamDef::choice(
                concat!("math", $n, "_input_a"),
                concat!("Math ", $n, " Input A"),
                SOURCE_NAMES,
                0.0,
            ),
            ParamDef::choice(
                concat!("math", $n, "_input_b"),
                concat!("Math ", $n, " Input B"),
                SOURCE_NAMES,
                0.0,
            ),
            ParamDef::percent(
                concat!("math", $n, "_amount"),
                concat!("Math ", $n, " Amount"),
                0.0,
                100.0,
                50.0,
            ),
        ]
    };
}

/// A tracker's controls, reading `$input` ([`SOURCE_NAMES`]' place) until told otherwise.
macro_rules! tracker_block {
    ($n:literal, $input:expr) => {
        [
            ParamDef::choice(
                concat!("tracker", $n, "_input"),
                concat!("Tracker ", $n, " Input"),
                SOURCE_NAMES,
                $input,
            ),
            time(
                concat!("tracker", $n, "_glide"),
                concat!("Tracker ", $n, " Glide"),
                10_000.0,
                0.0,
            ),
        ]
    };
}

/// The trackers' first inputs: velocity, the note, release velocity, aftertouch.
pub const TRACKER_DEFAULTS: [f64; UNITS] = [23.0, 24.0, 34.0, 26.0];

/// The core's twenty.
const SEEDED: [ParamDef; SEEDED_FIELDS] = [
    time("env1_attack", "Envelope 1 Attack", 20_000.0, 1.0),
    time("env1_hold", "Envelope 1 Hold", 20_000.0, 0.0),
    time("env1_decay", "Envelope 1 Decay", 20_000.0, 500.0),
    ParamDef::percent("env1_sustain", "Envelope 1 Sustain", 0.0, 100.0, 100.0),
    time("env1_release", "Envelope 1 Release", 20_000.0, 20.0),
    ParamDef::choice("lfo1_shape", "LFO 1 Shape", LFO_SHAPES, 0.0),
    rate("lfo1_rate", "LFO 1 Rate", 2.0),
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

/// Envelope 1's extras.
const ENV1_MORE: [ParamDef; env::FIELDS - env::SEEDED] = envelope_extras!("1");

/// Envelopes 2–4.
const ENVELOPE_BLOCKS: [[ParamDef; env::FIELDS]; ENVELOPE_COUNT - 1] = [
    envelope_block!("2"),
    envelope_block!("3"),
    envelope_block!("4"),
];

/// LFO 1's extras.
const LFO1_MORE: [ParamDef; lfo::FIELDS - lfo::SEEDED] = lfo_extras!("1");

/// LFOs 2–10.
const LFO_BLOCKS: [[ParamDef; lfo::FIELDS]; LFO_COUNT - 1] = [
    lfo_block!("2"),
    lfo_block!("3"),
    lfo_block!("4"),
    lfo_block!("5"),
    lfo_block!("6"),
    lfo_block!("7"),
    lfo_block!("8"),
    lfo_block!("9"),
    lfo_block!("10"),
];

/// The multi-segment envelopes.
const MSEG_BLOCKS: [[ParamDef; mseg::FIELDS]; UNITS] = [
    mseg_block!("1"),
    mseg_block!("2"),
    mseg_block!("3"),
    mseg_block!("4"),
];

/// The random sources.
const RANDOM_BLOCKS: [[ParamDef; random::FIELDS]; UNITS] = [
    random_block!("1"),
    random_block!("2"),
    random_block!("3"),
    random_block!("4"),
];

/// The math units.
const MATH_BLOCKS: [[ParamDef; math::FIELDS]; UNITS] = [
    math_block!("1"),
    math_block!("2"),
    math_block!("3"),
    math_block!("4"),
];

/// The trackers.
const TRACKER_BLOCKS: [[ParamDef; tracker::FIELDS]; UNITS] = [
    tracker_block!("1", TRACKER_DEFAULTS[0]),
    tracker_block!("2", TRACKER_DEFAULTS[1]),
    tracker_block!("3", TRACKER_DEFAULTS[2]),
    tracker_block!("4", TRACKER_DEFAULTS[3]),
];

/// The scales and the per-voice variation.
const GLOBALS: [ParamDef; FIELDS - ENVELOPE_SCALE] = [
    ParamDef::new(
        "envelope_time_scale",
        "Envelope Time Scale",
        Unit::Percent,
        10.0,
        1_000.0,
        100.0,
        Taper::Logarithmic,
        0,
    ),
    ParamDef::new(
        "lfo_rate_scale",
        "LFO Rate Scale",
        Unit::Percent,
        10.0,
        1_000.0,
        100.0,
        Taper::Logarithmic,
        0,
    ),
    ParamDef::percent(
        "voice_pan_variation",
        "Voice Pan Variation",
        0.0,
        100.0,
        0.0,
    ),
    ParamDef::new(
        "voice_detune_variation",
        "Voice Detune Variation",
        Unit::Cents,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamDef::percent(
        "voice_cutoff_variation",
        "Voice Cutoff Variation",
        0.0,
        100.0,
        0.0,
    ),
    ParamDef::percent(
        "voice_envelope_variation",
        "Voice Envelope Variation",
        0.0,
        100.0,
        0.0,
    ),
    ParamDef::percent("shape_bus1", "Shape Bus 1", -100.0, 100.0, 0.0),
    ParamDef::percent("shape_bus2", "Shape Bus 2", -100.0, 100.0, 0.0),
    ParamDef::percent("shape_bus3", "Shape Bus 3", -100.0, 100.0, 0.0),
    ParamDef::percent("shape_bus4", "Shape Bus 4", -100.0, 100.0, 0.0),
];

/// ⛔ The block, laid out as the module header says.
// ⚠ A const, large: read only through `PARAMS`, a reference, at compile time.
#[allow(clippy::large_const_arrays)]
const TABLE: [ParamDef; FIELDS] = {
    let mut out = [SEEDED[0]; FIELDS];
    let mut at = 0;
    macro_rules! put {
        ($part:expr) => {{
            let part: &[ParamDef] = &$part;
            let mut field = 0;
            while field < part.len() {
                out[at] = part[field];
                at += 1;
                field += 1;
            }
        }};
    }
    put!(SEEDED);
    put!(ENV1_MORE);
    let mut n = 0;
    while n < ENVELOPE_BLOCKS.len() {
        put!(ENVELOPE_BLOCKS[n]);
        n += 1;
    }
    put!(LFO1_MORE);
    n = 0;
    while n < LFO_BLOCKS.len() {
        put!(LFO_BLOCKS[n]);
        n += 1;
    }
    n = 0;
    while n < UNITS {
        put!(MSEG_BLOCKS[n]);
        n += 1;
    }
    n = 0;
    while n < UNITS {
        put!(RANDOM_BLOCKS[n]);
        n += 1;
    }
    n = 0;
    while n < UNITS {
        put!(MATH_BLOCKS[n]);
        n += 1;
    }
    n = 0;
    while n < UNITS {
        put!(TRACKER_BLOCKS[n]);
        n += 1;
    }
    put!(GLOBALS);
    assert!(at == FIELDS);
    out
};

/// ⛔ The block.
pub const PARAMS: &[ParamDef] = &TABLE;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modulation::sources::{SourceId, SOURCE_IDS};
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
            (ENVELOPE_SCALE, "envelope_time_scale"),
            (LFO_SCALE, "lfo_rate_scale"),
            (VOICE_PAN, "voice_pan_variation"),
            (VOICE_DETUNE, "voice_detune_variation"),
            (VOICE_CUTOFF, "voice_cutoff_variation"),
            (VOICE_ENVELOPE, "voice_envelope_variation"),
            (SHAPE_BUS1, "shape_bus1"),
            (SHAPE_BUS1 + 3, "shape_bus4"),
        ];
        for (field, id) in fields {
            assert_eq!(ALL[index(field)].id, id);
        }
        for knob in 0..MACROS {
            assert_eq!(ALL[index(MACRO1 + knob)].id, format!("macro{}", knob + 1));
        }
        assert_eq!(PARAMS.len(), FIELDS);
        assert_eq!(LFO_SYNC_BEATS.len(), LFO_SYNCS.len());
        assert_eq!(LFO_SYNCS[KEY_TRACK], "Key Track");
    }

    #[test]
    fn the_uniform_maps_reach_every_unit_field_by_field() {
        let envelope_fields = [
            "attack",
            "hold",
            "decay",
            "sustain",
            "release",
            "delay",
            "attack_curve",
            "decay_curve",
            "release_curve",
            "mode",
            "retrigger",
            "tempo",
            "velocity",
        ];
        assert_eq!(envelope_fields.len(), env::FIELDS);
        for n in 0..ENVELOPE_COUNT {
            for (field, name) in envelope_fields.iter().enumerate() {
                assert_eq!(ALL[envelope(n, field)].id, format!("env{}_{name}", n + 1));
            }
        }
        let lfo_fields = [
            "shape",
            "rate",
            "sync",
            "mode",
            "phase",
            "rise",
            "delay",
            "smooth",
            "direction",
            "voices",
            "swing",
            "loop_start",
        ];
        assert_eq!(lfo_fields.len(), lfo::FIELDS);
        for n in 0..LFO_COUNT {
            for (field, name) in lfo_fields.iter().enumerate() {
                assert_eq!(ALL[lfo(n, field)].id, format!("lfo{}_{name}", n + 1));
            }
        }
        for n in 0..UNITS {
            for (field, name) in ["speed", "tempo", "loop"].iter().enumerate() {
                assert_eq!(ALL[mseg(n, field)].id, format!("mseg{}_{name}", n + 1));
            }
            for (field, name) in ["kind", "rate", "sync", "voices", "input", "character"]
                .iter()
                .enumerate()
            {
                assert_eq!(ALL[random(n, field)].id, format!("random{}_{name}", n + 1));
            }
            for (field, name) in ["operation", "input_a", "input_b", "amount"]
                .iter()
                .enumerate()
            {
                assert_eq!(ALL[math(n, field)].id, format!("math{}_{name}", n + 1));
            }
            for (field, name) in ["input", "glide"].iter().enumerate() {
                assert_eq!(
                    ALL[tracker(n, field)].id,
                    format!("tracker{}_{name}", n + 1)
                );
            }
        }
        // ⚠ Envelope 1's and LFO 1's extras read as the others' do, numbers aside.
        for field in env::SEEDED..env::FIELDS {
            let (one, two) = (ALL[envelope(0, field)], ALL[envelope(1, field)]);
            assert_eq!(
                (one.min, one.max, one.default),
                (two.min, two.max, two.default)
            );
        }
        for field in 0..lfo::FIELDS {
            let (one, two) = (ALL[lfo(0, field)], ALL[lfo(1, field)]);
            assert_eq!(
                (one.min, one.max, one.default),
                (two.min, two.max, two.default)
            );
            assert_eq!(one.modulatable, two.modulatable);
        }
        // The trackers start on what their defaults say.
        let named = |field: f64| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let at = field as usize;
            SOURCE_IDS[at]
        };
        assert_eq!(named(TRACKER_DEFAULTS[0]), SourceId::VELOCITY);
        assert_eq!(named(TRACKER_DEFAULTS[1]), SourceId::NOTE);
        assert_eq!(named(TRACKER_DEFAULTS[2]), SourceId::RELEASE_VELOCITY);
        assert_eq!(named(TRACKER_DEFAULTS[3]), SourceId::AFTERTOUCH);
        // The macros are destinations.
        assert!(ALL[index(MACRO1)].modulatable);
    }
}
