//! ⛔⛔ **The modulation matrix a flagship effect carries** (TASK-642, `Wavelyne Delay`): four
//! step LFOs, two envelope generators, two envelope followers, two MIDI sources and six macros
//! (the XY pads and sliders), routed by fifty slots onto any continuous control — a time, a
//! filter's frequency, another slot's amount.
//!
//! ▶ **Generalised from `Wavelyne Saturator`'s** (TASK-641, built at the same time in its own
//! branch): the same sources, the same labels, the same arithmetic, but laid at any place in a
//! device's controls ([`Layout`]) and aimed through the device's own target list — so the two
//! devices can run ONE engine (*never two of the same*; the merge ports the Saturator onto it).
//!
//! ## Once a tick
//!
//! Every source is advanced once a tick (the device's: `Wavelyne Delay` runs 32 samples) on an
//! absolute count, so how a host splits its blocks never moves a source. The levels the
//! followers and the envelopes read are the last tick's, so everything modulated runs one tick
//! behind what it hears, at every block size alike.
//!
//! ## The matrix
//!
//! A slot adds `amount × source` to its target **in the control's own travel** (a frequency moves
//! in octaves, a time by its own taper, as its knob does), and the result is held to the
//! control's range. A slot aimed at another slot's amount moves that amount first — one level
//! deep — and a negative amount is the slot inverted.
//!
//! ⛔ Nothing here draws from a generator that is not the project's: a random step takes its value
//! from `rng::stream(seed, <domain>/lfo<n>)`, reset with the device, so the same render is the
//! same render.

use crate::device::{Context, Expression, NoteMessage, ParamSpec};
use crate::devices::Params;

/// How many step LFOs.
pub(crate) const LFOS: usize = 4;
/// How many envelope generators.
pub(crate) const ENVELOPES: usize = 2;
/// How many envelope followers.
pub(crate) const FOLLOWERS: usize = 2;
/// How many MIDI sources.
pub(crate) const MIDIS: usize = 2;
/// How many macros (the XY pads' axes and the sliders).
pub(crate) const MACROS: usize = 6;
/// How many slots.
pub(crate) const SLOTS: usize = 50;
/// How many steps an LFO has.
pub(crate) const STEPS: usize = 16;
/// How many levels a follower or an envelope's trigger can listen to.
pub(crate) const LEVELS: usize = 8;

// ── Each source's controls, in order ─────────────────────────────────────────────────────────
/// An LFO's rate, free.
pub(crate) const L_RATE: usize = 0;
/// Its synced length.
pub(crate) const L_SYNC: usize = 1;
/// How many of its steps play.
pub(crate) const L_STEPS: usize = 2;
/// How far into each step it glides to the next.
pub(crate) const L_SMOOTH: usize = 3;
/// The glide's curve.
pub(crate) const L_CURVE: usize = 4;
/// Where it starts.
pub(crate) const L_PHASE: usize = 5;
/// Up or down from the middle.
pub(crate) const L_BALANCE: usize = 6;
/// Free, retriggered by a note, or by a first note.
pub(crate) const L_MODE: usize = 7;
/// Its values snapped to semitone-like steps.
pub(crate) const L_SNAP: usize = 8;
/// A scale on its rate.
pub(crate) const L_OFFSET: usize = 9;
/// How many controls an LFO has.
pub(crate) const LFO_FIELDS: usize = 10;
/// An envelope's delay.
pub(crate) const E_DELAY: usize = 0;
/// Its attack.
pub(crate) const E_ATTACK: usize = 1;
/// Its hold.
pub(crate) const E_HOLD: usize = 2;
/// Its decay.
pub(crate) const E_DECAY: usize = 3;
/// Its sustain.
pub(crate) const E_SUSTAIN: usize = 4;
/// Its release.
pub(crate) const E_RELEASE: usize = 5;
/// What starts it.
pub(crate) const E_TRIGGER: usize = 6;
/// The level that starts it.
pub(crate) const E_THRESHOLD: usize = 7;
/// Its segments' curve.
pub(crate) const E_CURVE: usize = 8;
/// How far under the threshold lets it go.
pub(crate) const E_RANGE: usize = 9;
/// How many controls an envelope has.
pub(crate) const ENVELOPE_FIELDS: usize = 10;
/// A follower's attack.
pub(crate) const F_ATTACK: usize = 0;
/// Its release.
pub(crate) const F_RELEASE: usize = 1;
/// What it listens to.
pub(crate) const F_SOURCE: usize = 2;
/// Level or transient.
pub(crate) const F_MODE: usize = 3;
/// A gain on what it hears.
pub(crate) const F_GAIN: usize = 4;
/// How many controls a follower has.
pub(crate) const FOLLOWER_FIELDS: usize = 5;
/// A MIDI source's kind.
pub(crate) const M_KIND: usize = 0;
/// Which controller, for the Controller kind.
pub(crate) const M_CONTROLLER: usize = 1;
/// Its response.
pub(crate) const M_CURVE: usize = 2;
/// How many controls a MIDI source has.
pub(crate) const MIDI_FIELDS: usize = 3;
/// A macro's value.
pub(crate) const K_VALUE: usize = 0;
/// One-sided or both ways.
pub(crate) const K_POLARITY: usize = 1;
/// How many controls a macro has.
pub(crate) const MACRO_FIELDS: usize = 2;
/// A slot's source.
pub(crate) const S_SOURCE: usize = 0;
/// Its target.
pub(crate) const S_TARGET: usize = 1;
/// How much.
pub(crate) const S_AMOUNT: usize = 2;
/// How many controls a slot has.
pub(crate) const SLOT_FIELDS: usize = 3;

