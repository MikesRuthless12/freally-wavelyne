//! ⛔⛔ **The oscillator seam: [`OscKind`]** — the five kinds a main oscillator can be.
//!
//! Each of the three main oscillators holds one instance of **every** kind (built at
//! construction), so switching an oscillator's kind on the audio thread allocates nothing; the
//! engine starts the newly chosen kind's voice where the old one was. This crate builds the
//! wavetable kind ([`wavetable::WavetableOsc`]); the other four are a file each, silent stubs
//! until their builders replace them:
//!
//! | kind | file | builder |
//! |---|---|---|
//! | Wavetable | [`wavetable`] | TASK-661/662 (here) |
//! | Sample | [`sample`] | TASK-664 |
//! | Multisample | [`multisample`] | TASK-664 |
//! | Granular | [`granular`] | TASK-665 |
//! | Spectral | [`spectral`] | TASK-666 |
//!
//! ## The contract a kind keeps
//!
//! - **One instance serves every voice** of its oscillator: `prepare` sizes per-voice state for
//!   [`crate::SLOTS`] voices; `start` and `render` name the voice.
//! - **`render` ADDS one voice's segment at unit level**, stereo, into the buffers it is handed
//!   — the engine applies the oscillator's level and pan and routes it. It honours the unison
//!   layout ([`OscFrame::unison`]), the pitch ([`OscFrame::increment`], cycles a sample at the
//!   note's own frequency), the position (its own meaning: a table frame, a sample start, a grain
//!   position) and the two warp slots it can apply, reading the warps' sources from
//!   [`OscFrame::sources`].
//! - **The audio thread**: no allocation, no lock, no panic; every value is read at
//!   `origin + step · (offset + i)` ([`Ramp::at`]), so a segment rendered whole or in pieces
//!   gives the same bits.
//! - **Data a kind needs from outside** (a sample, a multisample's zones) arrives off the audio
//!   thread: the device downcasts through [`OscKind::as_any_mut`] to its own type. A kind that
//!   needs `wavelyne_dsp` (its read heads, its granular engine, its STFT) is written there,
//!   in `wavelyne_dsp::devices::wavetable::kinds`, and installed with `Engine::set_kind`.

pub mod granular;
pub mod multisample;
pub mod noise;
pub mod sample;
pub mod spectral;
pub mod wavetable;

use crate::table::Wavetable;
use crate::unison::Layout;
use crate::warp::{CurveTable, Warp};

/// ⛔ The five kinds. ⚠ Order is `params::osc::KINDS`'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KindId {
    /// Frames of a wavetable, warped.
    Wavetable,
    /// One sample, looped or played through.
    Sample,
    /// A sampled instrument, zoned by key and velocity.
    Multisample,
    /// Grains of a sample.
    Granular,
    /// A sample resynthesised from its partials.
    Spectral,
}

impl KindId {
    /// Every kind, in the selector's order.
    pub const ALL: [Self; 5] = [
        Self::Wavetable,
        Self::Sample,
        Self::Multisample,
        Self::Granular,
        Self::Spectral,
    ];

    /// The kind at a selector's index; past the end is [`Self::Wavetable`].
    #[must_use]
    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Self::Wavetable)
    }
}

/// ⛔ **A value across a control tick**: `origin` at the tick's first sample, moving `step` a
/// sample.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ramp {
    /// The value at the tick's first sample.
    pub origin: f64,
    /// How far it moves each sample.
    pub step: f64,
}

impl Ramp {
    /// A value that does not move.
    #[must_use]
    pub const fn hold(value: f64) -> Self {
        Self {
            origin: value,
            step: 0.0,
        }
    }

    /// ⛔ The value `index` samples into the tick. ⚠ Computed from the tick's origin, never
    /// accumulated, so a tick rendered in pieces gives the same bits.
    ///
    /// ⚠ **A multiply and an add, never `mul_add`**, here and in every per-sample path of the
    /// engine: the workspace builds for baseline x86-64, where `f64::mul_add` is a call into the
    /// C runtime's `fma` — measured, it tripled the oscillators' cost.
    #[inline]
    #[must_use]
    pub fn at(self, index: usize) -> f64 {
        self.step * index as f64 + self.origin
    }
}

/// One warp slot, for one segment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WarpSlot {
    /// Which warp.
    pub warp: Warp,
    /// Its amount, `0 ..= 1`.
    pub amount: Ramp,
}

impl Default for WarpSlot {
    fn default() -> Self {
        Self {
            warp: Warp::Off,
            amount: Ramp::hold(0.0),
        }
    }
}

