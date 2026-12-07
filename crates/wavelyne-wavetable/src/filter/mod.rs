//! ⛔⛔ **The filter seam: [`FilterModel`]** — TASK-668's two units and their 111 types.
//!
//! A voice has two filter units. Each unit runs one **type** at a time ([`TYPE_NAMES`], the
//! `filter1_type` selector), and may **morph** into a second (`filter1_morph_type`, by
//! `filter1_morph`); a type is a **model** (a [`FilterModel`], one per file of this module) and a
//! **mode** of it. Every model is zero-delay-feedback: trapezoidal integrators solved per sample,
//! each at the cutoff the voice gives it (key-tracked, modulated, a cutoff a channel through the
//! stereo offset), driven ([`math::Drive`]: pushed, soft-clipped unless clean), mixed against
//! the dry, and drawn by [`FilterModel::response_db`] — the same structure's transfer function.
//!
//! ## The families ([`CATALOGUE`])
//!
//! | model | file | types |
//! |---|---|---|
//! | 0 | [`svf`] | the seeded 12 dB low, high, band, notch |
//! | 1 | [`cascade`] | low and high at 6–48 dB, band, notch, peaks, a band reject |
//! | 2 | [`circuit`] (ladder) | a transistor ladder's four poles and its pole mixes, driven, round, buzzing |
//! | 3 | [`circuit`] (diode) | a diode cascade at 24 and 18 dB, and squelching |
//! | 4 | [`circuit`] (Sallen-Key) | an aggressive two-pole, low, high, band, and howling |
//! | 5 | [`dual`] | twelve pairs of responses, four morphing multimodes, a one-knob sweep |
//! | 6 | [`comb`] | combs, flangers, a comb bank, saturated combs, a resonant comb |
//! | 7 | [`allpass`] | phasers, the all-pass spread (a chirp), the smear |
//! | 8 | [`bank`] | three vowel filters, spread peaks, harmonic and inharmonic banks |
//! | 9 | [`eq`] | shelves at 6 and 12 dB, a bell, a bass lift |
//! | 10 | [`lofi`] | sample-and-hold (and smoothed), ring modulation by a sine and a square |
//! | 11 | [`circuit`] (hot) | the state-variable filter saturating in its loop, through five curves |
//! | 12 | [`warped`] | low passes whose cutoff or resonance moves with the level |
//! | 13 | [`room`] | a tiny room, a pitched room, a diffuser |
//! | 14 | [`polezero`] | a pole pair and a zero pair placed by the knobs |
//! | 15 | [`Wire`] here; the device's frequency shifter | shifting up, down, both ways |
//!
//! ## ⛔ Adding a model or a type
//!
//! 1. A model in its own file here, implementing [`FilterModel`]: state sized for
//!    [`crate::SLOTS`] voices in `prepare`, `process` one voice's segment in place. ⚠ If it needs
//!    `wavelyne_dsp`'s shared DSP, write it in `wavelyne_dsp::devices::wavetable::filters` and
//!    hold its index here with a [`Wire`] (as [`MODEL_SHIFT`] is); the device installs it with
//!    `Engine::set_filter_model`.
//! 2. Its constructor at the end of [`MODELS`].
//! 3. Its types at the end of [`CATALOGUE`] — ⛔ never between: a project stores the selector's
//!    index. Every name is ours, plain English, clean-room checked.
//!
//! The engine builds one instance of every model for each of [`SETS`] sets (each unit's own and
//! its morph's), so changing a type on the audio thread allocates nothing.

pub mod allpass;
pub mod bank;
pub mod cascade;
pub mod circuit;
pub mod comb;
pub mod dual;
pub mod eq;
pub mod lofi;
pub mod math;
pub mod network;
pub mod polezero;
pub mod room;
pub mod svf;
pub mod warped;

#[cfg(test)]
mod tests;