/// Where the envelopes start in the block.
const ENVELOPE_AT: usize = LFOS * LFO_FIELDS;
/// Where the followers start.
const FOLLOWER_AT: usize = ENVELOPE_AT + ENVELOPES * ENVELOPE_FIELDS;
/// Where the MIDI sources start.
const MIDI_AT: usize = FOLLOWER_AT + FOLLOWERS * FOLLOWER_FIELDS;
/// Where the macros start.
const MACRO_AT: usize = MIDI_AT + MIDIS * MIDI_FIELDS;
/// Where the slots start.
const SLOT_AT: usize = MACRO_AT + MACROS * MACRO_FIELDS;
/// ⛔ **How many controls the block is** — what a device appends.
pub(crate) const BLOCK: usize = SLOT_AT + SLOTS * SLOT_FIELDS;

// ── The sources' choices ─────────────────────────────────────────────────────────────────────
/// Every two-state control's. ⚠ "Off" first: `Params::on`'s rule.
pub(crate) const OFF_ON: &[&str] = &["Off", "On"];
/// An LFO's synced lengths, Free first.
pub(crate) const LFO_SYNCS: &[&str] = &[
    "Free",
    "16 bars",
    "8 bars",
    "4 bars",
    "2 bars",
    "1 bar",
    "1/2",
    "1/2 dotted",
    "1/2 triplet",
    "1/4",
    "1/4 dotted",
    "1/4 triplet",
    "1/8",
    "1/8 dotted",
    "1/8 triplet",
    "1/16",
    "1/16 dotted",
    "1/16 triplet",
    "1/32",
    "1/64",
];
/// Each synced length in beats, [`LFO_SYNCS`]' order.
pub(crate) const LFO_SYNC_BEATS: [f64; 20] = [
    0.0,
    64.0,
    32.0,
    16.0,
    8.0,
    4.0,
    2.0,
    3.0,
    4.0 / 3.0,
    1.0,
    1.5,
    2.0 / 3.0,
    0.5,
    0.75,
    1.0 / 3.0,
    0.25,
    0.375,
    1.0 / 6.0,
    0.125,
    0.0625,
];
/// A step glide's curves.
pub(crate) const LFO_CURVES: &[&str] = &["Linear", "Square", "Root", "Sine"];
/// When an LFO restarts.
pub(crate) const LFO_MODES: &[&str] = &["Free", "Retrigger", "Legato"];
/// A follower's two readings.
pub(crate) const FOLLOWER_MODES: &[&str] = &["Level", "Transient"];
/// What a MIDI source reads.
pub(crate) const MIDI_KINDS: &[&str] = &[
    "Velocity",
    "Pitch Bend",
    "Mod Wheel",
    "Pressure",
    "Controller",
];
/// A MIDI source's responses.
pub(crate) const MIDI_CURVES: &[&str] = &[
    "Linear",
    "Exponential",
    "Logarithmic",
    "Square",
    "Root",
    "Sine",
];
/// A macro's polarity.
pub(crate) const POLARITIES: &[&str] = &["Unipolar", "Bipolar"];
/// ⛔ **The matrix's sources**, in the order [`Modulation::values`] holds them. ⚠ "Off" first.
pub(crate) const SOURCES: &[&str] = &[
    "Off",
    "LFO 1",
    "LFO 2",
    "LFO 3",
    "LFO 4",
    "Envelope 1",
    "Envelope 2",
    "Follower 1",
    "Follower 2",
    "MIDI 1",
    "MIDI 2",
    "Macro 1",
    "Macro 2",
    "Macro 3",
    "Macro 4",
    "Macro 5",
    "Macro 6",
];

/// Where each kind of source starts in [`SOURCES`].
pub(crate) const FIRST_LFO: usize = 1;
/// The first envelope.
pub(crate) const FIRST_ENVELOPE: usize = FIRST_LFO + LFOS;
/// The first follower.
pub(crate) const FIRST_FOLLOWER: usize = FIRST_ENVELOPE + ENVELOPES;
/// The first MIDI source.
pub(crate) const FIRST_MIDI: usize = FIRST_FOLLOWER + FOLLOWERS;
/// The first macro.
pub(crate) const FIRST_MACRO: usize = FIRST_MIDI + MIDIS;
/// How many sources, Off included.
pub(crate) const SOURCE_COUNT: usize = FIRST_MACRO + MACROS;

/// ⛔ **What a target choice moves**: one of the device's controls, or a slot's amount.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// A control, by its index in the device.
    Control(usize),
    /// Another slot's amount.
    SlotAmount(usize),
}

/// ⛔ **Where the block sits in a device, and what its targets are.**
#[derive(Clone, Copy, Debug)]
pub(crate) struct Layout {
    /// The block's first control in the device.
    pub(crate) base: usize,
    /// The Mod Target selector's choices, in order — each what it moves.
    pub(crate) targets: &'static [Target],
    /// The Envelope Trigger choice that means MIDI notes; every lower one is a level.
    pub(crate) midi_trigger: usize,
}

