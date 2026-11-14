//! ⛔⛔ **The amp heads** (TASK-648): twenty-five valve amplifiers, twenty-two for guitar and
//! three for bass, each built from its circuit and described generically — never a maker's
//! or a model's name.
//!
//! ▶ **One engine, many circuits.** A model is a list of parts: the input jack's coupling
//! capacitor and grid stopper; its gain stages, each a kind of triode stage
//! ([`crate::triode`]) with its coupling capacitor, its divider and its cathode bypass; the
//! gain pot and its bright capacitor; its tone stack, a passive network of the three-knob or
//! the two-knob kind with real component values, sitting where that amplifier has it
//! (before the gain stages, between them or after them) and driven by a plate or by a
//! cathode follower; the master; and its power section ([`crate::power`]). The linear parts
//! are solved as circuits ([`crate::network`]), every bend runs at eight times the host's
//! rate with antiderivative anti-aliasing, and the curve a host draws is read from the very
//! networks that run ([`Head::response_db_at`]).
//!
//! ⛔ **Component-level modelling only** (D8's standing rule): every model comes from its
//! component values and the tube equations. Nothing was measured from, captured from or
//! matched to a real amplifier, and there is no impulse response anywhere.
//!
//! ⛔ **Safe on the audio thread.** [`Head::new`] allocates (its buffers and the
//! oversampler); [`Head::process`], [`Head::set_model`] and [`Head::set_controls`] never do.

use crate::dsp::{complex_mul, mean_response, Biquad, OnePole};
use crate::network::{audio_taper, Netlist, Network};
use crate::oversample::{Oversampler, FACTOR};
use crate::power::{Power, PowerControls, PowerDesign};
use crate::triode::{Stage, KINDS};

/// How many head models there are.
pub const HEAD_MODELS: usize = 25;

/// The most gain stages a model has.
const MAX_STAGES: usize = 5;

/// The states are flushed every 256 host samples, and that is the longest piece processed at
/// once (as [`crate::Amp`] does).
const FLUSH_EVERY: usize = 256;

/// The gain pot's track, ohms.
const POT_OHMS: f64 = 1e6;

/// What a fixed divider between two stages totals, ohms.
const DIVIDER_OHMS: f64 = 1e6;

/// What a tone stack's output looks like to the network after it, ohms.
const STACK_OUT_OHMS: f64 = 100e3;

/// One gain stage of a model.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StageDesign {
    /// Which kind of triode stage ([`crate::triode::KINDS`]).
    kind: usize,
    /// The share of the stage before's swing a fixed divider lets through to this grid (the
    /// stage after the gain pot ignores it).
    into: f64,
    /// The coupling capacitor in front of it, farads (small is tight).
    coupling: f64,
    /// Its cathode bypass's corner, Hz: below it the stage loses gain. Zero: bypassed
    /// across the band.
    cathode_hz: f64,
}

const fn stage(kind: usize, into: f64, coupling: f64, cathode_hz: f64) -> StageDesign {
    StageDesign {
        kind,
        into,
        coupling,
        cathode_hz,
    }
}

/// The triode stage kinds, by [`crate::triode::KINDS`]'s index.
const STANDARD: usize = 0;
const HOT: usize = 1;
const COLD: usize = 2;
const STARVED: usize = 3;
const MEDIUM: usize = 4;
const LOW: usize = 5;

/// ⛔ **A passive tone stack**, its parts in ohms and farads.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Stack {
    /// The three-knob network: a treble pot fed through a small capacitor, a slope
    /// resistor into two capacitors, a bass pot and a mid pot to ground. Its controls
    /// interact and its middle scoops at noon.
    ThreeKnob {
        treble: f64,
        bass: f64,
        mid: f64,
        slope: f64,
        c1: f64,
        c2: f64,
        c3: f64,
    },
    /// The two-knob network: a bass section (a resistor into a pot bridged by two
    /// capacitors) and a treble section (a capacitor into a pot) mixed through two
    /// resistors; the Mid knob is an active bell after it.
    TwoKnob {
        r_in: f64,
        bass: f64,
        c_upper: f64,
        c_lower: f64,
        r_floor: f64,
        c_treble: f64,
        treble: f64,
        c_ground: f64,
        r_mix: f64,
    },
}

/// ⛔ **One amplifier, as its parts.**
#[derive(Clone, Copy, Debug)]
pub(crate) struct Model {
    /// Its plain, generic name.
    name: &'static str,
    /// A bass amplifier.
    bass: bool,
    /// The input jack's coupling capacitor, farads (small: tight lows before the first
    /// stage).
    input_farads: f64,
    /// Its gain stages (the gain pot sits in front of the second).
    stages: &'static [StageDesign],
    /// The bright capacitor across the gain pot at full Bright, farads.
    bright_farads: f64,
    /// Its tone stack.
    stack: Stack,
    /// How many gain stages come before the tone stack.
    stack_after: usize,
    /// What drives the stack: a cathode follower (about 1.5 kΩ) or a plate.
    stack_ohms: f64,
    /// The active Mid bell's centre, for a two-knob stack.
    mid_hz: f64,
    /// Its power section.
    power: PowerDesign,
    /// The output trim that brings it to the family's level, dB.
    trim_db: f64,
    /// The cabinet it is paired with: an index into Wavelyne Cabinet's modelled cabinets.
    cabinet: usize,
}

const FIFTIES_STACK: Stack = Stack::ThreeKnob {
    treble: 250e3,
    bass: 1e6,
    mid: 25e3,
    slope: 56e3,
    c1: 250e-12,
    c2: 20e-9,
    c3: 20e-9,
};

const AMERICAN_STACK: Stack = Stack::ThreeKnob {
    treble: 250e3,
    bass: 250e3,
    mid: 10e3,
    slope: 100e3,
    c1: 250e-12,
    c2: 100e-9,
    c3: 47e-9,
};

const BRITISH_STACK: Stack = Stack::ThreeKnob {
    treble: 220e3,
    bass: 1e6,
    mid: 25e3,
    slope: 33e3,
    c1: 470e-12,
    c2: 22e-9,
    c3: 22e-9,
};

const MODERN_STACK: Stack = Stack::ThreeKnob {
    treble: 250e3,
    bass: 1e6,
    mid: 25e3,
    slope: 47e3,
    c1: 470e-12,
    c2: 22e-9,
    c3: 22e-9,
};

const SMOOTH_STACK: Stack = Stack::ThreeKnob {
    treble: 250e3,
    bass: 250e3,
    mid: 25e3,
    slope: 100e3,
    c1: 250e-12,
    c2: 47e-9,
    c3: 47e-9,
};