/// ⛔ **What a filter is told for one segment of one voice.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilterSettings {
    /// The mode within the model ([`Type::mode`]).
    pub mode: usize,
    /// The cutoff, in hertz, already key-tracked and modulated.
    pub cutoff: f64,
    /// The resonance, `0 ..= 1`.
    pub resonance: f64,
    /// The drive, `0 ..= 1`.
    pub drive: f64,
    /// Dry against filtered, `0 ..= 1`.
    pub mix: f64,
    /// The sample rate.
    pub rate: f64,
    /// ⛔ The type-dependent control, `−1 ..= 1` (what it does: [`Type::shape`]).
    pub shape: f64,
    /// ⛔ The stereo offset, in semitones: the left channel's cutoff half of it below, the
    /// right's half above.
    pub stereo: f64,
    /// ⛔ Clean drive: the input pushed but never clipped (a linear model is then unchanged by
    /// drive; a saturating one is pushed into its own saturation).
    pub clean: bool,
}

impl Default for FilterSettings {
    fn default() -> Self {
        Self {
            mode: 0,
            cutoff: 1_000.0,
            resonance: 0.0,
            drive: 0.0,
            mix: 1.0,
            rate: 48_000.0,
            shape: 0.0,
            stereo: 0.0,
            clean: false,
        }
    }
}

impl FilterSettings {
    /// ⛔ **The cutoff channel `channel` runs at**: the stereo offset split either side.
    #[must_use]
    pub fn cutoff_of(&self, channel: usize) -> f64 {
        if self.stereo == 0.0 || !self.stereo.is_finite() {
            return self.cutoff;
        }
        let half = self.stereo / 24.0;
        let octaves = if channel == 0 { -half } else { half };
        self.cutoff * octaves.exp2()
    }
}

/// ⛔⛔ **One filter model, for every voice of one unit.**
pub trait FilterModel: Send {
    /// ⛔ Size its state for `voices` voices at `rate`. Off the audio thread; may allocate.
    fn prepare(&mut self, rate: f64, voices: usize);
    /// Empty every voice's state.
    fn reset(&mut self);
    /// Empty one voice's state — called when a voice starts.
    fn reset_voice(&mut self, voice: usize);
    /// ⛔ **One voice's segment, in place.** The audio thread: no allocation, no panic.
    fn process(
        &mut self,
        voice: usize,
        settings: &FilterSettings,
        left: &mut [f64],
        right: &mut [f64],
    );
    /// ⛔ The magnitude response at `freq` hertz, in decibels — what the face draws and the
    /// tests measure against.
    fn response_db(&self, settings: &FilterSettings, freq: f64) -> f64;
    /// ⛔ For delivering a model's own data off the audio thread (a drawn response): the device
    /// downcasts to its own type. `self`.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;
}

/// ⛔ **What the Shape control does for a type** — the face labels the knob by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeRole {
    /// Nothing.
    None,
    /// How hard the resonance saturates.
    Saturation,
    /// How far apart its responses, peaks or stages sit.
    Spread,
    /// Where between its responses it sits.
    Morph,
    /// Its gain.
    Gain,
    /// Where its loop's damping filters sit.
    Damping,
    /// Which vowel (a → e → i → o → u).
    Vowel,
    /// How many stages.
    Stages,
    /// How many bits (above zero).
    Bits,
    /// Its carrier's shape.
    Carrier,
    /// How far the level moves it.
    Warp,
    /// How its harmonics fall.
    Tilt,
    /// Where its zeros sit.
    Zero,
    /// The balance between its two sidebands.
    Balance,
}

/// ⛔ **How a type answers its response** — what the tests hold it to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Linear at small levels: a quiet sine measures as [`FilterModel::response_db`] says.
    Exact,
    /// [`Kind::Exact`] below full resonance, and at full resonance it sustains on its cutoff.
    Rings,
    /// Not linear at any level (a hold, a ring, a crush, a level-warped cutoff, a shifter): its
    /// response is a nominal line, and its own test says what it does.
    Nominal,
}

/// ⛔ One selectable type: which model, which of its modes, and how it answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Type {
    /// An index into [`MODELS`].
    pub model: usize,
    /// The model's own mode.
    pub mode: usize,
    /// What the Shape control does.
    pub shape: ShapeRole,
    /// How it answers its response.
    pub kind: Kind,
}

/// One row of the catalogue.
const fn t(model: usize, mode: usize, shape: ShapeRole, kind: Kind) -> Type {
    Type {
        model,
        mode,
        shape,
        kind,
    }
}

use Kind::{Exact, Nominal, Rings};
use ShapeRole as S;