impl Layout {
    /// LFO `n`'s `field`, as a device control index.
    pub(crate) const fn lfo(&self, n: usize, field: usize) -> usize {
        self.base + n * LFO_FIELDS + field
    }

    /// Envelope `n`'s `field`.
    pub(crate) const fn envelope(&self, n: usize, field: usize) -> usize {
        self.base + ENVELOPE_AT + n * ENVELOPE_FIELDS + field
    }

    /// Follower `n`'s `field`.
    pub(crate) const fn follower(&self, n: usize, field: usize) -> usize {
        self.base + FOLLOWER_AT + n * FOLLOWER_FIELDS + field
    }

    /// MIDI source `n`'s `field`.
    pub(crate) const fn midi(&self, n: usize, field: usize) -> usize {
        self.base + MIDI_AT + n * MIDI_FIELDS + field
    }

    /// Macro `n`'s `field`.
    pub(crate) const fn macro_control(&self, n: usize, field: usize) -> usize {
        self.base + MACRO_AT + n * MACRO_FIELDS + field
    }

    /// Slot `n`'s `field`.
    pub(crate) const fn slot(&self, n: usize, field: usize) -> usize {
        self.base + SLOT_AT + n * SLOT_FIELDS + field
    }

    /// What target choice `index` moves — the last slot's amount past the end.
    pub(crate) fn target(&self, index: usize) -> Target {
        self.targets
            .get(index)
            .copied()
            .unwrap_or(Target::SlotAmount(SLOTS - 1))
    }
}