/// ⛔ **How a voice starts an oscillator.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    /// ⛔ Whether the phases restart. `false` for a legato note and for the Free phase mode —
    /// the oscillator runs on from where it was.
    pub restart: bool,
    /// The start phase, in cycles.
    pub phase: f64,
    /// How much of the start phase is random, `0 ..= 1`, drawn per copy from `seed`.
    pub random_phase: f64,
    /// This start's own seed.
    pub seed: u64,
    /// The note.
    pub note: u8,
    /// Its velocity, `0 ..= 1`.
    pub velocity: f64,
}

/// ⛔⛔ **What one segment of one voice's oscillator is told.**
#[derive(Clone, Copy, Debug)]
pub struct OscFrame<'a> {
    /// The sample rate.
    pub rate: f64,
    /// Where the segment starts within its control tick, `0 .. TICK`.
    pub offset: usize,
    /// The oscillator's fundamental, in cycles a sample — pitch, glide, bend and modulation all
    /// in it.
    pub increment: Ramp,
    /// The position, `0 ..= 1` (a wavetable's frame; each kind's own meaning).
    pub position: Ramp,
    /// The two warp slots.
    pub warps: [WarpSlot; 2],
    /// ⛔ Each slot's source signal for this segment, one value a sample; empty for a warp
    /// that takes none.
    pub sources: [&'a [f64]; 2],
    /// ⛔ Each slot's drawn Curve Map (TASK-674), read by a slot whose warp is Curve Map
    /// (`warp::amplitude_drawn`); `None` plays the fixed S-curve. The patch's drawings own it.
    pub curves: [Option<&'a CurveTable>; 2],
    /// Where the copies sit.
    pub unison: &'a Layout,
    /// 1, 2 or 4: how many times oversampled to run.
    pub factor: usize,
    /// The table to read, for the wavetable kind; `None` reads silence.
    pub table: Option<&'a Wavetable>,
    /// ⛔ **The kind's own controls** (TASK-664–666): its blocks' fields for this oscillator
    /// (`crate::params::kinds::blocks_of`), this voice's values across the tick — the matrix
    /// included — in that order. Empty for a kind with none. ⚠ A selector or switch holds still
    /// across the tick; read it at `origin`.
    pub controls: &'a [Ramp],
    /// ⛔ Whether the voice's key is still down — false from its release on (a sustain loop
    /// lets go there).
    pub held: bool,
    /// The song's tempo, in beats a minute — for a kind that locks to it.
    pub tempo_bpm: f64,
}

impl OscFrame<'_> {
    /// ⛔ The kind's control `at` (in [`Self::controls`]' order), `index` samples into the tick
    /// — or `fallback` where the voice handed none (a frame built without them).
    #[inline]
    #[must_use]
    pub fn control(&self, at: usize, index: usize, fallback: f64) -> f64 {
        self.controls
            .get(at)
            .map_or(fallback, |ramp| ramp.at(index))
    }

    /// ⛔ The kind's control `at` as it stands at the segment's first sample.
    #[inline]
    #[must_use]
    pub fn control_now(&self, at: usize, fallback: f64) -> f64 {
        self.control(at, self.offset, fallback)
    }
}

/// ⛔⛔ **One kind of oscillator, for every voice of one main oscillator.**
pub trait OscKind: Send {
    /// ⛔ Size per-voice state for `voices` voices at `rate`, blocks up to `max_block`. Off the
    /// audio thread; may allocate.
    fn prepare(&mut self, rate: f64, voices: usize);
    /// Empty every voice.
    fn reset(&mut self);
    /// ⛔ A voice starts (or, with `restart` false, carries on into a new note).
    fn start(&mut self, voice: usize, start: &Start);
    /// ⛔ **ADD one voice's segment**, unit level, into `left` and `right` (each the segment's
    /// length). The audio thread: no allocation, no panic.
    fn render(&mut self, voice: usize, frame: &OscFrame<'_>, left: &mut [f64], right: &mut [f64]);
    /// ⛔ Whether it makes no sound at all — a stub. The engine skips it, and its taps read
    /// silence.
    fn is_silent(&self) -> bool {
        false
    }
    /// For data handed in off the audio thread: the device downcasts to its own type. `self`.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;
}

/// ⛔ One instance of every kind, in [`KindId::ALL`]'s order — what each main oscillator holds.
#[must_use]
pub fn every_kind() -> [Box<dyn OscKind>; 5] {
    [
        Box::new(wavetable::WavetableOsc::default()),
        Box::new(sample::SampleOsc),
        Box::new(multisample::MultisampleOsc),
        Box::new(granular::GranularOsc),
        Box::new(spectral::SpectralOsc),
    ]
}