/// The model that holds the frequency shifter's place (installed by the device).
pub const MODEL_SHIFT: usize = 15;

/// ⛔⛔ **Every type, in the selector's order: its name and what it is.** ⚠ Append, never
/// insert: a project stores the selector's index.
pub const CATALOGUE: [(&str, Type); 111] = [
    // The seeded state-variable filter (model 0).
    ("Low Pass 12", t(0, 0, S::Saturation, Exact)),
    ("High Pass 12", t(0, 1, S::Saturation, Exact)),
    ("Band Pass 12", t(0, 2, S::Saturation, Exact)),
    ("Notch 12", t(0, 3, S::Saturation, Exact)),
    // The slopes (model 1).
    ("Low Pass 6", t(1, 0, S::None, Exact)),
    ("Low Pass 18", t(1, 1, S::Saturation, Exact)),
    ("Low Pass 24", t(1, 2, S::Saturation, Exact)),
    ("Low Pass 36", t(1, 3, S::Saturation, Exact)),
    ("Low Pass 48", t(1, 4, S::Saturation, Exact)),
    ("High Pass 6", t(1, 5, S::None, Exact)),
    ("High Pass 18", t(1, 6, S::Saturation, Exact)),
    ("High Pass 24", t(1, 7, S::Saturation, Exact)),
    ("High Pass 36", t(1, 8, S::Saturation, Exact)),
    ("High Pass 48", t(1, 9, S::Saturation, Exact)),
    ("Band Pass 24", t(1, 10, S::Saturation, Exact)),
    ("Notch 24", t(1, 11, S::Saturation, Exact)),
    ("Peak 12", t(1, 12, S::Saturation, Exact)),
    ("Peak 24", t(1, 13, S::Saturation, Exact)),
    ("Band Reject", t(1, 14, S::Spread, Exact)),
    // The transistor ladder (model 2).
    ("Ladder Low 6", t(2, 0, S::Saturation, Rings)),
    ("Ladder Low 12", t(2, 1, S::Saturation, Rings)),
    ("Ladder Low 18", t(2, 2, S::Saturation, Rings)),
    ("Ladder Low 24", t(2, 3, S::Saturation, Rings)),
    ("Ladder High 12", t(2, 4, S::Saturation, Rings)),
    ("Ladder High 24", t(2, 5, S::Saturation, Rings)),
    ("Ladder Band 12", t(2, 6, S::Saturation, Rings)),
    ("Ladder Band 24", t(2, 7, S::Saturation, Rings)),
    ("Ladder Notch", t(2, 8, S::Saturation, Exact)),
    ("Ladder Phase", t(2, 9, S::Saturation, Rings)),
    ("Ladder Driven 24", t(2, 10, S::Saturation, Rings)),
    ("Ladder Round 24", t(2, 11, S::Saturation, Rings)),
    ("Ladder Buzz 24", t(2, 12, S::Saturation, Rings)),
    // The diode cascade (model 3).
    ("Diode Low 24", t(3, 0, S::Saturation, Rings)),
    ("Diode Low 18", t(3, 1, S::Saturation, Rings)),
    ("Diode Squelch 24", t(3, 2, S::Saturation, Exact)),
    // The Sallen-Key pair (model 4).
    ("Sallen-Key Low 12", t(4, 0, S::Saturation, Rings)),
    ("Sallen-Key High 12", t(4, 1, S::Saturation, Rings)),
    ("Sallen-Key Band 12", t(4, 2, S::Saturation, Rings)),
    ("Howl Low 12", t(4, 3, S::Saturation, Rings)),
    ("Howl Band 12", t(4, 4, S::Saturation, Rings)),
    // Pairs, morphs and the sweep (model 5).
    ("Dual Low Band", t(5, 0, S::Spread, Exact)),
    ("Dual Low High", t(5, 1, S::Spread, Exact)),
    ("Dual Low Notch", t(5, 2, S::Spread, Exact)),
    ("Dual Low Peak", t(5, 3, S::Spread, Exact)),
    ("Dual Band Band", t(5, 4, S::Spread, Exact)),
    ("Dual Band High", t(5, 5, S::Spread, Exact)),
    ("Dual Band Notch", t(5, 6, S::Spread, Exact)),
    ("Dual High Notch", t(5, 7, S::Spread, Exact)),
    ("Dual High Peak", t(5, 8, S::Spread, Exact)),
    ("Dual Notch Notch", t(5, 9, S::Spread, Exact)),
    ("Dual Peak Peak", t(5, 10, S::Spread, Exact)),
    ("Dual Peak Notch", t(5, 11, S::Spread, Exact)),
    ("Morph Low Band High", t(5, 12, S::Morph, Exact)),
    ("Morph Low Peak High", t(5, 13, S::Morph, Exact)),
    ("Morph Low Notch High", t(5, 14, S::Morph, Exact)),
    ("Morph Notch Bell", t(5, 15, S::Morph, Exact)),
    ("Sweep Low to High", t(5, 16, S::None, Exact)),
    // Combs and flangers (model 6).
    ("Comb Plus", t(6, 0, S::None, Exact)),
    ("Comb Minus", t(6, 1, S::None, Exact)),
    ("Comb Low Damp", t(6, 2, S::Damping, Exact)),
    ("Comb High Damp", t(6, 3, S::Damping, Exact)),
    ("Comb Band Damp", t(6, 4, S::Damping, Exact)),
    ("Flanger Low", t(6, 5, S::Damping, Exact)),
    ("Flanger High", t(6, 6, S::Damping, Exact)),
    ("Flanger Band", t(6, 7, S::Damping, Exact)),
    ("Comb Bank", t(6, 8, S::Spread, Exact)),
    ("Comb Soft", t(6, 9, S::Saturation, Exact)),
    ("Comb Hard", t(6, 10, S::Saturation, Exact)),
    ("Comb Fold", t(6, 11, S::Saturation, Exact)),
    ("Comb Crush", t(6, 12, S::Bits, Nominal)),
    ("Comb Resonant", t(6, 13, S::Damping, Rings)),
    // The all-pass family (model 7).
    ("Phaser Low", t(7, 0, S::Spread, Exact)),
    ("Phaser High", t(7, 1, S::Spread, Exact)),
    ("Phaser Band", t(7, 2, S::Spread, Exact)),
    ("All-Pass Spread", t(7, 3, S::Stages, Exact)),
    ("All-Pass Smear", t(7, 4, S::Spread, Exact)),
    // The banks (model 8).
    ("Vowel Deep", t(8, 0, S::Vowel, Exact)),
    ("Vowel Bright", t(8, 1, S::Vowel, Exact)),
    ("Vowel Small", t(8, 2, S::Vowel, Exact)),
    ("Peaks Spread", t(8, 3, S::Spread, Exact)),
    ("Harmonic Bank", t(8, 4, S::Tilt, Exact)),
    ("Inharmonic Bank", t(8, 5, S::Spread, Exact)),
    // The tone shapers (model 9).
    ("Low Shelf 6", t(9, 0, S::Gain, Exact)),
    ("Low Shelf 12", t(9, 1, S::Gain, Exact)),
    ("Bell", t(9, 2, S::Gain, Exact)),
    ("High Shelf 6", t(9, 3, S::Gain, Exact)),
    ("High Shelf 12", t(9, 4, S::Gain, Exact)),
    ("Bass Lift", t(9, 5, S::Gain, Exact)),
    // Lo-fi and ring (model 10).
    ("Sample and Hold", t(10, 0, S::Bits, Nominal)),
    ("Sample and Hold Smooth", t(10, 1, S::Bits, Nominal)),
    ("Ring Sine", t(10, 2, S::Carrier, Nominal)),
    ("Ring Square", t(10, 3, S::Carrier, Nominal)),
    // The saturating state-variable filter (model 11).
    ("Hot Low", t(11, 0, S::Saturation, Rings)),
    ("Hot Band", t(11, 1, S::Saturation, Rings)),
    ("Hot High", t(11, 2, S::Saturation, Rings)),
    ("Hot Notch", t(11, 3, S::Saturation, Exact)),
    ("Hot All-Pass", t(11, 4, S::Saturation, Rings)),
    ("Low Clip", t(11, 5, S::Saturation, Rings)),
    ("Low Fold", t(11, 6, S::Saturation, Rings)),
    ("Low Lopsided", t(11, 7, S::Saturation, Rings)),
    ("Low Crush", t(11, 8, S::Bits, Nominal)),
    // Level-warped (model 12).
    ("Warp Cutoff Low", t(12, 0, S::Warp, Nominal)),
    ("Warp Resonance Low", t(12, 1, S::Warp, Nominal)),
    // Small spaces (model 13).
    // ⛔ TASK-LEGAL5: the cutoff is its damping now, and no control moves its lines.
    ("Tiny Room", t(13, 0, S::None, Exact)),
    ("Pitched Room", t(13, 1, S::Damping, Exact)),
    ("Diffuser", t(13, 2, S::Stages, Exact)),
    // Poles and zeros (model 14).
    ("Poles and Zeros", t(14, 0, S::Zero, Exact)),
    // The frequency shifter (model 15: the device's, `crate::freqshift` there).
    ("Shift Up", t(MODEL_SHIFT, 0, S::None, Nominal)),
    ("Shift Down", t(MODEL_SHIFT, 1, S::None, Nominal)),
    ("Shift Both", t(MODEL_SHIFT, 2, S::Balance, Nominal)),
    // Appended: the low-pass gate (model 5).
    ("Low Pass Gate", t(5, 17, S::None, Exact)),
];