/// ⛔⛔ **The block's controls**, appended at a device's end: four LFOs, two envelopes, two
/// followers, two MIDI sources, six macros, fifty slots — in [`Layout`]'s order.
///
/// `$triggers` are the Envelope Trigger choices (the levels, then MIDI), `$levels` the Follower
/// Source choices, `$targets` the Mod Target choices.
macro_rules! mod_matrix_params {
    ($triggers:expr, $levels:expr, $targets:expr) => {
        $crate::devices::mod_matrix::mod_matrix_params!(@
            $triggers, $levels, $targets;
            "1" "2" "3" "4";
            "1" "2";
            "1" "2";
            "1" "2";
            "1" "2" "3" "4" "5" "6";
            "1" "2" "3" "4" "5" "6" "7" "8" "9" "10" "11" "12" "13" "14" "15" "16" "17" "18" "19"
            "20" "21" "22" "23" "24" "25" "26" "27" "28" "29" "30" "31" "32" "33" "34" "35" "36"
            "37" "38" "39" "40" "41" "42" "43" "44" "45" "46" "47" "48" "49" "50"
        )
    };
    (@ $triggers:expr, $levels:expr, $targets:expr;
        $($l:literal)*; $($e:literal)*; $($f:literal)*; $($m:literal)*; $($k:literal)*;
        $($s:literal)*) => {{
        use $crate::device::{ParamSpec, Taper, Unit};
        use $crate::devices::mod_matrix as m;
        [
            $(
                ParamSpec::new(concat!("lfo", $l, "_rate"), concat!("LFO ", $l, " Rate"),
                    Unit::Hertz, 0.02, 500.0, 1.0, Taper::Logarithmic, 2),
                ParamSpec::choice(concat!("lfo", $l, "_sync"), concat!("LFO ", $l, " Sync"),
                    m::LFO_SYNCS, 0.0),
                ParamSpec::new(concat!("lfo", $l, "_steps"), concat!("LFO ", $l, " Steps"),
                    Unit::Count, 1.0, 16.0, 16.0, Taper::Stepped, 0),
                ParamSpec::new(concat!("lfo", $l, "_smooth"), concat!("LFO ", $l, " Smooth"),
                    Unit::Percent, 0.0, 100.0, 50.0, Taper::Linear, 0),
                ParamSpec::choice(concat!("lfo", $l, "_curve"), concat!("LFO ", $l, " Curve"),
                    m::LFO_CURVES, 3.0),
                ParamSpec::new(concat!("lfo", $l, "_phase"), concat!("LFO ", $l, " Phase"),
                    Unit::Degrees, 0.0, 360.0, 0.0, Taper::Linear, 0),
                ParamSpec::new(concat!("lfo", $l, "_balance"), concat!("LFO ", $l, " Balance"),
                    Unit::Percent, -100.0, 100.0, 0.0, Taper::Linear, 0),
                ParamSpec::choice(concat!("lfo", $l, "_mode"), concat!("LFO ", $l, " Mode"),
                    m::LFO_MODES, 0.0),
                ParamSpec::choice(concat!("lfo", $l, "_snap"), concat!("LFO ", $l, " Snap"),
                    m::OFF_ON, 0.0),
                ParamSpec::new(concat!("lfo", $l, "_offset"), concat!("LFO ", $l, " Offset"),
                    Unit::None, 0.5, 2.0, 1.0, Taper::Logarithmic, 2),
            )*
            $(
                ParamSpec::new(concat!("env", $e, "_delay"), concat!("Envelope ", $e, " Delay"),
                    Unit::Milliseconds, 0.0, 2_000.0, 0.0, Taper::Squared, 0),
                ParamSpec::new(concat!("env", $e, "_attack"), concat!("Envelope ", $e, " Attack"),
                    Unit::Milliseconds, 0.0, 5_000.0, 10.0, Taper::Squared, 0),
                ParamSpec::new(concat!("env", $e, "_hold"), concat!("Envelope ", $e, " Hold"),
                    Unit::Milliseconds, 0.0, 5_000.0, 0.0, Taper::Squared, 0),
                ParamSpec::new(concat!("env", $e, "_decay"), concat!("Envelope ", $e, " Decay"),
                    Unit::Milliseconds, 0.0, 5_000.0, 200.0, Taper::Squared, 0),
                ParamSpec::new(concat!("env", $e, "_sustain"),
                    concat!("Envelope ", $e, " Sustain"),
                    Unit::Percent, 0.0, 100.0, 50.0, Taper::Linear, 0),
                ParamSpec::new(concat!("env", $e, "_release"),
                    concat!("Envelope ", $e, " Release"),
                    Unit::Milliseconds, 0.0, 10_000.0, 300.0, Taper::Squared, 0),
                ParamSpec::choice(concat!("env", $e, "_trigger"),
                    concat!("Envelope ", $e, " Trigger"), $triggers, 0.0),
                ParamSpec::new(concat!("env", $e, "_threshold"),
                    concat!("Envelope ", $e, " Threshold"),
                    Unit::Decibels, -80.0, 0.0, -30.0, Taper::Linear, 1),
                ParamSpec::new(concat!("env", $e, "_curve"), concat!("Envelope ", $e, " Curve"),
                    Unit::Percent, -100.0, 100.0, 0.0, Taper::Linear, 0),
                ParamSpec::new(concat!("env", $e, "_range"), concat!("Envelope ", $e, " Range"),
                    Unit::Decibels, 0.0, 48.0, 6.0, Taper::Linear, 1),
            )*
            $(
                ParamSpec::new(concat!("follower", $f, "_attack"),
                    concat!("Follower ", $f, " Attack"),
                    Unit::Milliseconds, 0.1, 500.0, 10.0, Taper::Logarithmic, 1),
                ParamSpec::new(concat!("follower", $f, "_release"),
                    concat!("Follower ", $f, " Release"),
                    Unit::Milliseconds, 5.0, 5_000.0, 150.0, Taper::Logarithmic, 0),
                ParamSpec::choice(concat!("follower", $f, "_source"),
                    concat!("Follower ", $f, " Source"), $levels, 0.0),
                ParamSpec::choice(concat!("follower", $f, "_mode"),
                    concat!("Follower ", $f, " Mode"), m::FOLLOWER_MODES, 0.0),
                ParamSpec::new(concat!("follower", $f, "_gain"), concat!("Follower ", $f, " Gain"),
                    Unit::Decibels, -24.0, 24.0, 0.0, Taper::Linear, 1),
            )*
            $(
                ParamSpec::choice(concat!("midi", $m, "_kind"), concat!("MIDI ", $m, " Source"),
                    m::MIDI_KINDS, 0.0),
                ParamSpec::new(concat!("midi", $m, "_controller"),
                    concat!("MIDI ", $m, " Controller"),
                    Unit::Count, 0.0, 127.0, 1.0, Taper::Stepped, 0),
                ParamSpec::choice(concat!("midi", $m, "_curve"), concat!("MIDI ", $m, " Curve"),
                    m::MIDI_CURVES, 0.0),
            )*
            $(
                ParamSpec::new(concat!("macro", $k), concat!("Macro ", $k),
                    Unit::Percent, 0.0, 100.0, 0.0, Taper::Linear, 0),
                ParamSpec::choice(concat!("macro", $k, "_polarity"),
                    concat!("Macro ", $k, " Polarity"), m::POLARITIES, 0.0),
            )*
            $(
                ParamSpec::choice(concat!("mod", $s, "_source"), concat!("Mod ", $s, " Source"),
                    m::SOURCES, 0.0),
                ParamSpec::choice(concat!("mod", $s, "_target"), concat!("Mod ", $s, " Target"),
                    $targets, 0.0),
                ParamSpec::new(concat!("mod", $s, "_amount"), concat!("Mod ", $s, " Amount"),
                    Unit::Percent, -100.0, 100.0, 0.0, Taper::Linear, 0),
            )*
        ]
    }};
}
pub(crate) use mod_matrix_params;

/// ⛔ **The names of the fifty slots' amounts as targets** — what a target list ends with.
pub(crate) const SLOT_AMOUNT_NAMES: [&str; SLOTS] = [
    "Mod 1 Amount",
    "Mod 2 Amount",
    "Mod 3 Amount",
    "Mod 4 Amount",
    "Mod 5 Amount",
    "Mod 6 Amount",
    "Mod 7 Amount",
    "Mod 8 Amount",
    "Mod 9 Amount",
    "Mod 10 Amount",
    "Mod 11 Amount",
    "Mod 12 Amount",
    "Mod 13 Amount",
    "Mod 14 Amount",
    "Mod 15 Amount",
    "Mod 16 Amount",
    "Mod 17 Amount",
    "Mod 18 Amount",
    "Mod 19 Amount",
    "Mod 20 Amount",
    "Mod 21 Amount",
    "Mod 22 Amount",
    "Mod 23 Amount",
    "Mod 24 Amount",
    "Mod 25 Amount",
    "Mod 26 Amount",
    "Mod 27 Amount",
    "Mod 28 Amount",
    "Mod 29 Amount",
    "Mod 30 Amount",
    "Mod 31 Amount",
    "Mod 32 Amount",
    "Mod 33 Amount",
    "Mod 34 Amount",
    "Mod 35 Amount",
    "Mod 36 Amount",
    "Mod 37 Amount",
    "Mod 38 Amount",
    "Mod 39 Amount",
    "Mod 40 Amount",
    "Mod 41 Amount",
    "Mod 42 Amount",
    "Mod 43 Amount",
    "Mod 44 Amount",
    "Mod 45 Amount",
    "Mod 46 Amount",
    "Mod 47 Amount",
    "Mod 48 Amount",
    "Mod 49 Amount",
    "Mod 50 Amount",
];