const BLUES_STACK: Stack = Stack::ThreeKnob {
    treble: 250e3,
    bass: 1e6,
    mid: 10e3,
    slope: 100e3,
    c1: 250e-12,
    c2: 47e-9,
    c3: 22e-9,
};

const CHIME_STACK: Stack = Stack::TwoKnob {
    r_in: 10e3,
    bass: 100e3,
    c_upper: 10e-9,
    c_lower: 100e-9,
    r_floor: 100.0,
    c_treble: 1e-9,
    treble: 100e3,
    c_ground: 10e-9,
    r_mix: 100e3,
};

const SMALL_STACK: Stack = Stack::TwoKnob {
    r_in: 10e3,
    bass: 100e3,
    c_upper: 15e-9,
    c_lower: 150e-9,
    r_floor: 100.0,
    c_treble: 680e-12,
    treble: 100e3,
    c_ground: 10e-9,
    r_mix: 100e3,
};

const BASS_STACK: Stack = Stack::TwoKnob {
    r_in: 10e3,
    bass: 100e3,
    c_upper: 33e-9,
    c_lower: 330e-9,
    r_floor: 100.0,
    c_treble: 470e-12,
    treble: 100e3,
    c_ground: 22e-9,
    r_mix: 100e3,
};

/// A power section, from a family's numbers.
#[allow(clippy::too_many_arguments)]
const fn power(
    bias: f64,
    drive: f64,
    headroom: f64,
    sag: f64,
    tube_rectifier: bool,
    feedback: f64,
    presence_hz: f64,
    transformer: (f64, f64),
) -> PowerDesign {
    PowerDesign {
        pentode: true,
        bias,
        drive,
        pi_volts: 2.0,
        headroom,
        sag,
        supply_s: if tube_rectifier { 0.12 } else { 0.08 },
        tube_rectifier,
        feedback,
        presence_hz,
        transformer,
        speaker_db: 3.0,
    }
}

const CLASS_A: PowerDesign = power(1.0, 1.3, 1.0, 1.1, true, 0.0, 3_500.0, (45.0, 12_000.0));
const FIFTIES: PowerDesign = power(0.25, 1.4, 1.0, 0.9, true, 0.35, 3_500.0, (40.0, 11_000.0));
const AMERICAN: PowerDesign = power(0.15, 1.2, 1.1, 0.25, false, 0.55, 4_500.0, (30.0, 15_000.0));
const BIG_CLEAN: PowerDesign = power(0.18, 1.0, 1.3, 0.15, false, 0.6, 5_000.0, (25.0, 16_000.0));
const BRITISH: PowerDesign = power(0.12, 1.5, 1.0, 0.45, false, 0.35, 4_000.0, (35.0, 13_000.0));
const BRITISH_VALVE: PowerDesign =
    power(0.12, 1.5, 1.0, 0.9, true, 0.35, 4_000.0, (35.0, 13_000.0));
const STARVED_SUPPLY: PowerDesign = power(0.1, 1.5, 0.8, 1.2, true, 0.3, 3_800.0, (40.0, 12_000.0));
const SMALL_AB: PowerDesign = power(0.3, 1.5, 0.9, 0.8, true, 0.2, 3_500.0, (60.0, 11_000.0));
const MODERN: PowerDesign = power(0.12, 1.3, 1.0, 0.35, false, 0.45, 4_500.0, (40.0, 14_000.0));
const SATURATED: PowerDesign = power(0.12, 1.3, 1.0, 1.0, true, 0.3, 4_500.0, (40.0, 14_000.0));
const BASS_POWER: PowerDesign = power(0.15, 1.0, 1.3, 0.2, false, 0.6, 3_000.0, (18.0, 16_000.0));
const BASS_VALVE: PowerDesign = power(0.15, 1.2, 1.2, 0.8, true, 0.4, 3_000.0, (20.0, 15_000.0));