/// How many types.
pub const COUNT: usize = CATALOGUE.len();

/// The names alone, at compile time.
const NAMES: [&str; COUNT] = {
    let mut out = [""; COUNT];
    let mut at = 0;
    while at < COUNT {
        out[at] = CATALOGUE[at].0;
        at += 1;
    }
    out
};

/// The types alone, at compile time.
const KINDS: [Type; COUNT] = {
    let mut out = [CATALOGUE[0].1; COUNT];
    let mut at = 0;
    while at < COUNT {
        out[at] = CATALOGUE[at].1;
        at += 1;
    }
    out
};

/// ⛔ The types' names, in the selector's order ([`CATALOGUE`]).
pub const TYPE_NAMES: &[&str] = &NAMES;

/// ⛔ What each of [`TYPE_NAMES`] is.
pub const TYPES: &[Type] = &KINDS;

/// ⛔ **How many instances of every model the engine keeps**: unit 1's, unit 2's, and each
/// unit's morph's (`unit + 2`).
pub const SETS: usize = 4;

/// ⛔ **Holds a model's place until the device installs it** (the frequency shifter): the
/// input passes untouched (a non-finite sample as silence, as every model takes it).
#[derive(Clone, Copy, Debug, Default)]
pub struct Wire;

impl FilterModel for Wire {
    fn prepare(&mut self, _rate: f64, _voices: usize) {}