/// ⛔ **One step of an LFO**: its value, `-1 ..= 1`, or a fresh random value each time it plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Step {
    /// The value.
    pub(crate) value: f64,
    /// Whether it is drawn anew each pass.
    pub(crate) random: bool,
}

/// ⛔ **The steps an LFO starts with**: a sine in sixteen, so a slot routed before anything is
/// drawn moves the way a producer expects an LFO to.
pub(crate) fn default_steps() -> [[Step; STEPS]; LFOS] {
    let mut steps = [[Step {
        value: 0.0,
        random: false,
    }; STEPS]; LFOS];
    for lane in &mut steps {
        for (index, step) in lane.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let turn = index as f64 / STEPS as f64;
            step.value = (core::f64::consts::TAU * turn).sin();
        }
    }
    steps
}

/// An envelope generator's stage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    /// Waiting.
    #[default]
    Idle,
    /// The delay before the attack.
    Delay,
    /// Rising.
    Attack,
    /// Held at the top.
    Hold,
    /// Falling to the sustain.
    Decay,
    /// At the sustain while the gate is open.
    Sustain,
    /// Falling to nothing.
    Release,
}

/// One envelope generator.
#[derive(Clone, Copy, Debug, Default)]
struct Generator {
    /// Where it is.
    stage: Stage,
    /// How long it has been there, in seconds.
    time: f64,
    /// Its output.
    value: f64,
    /// Where the release started from.
    from: f64,
    /// Whether its gate is open.
    open: bool,
}

/// ⛔ A segment's progress `p` through a curve: linear at zero, faster to start above, slower
/// below.
fn bend(progress: f64, curve: f64) -> f64 {
    progress
        .clamp(0.0, 1.0)
        .powf((-2.0 * curve.clamp(-1.0, 1.0)).exp2())
}

impl Generator {
    /// Open the gate: start from the delay.
    fn trigger(&mut self) {
        self.open = true;
        self.stage = Stage::Delay;
        self.time = 0.0;
    }

    /// Close it: release from wherever it is.
    fn release(&mut self) {
        self.open = false;
        if self.stage != Stage::Idle {
            self.from = self.value;
            self.stage = Stage::Release;
            self.time = 0.0;
        }
    }

    /// Advance `dt` seconds.
    fn advance(&mut self, dt: f64, times: [f64; 5], sustain: f64, curve: f64) {
        let [delay, attack, hold, decay, release] = times;
        self.time += dt;
        loop {
            let length = match self.stage {
                Stage::Idle | Stage::Sustain => break,
                Stage::Delay => delay,
                Stage::Attack => attack,
                Stage::Hold => hold,
                Stage::Decay => decay,
                Stage::Release => release,
            };
            if self.time < length {
                break;
            }
            self.time -= length;
            self.stage = match self.stage {
                Stage::Delay => Stage::Attack,
                Stage::Attack => Stage::Hold,
                Stage::Hold => Stage::Decay,
                Stage::Decay => Stage::Sustain,
                _ => Stage::Idle,
            };
        }
        let progress = |length: f64| {
            if length > 0.0 {
                self.time / length
            } else {
                1.0
            }
        };
        self.value = match self.stage {
            Stage::Idle => 0.0,
            Stage::Delay => self.value,
            Stage::Attack => bend(progress(attack), curve),
            Stage::Hold => 1.0,
            Stage::Decay => 1.0 - (1.0 - sustain) * bend(progress(decay), curve),
            Stage::Sustain => sustain,
            Stage::Release => self.from * (1.0 - bend(progress(release), curve)),
        };
    }
}

/// The MIDI the device has heard.
#[derive(Clone, Copy, Debug)]
struct Midi {
    /// The last note-on's velocity, `0 ..= 1`.
    velocity: f64,
    /// The pitch wheel, `-1 ..= 1`.
    bend: f64,
    /// The mod wheel.
    wheel: f64,
    /// Channel pressure.
    pressure: f64,
    /// Every controller, `0 ..= 1`.
    controllers: [f64; 128],
    /// How many notes are held.
    held: u32,
}

impl Default for Midi {
    fn default() -> Self {
        Self {
            velocity: 0.0,
            bend: 0.0,
            wheel: 0.0,
            pressure: 0.0,
            controllers: [0.0; 128],
            held: 0,
        }
    }
}