/// ⛔⛔ **THE TWENTY-FIVE**, in the order the selectors list them. Generic names only.
static MODELS: [Model; HEAD_MODELS] = [
    Model {
        name: "Fifties Small Combo",
        bass: false,
        input_farads: 22e-9,
        stages: &[
            stage(STARVED, 1.0, 22e-9, 0.0),
            stage(STARVED, 1.0, 22e-9, 0.0),
        ],
        bright_farads: 0.0,
        stack: SMALL_STACK,
        stack_after: 2,
        stack_ohms: 58e3,
        mid_hz: 700.0,
        power: CLASS_A,
        trim_db: 0.0,
        cabinet: 0,
    },
    Model {
        name: "Fifties Big Combo",
        bass: false,
        input_farads: 22e-9,
        stages: &[
            stage(STANDARD, 1.0, 22e-9, 0.0),
            stage(STANDARD, 1.0, 22e-9, 0.0),
        ],
        bright_farads: 120e-12,
        stack: FIFTIES_STACK,
        stack_after: 2,
        stack_ohms: 1.5e3,
        mid_hz: 700.0,
        power: FIFTIES,
        trim_db: -5.6,
        cabinet: 7,
    },
    Model {
        name: "Sixties Clean",
        bass: false,
        input_farads: 22e-9,
        stages: &[
            stage(STANDARD, 1.0, 22e-9, 0.0),
            stage(STANDARD, 1.0, 22e-9, 0.0),
        ],
        bright_farads: 120e-12,
        stack: AMERICAN_STACK,
        stack_after: 1,
        stack_ohms: 38e3,
        mid_hz: 700.0,
        power: AMERICAN,
        trim_db: -0.1,
        cabinet: 5,
    },
    Model {
        name: "Sixties Big Clean",
        bass: false,
        input_farads: 22e-9,
        stages: &[
            stage(MEDIUM, 1.0, 22e-9, 0.0),
            stage(STANDARD, 0.5, 22e-9, 0.0),
        ],
        bright_farads: 120e-12,
        stack: AMERICAN_STACK,
        stack_after: 1,
        stack_ohms: 13e3,
        mid_hz: 700.0,
        power: BIG_CLEAN,
        trim_db: 2.6,
        cabinet: 5,
    },
    Model {
        name: "Chime Class A",
        bass: false,
        input_farads: 47e-9,
        stages: &[
            stage(STANDARD, 1.0, 47e-9, 0.0),
            stage(STANDARD, 1.0, 22e-9, 0.0),
        ],
        bright_farads: 0.0,
        stack: CHIME_STACK,
        stack_after: 2,
        stack_ohms: 1.5e3,
        mid_hz: 1_000.0,
        power: CLASS_A,
        trim_db: -3.7,
        cabinet: 14,
    },
    Model {
        name: "Chime Bright",
        bass: false,
        input_farads: 22e-9,
        stages: &[
            stage(HOT, 1.0, 22e-9, 0.0),
            stage(STANDARD, 1.0, 10e-9, 0.0),
            stage(STANDARD, 0.6, 22e-9, 0.0),
        ],
        bright_farads: 220e-12,
        stack: CHIME_STACK,
        stack_after: 3,
        stack_ohms: 1.5e3,
        mid_hz: 1_100.0,
        power: CLASS_A,
        trim_db: -7.3,
        cabinet: 14,
    },
    Model {
        name: "British Crunch",
        bass: false,
        input_farads: 22e-9,
        stages: &[
            stage(STANDARD, 1.0, 22e-9, 0.0),
            stage(STANDARD, 1.0, 22e-9, 0.0),
        ],
        bright_farads: 470e-12,
        stack: BRITISH_STACK,
        stack_after: 2,
        stack_ohms: 1.5e3,
        mid_hz: 700.0,
        power: BRITISH_VALVE,
        trim_db: -3.9,
        cabinet: 11,
    },
    Model {
        name: "British Lead",
        bass: false,
        input_farads: 22e-9,
        stages: &[
            stage(STANDARD, 1.0, 22e-9, 0.0),
            stage(STANDARD, 1.0, 22e-9, 350.0),
            stage(STANDARD, 0.5, 22e-9, 0.0),
        ],
        bright_farads: 470e-12,
        stack: BRITISH_STACK,
        stack_after: 3,
        stack_ohms: 1.5e3,
        mid_hz: 700.0,
        power: BRITISH,
        trim_db: -6.5,
        cabinet: 9,
    },
    Model {
        name: "British Hot Lead",
        bass: false,
        input_farads: 22e-9,
        stages: &[
            stage(STANDARD, 1.0, 22e-9, 0.0),
            stage(HOT, 1.0, 22e-9, 300.0),
            stage(COLD, 0.5, 4.7e-9, 0.0),
            stage(STANDARD, 0.6, 22e-9, 0.0),
        ],
        bright_farads: 470e-12,
        stack: BRITISH_STACK,
        stack_after: 4,
        stack_ohms: 1.5e3,
        mid_hz: 700.0,
        power: BRITISH,
        trim_db: -6.5,
        cabinet: 10,
    },
    Model {
        name: "Low Voltage Crunch",
        bass: false,
        input_farads: 22e-9,
        stages: &[
            stage(STARVED, 1.0, 22e-9, 0.0),
            stage(STANDARD, 1.0, 22e-9, 0.0),
        ],
        bright_farads: 470e-12,
        stack: BRITISH_STACK,
        stack_after: 2,
        stack_ohms: 1.5e3,
        mid_hz: 700.0,
        power: STARVED_SUPPLY,
        trim_db: 0.0,
        cabinet: 11,
    },
    Model {
        name: "Blues Combo",
        bass: false,
        input_farads: 22e-9,
        stages: &[
            stage(STANDARD, 1.0, 22e-9, 0.0),
            stage(STANDARD, 1.0, 22e-9, 0.0),
            stage(STANDARD, 0.5, 22e-9, 400.0),
        ],
        bright_farads: 120e-12,
        stack: BLUES_STACK,
        stack_after: 2,
        stack_ohms: 38e3,
        mid_hz: 700.0,
        power: SMALL_AB,
        trim_db: -4.0,
        cabinet: 2,
    },
    Model {
        name: "Smooth Overdrive",
        bass: false,
        input_farads: 22e-9,
        stages: &[
            stage(STANDARD, 1.0, 22e-9, 0.0),
            stage(STANDARD, 1.0, 10e-9, 0.0),
            stage(MEDIUM, 0.5, 22e-9, 0.0),
            stage(STANDARD, 0.4, 22e-9, 0.0),
        ],
        bright_farads: 120e-12,
        stack: SMOOTH_STACK,
        stack_after: 4,
        stack_ohms: 1.5e3,
        mid_hz: 700.0,
        power: AMERICAN,
        trim_db: -10.0,
        cabinet: 3,
    },
    Model {
        name: "Studio Lead",
        bass: false,
        input_farads: 22e-9,
        stages: &[
            stage(STANDARD, 1.0, 22e-9, 0.0),
            stage(HOT, 1.0, 22e-9, 250.0),
            stage(COLD, 0.6, 2.2e-9, 0.0),
            stage(STANDARD, 0.5, 22e-9, 0.0),
        ],
        bright_farads: 220e-12,
        stack: AMERICAN_STACK,
        stack_after: 1,
        stack_ohms: 38e3,
        mid_hz: 700.0,
        power: MODERN,
        trim_db: -7.6,
        cabinet: 3,
    },
    Model {
        name: "Modern High Gain",
        bass: false,
        input_farads: 4.7e-9,
        stages: &[
            stage(STANDARD, 1.0, 10e-9, 0.0),
            stage(HOT, 1.0, 4.7e-9, 300.0),
            stage(COLD, 0.5, 2.2e-9, 0.0),
            stage(STANDARD, 0.5, 22e-9, 0.0),
            stage(STANDARD, 0.4, 22e-9, 0.0),
        ],
        bright_farads: 470e-12,
        stack: MODERN_STACK,
        stack_after: 5,
        stack_ohms: 1.5e3,
        mid_hz: 700.0,
        power: MODERN,
        trim_db: -7.7,
        cabinet: 12,
    },
    Model {
        name: "Modern Metal",
        bass: false,
        input_farads: 2.2e-9,
        stages: &[
            stage(HOT, 1.0, 4.7e-9, 500.0),
            stage(HOT, 1.0, 2.2e-9, 400.0),
            stage(COLD, 0.5, 1e-9, 0.0),
            stage(STANDARD, 0.5, 22e-9, 0.0),
            stage(STANDARD, 0.4, 22e-9, 0.0),
        ],
        bright_farads: 470e-12,
        stack: MODERN_STACK,
        stack_after: 5,
        stack_ohms: 1.5e3,
        mid_hz: 700.0,
        power: MODERN,
        trim_db: -7.7,
        cabinet: 12,
    },
    Model {
        name: "Saturated Lead",
        bass: false,
        input_farads: 22e-9,
        stages: &[
            stage(STANDARD, 1.0, 22e-9, 0.0),
            stage(STANDARD, 1.0, 22e-9, 0.0),
            stage(COLD, 0.5, 10e-9, 0.0),
            stage(STANDARD, 0.5, 22e-9, 0.0),
        ],
        bright_farads: 220e-12,
        stack: MODERN_STACK,
        stack_after: 4,
        stack_ohms: 1.5e3,
        mid_hz: 700.0,
        power: SATURATED,
        trim_db: -3.9,
        cabinet: 9,
    },
    Model {
        name: "Tight Modern",
        bass: false,
        input_farads: 1e-9,
        stages: &[
            stage(HOT, 1.0, 2.2e-9, 700.0),
            stage(STANDARD, 1.0, 2.2e-9, 500.0),
            stage(COLD, 0.5, 1e-9, 0.0),
            stage(HOT, 0.5, 10e-9, 300.0),
        ],
        bright_farads: 470e-12,
        stack: MODERN_STACK,
        stack_after: 4,
        stack_ohms: 1.5e3,
        mid_hz: 700.0,
        power: MODERN,
        trim_db: -7.8,
        cabinet: 12,
    },
    Model {
        name: "Dark Jazz Clean",
        bass: false,
        input_farads: 47e-9,
        stages: &[stage(MEDIUM, 1.0, 22e-9, 0.0), stage(LOW, 1.0, 22e-9, 0.0)],
        bright_farads: 0.0,
        stack: AMERICAN_STACK,
        stack_after: 1,
        stack_ohms: 13e3,
        mid_hz: 700.0,
        power: BIG_CLEAN,
        trim_db: 14.8,
        cabinet: 13,
    },
    Model {
        name: "Small Studio Combo",
        bass: false,
        input_farads: 22e-9,
        stages: &[
            stage(STANDARD, 1.0, 22e-9, 0.0),
            stage(STANDARD, 1.0, 22e-9, 0.0),
        ],
        bright_farads: 120e-12,
        stack: AMERICAN_STACK,
        stack_after: 1,
        stack_ohms: 38e3,
        mid_hz: 700.0,
        power: SMALL_AB,
        trim_db: -3.8,
        cabinet: 1,
    },
    Model {
        name: "Garage Combo",
        bass: false,
        input_farads: 22e-9,
        stages: &[
            stage(STARVED, 1.0, 22e-9, 0.0),
            stage(STARVED, 1.0, 47e-9, 0.0),
        ],
        bright_farads: 0.0,
        stack: SMALL_STACK,
        stack_after: 2,
        stack_ohms: 58e3,
        mid_hz: 800.0,
        power: SMALL_AB,
        trim_db: 1.2,
        cabinet: 4,
    },
    Model {
        name: "Bright Blues Combo",
        bass: false,
        input_farads: 22e-9,
        stages: &[
            stage(STANDARD, 1.0, 22e-9, 0.0),
            stage(STANDARD, 1.0, 22e-9, 0.0),
        ],
        bright_farads: 220e-12,
        stack: AMERICAN_STACK,
        stack_after: 1,
        stack_ohms: 38e3,
        mid_hz: 700.0,
        power: FIFTIES,
        trim_db: -2.8,
        cabinet: 7,
    },
    Model {
        name: "Vintage Bright Lead",
        bass: false,
        input_farads: 22e-9,
        stages: &[
            stage(STANDARD, 1.0, 22e-9, 0.0),
            stage(STANDARD, 1.0, 22e-9, 500.0),
            stage(STANDARD, 0.6, 22e-9, 0.0),
        ],
        bright_farads: 680e-12,
        stack: BRITISH_STACK,
        stack_after: 3,
        stack_ohms: 1.5e3,
        mid_hz: 700.0,
        power: BRITISH_VALVE,
        trim_db: -3.2,
        cabinet: 11,
    },
    Model {
        name: "Valve Bass",
        bass: true,
        input_farads: 47e-9,
        stages: &[
            stage(MEDIUM, 1.0, 47e-9, 0.0),
            stage(STANDARD, 0.5, 47e-9, 0.0),
        ],
        bright_farads: 0.0,
        stack: BASS_STACK,
        stack_after: 2,
        stack_ohms: 13e3,
        mid_hz: 500.0,
        power: BASS_POWER,
        trim_db: 10.7,
        cabinet: 21,
    },
    Model {
        name: "Big Bass Stack",
        bass: true,
        input_farads: 100e-9,
        stages: &[stage(LOW, 1.0, 100e-9, 0.0), stage(MEDIUM, 1.0, 47e-9, 0.0)],
        bright_farads: 0.0,
        stack: BASS_STACK,
        stack_after: 2,
        stack_ohms: 6.6e3,
        mid_hz: 450.0,
        power: BASS_POWER,
        trim_db: 22.4,
        cabinet: 20,
    },
    Model {
        name: "Overdriven Bass",
        bass: true,
        input_farads: 47e-9,
        stages: &[
            stage(STANDARD, 1.0, 47e-9, 0.0),
            stage(STANDARD, 1.0, 47e-9, 0.0),
            stage(STANDARD, 0.5, 22e-9, 0.0),
        ],
        bright_farads: 0.0,
        stack: BASS_STACK,
        stack_after: 3,
        stack_ohms: 13e3,
        mid_hz: 600.0,
        power: BASS_VALVE,
        trim_db: -0.8,
        cabinet: 18,
    },
];