    fn reset(&mut self) {}

    fn reset_voice(&mut self, _voice: usize) {}

    fn process(
        &mut self,
        _voice: usize,
        _settings: &FilterSettings,
        left: &mut [f64],
        right: &mut [f64],
    ) {
        for sample in left.iter_mut().chain(right.iter_mut()) {
            *sample = math::finite(*sample);
        }
    }

    fn response_db(&self, _settings: &FilterSettings, _freq: f64) -> f64 {
        0.0
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// ⛔ Every model's constructor, in model-index order. ⚠ Append, never insert.
pub const MODELS: &[fn() -> Box<dyn FilterModel>] = &[
    || Box::new(svf::Svf::default()),
    || Box::new(cascade::Cascade::default()),
    || Box::new(circuit::Circuit::ladder()),
    || Box::new(circuit::Circuit::diode()),
    || Box::new(circuit::Circuit::sallen_key()),
    || Box::new(dual::Dual::default()),
    || Box::new(comb::Comb::default()),
    || Box::new(allpass::AllPass::default()),
    || Box::new(bank::Bank::default()),
    || Box::new(eq::Eq::default()),
    || Box::new(lofi::Lofi::default()),
    || Box::new(circuit::Circuit::hot()),
    || Box::new(warped::Warped::default()),
    || Box::new(room::Room::default()),
    || Box::new(polezero::PoleZero::default()),
    || Box::new(Wire),
];

/// The type at a selector's index; past the end is the first.
#[must_use]
pub fn type_at(index: usize) -> Type {
    TYPES.get(index).copied().unwrap_or(TYPES[0])
}