/// ⛔ A MIDI source's response, `curve` of [`MIDI_CURVES`], on `|x|`.
fn respond(x: f64, curve: usize) -> f64 {
    let magnitude = x.abs().clamp(0.0, 1.0);
    let shaped = match curve {
        1 => ((4.0 * magnitude).exp2() - 1.0) / 15.0,
        2 => 15.0f64.mul_add(magnitude, 1.0).log2() / 4.0,
        3 => magnitude * magnitude,
        4 => magnitude.sqrt(),
        5 => 0.5 - 0.5 * (core::f64::consts::PI * magnitude).cos(),
        _ => magnitude,
    };
    shaped.copysign(x)
}

/// ⛔ A step's glide `t` through its curve, [`LFO_CURVES`].
fn glide(t: f64, curve: usize) -> f64 {
    let t = t.clamp(0.0, 1.0);
    match curve {
        1 => t * t,
        2 => t.sqrt(),
        3 => 0.5 - 0.5 * (core::f64::consts::PI * t).cos(),
        _ => t,
    }
}

/// ⛔⛔ **Every source, its state, and the matrix.**
#[derive(Clone, Debug)]
pub(crate) struct Modulation {
    /// The rate.
    rate: f64,
    /// The domain its random steps are drawn under (`"<device>/lfo"`).
    domain: [&'static str; LFOS],
    /// ⛔ The drawn steps (the device's own data, `load_state`).
    pub(crate) steps: [[Step; STEPS]; LFOS],
    /// Each LFO's phase, in turns.
    phase: [f64; LFOS],
    /// The step each LFO last played, for its random draws.
    playing: [usize; LFOS],
    /// Each random step's value now.
    random: [[f64; STEPS]; LFOS],
    /// Each LFO's stream.
    streams: [crate::rng::Stream; LFOS],
    /// The seed the streams were drawn under.
    seed: Option<u64>,
    /// The envelope generators.
    generators: [Generator; ENVELOPES],
    /// The followers' envelopes, slow and fast.
    follow: [(f64, f64); FOLLOWERS],
    /// The MIDI heard.
    midi: Midi,
    /// A note started since the last tick, and whether none was held before it.
    struck: (bool, bool),
    /// ⛔ The levels the last tick heard, by the trigger and source choices' order.
    pub(crate) levels: [f64; LEVELS],
    /// ⛔ Every source's value now, by [`SOURCES`]' index.
    pub(crate) values: [f64; SOURCE_COUNT],
    /// Each slot's amount after the slots aimed at it.
    amounts: [f64; SLOTS],
    /// The travel added to each control this tick.
    added: Vec<f64>,
    /// The controls a slot touched this tick.
    touched: [usize; SLOTS],
    /// How many.
    touched_count: usize,
}

impl Modulation {
    /// ⛔ A matrix whose random steps draw under `domain` (one fixed string per LFO, so nothing
    /// is allocated when a seed arrives).
    pub(crate) fn new(domain: [&'static str; LFOS]) -> Self {
        Self {
            rate: 48_000.0,
            domain,
            steps: default_steps(),
            phase: [0.0; LFOS],
            playing: [usize::MAX; LFOS],
            random: [[0.0; STEPS]; LFOS],
            streams: core::array::from_fn(|index| crate::rng::stream(0, domain[index])),
            seed: None,
            generators: [Generator::default(); ENVELOPES],
            follow: [(0.0, 0.0); FOLLOWERS],
            midi: Midi::default(),
            struck: (false, false),
            levels: [0.0; LEVELS],
            values: [0.0; SOURCE_COUNT],
            amounts: [0.0; SLOTS],
            added: Vec::new(),
            touched: [0; SLOTS],
            touched_count: 0,
        }
    }

    /// ⛔ Sized for `rate` and a device of `controls` controls. Off the audio thread.
    pub(crate) fn prepare(&mut self, rate: f64, controls: usize) {
        self.rate = rate;
        self.added = vec![0.0; controls];
        self.reset();
    }

    /// ⛔ Every source back to its start; the MIDI wheels kept (a reset empties buffers, and the
    /// wheel under the producer's thumb has not moved).
    pub(crate) fn reset(&mut self) {
        self.phase = [0.0; LFOS];
        self.playing = [usize::MAX; LFOS];
        self.random = [[0.0; STEPS]; LFOS];
        let seed = self.seed.unwrap_or(0);
        let domain = self.domain;
        self.streams = core::array::from_fn(|index| crate::rng::stream(seed, domain[index]));
        self.generators = [Generator::default(); ENVELOPES];
        self.follow = [(0.0, 0.0); FOLLOWERS];
        self.midi.held = 0;
        self.struck = (false, false);
        self.levels = [0.0; LEVELS];
        self.values = [0.0; SOURCE_COUNT];
    }

    /// ⛔ **One note message taken in.** The audio thread.
    pub(crate) fn hear(&mut self, message: NoteMessage) {
        match message {
            NoteMessage::On { velocity, .. } => {
                self.struck = (true, self.struck.1 || self.midi.held == 0);
                self.midi.held = self.midi.held.saturating_add(1);
                self.midi.velocity = f64::from(velocity).clamp(0.0, 1.0);
            }
            NoteMessage::Off { .. } => self.midi.held = self.midi.held.saturating_sub(1),
            NoteMessage::AllOff => self.midi.held = 0,
            NoteMessage::Channel(expression) => match expression {
                Expression::Bend { position, .. } if position.is_finite() => {
                    self.midi.bend = f64::from(position).clamp(-1.0, 1.0);
                }
                Expression::Modulation { amount } if amount.is_finite() => {
                    self.midi.wheel = f64::from(amount).clamp(0.0, 1.0);
                }
                Expression::Pressure { amount } if amount.is_finite() => {
                    self.midi.pressure = f64::from(amount).clamp(0.0, 1.0);
                }
                Expression::Controller { controller, value } => {
                    if let Some(slot) = self.midi.controllers.get_mut(usize::from(controller)) {
                        *slot = f64::from(value.min(127)) / 127.0;
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    /// ⛔ **Whether any slot is routed**: a source and an amount. When none is, the device's
    /// controls are its own and nothing here runs.
    pub(crate) fn active(params: &Params, layout: &Layout) -> bool {
        (0..SLOTS).any(|index| {
            params.index_at(layout.slot(index, S_SOURCE)) != 0
                && params.get(layout.slot(index, S_AMOUNT)).abs() > 1e-9
        })
    }

    /// ⛔⛔ **One tick of every source**: `frames` long, starting `offset` frames into the block
    /// `context` describes. The audio thread: nothing allocated.
    pub(crate) fn advance(
        &mut self,
        params: &Params,
        layout: &Layout,
        context: &Context<'_>,
        offset: usize,
        frames: usize,
    ) {
        if self.seed != Some(context.seed) {
            self.seed = Some(context.seed);
            let domain = self.domain;
            self.streams =
                core::array::from_fn(|index| crate::rng::stream(context.seed, domain[index]));
        }
        #[allow(clippy::cast_precision_loss)]
        let dt = frames as f64 / self.rate;
        let (struck, legato_start) = self.struck;
        self.struck = (false, false);
        // ── The LFOs ─────────────────────────────────────────────────────────────────────────
        for index in 0..LFOS {
            let at = |field| layout.lfo(index, field);
            let offset_mul = params.get(at(L_OFFSET)).clamp(0.5, 2.0);
            let sync = params.index_at(at(L_SYNC)).min(LFO_SYNC_BEATS.len() - 1);
            let mode = params.index_at(at(L_MODE));
            if (mode == 1 && struck) || (mode == 2 && legato_start) {
                self.phase[index] = 0.0;
            }
            let start_phase = params.get(at(L_PHASE)) / 360.0;
            let turn = if sync == 0 {
                self.phase[index] =
                    (self.phase[index] + params.get(at(L_RATE)) * offset_mul * dt).fract();
                self.phase[index]
            } else {
                let cycle = LFO_SYNC_BEATS[sync] / offset_mul;
                if context.rolling && mode == 0 {
                    // ⚠ Locked to the transport: where the bar is decides where the cycle is.
                    let ppq = f64::from(context.ppq.max(1));
                    #[allow(clippy::cast_precision_loss)]
                    let beats = context.playhead_ticks as f64 / ppq
                        + offset as f64 / self.rate * context.tempo_bpm / 60.0;
                    self.phase[index] = (beats / cycle).fract();
                } else {
                    let hz = context.tempo_bpm / 60.0 / cycle;
                    self.phase[index] = (self.phase[index] + hz * dt).fract();
                }
                self.phase[index]
            };
            let value = self.step_value(index, (turn + start_phase).fract(), params, layout);
            self.values[FIRST_LFO + index] = value;
        }
        // ── The envelope generators ──────────────────────────────────────────────────────────
        for index in 0..ENVELOPES {
            let at = |field| layout.envelope(index, field);
            let trigger = params.index_at(at(E_TRIGGER));
            let generator = &mut self.generators[index];
            if trigger >= layout.midi_trigger {
                if struck {
                    generator.trigger();
                } else if generator.open && self.midi.held == 0 {
                    generator.release();
                }
            } else {
                let level_db = crate::level::to_db(self.levels[trigger.min(LEVELS - 1)]);
                let threshold = params.get(at(E_THRESHOLD));
                if !generator.open && level_db > threshold {
                    generator.trigger();
                } else if generator.open && level_db < threshold - params.get(at(E_RANGE)) {
                    generator.release();
                }
            }
            let seconds = |field| params.get(at(field)) / 1_000.0;
            generator.advance(
                dt,
                [
                    seconds(E_DELAY),
                    seconds(E_ATTACK),
                    seconds(E_HOLD),
                    seconds(E_DECAY),
                    seconds(E_RELEASE),
                ],
                params.get(at(E_SUSTAIN)) / 100.0,
                params.get(at(E_CURVE)) / 100.0,
            );
            self.values[FIRST_ENVELOPE + index] = generator.value;
        }
        // ── The followers ────────────────────────────────────────────────────────────────────
        for index in 0..FOLLOWERS {
            let at = |field| layout.follower(index, field);
            let level = self.levels[params.index_at(at(F_SOURCE)).min(LEVELS - 1)];
            let attack = params.get(at(F_ATTACK)).max(0.01) / 1_000.0;
            let release = params.get(at(F_RELEASE)).max(0.1) / 1_000.0;
            let follow = |value: f64, attack: f64, release: f64| {
                let time = if level > value { attack } else { release };
                let pole = (-dt / time).exp();
                pole.mul_add(value - level, level)
            };
            let (slow, fast) = self.follow[index];
            let slow = follow(slow, attack, release);
            let fast = follow(fast, attack * 0.1, release * 0.1);
            self.follow[index] = (slow, fast);
            let gain = params.get(at(F_GAIN));
            let value = if params.index_at(at(F_MODE)) == 1 {
                ((crate::level::to_db(fast) - crate::level::to_db(slow)) / 12.0).clamp(0.0, 1.0)
            } else {
                ((crate::level::to_db(slow) + gain + 60.0) / 60.0).clamp(0.0, 1.0)
            };
            self.values[FIRST_FOLLOWER + index] = value;
        }
        // ── MIDI ─────────────────────────────────────────────────────────────────────────────
        for index in 0..MIDIS {
            let at = |field| layout.midi(index, field);
            let raw = match params.index_at(at(M_KIND)) {
                1 => self.midi.bend,
                2 => self.midi.wheel,
                3 => self.midi.pressure,
                4 => self.midi.controllers[params.index_at(at(M_CONTROLLER)).min(127)],
                _ => self.midi.velocity,
            };
            self.values[FIRST_MIDI + index] = respond(raw, params.index_at(at(M_CURVE)));
        }
        // ── The macros ───────────────────────────────────────────────────────────────────────
        for index in 0..MACROS {
            let value = params.get(layout.macro_control(index, K_VALUE)) / 100.0;
            self.values[FIRST_MACRO + index] = if params.on(layout.macro_control(index, K_POLARITY))
            {
                value.mul_add(2.0, -1.0)
            } else {
                value
            };
        }
    }

    /// ⛔ LFO `index`'s value at `turn` of its cycle, `-1 ..= 1`.
    fn step_value(&mut self, index: usize, turn: f64, params: &Params, layout: &Layout) -> f64 {
        let at = |field| layout.lfo(index, field);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count = (params.get(at(L_STEPS)).round() as usize).clamp(1, STEPS);
        #[allow(clippy::cast_precision_loss)]
        let position = turn * count as f64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let step = (position.floor() as usize).min(count - 1);
        let fraction = position - position.floor();
        if step != self.playing[index] {
            self.playing[index] = step;
            if self.steps[index][step].random {
                self.random[index][step] = self.streams[index].bipolar();
            }
        }
        let read = |this: &Self, step: usize| {
            let spec = this.steps[index][step];
            if spec.random {
                this.random[index][step]
            } else {
                spec.value.clamp(-1.0, 1.0)
            }
        };
        let here = read(self, step);
        let smooth = params.get(at(L_SMOOTH)) / 100.0;
        let mut value = if smooth > 0.0 && fraction > 1.0 - smooth {
            let next = read(self, (step + 1) % count);
            let t = (fraction - (1.0 - smooth)) / smooth;
            (next - here).mul_add(glide(t, params.index_at(at(L_CURVE))), here)
        } else {
            here
        };
        if params.on(at(L_SNAP)) {
            value = (value * 24.0).round() / 24.0;
        }
        let balance = params.get(at(L_BALANCE)) / 100.0;
        value.mul_add(1.0 - balance.abs(), balance)
    }

    /// ⛔⛔ **The matrix onto `effective`**: every control at its own value, then each routed
    /// slot's amount times its source added in the target's travel and held to its range. The
    /// audio thread: nothing allocated.
    pub(crate) fn apply(
        &mut self,
        params: &Params,
        layout: &Layout,
        specs: &[ParamSpec],
        effective: &mut [f64],
    ) {
        for (index, value) in effective.iter_mut().enumerate() {
            *value = params.get(index);
        }
        // ── First, slots moving slots' amounts — one level ───────────────────────────────────
        for index in 0..SLOTS {
            self.amounts[index] = params.get(layout.slot(index, S_AMOUNT)) / 100.0;
        }
        for index in 0..SLOTS {
            let source = params.index_at(layout.slot(index, S_SOURCE));
            if source == 0 || source >= SOURCE_COUNT {
                continue;
            }
            if let Target::SlotAmount(other) =
                layout.target(params.index_at(layout.slot(index, S_TARGET)))
            {
                let moved = params.get(layout.slot(index, S_AMOUNT)) / 100.0 * self.values[source];
                if let Some(amount) = self.amounts.get_mut(other) {
                    *amount = (*amount + moved).clamp(-1.0, 1.0);
                }
            }
        }
        // ── Then every slot onto its control ─────────────────────────────────────────────────
        self.touched_count = 0;
        for index in 0..SLOTS {
            let source = params.index_at(layout.slot(index, S_SOURCE));
            if source == 0 || source >= SOURCE_COUNT {
                continue;
            }
            let Target::Control(control) =
                layout.target(params.index_at(layout.slot(index, S_TARGET)))
            else {
                continue;
            };
            let Some(added) = self.added.get_mut(control) else {
                continue;
            };
            if *added == 0.0 && !self.touched[..self.touched_count].contains(&control) {
                self.touched[self.touched_count] = control;
                self.touched_count += 1;
            }
            *added += self.amounts[index] * self.values[source];
        }
        for &control in &self.touched[..self.touched_count] {
            let (Some(spec), Some(added)) = (specs.get(control), self.added.get_mut(control))
            else {
                continue;
            };
            let travel = spec.to_travel(params.get(control)) + *added;
            if let Some(slot) = effective.get_mut(control) {
                *slot = spec.from_travel(travel.clamp(0.0, 1.0));
            }
            *added = 0.0;
        }
    }
}