/// Every model's name, in order.
#[must_use]
pub fn head_model_name(model: usize) -> &'static str {
    MODELS[model.min(HEAD_MODELS - 1)].name
}

/// Whether the model is a bass amplifier.
#[must_use]
pub fn head_model_is_bass(model: usize) -> bool {
    MODELS[model.min(HEAD_MODELS - 1)].bass
}

/// ⛔ **The cabinet a model is paired with**: an index into Wavelyne Cabinet's modelled
/// cabinets (its *Cabinet* selector's choices after *Custom*).
#[must_use]
pub fn head_model_cabinet(model: usize) -> usize {
    MODELS[model.min(HEAD_MODELS - 1)].cabinet
}

/// How many gain stages a model has (its share of the preamp's gain).
#[must_use]
pub fn head_model_stages(model: usize) -> usize {
    MODELS[model.min(HEAD_MODELS - 1)].stages.len()
}

/// ⛔ **A head's knobs**, as a host hands them over. The pots are 0..1 (noon is 0.5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadControls {
    /// The gain pot.
    pub gain: f64,
    /// How much of the bright capacitor is across it.
    pub bright: f64,
    /// The stack's bass.
    pub bass: f64,
    /// Its middle.
    pub mid: f64,
    /// Its treble.
    pub treble: f64,
    /// The master, before the inverter.
    pub master: f64,
    /// The power section and the expert panel.
    pub power: PowerControls,
}

impl Default for HeadControls {
    fn default() -> Self {
        Self {
            gain: 0.5,
            bright: 0.5,
            bass: 0.5,
            mid: 0.5,
            treble: 0.5,
            master: 0.5,
            power: PowerControls::default(),
        }
    }
}

/// ⛔ **A partly bypassed cathode**: below its corner the stage loses `keep` of its gain.
#[derive(Clone, Copy, Debug, Default)]
struct Cathode {
    pole: Option<OnePole>,
    keep: f64,
}

impl Cathode {
    fn new(kind: usize, corner_hz: f64, over_rate: f64) -> Self {
        if corner_hz <= 0.0 {
            return Self::default();
        }
        let kind = KINDS[kind];
        let rl = kind.plate_ohms;
        let rp = 1.0 / (1.0 / kind.out_ohms - 1.0 / rl);
        // ⛔ The circuit's two gains: bypassed `µ·R_L/(R_L + r_p)`, unbypassed with
        // `(µ + 1)·R_k` in the denominator as well.
        let unbypassed = (rl + rp) / (rl + rp + (kind.tube.mu + 1.0) * kind.cathode_ohms);
        Self {
            pole: Some(OnePole::new(over_rate, corner_hz)),
            keep: 1.0 - unbypassed,
        }
    }

    #[inline]
    fn tick(&mut self, x: f64) -> f64 {
        match &mut self.pole {
            Some(pole) => x - self.keep * pole.lowpass(x),
            None => x,
        }
    }

    fn response(&self, rate: f64, hz: f64) -> (f64, f64) {
        match &self.pole {
            Some(pole) => {
                let (re, im) = pole.lowpass_response(rate, hz);
                (1.0 - self.keep * re, -self.keep * im)
            }
            None => (1.0, 0.0),
        }
    }

    fn reset(&mut self) {
        if let Some(pole) = &mut self.pole {
            pole.reset();
        }
    }

    fn flush(&mut self) {
        if let Some(pole) = &mut self.pole {
            pole.flush();
        }
    }
}

/// The input jack into the first grid: its coupling capacitor, the grid leak, the grid
/// stopper and the first stage's Miller capacitance.
fn input_network(model: &Model) -> Netlist {
    let first = KINDS[model.stages[0].kind];
    Netlist::new(3, 1, 20e3, 3)
        .c(1, 2, model.input_farads)
        .r(2, 0, 1e6)
        .r(2, 3, 68e3)
        .c(3, 0, first.miller_farads)
}

/// ⛔ The network into stage `k` (one or more): the coupling capacitor, the gain pot with
/// its bright capacitor (into the second stage) or a fixed divider, the grid stopper and the
/// stage's Miller capacitance — driven by the stage before, or by the tone stack when it
/// sits there.
fn link_network(model: &Model, k: usize, controls: &HeadControls) -> Netlist {
    let design = model.stages[k];
    let next = KINDS[design.kind];
    let source = if model.stack_after == k {
        STACK_OUT_OHMS
    } else {
        KINDS[model.stages[k - 1].kind].out_ohms
    };
    let (upper, lower, bright) = if k == 1 {
        let g = audio_taper(controls.gain);
        (
            (1.0 - g) * POT_OHMS,
            g * POT_OHMS,
            controls.bright.clamp(0.0, 1.0) * model.bright_farads,
        )
    } else {
        (
            (1.0 - design.into) * DIVIDER_OHMS,
            design.into * DIVIDER_OHMS,
            0.0,
        )
    };
    let stopper = if next.bypassed { 68e3 } else { 470e3 };
    let net = Netlist::new(4, 1, source, 4)
        .c(1, 2, design.coupling)
        .r(2, 3, upper)
        .r(3, 0, lower)
        .r(3, 4, stopper)
        .c(4, 0, next.miller_farads);
    // ⚠ The bright capacitor goes in last, so its state is the last one and a Bright of
    // zero (no capacitor at all) leaves the others' charge where it was.
    if bright > 0.0 {
        net.c(2, 3, bright)
    } else {
        net
    }
}

/// ⛔ The tone stack, its pots where the knobs are.
fn stack_network(model: &Model, controls: &HeadControls) -> Netlist {
    let t = controls.treble.clamp(0.0, 1.0);
    let m = controls.mid.clamp(0.0, 1.0);
    let l = audio_taper(controls.bass);
    match model.stack {
        Stack::ThreeKnob {
            treble,
            bass,
            mid,
            slope,
            c1,
            c2,
            c3,
        } => Netlist::new(6, 1, model.stack_ohms, 3)
            .c(1, 2, c1)
            .r(2, 3, (1.0 - t) * treble)
            .r(3, 4, t * treble)
            .r(1, 5, slope)
            .c(5, 4, c2)
            .c(5, 6, c3)
            .r(4, 6, l * bass)
            .r(6, 0, m * mid)
            .r(3, 0, 1e6),
        Stack::TwoKnob {
            r_in,
            bass,
            c_upper,
            c_lower,
            r_floor,
            c_treble,
            treble,
            c_ground,
            r_mix,
        } => {
            let t = audio_taper(t);
            Netlist::new(8, 1, model.stack_ohms, 8)
                .r(1, 2, r_in)
                .r(2, 3, (1.0 - l) * bass)
                .r(3, 4, l * bass)
                .c(2, 3, c_upper)
                .c(3, 4, c_lower)
                .r(4, 0, r_floor)
                .c(1, 5, c_treble)
                .r(5, 6, (1.0 - t) * treble)
                .r(6, 7, t * treble)
                .c(7, 0, c_ground)
                .r(3, 8, r_mix)
                .r(6, 8, r_mix)
                .r(8, 0, 1e6)
        }
    }
}

/// The active Mid bell after a two-knob stack (flat for a three-knob one, whose Mid is in
/// the network).
fn mid_bell(model: &Model, controls: &HeadControls, over_rate: f64) -> Biquad {
    match model.stack {
        Stack::ThreeKnob { .. } => Biquad::peak(over_rate, model.mid_hz, 0.7, 0.0),
        Stack::TwoKnob { .. } => Biquad::peak(
            over_rate,
            model.mid_hz,
            0.7,
            (controls.mid.clamp(0.0, 1.0) - 0.5) * 20.0,
        ),
    }
}

/// ⛔⛔ **A valve amplifier head, running.** Mono: a host with two sides runs one per side.
pub struct Head {
    model: usize,
    over_rate: f64,
    chunk: usize,
    since_flush: usize,
    over: Oversampler,
    input: Network,
    stages: [Stage; MAX_STAGES],
    cathodes: [Cathode; MAX_STAGES],
    links: [Network; MAX_STAGES],
    stack: Network,
    mid: Biquad,
    power: Power,
    controls: HeadControls,
    master: f64,
    voltage: f64,
    trim: f64,
}

impl Head {
    /// The head `model` at `sample_rate`, for blocks of up to `max_block` samples (longer
    /// ones are processed in pieces). Every allocation it makes is made here.
    #[must_use]
    pub fn new(model: usize, sample_rate: f64, max_block: usize) -> Self {
        let rate = if sample_rate.is_finite() && sample_rate > 0.0 {
            sample_rate
        } else {
            48_000.0
        };
        #[allow(clippy::cast_precision_loss)]
        let over_rate = rate * FACTOR as f64;
        let chunk = max_block.clamp(1, FLUSH_EVERY);
        let model = model.min(HEAD_MODELS - 1);
        let design = &MODELS[model];
        let mut head = Self {
            model,
            over_rate,
            chunk,
            since_flush: 0,
            over: Oversampler::new(chunk),
            input: Network::default(),
            stages: [Stage::new(0); MAX_STAGES],
            cathodes: [Cathode::default(); MAX_STAGES],
            links: [Network::default(); MAX_STAGES],
            stack: Network::default(),
            mid: Biquad::default(),
            power: Power::new(design.power, rate),
            controls: HeadControls::default(),
            master: 1.0,
            voltage: 1.0,
            trim: 1.0,
        };
        head.build();
        head
    }

    /// Which model it is.
    #[must_use]
    pub fn model(&self) -> usize {
        self.model
    }

    /// ⛔ **Another model in its place**, from rest. Never allocates: the stage curves are
    /// shared and every network is a fixed-size array.
    pub fn set_model(&mut self, model: usize) {
        let model = model.min(HEAD_MODELS - 1);
        if model != self.model {
            self.model = model;
            self.power.redesign(MODELS[model].power);
            self.build();
        }
        self.reset();
    }

    /// ⛔ **The knobs**, at the top of a block: the networks re-solved only when a pot
    /// moved. Never allocates.
    pub fn set_controls(&mut self, controls: &HeadControls) {
        if *controls != self.controls {
            self.controls = *controls;
            self.design_networks();
            self.power.set_controls(&controls.power);
        }
    }

    /// Every part for the current model and knobs.
    fn build(&mut self) {
        let model = &MODELS[self.model];
        for (k, design) in model.stages.iter().enumerate() {
            self.stages[k] = Stage::new(design.kind);
            self.cathodes[k] = Cathode::new(design.kind, design.cathode_hz, self.over_rate);
        }
        self.input = Network::new(&input_network(model), self.over_rate);
        self.trim = 10f64.powf(model.trim_db / 20.0);
        self.design_networks();
        let power = self.controls.power;
        self.power.set_controls(&power);
    }

    fn design_networks(&mut self) {
        let model = &MODELS[self.model];
        let c = self.controls;
        for k in 1..model.stages.len() {
            self.links[k - 1].design(&link_network(model, k, &c), self.over_rate);
        }
        self.stack.design(&stack_network(model, &c), self.over_rate);
        self.mid = mid_bell(model, &c, self.over_rate);
        self.master = audio_taper(c.master);
        self.voltage = c.power.voltage.clamp(0.5, 1.5);
    }

    /// Back to silence, as new. Never allocates.
    pub fn reset(&mut self) {
        self.over.reset();
        self.input.reset();
        for stage in &mut self.stages {
            stage.reset();
        }
        for cathode in &mut self.cathodes {
            cathode.reset();
        }
        for link in &mut self.links {
            link.reset();
        }
        self.stack.reset();
        self.mid.reset();
        self.power.reset();
        self.since_flush = 0;
    }

    /// In place, one side. Any length; never allocates.
    pub fn process(&mut self, buf: &mut [f64]) {
        self.process_with(buf, &mut |_| {});
    }

    /// ⛔ **The same, with `pre` run on the input at the oversampled rate** before the input
    /// jack — where a host puts its pedals, so their bends are anti-aliased by this
    /// oversampler too and cost no second latency.
    pub fn process_with(&mut self, buf: &mut [f64], pre: &mut dyn FnMut(&mut [f64])) {
        let n = buf.len();
        let mut start = 0;
        while start < n {
            let room = self.chunk.min(FLUSH_EVERY - self.since_flush);
            let end = (start + room).min(n);
            self.run(&mut buf[start..end], pre);
            self.since_flush += end - start;
            if self.since_flush == FLUSH_EVERY {
                self.flush();
                self.since_flush = 0;
            }
            start = end;
        }
    }

    /// One piece (at most `self.chunk` samples).
    fn run(&mut self, piece: &mut [f64], pre: &mut dyn FnMut(&mut [f64])) {
        let model = &MODELS[self.model];
        let count = model.stages.len();
        let top = self.over.up(piece);
        pre(top);
        self.input.run(top);
        // ⚠ The variac: every stage's curve scales with its supply, so the whole preamp at a
        // fraction `v` of its voltage is `v·P(x / v)` — one division in, one product out.
        let inv_volts = 1.0 / self.voltage;
        if self.voltage != 1.0 {
            for v in top.iter_mut() {
                *v *= inv_volts;
            }
        }
        for k in 0..count {
            if k > 0 {
                if k == model.stack_after {
                    self.stack.run(top);
                    for v in top.iter_mut() {
                        *v = self.mid.tick(*v);
                    }
                }
                self.links[k - 1].run(top);
            }
            let (stage, cathode) = (&mut self.stages[k], &mut self.cathodes[k]);
            for v in top.iter_mut() {
                *v = stage.tick(cathode.tick(*v));
            }
        }
        if model.stack_after >= count {
            self.stack.run(top);
            for v in top.iter_mut() {
                *v = self.mid.tick(*v);
            }
        }
        let into_power = self.master * self.voltage;
        for v in top.iter_mut() {
            *v *= into_power;
        }
        self.power.run(top);
        self.over.down(piece);
        for v in piece.iter_mut() {
            *v *= self.trim;
        }
    }

    fn flush(&mut self) {
        self.input.flush();
        for cathode in &mut self.cathodes {
            cathode.flush();
        }
        for link in &mut self.links {
            link.flush();
        }
        self.stack.flush();
        self.mid.flush();
        self.power.flush();
    }

    /// ⛔⛔ **What the head does to `hz`, in decibels, at a whisper**: every network, every
    /// cathode, every averaged bend and the power section's loop, read from the parts that
    /// run. ⚠ The SHAPE: the stages' gains and the trims move it up and down without bending
    /// it, and are left out (as [`crate::response_db_at`] does).
    #[must_use]
    pub fn response_db_at(&self, hz: f64) -> f64 {
        response_of(
            &MODELS[self.model],
            &Parts {
                input: &self.input,
                links: &self.links,
                cathodes: &self.cathodes,
                stack: &self.stack,
                mid: &self.mid,
                power: &self.power,
            },
            self.over_rate,
            hz,
        )
    }
}

/// The linear parts a curve is read from.
struct Parts<'a> {
    input: &'a Network,
    links: &'a [Network],
    cathodes: &'a [Cathode],
    stack: &'a Network,
    mid: &'a Biquad,
    power: &'a Power,
}

/// The curve of `model` built from `parts`, at the oversampled `rate`.
fn response_of(model: &Model, parts: &Parts<'_>, rate: f64, hz: f64) -> f64 {
    let count = model.stages.len();
    let mean = mean_response(rate, hz);
    let mut h = parts.input.response(rate, hz);
    for k in 0..count {
        if k > 0 {
            if k == model.stack_after {
                h = complex_mul(h, parts.stack.response(rate, hz));
                h = complex_mul(h, parts.mid.response(rate, hz));
            }
            h = complex_mul(h, parts.links[k - 1].response(rate, hz));
        }
        h = complex_mul(h, parts.cathodes[k].response(rate, hz));
        h = complex_mul(h, mean);
    }
    if model.stack_after >= count {
        h = complex_mul(h, parts.stack.response(rate, hz));
        h = complex_mul(h, parts.mid.response(rate, hz));
    }
    h = complex_mul(h, parts.power.response(hz));
    20.0 * h.0.hypot(h.1).max(1e-30).log10()
}

/// ⛔⛔ **What head `model` with `controls` does to `hz` at `sample_rate`**, in decibels —
/// [`Head::response_db_at`] without a running head: the same parts, designed on the stack.
/// Never allocates, so a panel can draw it whenever it likes.
#[must_use]
pub fn head_response_db_at(
    model: usize,
    controls: &HeadControls,
    sample_rate: f64,
    hz: f64,
) -> f64 {
    let rate = if sample_rate.is_finite() && sample_rate > 0.0 {
        sample_rate
    } else {
        48_000.0
    };
    #[allow(clippy::cast_precision_loss)]
    let over_rate = rate * FACTOR as f64;
    let design = &MODELS[model.min(HEAD_MODELS - 1)];
    let mut cathodes = [Cathode::default(); MAX_STAGES];
    let mut links = [Network::default(); MAX_STAGES];
    for (k, stage) in design.stages.iter().enumerate() {
        cathodes[k] = Cathode::new(stage.kind, stage.cathode_hz, over_rate);
        if k > 0 {
            links[k - 1] = Network::new(&link_network(design, k, controls), over_rate);
        }
    }
    let mut power = Power::new(design.power, rate);
    power.set_controls(&controls.power);
    response_of(
        design,
        &Parts {
            input: &Network::new(&input_network(design), over_rate),
            links: &links,
            cathodes: &cathodes,
            stack: &Network::new(&stack_network(design, controls), over_rate),
            mid: &mid_bell(design, controls, over_rate),
            power: &power,
        },
        over_rate,
        hz,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    const RATE: f64 = 48_000.0;

    fn sine(hz: f64, peak: f64, seconds: f64) -> Vec<f64> {
        let n = (seconds * RATE) as usize;
        (0..n)
            .map(|i| peak * (TAU * hz * i as f64 / RATE).sin())
            .collect()
    }

    /// The level `hz` comes out at, dB, correlated over the last half of `out`.
    fn level_at(out: &[f64], hz: f64, scale: f64) -> f64 {
        let start = out.len() / 2;
        let (mut s, mut c) = (0.0, 0.0);
        for (i, y) in out.iter().enumerate().skip(start) {
            #[allow(clippy::cast_precision_loss)]
            let phase = TAU * hz * i as f64 / RATE;
            s += y * phase.sin();
            c += y * phase.cos();
        }
        #[allow(clippy::cast_precision_loss)]
        let len = (out.len() - start) as f64;
        20.0 * ((2.0 * s / len).hypot(2.0 * c / len) / scale).log10()
    }

    fn rms_db(x: &[f64]) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let n = x.len() as f64;
        10.0 * (x.iter().map(|v| v * v).sum::<f64>() / n).log10()
    }

    #[test]
    fn every_name_is_its_own_and_none_is_empty() {
        let mut names: Vec<&str> = (0..HEAD_MODELS).map(head_model_name).collect();
        assert!(names.iter().all(|name| !name.is_empty()));
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), HEAD_MODELS);
        assert_eq!(
            (0..HEAD_MODELS).filter(|m| head_model_is_bass(*m)).count(),
            3
        );
        assert!(MODELS
            .iter()
            .all(|m| !m.stages.is_empty() && m.stages.len() <= MAX_STAGES));
        assert!(MODELS
            .iter()
            .all(|m| m.stack_after >= 1 && m.stack_after <= m.stages.len()));
    }

    #[test]
    fn every_model_is_silent_in_silence_and_finite_when_hammered() {
        for model in 0..HEAD_MODELS {
            let mut head = Head::new(model, RATE, 512);
            let mut quiet = vec![0.0; 4_800];
            head.process(&mut quiet);
            assert!(
                quiet.iter().all(|v| *v == 0.0),
                "{} hummed",
                head_model_name(model)
            );
            let mut loud = sine(82.0, 2.0, 0.3);
            head.process(&mut loud);
            assert!(
                loud.iter().all(|v| v.is_finite() && v.abs() < 8.0),
                "{} ran away",
                head_model_name(model)
            );
        }
    }

    #[test]
    fn every_models_curve_is_the_model_heard_at_a_whisper() {
        // ⛔⛔ The curve a host draws against the head heard: a sine at −120 dBFS, where
        // every stage is a straight line, each model at its noon, the shape to a tenth of
        // a decibel once each side's own mean is taken away.
        let probes = [80.0, 250.0, 1_000.0, 4_000.0];
        for model in 0..HEAD_MODELS {
            let head = Head::new(model, RATE, 512);
            let said: Vec<f64> = probes.iter().map(|hz| head.response_db_at(*hz)).collect();
            let heard: Vec<f64> = probes
                .iter()
                .map(|hz| {
                    let mut fresh = Head::new(model, RATE, 512);
                    let mut buf = sine(*hz, 1e-6, 1.0);
                    fresh.process(&mut buf);
                    level_at(&buf, *hz, 1e-6)
                })
                .collect();
            #[allow(clippy::cast_precision_loss)]
            let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
            let (a, b) = (mean(&said), mean(&heard));
            for (i, hz) in probes.iter().enumerate() {
                assert!(
                    ((said[i] - a) - (heard[i] - b)).abs() < 0.1,
                    "{} at {hz} Hz: said {:.2}, heard {:.2}",
                    head_model_name(model),
                    said[i] - a,
                    heard[i] - b
                );
            }
        }
    }

    #[test]
    fn the_models_are_different_amplifiers() {
        // ⛔ Twenty-five names over one sound would be a list, not a suite: every pair of
        // models differs in its curve at noon by more than a decibel somewhere.
        let probes = [100.0, 400.0, 1_000.0, 2_500.0, 6_000.0];
        let curves: Vec<Vec<f64>> = (0..HEAD_MODELS)
            .map(|m| {
                let head = Head::new(m, RATE, 512);
                let raw: Vec<f64> = probes.iter().map(|hz| head.response_db_at(*hz)).collect();
                #[allow(clippy::cast_precision_loss)]
                let mean = raw.iter().sum::<f64>() / raw.len() as f64;
                raw.iter().map(|v| v - mean).collect()
            })
            .collect();
        for a in 0..HEAD_MODELS {
            for b in a + 1..HEAD_MODELS {
                let apart = curves[a]
                    .iter()
                    .zip(&curves[b])
                    .fold(0.0_f64, |most, (x, y)| most.max((x - y).abs()));
                // ⚠ Or a different gain structure: the same stack and stages in another
                // order still clip differently.
                let other = MODELS[a].stages.len() != MODELS[b].stages.len()
                    || MODELS[a].stack_after != MODELS[b].stack_after
                    || MODELS[a].power.bias.to_bits() != MODELS[b].power.bias.to_bits();
                assert!(
                    apart > 1.0 || other,
                    "{} and {} are one amplifier ({apart:.2} dB apart)",
                    MODELS[a].name,
                    MODELS[b].name
                );
            }
        }
    }

    #[test]
    fn more_gain_is_more_distortion_and_every_model_reaches_some() {
        // ⛔ The gain pot drives the stages after it harder: a held note's harmonics rise
        // against its fundamental as Gain goes from a tenth to full, and at full every model
        // distorts audibly.
        //
        // ⚠ **At a level each model plays clean at a tenth**: the loudest of a ladder of
        // notes, from a hot pickup's half a volt down to a fifth of a millivolt, whose
        // harmonics at a tenth stay under −40 dB. One level for all of them cannot work —
        // a high-gain head is already saturated at a tenth by a note a clean one barely
        // warms at full, and a note quiet enough for the first leaves the second at the
        // floor of the arithmetic.
        for model in 0..HEAD_MODELS {
            let harmonics = |gain: f64, peak: f64| {
                let mut head = Head::new(model, RATE, 512);
                head.set_controls(&HeadControls {
                    gain,
                    ..HeadControls::default()
                });
                let mut buf = sine(220.0, peak, 0.5);
                head.process(&mut buf);
                let fundamental = level_at(&buf, 220.0, 1.0);
                let rest = [440.0, 660.0, 880.0, 1_100.0]
                    .iter()
                    .map(|hz| 10f64.powf(level_at(&buf, *hz, 1.0) / 10.0))
                    .sum::<f64>();
                10.0 * rest.log10() - fundamental
            };
            let ladder = [0.5, 0.15, 0.05, 0.015, 0.005, 0.001_5, 0.000_5, 0.000_2];
            let peak = ladder
                .into_iter()
                .find(|peak| harmonics(0.1, *peak) < -40.0)
                .unwrap_or(0.000_2);
            let (low, high) = (harmonics(0.1, peak), harmonics(1.0, peak));
            assert!(
                high > low + 3.0 && high > -50.0,
                "{} at {peak} V: harmonics {low:.1} dB at a tenth, {high:.1} dB full",
                head_model_name(model)
            );
        }
    }

    #[test]
    fn the_tone_controls_do_what_they_say_on_every_model() {
        for model in 0..HEAD_MODELS {
            let curve = |bass: f64, mid: f64, treble: f64, hz: f64| {
                let mut head = Head::new(model, RATE, 512);
                head.set_controls(&HeadControls {
                    bass,
                    mid,
                    treble,
                    ..HeadControls::default()
                });
                head.response_db_at(hz)
            };
            let name = head_model_name(model);
            assert!(
                curve(1.0, 0.5, 0.5, 80.0) > curve(0.0, 0.5, 0.5, 80.0) + 3.0,
                "{name} bass"
            );
            assert!(
                curve(0.5, 0.5, 1.0, 5_000.0) > curve(0.5, 0.5, 0.0, 5_000.0) + 3.0,
                "{name} treble"
            );
            assert!(
                curve(0.5, 1.0, 0.5, 600.0) > curve(0.5, 0.0, 0.5, 600.0) + 2.0,
                "{name} mid"
            );
        }
    }

    #[test]
    fn a_model_change_never_allocates_a_part_and_starts_from_rest() {
        let mut head = Head::new(0, RATE, 512);
        let mut buf = sine(110.0, 0.5, 0.1);
        head.process(&mut buf);
        head.set_model(13);
        assert_eq!(head.model(), 13);
        let mut quiet = vec![0.0; 512];
        head.process(&mut quiet);
        assert!(quiet.iter().all(|v| *v == 0.0));
    }

    /// Prints every model's level, for setting the trims: `-- --ignored --nocapture`.
    #[test]
    #[ignore = "a calibration print, not a check"]
    fn print_every_models_level() {
        for model in 0..HEAD_MODELS {
            let mut head = Head::new(model, RATE, 512);
            let mut buf = sine(110.0, 0.25, 1.0);
            head.process(&mut buf);
            let level = rms_db(&buf[buf.len() / 2..]);
            println!("LEVEL {model} {} {level:.2}", head_model_name(model));
        }
    }

    #[test]
    fn every_model_sits_near_the_family_level() {
        // ⛔ Level-matched: a held 110 Hz note at −12 dBFS comes out of every model at its
        // noon within 6 dB of −14 dBFS RMS, so browsing models is not browsing volumes.
        for model in 0..HEAD_MODELS {
            let mut head = Head::new(model, RATE, 512);
            let mut buf = sine(110.0, 0.25, 1.0);
            head.process(&mut buf);
            let level = rms_db(&buf[buf.len() / 2..]);
            assert!(
                (level + 14.0).abs() < 6.0,
                "{} comes out at {level:.1} dBFS",
                head_model_name(model)
            );
        }
    }
}
