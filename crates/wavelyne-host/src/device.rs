//! ⛔ **The one interface a stock device and a hosted plugin both implement** —
//! TASK-066.
//!
//! ⛔ **Written before either implementation, and settled against somebody
//! else's code first.** The roadmap's instruction is exact: *"an interface
//! designed only against our own code will not survive somebody else's."* So
//! every decision below was taken by asking what CLAP and VST 3 each actually
//! require, and where they disagree the answer is the one that can express both
//! — never the one that is tidier for Wavelyne's own effects.
//!
//! ## The five places the two formats disagree, and what was chosen
//!
//! 1. **Parameter values.** CLAP hands out *plain* values in the parameter's own
//!    units with a `min`/`max`; VST 3 hands out a *normalised* `f64` in `0..=1`
//!    and formats the units itself. ⛔ **Normalised wins**, because
//!    `wavelyne_project::automation` already stores curves as a fraction of the
//!    range and says why: a curve stored in decibels means something different
//!    after the plugin updates its range. [`ParamInfo`] carries the plain range
//!    beside it so a readout can still show real units, and the CLAP side
//!    denormalises on the way in and normalises on the way out — in one place.
//!
//! 2. **Parameter addressing.** ⛔ **By the plugin's own `u32` id, never by
//!    position in the list.** Both formats guarantee the id and neither
//!    guarantees the order; a lane addressed by position silently automates a
//!    different knob after the plugin adds a parameter. `AutomationTarget::
//!    Device { parameter }` is that id.
//!
//! 3. **Buses.** CLAP has audio *ports* with per-port channel counts; VST 3 has
//!    buses with speaker arrangements. Both are "an ordered list of named things
//!    with a channel count and an on/off", which is [`BusLayout`]. Speaker
//!    *arrangements* are deliberately not modelled — Wavelyne is stereo through
//!    Phase 6, and a surround model nothing renders is a model that will be
//!    wrong when something does.
//!
//! 4. **Events.** CLAP has one input event stream carrying notes *and*
//!    parameter changes; VST 3 has an `IEventList` and a separate
//!    `IParameterChanges`. ⛔ **One stream, sorted by sample offset**, split on
//!    the VST 3 side. Merging is arithmetic; un-merging two streams that were
//!    never ordered against each other is guesswork.
//!
//! 5. **Activation.** Both need the sample rate and a maximum block size before
//!    processing and forbid changing them while active. [`Activation`] is that
//!    pair, and [`Device::activate`] is the only way in.
//!
//! ## ⛔ What this trait may never do
//!
//! **Allocate, lock or block inside [`Device::process`].** It is called from the
//! audio thread — or, for a sandboxed plugin, from the thread that is *feeding*
//! the audio thread — and `crates/wavelyne-audio/tests/audio_thread.rs` is the gate
//! that already proves the rest of the graph obeys it. Every type reaching
//! `process` is therefore a borrowed slice or a fixed-size buffer, and
//! [`EventList`] is bounded rather than a `Vec` for exactly that reason.
//!
//! ⚠ **A hosted plugin can and will break that rule**, because it is somebody
//! else's code. That is not a hole in the design; it is the reason
//! [`crate::sandbox`] exists and the reason a hosted device runs **one block
//! behind** with its block of delay declared to plugin-delay compensation.

use std::fmt;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// ⛔ **The most bytes a device's opaque state may be** — 64 MiB.
///
/// ⛔ **A bound before an allocation, `prd.md` § 2.7.** A `.wavelyne` file is
/// untrusted and a plugin's state chunk is a length-prefixed blob written by
/// somebody else's code. Without this, a corrupt or hostile length is
/// `Vec::with_capacity(u64)` and the process aborts — the exact bug Freally MIDI
/// Master found in `nih-plug` and the exact one § 2.7 forbids reproducing.
///
/// ⚠ **Chosen to be larger than any state a producer will really have and
/// smaller than a number that hurts.** A synth's patch is kilobytes; a sampler
/// that embeds its samples is the case that gets big, and 64 MiB covers a
/// generous one. A plugin that genuinely needs more fails with
/// [`DeviceError::StateTooLarge`], which names the limit, rather than taking the
/// application down.
pub const MAX_STATE_BYTES: usize = 64 * 1024 * 1024;

/// ⛔ **The most events one block may carry, in either direction.**
///
/// ⚠ Deliberately the same order of magnitude as
/// `wavelyne_audio::graph::MAX_BLOCK_NOTES`, and deliberately **not** that
/// constant: `wavelyne-audio` depends on this crate and not the other way round,
/// so importing it would invert the graph. A block is a few milliseconds; 512
/// events in one is a parameter sweep at every sample of a small buffer, which
/// is more than any automation pass produces.
///
/// ⚠ Events past the limit are **dropped and counted**, never silently lost —
/// see [`EventList::overflowed`].
pub const MAX_BLOCK_EVENTS: usize = 512;

/// The most channels one bus may carry.
///
/// ⛔ Another bound-before-allocation. A plugin reports its own channel counts
/// and a broken one reports nonsense; `MAX_CHANNELS` in `wavelyne_audio::wav` is
/// the same guard at the file end of the product, added after a `.wav` header
/// claiming 65 535 channels asked for a two-gigabyte allocation.
pub const MAX_BUS_CHANNELS: u16 = 64;

// ─────────────────────────────────────────────────────────────────────────────
// Parameter values waiting for the next block
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔⛔ **PARAMETER VALUES WAITING FOR THE NEXT BLOCK** — IT4.
///
/// ▶ **Both plugin formats deliver a parameter to the PROCESSOR inside the
/// block**, not beside it: VST 3 through `IParameterChanges`, CLAP through a
/// `ParamValue` event. So a value set between blocks — by the host's
/// `set_param`, or by a knob turned in the plugin's own window — has to wait
/// somewhere for the next `process`. There was nowhere: CLAP's `set_param`
/// wrote a number the processor never saw, and VST 3's editor edits piled up
/// in a list that filled at 512 and then dropped every edit after it.
///
/// ⚠ **Coalescing, bounded and allocation-free.** Only the newest value of a
/// parameter matters to a block that has not run yet, so a sweep of ten
/// thousand steps on one knob is ONE entry. The capacity is reserved once and
/// never grown; a value for a parameter beyond it is counted in
/// [`Self::dropped`] rather than allocated for, and [`Self::drain`] keeps the
/// capacity for the next block.
#[derive(Debug)]
pub struct PendingParams {
    values: Vec<(ParamId, f64)>,
    capacity: usize,
    dropped: u64,
}

impl PendingParams {
    /// Room for `capacity` distinct parameters. ⛔ Off the audio path: this is
    /// the one allocation the queue ever makes.
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            values: Vec::with_capacity(capacity),
            capacity,
            dropped: 0,
        }
    }

    /// ⛔ **Queue a value — the newest one for a parameter wins.** Answers
    /// `false` when the queue already holds `capacity` OTHER parameters, in
    /// which case the value is counted and dropped rather than allocated for.
    pub fn set(&mut self, id: ParamId, normalized: f64) -> bool {
        if let Some(slot) = self.values.iter_mut().find(|(held, _)| *held == id) {
            slot.1 = normalized;
            return true;
        }
        if self.values.len() >= self.capacity {
            self.dropped = self.dropped.saturating_add(1);
            return false;
        }
        self.values.push((id, normalized));
        true
    }

    /// ⛔ **Hand every queued value to `each`, oldest first, and empty the
    /// queue — without giving its capacity back.** Allocation-free.
    pub fn drain(&mut self, mut each: impl FnMut(ParamId, f64)) {
        for (id, value) in &self.values {
            each(*id, *value);
        }
        self.values.clear();
    }

    /// ⛔⛔ **Hand queued values to `each` until it says it could take no more
    /// — and KEEP the rest for the next block** — H1, review item 10.
    ///
    /// ▶ `drain` cleared everything whatever the consumer did with it, and a
    /// VST 3's block changes are a pool of 128: every value past it was lost
    /// for good, so the card and the project disagreed with the sound. ⚠
    /// Allocation-free: the values that stay are moved to the front in place.
    pub fn drain_while(&mut self, mut each: impl FnMut(ParamId, f64) -> bool) {
        let taken = self
            .values
            .iter()
            .take_while(|(id, value)| each(*id, *value))
            .count();
        self.values.drain(..taken);
    }

    /// How many parameters are waiting.
    #[must_use]
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Whether nothing is waiting.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// ⚠ The reserved room, which [`Self::drain`] never gives back.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.values.capacity()
    }

    /// ⚠ How many values were refused because the queue was full, ever.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.dropped
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Activation
// ─────────────────────────────────────────────────────────────────────────────

/// The sample rate and block size a device is being asked to run at.
///
/// ⛔ **Both formats forbid changing either while active**, so this is taken
/// once by [`Device::activate`] and is immutable until [`Device::deactivate`].
/// A sample-rate change under a running session is a deactivate, a new
/// `Activation` and an activate — which is exactly what `prd.md` § 12 promises
/// ("graph rebuilds, clips re-resample off the audio thread").
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Activation {
    /// Frames per second, as the device stream reported it.
    pub sample_rate: f64,
    /// The largest block [`Device::process`] will ever be handed.
    ///
    /// ⚠ The **largest**, not the only one. A callback may deliver fewer frames
    /// than it asked for and every host has to cope; what a plugin is promised
    /// is that it will never be handed more.
    pub max_block_frames: u32,
}

impl Activation {
    /// Whether these values could describe a real audio stream.
    ///
    /// ⛔ Checked before it reaches a plugin. A zero sample rate divides by zero
    /// inside somebody else's DSP, and a block size of four billion is an
    /// allocation request.
    #[must_use]
    pub fn is_plausible(&self) -> bool {
        self.sample_rate.is_finite()
            && self.sample_rate >= 8_000.0
            && self.sample_rate <= 768_000.0
            && self.max_block_frames > 0
            && self.max_block_frames <= 65_536
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Parameters
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **The plugin's own stable identifier for one parameter.**
///
/// ⚠ **Not an index into [`Device::params`].** CLAP calls it `clap_id` and VST 3
/// calls it `ParamID`; both promise it survives a plugin update and neither
/// promises the list order does. This is the value
/// `wavelyne_project::automation::AutomationTarget::Device::parameter` holds, and
/// it is why an automation lane still moves the right knob after an update.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
// ⚠ `ts-rs` does not read `#[serde(transparent)]`, so the TypeScript is stated
// here — the same trap `wavelyne_project::log::Lamport` carries. Without it the
// binding would be `{ 0: number }`, an object the wire format never carries.
#[serde(transparent)]
#[ts(export, export_to = "../../../src/bindings/", type = "number")]
pub struct ParamId(pub u32);

impl fmt::Display for ParamId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// What a host is allowed to do with a parameter.
///
/// ⚠ **Flags rather than a `bool` soup** so the set can grow without every
/// caller's pattern match changing shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ParamFlags {
    /// A curve may drive it. ⛔ A lane is offered on nothing else.
    pub automatable: bool,
    /// The plugin reports it and the host may not set it — a meter, a readout.
    pub read_only: bool,
    /// ⛔ This is the plugin's *own* bypass.
    ///
    /// ⚠ Wavelyne does **not** drive it from the device card. `Device.enabled` is
    /// the host's bypass and it keeps the plugin loaded and its latency in the
    /// compensation graph (TASK-071A); a plugin's internal bypass may do
    /// anything at all, including changing its reported latency. Knowing which
    /// parameter it is matters so the rack can say *"this is the plugin's own"*
    /// rather than showing two controls that look identical and are not.
    pub is_bypass: bool,
    /// Its value is a whole number of steps — a mode switch, an oscillator type.
    pub stepped: bool,
}

/// Everything the host knows about one parameter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ParamInfo {
    /// The plugin's own id.
    pub id: ParamId,
    /// What to show a human.
    pub name: String,
    /// The plugin's own grouping, where it offers one. Empty is the top level.
    pub module: String,
    /// The unit of [`Self::min_plain`] and [`Self::max_plain`] — `dB`, `Hz`, ``.
    pub unit: String,
    /// The bottom of the range, in the plugin's own units.
    pub min_plain: f64,
    /// The top of the range, in the plugin's own units.
    pub max_plain: f64,
    /// Where it sits with nothing done to it, **normalised**.
    pub default_normalized: f64,
    /// How many discrete steps, or `0` for continuous.
    pub step_count: u32,
    /// What the host may do with it.
    pub flags: ParamFlags,
}

impl ParamInfo {
    /// The plain value a normalised one stands for.
    ///
    /// ⛔ **The one function that converts**, so the two directions cannot
    /// drift. ⚠ A degenerate range (`min == max`) answers with `min` rather
    /// than a `NaN`: a plugin reporting one is broken, and a `NaN` reaching the
    /// audio thread is a click in every speaker on the machine.
    #[must_use]
    pub fn to_plain(&self, normalized: f64) -> f64 {
        let clamped = normalized.clamp(0.0, 1.0);
        self.min_plain + (self.max_plain - self.min_plain) * clamped
    }

    /// The normalised value a plain one stands for. The inverse of
    /// [`Self::to_plain`].
    #[must_use]
    pub fn to_normalized(&self, plain: f64) -> f64 {
        let span = self.max_plain - self.min_plain;
        if span == 0.0 || !span.is_finite() {
            return 0.0;
        }
        ((plain - self.min_plain) / span).clamp(0.0, 1.0)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Buses
// ─────────────────────────────────────────────────────────────────────────────

/// What a bus carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum BusKind {
    /// The signal path. ⛔ Every device has exactly one main output.
    Main,
    /// A side-chain in, or an extra out — a compressor's key input, a
    /// multi-output sampler's second pair.
    Aux,
}

/// One audio bus, in either direction.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct BusInfo {
    /// What the plugin calls it.
    pub name: String,
    /// How many channels it carries. Bounded by [`MAX_BUS_CHANNELS`].
    pub channels: u16,
    /// Main or auxiliary.
    pub kind: BusKind,
    /// Whether the host has switched it on.
    ///
    /// ⚠ An inactive bus is still *described*. A compressor with its side-chain
    /// off still has one, and the rack has to be able to offer it.
    pub active: bool,
}

/// Every bus a device has, in the order the format reports them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct BusLayout {
    /// Audio in.
    pub inputs: Vec<BusInfo>,
    /// Audio out.
    pub outputs: Vec<BusInfo>,
    /// How many note inputs the device has. ⚠ A count, because a note port has
    /// no channel width to report.
    pub note_inputs: u16,
    /// How many note outputs — an arpeggiator has one, a reverb has none.
    pub note_outputs: u16,
}

impl BusLayout {
    /// The channel count of the first main input bus, or `0`.
    #[must_use]
    pub fn main_input_channels(&self) -> u16 {
        self.inputs
            .iter()
            .find(|bus| bus.kind == BusKind::Main)
            .map_or(0, |bus| bus.channels)
    }

    /// ⛔⛔ **The channel count of the side-chain input this host feeds**, or
    /// `0` — TASK-361H.
    ///
    /// ⚠ **The first auxiliary input, and only when it follows the main one**
    /// (main at index 0, the key at index 1) — the layout every side-chained
    /// plugin this product meets declares, Freally Takelight's included. A
    /// plugin whose first input is not its main one, or whose side chain sits
    /// behind other buses, is fed no key rather than a key on the wrong bus:
    /// both formats hand a plugin its buses BY POSITION, and a guess here is
    /// the vocal arriving on the side chain.
    #[must_use]
    pub fn key_input_channels(&self) -> u16 {
        match self.inputs.as_slice() {
            [main, key, ..] if main.kind == BusKind::Main && key.kind == BusKind::Aux => {
                key.channels
            }
            _ => 0,
        }
    }

    /// The channel count of the first main output bus, or `0`.
    #[must_use]
    pub fn main_output_channels(&self) -> u16 {
        self.outputs
            .iter()
            .find(|bus| bus.kind == BusKind::Main)
            .map_or(0, |bus| bus.channels)
    }

    /// Whether every bus reports a channel count this host will allocate for.
    ///
    /// ⛔ Called on the way in from a plugin, not on the way out to one.
    #[must_use]
    pub fn is_plausible(&self) -> bool {
        self.inputs
            .iter()
            .chain(self.outputs.iter())
            .all(|bus| bus.channels <= MAX_BUS_CHANNELS)
    }

    /// ⛔ **What [`wavelyne_project::track::Domain`] this layout makes the device.**
    ///
    /// ⚠ Derived rather than asked for. § 2.4a's chain rule — `Note*
    /// Instrument? Audio*` — is enforced against `Domain`, and a plugin that
    /// declared its own would be a plugin that could lie its way past the rule.
    /// Notes in and audio out is an instrument; notes in and notes out is a note
    /// device; anything else is an audio effect.
    #[must_use]
    pub fn domain(&self) -> wavelyne_project::track::Domain {
        use wavelyne_project::track::Domain;
        let takes_notes = self.note_inputs > 0;
        let makes_audio = self.main_output_channels() > 0;
        let takes_audio = self.main_input_channels() > 0;
        match (takes_notes, takes_audio, makes_audio) {
            (true, false, true) => Domain::Instrument,
            (true, _, false) => Domain::Note,
            _ => Domain::Audio,
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Events
// ─────────────────────────────────────────────────────────────────────────────

/// One thing that happens at one moment inside a block.
///
/// ⛔ **Notes and parameter changes in ONE stream**, ordered by
/// [`Self::sample_offset`]. CLAP wants exactly this; the VST 3 side splits it
/// into an `IEventList` and an `IParameterChanges` on the way out. See the
/// module header, point 4.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A note starts.
    NoteOn {
        /// Frames from the start of the block.
        sample_offset: u32,
        /// MIDI channel, `0..16`.
        channel: u8,
        /// MIDI note number.
        key: u8,
        /// `0.0..=1.0`. ⚠ A float, not a `u8`: CLAP and VST 3 are both
        /// floating-point here and quantising to 127 steps on the way through
        /// would throw away resolution neither format loses.
        velocity: f64,
    },
    /// A note ends.
    NoteOff {
        /// Frames from the start of the block.
        sample_offset: u32,
        /// MIDI channel, `0..16`.
        channel: u8,
        /// MIDI note number.
        key: u8,
        /// Release velocity, `0.0..=1.0`.
        velocity: f64,
    },
    /// ⛔ **Stop this voice now, without a release.**
    ///
    /// ⚠ Not a note-off. A choke is what the host sends when a voice must go
    /// away immediately — the transport stopped, the device is being removed —
    /// and a plugin that treats it as a release leaves a tail behind after
    /// Stop.
    NoteChoke {
        /// Frames from the start of the block.
        sample_offset: u32,
        /// MIDI channel, `0..16`.
        channel: u8,
        /// MIDI note number.
        key: u8,
    },
    /// A parameter moves.
    ParamValue {
        /// Frames from the start of the block.
        sample_offset: u32,
        /// Which parameter.
        id: ParamId,
        /// Its new value, **normalised**.
        normalized: f64,
    },
    /// A continuous controller moves.
    ///
    /// ⚠ Carried as MIDI rather than mapped to a parameter, because what a
    /// plugin does with CC 1 is the plugin's business.
    Controller {
        /// Frames from the start of the block.
        sample_offset: u32,
        /// MIDI channel, `0..16`.
        channel: u8,
        /// Controller number.
        controller: u8,
        /// `0.0..=1.0`.
        value: f64,
    },
    /// Pitch bend, `-1.0..=1.0`, where `0.0` is centre.
    PitchBend {
        /// Frames from the start of the block.
        sample_offset: u32,
        /// MIDI channel, `0..16`.
        channel: u8,
        /// `-1.0..=1.0`.
        value: f64,
    },
    /// ⛔ **Channel pressure** — aftertouch over the whole keyboard
    /// (TASK-381). ⚠ Carried as MIDI, like [`Self::Controller`]: what a plugin
    /// does with it is the plugin's business.
    ChannelPressure {
        /// Frames from the start of the block.
        sample_offset: u32,
        /// MIDI channel, `0..16`.
        channel: u8,
        /// `0.0..=1.0`.
        value: f64,
    },
    /// ⛔⛔ **ONE NOTE'S OWN EXPRESSION** — TASK-618: the roll's per-note Mod X and Mod Y,
    /// a note's own bend, and a step's fine pitch and pan, for the sounding note on `key`
    /// alone. A CLAP whose note port speaks CLAP's own dialect hears it as a note
    /// expression; a VST 3 that implements `INoteExpressionController` as a note expression
    /// value (pressure as a poly-pressure event, which every VST 3 may read). ⚠ A plugin
    /// that takes none hears what it always did: the track's wheels as MIDI, and this left
    /// out — never smeared across the channel, which would move every other note sounding.
    NoteExpression {
        /// Frames from the start of the block.
        sample_offset: u32,
        /// MIDI channel, `0..16`.
        channel: u8,
        /// The sounding note it belongs to.
        key: u8,
        /// Which expression.
        kind: NoteExpressionKind,
        /// In the kind's own range ([`NoteExpressionKind::clamp`]).
        value: f64,
    },
}

/// ⛔⛔ **WHICH OF A NOTE'S OWN EXPRESSIONS** — TASK-618. The four Wavelyne's notes carry,
/// each in the unit CLAP's note expressions use, so one value crosses the sandbox and each
/// format's own scale is applied at the format ([`Self::vst3_normalized`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteExpressionKind {
    /// ⛔ **How hard**, `0.0..=1.0` — MPE's Z axis, the roll's Mod Y. CLAP's pressure; a
    /// VST 3's poly pressure.
    Pressure,
    /// ⛔ **The timbre**, `0.0..=1.0` with `0.5` at rest — MPE's Y axis (the slide), the
    /// roll's Mod X. CLAP's and VST 3's brightness.
    Brightness,
    /// ⛔ **How far off its pitch**, in semitones, `-120.0..=120.0` — a note's own bend and a
    /// step's fine pitch. CLAP's tuning; VST 3's `kTuningTypeID`.
    Tuning,
    /// ⛔ **Where it sits**, `0.0..=1.0` with `0.5` the middle — a step's pan. CLAP's pan;
    /// VST 3's `kPanTypeID`.
    Pan,
}

impl NoteExpressionKind {
    /// Every kind, in wire order.
    pub const ALL: [Self; 4] = [Self::Pressure, Self::Brightness, Self::Tuning, Self::Pan];

    /// ⚠ How far a tuning reaches either way, in semitones — CLAP's and VST 3's own bound.
    pub const TUNING_RANGE: f64 = 120.0;

    /// Where it rests: no pressure, the timbre centred, in tune, in the middle.
    #[must_use]
    pub const fn rest(self) -> f64 {
        match self {
            Self::Pressure | Self::Tuning => 0.0,
            Self::Brightness | Self::Pan => 0.5,
        }
    }

    /// ⛔ **The value inside its own range** — a NaN is the rest, never a wrapped number.
    #[must_use]
    pub fn clamp(self, value: f64) -> f64 {
        if value.is_nan() {
            return self.rest();
        }
        match self {
            Self::Tuning => value.clamp(-Self::TUNING_RANGE, Self::TUNING_RANGE),
            Self::Pressure | Self::Brightness | Self::Pan => value.clamp(0.0, 1.0),
        }
    }

    /// ⛔ **The value as a VST 3 note expression takes it, normalised** — tuning's ±120
    /// semitones as `0.5 + st / 240` (the SDK's own range for `kTuningTypeID`), the rest as
    /// they are.
    #[must_use]
    pub fn vst3_normalized(self, value: f64) -> f64 {
        let value = self.clamp(value);
        match self {
            Self::Tuning => 0.5 + value / (2.0 * Self::TUNING_RANGE),
            Self::Pressure | Self::Brightness | Self::Pan => value,
        }
    }

    /// Its byte on the sandbox's wire.
    #[must_use]
    pub const fn wire(self) -> u8 {
        match self {
            Self::Pressure => 1,
            Self::Brightness => 2,
            Self::Tuning => 3,
            Self::Pan => 4,
        }
    }

    /// The kind a wire byte names, or `None` for one this build does not know.
    #[must_use]
    pub fn from_wire(byte: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.wire() == byte)
    }
}

impl Event {
    /// Where in the block it happens.
    #[must_use]
    pub fn sample_offset(&self) -> u32 {
        match *self {
            Self::NoteOn { sample_offset, .. }
            | Self::NoteOff { sample_offset, .. }
            | Self::NoteChoke { sample_offset, .. }
            | Self::ParamValue { sample_offset, .. }
            | Self::Controller { sample_offset, .. }
            | Self::PitchBend { sample_offset, .. }
            | Self::ChannelPressure { sample_offset, .. }
            | Self::NoteExpression { sample_offset, .. } => sample_offset,
        }
    }

    /// ⛔⛔ **A CONTROLLER, A BEND OR CHANNEL PRESSURE AS MIDI'S OWN BYTES** —
    /// what a CLAP's note port is handed (TASK-381), or `None` for an event
    /// that is not one of the three.
    ///
    /// ⚠ One translation, here rather than in `clap.rs`, so it is tested on
    /// every build and not only the one that links a plugin loader. Values are
    /// clamped first (`unit`, `wheel_raw`): a 2.0 from upstream is a
    /// full-scale byte and a NaN is at rest, never a wrapped byte. Channel
    /// pressure is two bytes; the third is zero.
    #[must_use]
    pub fn midi_bytes(&self) -> Option<[u8; 3]> {
        /// `0.0..=1.0` as a seven-bit byte.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        fn seven(value: f64) -> u8 {
            (unit(value) * 127.0).round() as u8
        }
        match *self {
            Self::Controller {
                channel,
                controller,
                value,
                ..
            } => Some([0xB0 | (channel & 0x0F), controller & 0x7F, seven(value)]),
            Self::PitchBend { channel, value, .. } => {
                let raw = wheel_raw(value);
                let [low, high] =
                    [raw & 0x7F, (raw >> 7) & 0x7F].map(|half| u8::try_from(half).unwrap_or(0));
                Some([0xE0 | (channel & 0x0F), low, high])
            }
            Self::ChannelPressure { channel, value, .. } => {
                Some([0xD0 | (channel & 0x0F), seven(value), 0])
            }
            Self::NoteOn { .. }
            | Self::NoteOff { .. }
            | Self::NoteChoke { .. }
            | Self::ParamValue { .. }
            | Self::NoteExpression { .. } => None,
        }
    }

    /// ⛔⛔ **WHICH OF VST 3'S MIDI CONTROLLER NUMBERS THIS IS, AND ITS VALUE
    /// NORMALISED** — TASK-381, for a plugin's `IMidiMapping`.
    ///
    /// ▶ A VST 3 takes no MIDI controllers as events: it maps each to one of
    /// its own parameters, and the host asks which. So a controller is its own
    /// number (0–127), channel pressure is `kAfterTouch` (128) and the pitch
    /// wheel `kPitchBend` (129) — the SDK's own numbering. `None` for anything
    /// else.
    ///
    /// ⛔ **The wheel is its fourteen bits over 16,383** — R3-7, the M3 review
    /// of 2026-10-31: what a VST 3 host hands a plugin for MIDI's pitch-bend,
    /// and what a plugin built on a framework turns back into the wheel
    /// (`round(value × 16,383)`). ▶ It was `(v + 1) / 2`, so full up reached a
    /// plugin as 0.99994 — one step short — and the centre, 8,192, is
    /// 8,192 / 16,383 here, a hair over a half, exactly as MIDI has it.
    #[must_use]
    pub fn vst3_controller(&self) -> Option<(u16, f64)> {
        match *self {
            Self::Controller {
                controller, value, ..
            } => Some((u16::from(controller & 0x7F), unit(value))),
            Self::ChannelPressure { value, .. } => Some((VST3_AFTERTOUCH, unit(value))),
            Self::PitchBend { value, .. } => Some((
                VST3_PITCH_BEND,
                f64::from(wheel_raw(value)) / f64::from(WHEEL_TOP),
            )),
            Self::NoteOn { .. }
            | Self::NoteOff { .. }
            | Self::NoteChoke { .. }
            | Self::ParamValue { .. }
            | Self::NoteExpression { .. } => None,
        }
    }

    /// ⛔ **A note's own pressure as MIDI's polyphonic aftertouch** — TASK-618: what a CLAP
    /// whose note port speaks only MIDI is handed for it, since MIDI 1.0 carries pressure
    /// per key losslessly. `None` for anything else: MIDI has no per-key timbre, tuning or
    /// pan.
    #[must_use]
    pub fn poly_pressure_bytes(&self) -> Option<[u8; 3]> {
        match *self {
            Self::NoteExpression {
                channel,
                key,
                kind: NoteExpressionKind::Pressure,
                value,
                ..
            } => {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let pressure = (unit(value) * 127.0).round() as u8;
                Some([0xA0 | (channel & 0x0F), key & 0x7F, pressure])
            }
            _ => None,
        }
    }
}

/// ⚠ A controller's or the pressure's `0.0..=1.0`, clamped — a NaN is
/// nothing, never a wrapped byte. Both of [`Event::midi_bytes`] and
/// [`Event::vst3_controller`] read it.
fn unit(value: f64) -> f64 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// Where the pitch wheel rests — the middle of its fourteen bits.
const WHEEL_CENTRE: u16 = 8_192;

/// The wheel's highest step.
const WHEEL_TOP: u16 = 16_383;

/// ⛔⛔ **A BEND'S `-1.0..=1.0` AS THE WHEEL'S FOURTEEN BITS** — R3-7, the M3
/// review of 2026-10-31. Both of [`Event::midi_bytes`] and
/// [`Event::vst3_controller`] read it.
///
/// ▶ **The exact inverse of the door** (`wavelyne_audio::midi`), which reads
/// a wheel as `(raw − 8192) / 8192` — so this is `8192 + round(v × 8192)`, and
/// every step a keyboard sends reaches a plugin as itself. ⚠ It was
/// `round((v + 1) / 2 × 16383)`, a second scale: full up (8191/8192 from the
/// door) became 16,382, and steps all along the wheel landed one off. ⚠ The
/// door never makes +1.0 — its top is 8,191/8,192 — but automation can, and
/// it is the top step, as −1.0 is the bottom; a NaN bends nothing.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn wheel_raw(value: f64) -> u16 {
    if value.is_nan() {
        return WHEEL_CENTRE;
    }
    let centre = f64::from(WHEEL_CENTRE);
    value
        .clamp(-1.0, 1.0)
        .mul_add(centre, centre)
        .round()
        .clamp(0.0, f64::from(WHEEL_TOP)) as u16
}

/// VST 3's controller number for channel pressure — `kAfterTouch`.
pub const VST3_AFTERTOUCH: u16 = 128;

/// VST 3's controller number for the pitch wheel — `kPitchBend`.
pub const VST3_PITCH_BEND: u16 = 129;

/// How many controller numbers VST 3's `IMidiMapping` is asked about: every
/// CC, aftertouch and the pitch wheel.
pub const VST3_CONTROLLERS: usize = VST3_PITCH_BEND as usize + 1;

/// ⛔ **A bounded list of events, allocated once.**
///
/// ⚠ **Not a `Vec`.** It is filled and drained on a thread that may not
/// allocate, and a `Vec` that has to grow allocates on whichever push crosses
/// its capacity — which is the push nobody tested. Its size is fixed at
/// [`MAX_BLOCK_EVENTS`] and a push past that is refused and **counted**.
#[derive(Clone, Debug)]
pub struct EventList {
    events: Vec<Event>,
    overflowed: u32,
}

impl Default for EventList {
    fn default() -> Self {
        Self::new()
    }
}

impl EventList {
    /// An empty list with its whole capacity already allocated.
    #[must_use]
    pub fn new() -> Self {
        Self {
            events: Vec::with_capacity(MAX_BLOCK_EVENTS),
            overflowed: 0,
        }
    }

    /// Add one event, if there is room.
    ///
    /// Returns `false` when the list is full, and counts it.
    pub fn push(&mut self, event: Event) -> bool {
        if self.events.len() >= MAX_BLOCK_EVENTS {
            self.overflowed = self.overflowed.saturating_add(1);
            return false;
        }
        self.events.push(event);
        true
    }

    /// The events, in the order they were pushed.
    #[must_use]
    pub fn as_slice(&self) -> &[Event] {
        &self.events
    }

    /// How many events there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.events.len()
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// ⛔ **How many events have been dropped for want of room, ever.**
    ///
    /// ⚠ It does not reset with [`Self::clear`]. A counter that resets every
    /// block can only ever report "none this block", which is the answer on
    /// every block including the ones that dropped something. Build Philosophy
    /// § 5: a readout that can lie will.
    #[must_use]
    pub fn overflowed(&self) -> u32 {
        self.overflowed
    }

    /// Empty the list, keeping the allocation and the overflow count.
    pub fn clear(&mut self) {
        self.events.clear();
    }

    /// Put the events in sample order, stably.
    ///
    /// ⛔ **Both formats require ordered events** and neither says what a host
    /// should do with unordered ones — which in practice means anything from
    /// ignoring the order to reading past the end of a buffer. ⚠ **Stable**, so
    /// two parameter changes at the same offset stay in the order they were
    /// written: last-one-wins is only meaningful if "last" survives the sort.
    pub fn sort(&mut self) {
        self.events.sort_by_key(Event::sample_offset);
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Transport
// ─────────────────────────────────────────────────────────────────────────────

/// Where the transport is, as a plugin needs to hear it.
///
/// ⚠ A tempo-synced delay, an arpeggiator and an LFO all need this and each
/// needs a different part of it, so all of it is carried rather than a subset
/// that turns out to be the wrong one.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct TransportInfo {
    /// Whether the transport is rolling.
    pub playing: bool,
    /// Whether the transport is recording.
    pub recording: bool,
    /// Whether a loop is switched on.
    pub looping: bool,
    /// Beats from the start of the project, at the first frame of the block.
    pub position_beats: f64,
    /// Seconds from the start of the project, at the first frame of the block.
    pub position_seconds: f64,
    /// Beats per minute at this moment. ⚠ At *this* moment — the map may bend.
    pub tempo: f64,
    /// The time signature's numerator.
    pub time_sig_numerator: u16,
    /// The time signature's denominator.
    pub time_sig_denominator: u16,
    /// Where the loop starts, in beats.
    pub loop_start_beats: f64,
    /// Where the loop ends, in beats.
    pub loop_end_beats: f64,
    /// ⛔ Where the loop starts, in **seconds**, off the tempo map.
    pub loop_start_seconds: f64,
    /// ⛔ Where the loop ends, in seconds. ⚠ CLAP declares these valid.
    pub loop_end_seconds: f64,
}

impl TransportInfo {
    /// ⛔⛔ **HOW MANY BEATS TO A BAR AT THIS METER.**
    ///
    /// ⚠ A beat is a quarter note, so the denominator scales: 7/8 is three and a
    /// half beats to the bar, not seven. ⚠ Zero or a nonsense meter answers
    /// `None` rather than dividing — a bar of no beats is an infinite loop in
    /// every bar calculation, and `Context::time_sig` is a bare tuple that has
    /// not been through `TimeSignature::new`'s clamps.
    #[must_use]
    pub fn beats_per_bar(&self) -> Option<f64> {
        if self.time_sig_numerator == 0 || self.time_sig_denominator == 0 {
            return None;
        }
        Some(f64::from(self.time_sig_numerator) * 4.0 / f64::from(self.time_sig_denominator))
    }

    /// ⛔ **Where the bar containing the playhead started, in beats.**
    ///
    /// ⛔⛔ **HERE, NOT IN `vst3.rs`, BECAUSE CLAP NEEDS IT TOO.** It was written
    /// against `ProcessContext::barPositionMusic` and wired into VST 3 only,
    /// while `transport_event` a file away still sent `bar_start: 0.0` — the
    /// same defect, in the sibling format, fixed for one of the two. A rule with
    /// two formats to serve belongs beside the type they share.
    #[must_use]
    pub fn bar_start_beats(&self) -> f64 {
        let Some(per_bar) = self.beats_per_bar() else {
            return 0.0;
        };
        if !self.position_beats.is_finite() {
            return 0.0;
        }
        (self.position_beats / per_bar).floor() * per_bar
    }

    /// ⛔ **Which bar the playhead is in**, counting from zero at the start.
    #[must_use]
    pub fn bar_number(&self) -> i32 {
        let Some(per_bar) = self.beats_per_bar() else {
            return 0;
        };
        if !self.position_beats.is_finite() {
            return 0;
        }
        // ⚠ Saturating rather than wrapping: a nonsense position must not become
        // a negative bar number a plugin then indexes with.
        let bar = (self.position_beats / per_bar).floor();
        if bar <= f64::from(i32::MIN) {
            i32::MIN
        } else if bar >= f64::from(i32::MAX) {
            i32::MAX
        } else {
            #[allow(clippy::cast_possible_truncation)]
            {
                bar as i32
            }
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// The process block
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **One block of work, entirely borrowed.**
///
/// ⚠ Two lifetimes on purpose: `'slice` is how long this struct borrows the
/// array of channel pointers, `'buf` is how long the samples themselves live.
/// One lifetime would tie the plan's scratch to the call, which is exactly what
/// `wavelyne_audio::graph` spends its header explaining it must not do.
pub struct ProcessBlock<'slice, 'buf> {
    /// How many frames of each channel are valid.
    ///
    /// ⚠ May be fewer than [`Activation::max_block_frames`]. Never more.
    pub frames: usize,
    /// The main input's channels.
    ///
    /// ⚠ **The main bus only.** It read *"flattened across buses"*, and no
    /// host ever fed a second one — `vst3.rs` switched every auxiliary bus off.
    /// The side chain is [`Self::key`], a field of its own, so a plugin whose
    /// main input is mono cannot have its key read as its second channel.
    pub inputs: &'slice [&'buf [f32]],
    /// ⛔⛔ **The side-chain input's channels** — TASK-361H — or empty.
    ///
    /// ⚠ **Empty is NO KEY ROUTED** — a plugin with no side chain, or one
    /// nothing keys — and never a silent key: VST 3 leaves the side-chain bus
    /// off then, as its convention asks, and CLAP, which has no switch, feeds
    /// the port silence. ⛔ So a key that IS routed is never emptied on the
    /// way (B-6 of the M2 closeout review). See
    /// [`BusLayout::key_input_channels`] for which bus this is.
    pub key: &'slice [&'buf [f32]],
    /// Output channels, flattened across buses in [`BusLayout::outputs`] order.
    ///
    /// ⛔ **Assumed to be dirty on entry.** A device writes every frame it is
    /// given or the previous block's samples play again — which is a buzz at
    /// block rate, and it is what an effect that only writes when it has
    /// something to say sounds like.
    pub outputs: &'slice mut [&'buf mut [f32]],
    /// Notes and parameter changes arriving, sorted by sample offset.
    pub events_in: &'slice [Event],
    /// Where a device writes the notes it produces. Empty for most.
    pub events_out: &'slice mut EventList,
    /// Where the transport is.
    pub transport: TransportInfo,
}

impl ProcessBlock<'_, '_> {
    /// Write silence to every output channel, for the valid frames only.
    ///
    /// ⚠ The way a bypassed or crashed device answers, and the way a device
    /// with nothing to say answers. ⛔ It does **not** clear past
    /// [`Self::frames`]: the buffers are the plan's scratch and are longer than
    /// the block.
    pub fn silence_outputs(&mut self) {
        let frames = self.frames;
        for channel in self.outputs.iter_mut() {
            let end = frames.min(channel.len());
            channel[..end].fill(0.0);
        }
    }

    /// Copy inputs to outputs channel for channel, then silence any output
    /// channel with no input to match.
    ///
    /// ⛔ **What a bypassed device does**, and it is here rather than in each
    /// implementation because "bypass" meaning something slightly different in
    /// three places is how a bypass ends up not being unity.
    pub fn passthrough(&mut self) {
        let frames = self.frames;
        for (index, channel) in self.outputs.iter_mut().enumerate() {
            copy_padded(
                channel,
                self.inputs.get(index).copied().unwrap_or_default(),
                frames,
            );
        }
    }
}

/// ⛔ **Copy up to `frames` of `source` into `target`, and zero the rest of the
/// first `frames`.**
///
/// ⚠ Every channel crossing between a block and a plugin's own buffers is this
/// one step, and it was written out at every crossing — the sandbox's answer,
/// both directions of a CLAP and of a VST 3, the sandbox binary's inputs, and a
/// bypass. ⛔ Both lengths are honoured: a `source` shorter than `frames` is
/// padded with silence rather than read past, and nothing past `frames` or past
/// the end of `target` is touched, because the buffers are longer than the
/// block.
pub fn copy_padded(target: &mut [f32], source: &[f32], frames: usize) {
    let end = frames.min(target.len());
    let copied = end.min(source.len());
    target[..copied].copy_from_slice(&source[..copied]);
    target[copied..end].fill(0.0);
}

/// ⚠ **Every one of a plugin's own lanes from the block's, by [`copy_padded`]** —
/// a lane the block does not carry is silence. One loop for a host's signal and
/// for its side chain (TASK-361H), in both formats: an unfed key bus must not
/// replay the last key it was given.
pub fn copy_lanes(targets: &mut [Vec<f32>], sources: &[&[f32]], frames: usize) {
    for (index, target) in targets.iter_mut().enumerate() {
        copy_padded(
            target,
            sources.get(index).copied().unwrap_or_default(),
            frames,
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Errors
// ─────────────────────────────────────────────────────────────────────────────

/// What can go wrong with a device.
///
/// ⛔ **Every variant names something.** `prd.md` § 12 promises a device is
/// *"bypassed and reported by name"*; an error that cannot say which plugin or
/// which parameter cannot keep that promise.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum DeviceError {
    /// The plugin file is not where the project says it is.
    #[error("plugin not found: {0}")]
    NotFound(String),
    /// The file is there and is not a plugin, or is a plugin for another CPU.
    #[error("{path} could not be loaded as a plugin: {reason}")]
    NotLoadable {
        /// Where it was.
        path: String,
        /// What the loader said.
        reason: String,
    },
    /// The bundle loaded and does not contain the plugin the project wants.
    #[error("{bundle} does not contain a plugin with id {uid}")]
    NoSuchPlugin {
        /// The file.
        bundle: String,
        /// The id the project asked for.
        uid: String,
    },
    /// [`Device::process`] was called before [`Device::activate`].
    #[error("device is not activated")]
    NotActivated,
    /// The sample rate or block size could not describe a real stream.
    #[error("implausible activation: {0:?}")]
    ImplausibleActivation(Activation),
    /// The plugin refused the sample rate or block size it was offered.
    #[error("plugin refused activation at {sample_rate} Hz / {frames} frames")]
    ActivationRefused {
        /// What it was offered.
        sample_rate: f64,
        /// How many frames.
        frames: u32,
    },
    /// A parameter id the plugin does not have.
    #[error("no such parameter: {0}")]
    NoSuchParam(ParamId),
    /// A read-only parameter was written.
    #[error("parameter {0} is read-only")]
    ReadOnlyParam(ParamId),
    /// The plugin will not run with the channel counts it was offered.
    #[error("plugin refused the bus layout it was offered")]
    BusLayoutRefused,
    /// A state blob larger than [`MAX_STATE_BYTES`].
    #[error("state is {got} bytes, and the limit is {MAX_STATE_BYTES}")]
    StateTooLarge {
        /// How big it claimed to be.
        got: usize,
    },
    /// The plugin rejected a state blob it was given.
    #[error("plugin refused the saved state")]
    StateRefused,
    /// ⛔ The sandbox died. FR-042: grey the card out, keep the name and state.
    #[error("the plugin's sandbox exited: {0}")]
    Crashed(String),
    /// ⛔⛔ **THE PLUGIN HAS NO WINDOW OF ITS OWN, AND THAT IS NOT A CRASH.**
    ///
    /// ▶ **This used to be `Crashed`**, whose message is *"the plugin's sandbox
    /// exited"* and whose meaning to the host is *the device is dead — grey it
    /// out*. ⚠ So asking a perfectly healthy plugin for an editor it does not
    /// have **destroyed the producer's loaded plugin**. A refusal is an answer,
    /// not a death.
    #[error("{0}")]
    NoEditor(String),
    /// ⛔ The sandbox is alive and stopped answering — `prd.md` § 12's hang.
    #[error("the plugin did not answer within {millis} ms")]
    TimedOut {
        /// How long the watchdog waited.
        millis: u64,
    },
}

impl DeviceError {
    /// ⚠ **A watchdog that waited `waited` and heard nothing**, in the
    /// milliseconds [`Self::TimedOut`] names — saturating, never a wrapped cast.
    #[must_use]
    pub fn timed_out(waited: std::time::Duration) -> Self {
        Self::TimedOut {
            millis: u64::try_from(waited.as_millis()).unwrap_or(u64::MAX),
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// The device itself
// ─────────────────────────────────────────────────────────────────────────────

/// What a device is, before it is loaded.
///
/// ⚠ Separate from [`wavelyne_project::track::PluginIdentity`], which is what the
/// **file** stores. This is what the *scan* found: everything the identity has,
/// plus the things that are true of this machine right now and must never be
/// written into a project — where the file is, and what it can do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct DeviceDescriptor {
    /// Enough to find it again, and to name it when it is gone.
    pub identity: wavelyne_project::track::PluginIdentity,
    /// Which format it speaks.
    pub format: PluginFormat,
    /// Where it is on **this** machine.
    ///
    /// ⛔ **Never written into a `.wavelyne` file.** A path is a fact about one
    /// computer; a project that carries one opens with a broken device on every
    /// other machine, and the same mistake was already paid for once with
    /// `AudioSource.path` at Phase Gate 4.
    pub path: String,
    /// What it consumes and produces.
    pub domain: wavelyne_project::track::Domain,
    /// Whether it can show a window of its own.
    pub has_editor: bool,
    /// ⛔ **Plain producer English, and the browser searches it** — empty for a
    /// hosted plugin, which only ever tells a host its name.
    ///
    /// ▶ `build-audio-midi-prompts.md` § 1: *"the search index over that column
    /// is not optional — it is the only thing making an evocative name usable,
    /// and shipping the names without it makes the whole set worse than generic
    /// ones."* `Wavelyne Compressor` is a compressor and nothing about the word says so; a
    /// producer who types "compressor" has to find it.
    ///
    /// ⚠ `serde(default)`, so a plugin cache written before this field existed
    /// still reads — and an empty string is exactly right for what is in one.
    #[serde(default)]
    pub what_it_is: String,
}

/// Which plugin format a device speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum PluginFormat {
    /// One of Wavelyne's own — Phase 7.
    Stock,
    /// A hosted CLAP.
    Clap,
    /// A hosted VST 3.
    Vst3,
}

impl PluginFormat {
    /// The badge text the device rack shows.
    ///
    /// ⛔ **Not translated, and that is deliberate.** "VST3" and "CLAP" are
    /// names of formats, not English words; a localised badge would be a
    /// different name for the same thing in eighteen catalogues.
    #[must_use]
    pub const fn badge(self) -> &'static str {
        match self {
            Self::Stock => "STOCK",
            Self::Clap => "CLAP",
            Self::Vst3 => "VST3",
        }
    }

    /// The file extension a plugin of this format has.
    #[must_use]
    pub const fn extension(self) -> Option<&'static str> {
        match self {
            Self::Stock => None,
            Self::Clap => Some("clap"),
            Self::Vst3 => Some("vst3"),
        }
    }
}

/// ⛔ **The one interface. TASK-066.**
///
/// A stock device (Phase 7) implements it directly. A hosted plugin implements
/// it through [`crate::sandbox`], where every method is a message to another
/// process — which is why every method that can fail returns a
/// [`DeviceError`] rather than panicking, and why [`Self::process`] is the only
/// one that does not: on the audio path there is nothing useful to do with an
/// error except render silence, and deciding that per-implementation is how one
/// of them ends up returning `?` from a callback.
///
/// ⚠ **It does NOT require `Send`, and that is a fact about CLAP rather than a
/// looseness.** `clack_host::plugin::PluginInstance` is `!Send` because CLAP's
/// thread model puts a plugin instance on the main thread and keeps it there.
/// The implementations that face the audio graph — [`crate::sandbox::Sandbox`]
/// and Phase 7's stock devices — are `Send`, and the graph asks for
/// `Box<dyn Device + Send>` where it needs one. Putting the bound here instead
/// would have made the whole of [`crate::clap`] unimplementable.
pub trait Device {
    /// What it is.
    fn descriptor(&self) -> &DeviceDescriptor;

    /// Prepare to run at this sample rate and block size.
    ///
    /// ⛔ Called off the audio thread, always. Both formats allocate here.
    ///
    /// # Errors
    /// [`DeviceError::ImplausibleActivation`] for values that cannot describe a
    /// stream, [`DeviceError::ActivationRefused`] when the plugin says no.
    fn activate(&mut self, activation: Activation) -> Result<(), DeviceError>;

    /// Stop running. Idempotent — deactivating a device twice is not an error.
    fn deactivate(&mut self);

    /// Whether [`Self::activate`] has been called and [`Self::deactivate`] has
    /// not.
    fn is_active(&self) -> bool;

    /// Every parameter, in the plugin's own order.
    fn params(&self) -> &[ParamInfo];

    /// One parameter's current value, normalised.
    ///
    /// # Errors
    /// [`DeviceError::NoSuchParam`] for an id the plugin does not have.
    fn param_value(&self, id: ParamId) -> Result<f64, DeviceError>;

    /// Set one parameter, normalised.
    ///
    /// ⚠ For a change that must land at an exact frame, use
    /// [`Event::ParamValue`] in the block instead. This is the gesture path —
    /// a knob turned by hand, a preset loaded — and it applies at the next
    /// block boundary.
    ///
    /// # Errors
    /// [`DeviceError::NoSuchParam`], or [`DeviceError::ReadOnlyParam`].
    fn set_param(&mut self, id: ParamId, normalized: f64) -> Result<(), DeviceError>;

    /// How the plugin would write a value — `"-6.0 dB"`, `"Sawtooth"`.
    ///
    /// ⚠ Returns `None` when the plugin has no opinion, and the caller then
    /// formats the plain value with the unit itself. A host that invented the
    /// text would show a different number from the plugin's own window.
    ///
    /// ⛔ **`&mut self`, and that is not an accident.** For a sandboxed plugin
    /// this is a request and a response across a pipe. A `&self` signature
    /// would force an interior lock, and a lock on a *read* is a lock the audio
    /// path can end up waiting behind — see [`crate::sandbox`].
    fn format_param(&mut self, id: ParamId, normalized: f64) -> Option<String>;

    /// The delay the device introduces, in frames at the active sample rate.
    ///
    /// ⛔ **Read after every activation and after every state load**, because
    /// both can change it — a plugin in linear-phase mode reports a different
    /// latency from the same plugin in minimum-phase. TASK-072 compensates it.
    fn latency_samples(&self) -> u32;

    /// Every bus it has.
    fn bus_layout(&self) -> &BusLayout;

    /// Ask for a different channel layout.
    ///
    /// # Errors
    /// [`DeviceError::BusLayoutRefused`] when the plugin will not run that way.
    fn set_bus_layout(&mut self, layout: &BusLayout) -> Result<(), DeviceError>;

    /// The plugin's own opaque state.
    ///
    /// ⛔ **`&mut self` for the same reason [`Self::format_param`] is**, and
    /// because both formats mutate to produce it: VST 3 writes into a stream
    /// the host provides and CLAP calls into the plugin's own save.
    ///
    /// # Errors
    /// [`DeviceError::StateTooLarge`] if the plugin produced more than
    /// [`MAX_STATE_BYTES`], [`DeviceError::Crashed`] if it died saving.
    fn save_state(&mut self) -> Result<Vec<u8>, DeviceError>;

    /// Give the plugin a state it wrote earlier.
    ///
    /// # Errors
    /// [`DeviceError::StateTooLarge`] before anything is allocated,
    /// [`DeviceError::StateRefused`] when the plugin will not take it.
    fn load_state(&mut self, state: &[u8]) -> Result<(), DeviceError>;

    /// ⛔ **Render one block.**
    ///
    /// ⛔ **Infallible by signature, and that is the design.** There is nothing
    /// useful an audio callback can do with a `Result`; what it can do is
    /// render silence and let the supervisor notice. A sandboxed device that has
    /// died answers by silencing its outputs and reporting through
    /// [`Self::fault`].
    fn process(&mut self, block: &mut ProcessBlock<'_, '_>);

    /// ⛔ **What went wrong, if anything has** — FR-042's greyed-out card.
    ///
    /// ⚠ Checked by the supervisor between blocks, never inside `process`. Once
    /// set it stays set until the device is reloaded, so a card that has greyed
    /// out does not flicker back on the next block that happened not to fail.
    fn fault(&self) -> Option<DeviceError>;
}

#[cfg(test)]
mod pending_tests {
    use super::{ParamId, PendingParams};

    /// ⛔ **The newest value of a parameter wins, and a sweep is one entry.**
    #[test]
    fn a_sweep_on_one_knob_is_one_pending_value() {
        let mut pending = PendingParams::with_capacity(4);
        for step in 0..1_000_u32 {
            assert!(pending.set(ParamId(3), f64::from(step)));
        }
        assert_eq!(pending.len(), 1);
        let mut seen = Vec::new();
        pending.drain(|id, value| seen.push((id, value)));
        assert_eq!(seen, vec![(ParamId(3), 999.0)]);
        assert!(pending.is_empty());
    }

    /// ⛔ **Bounded: a parameter past the capacity is counted, never grown
    /// into** — and the ones already queued survive.
    #[test]
    fn a_full_queue_counts_what_it_refuses_rather_than_growing() {
        let mut pending = PendingParams::with_capacity(2);
        let reserved = pending.capacity();
        assert!(pending.set(ParamId(1), 0.1));
        assert!(pending.set(ParamId(2), 0.2));
        assert!(
            !pending.set(ParamId(3), 0.3),
            "a third parameter fits in two"
        );
        assert!(
            pending.set(ParamId(1), 0.9),
            "an existing one still updates"
        );
        assert_eq!(pending.dropped(), 1);
        assert_eq!(pending.capacity(), reserved, "the queue grew");
    }

    /// ⛔ **Draining keeps the allocation**, so the next value queued after a
    /// block is not a `malloc`.
    #[test]
    fn draining_gives_nothing_back_to_the_allocator() {
        let mut pending = PendingParams::with_capacity(8);
        pending.set(ParamId(1), 0.5);
        let before = pending.capacity();
        pending.drain(|_, _| {});
        pending.set(ParamId(2), 0.5);
        assert_eq!(pending.capacity(), before);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A device that adds a constant, so a test can tell its output from
    /// silence and from passthrough.
    struct Offset {
        descriptor: DeviceDescriptor,
        params: Vec<ParamInfo>,
        buses: BusLayout,
        value: f64,
        active: bool,
    }

    fn descriptor() -> DeviceDescriptor {
        DeviceDescriptor {
            identity: wavelyne_project::track::PluginIdentity {
                uid: "test.offset".into(),
                name: "Offset".into(),
                vendor: "Wavelyne".into(),
                version: "1".into(),
            },
            format: PluginFormat::Stock,
            path: String::new(),
            domain: wavelyne_project::track::Domain::Audio,
            has_editor: false,
            what_it_is: String::new(),
        }
    }

    fn param() -> ParamInfo {
        ParamInfo {
            id: ParamId(7),
            name: "Offset".into(),
            module: String::new(),
            unit: "".into(),
            min_plain: -1.0,
            max_plain: 1.0,
            default_normalized: 0.5,
            step_count: 0,
            flags: ParamFlags {
                automatable: true,
                ..ParamFlags::default()
            },
        }
    }

    impl Offset {
        fn new() -> Self {
            Self {
                descriptor: descriptor(),
                params: vec![param()],
                buses: BusLayout {
                    inputs: vec![BusInfo {
                        name: "In".into(),
                        channels: 2,
                        kind: BusKind::Main,
                        active: true,
                    }],
                    outputs: vec![BusInfo {
                        name: "Out".into(),
                        channels: 2,
                        kind: BusKind::Main,
                        active: true,
                    }],
                    note_inputs: 0,
                    note_outputs: 0,
                },
                value: 0.5,
                active: false,
            }
        }
    }

    impl Device for Offset {
        fn descriptor(&self) -> &DeviceDescriptor {
            &self.descriptor
        }
        fn activate(&mut self, activation: Activation) -> Result<(), DeviceError> {
            if !activation.is_plausible() {
                return Err(DeviceError::ImplausibleActivation(activation));
            }
            self.active = true;
            Ok(())
        }
        fn deactivate(&mut self) {
            self.active = false;
        }
        fn is_active(&self) -> bool {
            self.active
        }
        fn params(&self) -> &[ParamInfo] {
            &self.params
        }
        fn param_value(&self, id: ParamId) -> Result<f64, DeviceError> {
            if id == ParamId(7) {
                Ok(self.value)
            } else {
                Err(DeviceError::NoSuchParam(id))
            }
        }
        fn set_param(&mut self, id: ParamId, normalized: f64) -> Result<(), DeviceError> {
            if id == ParamId(7) {
                self.value = normalized.clamp(0.0, 1.0);
                Ok(())
            } else {
                Err(DeviceError::NoSuchParam(id))
            }
        }
        fn format_param(&mut self, _id: ParamId, _normalized: f64) -> Option<String> {
            None
        }
        fn latency_samples(&self) -> u32 {
            0
        }
        fn bus_layout(&self) -> &BusLayout {
            &self.buses
        }
        fn set_bus_layout(&mut self, _layout: &BusLayout) -> Result<(), DeviceError> {
            Err(DeviceError::BusLayoutRefused)
        }
        fn save_state(&mut self) -> Result<Vec<u8>, DeviceError> {
            Ok(self.value.to_le_bytes().to_vec())
        }
        fn load_state(&mut self, state: &[u8]) -> Result<(), DeviceError> {
            let bytes: [u8; 8] = state.try_into().map_err(|_| DeviceError::StateRefused)?;
            self.value = f64::from_le_bytes(bytes);
            Ok(())
        }
        fn process(&mut self, block: &mut ProcessBlock<'_, '_>) {
            if !self.active {
                block.silence_outputs();
                return;
            }
            for event in block.events_in {
                if let Event::ParamValue { id, normalized, .. } = *event {
                    if id == ParamId(7) {
                        self.value = normalized;
                    }
                }
            }
            let offset = self.params[0].to_plain(self.value) as f32;
            let frames = block.frames;
            for (index, channel) in block.outputs.iter_mut().enumerate() {
                for frame in 0..frames.min(channel.len()) {
                    let input = block
                        .inputs
                        .get(index)
                        .and_then(|slice| slice.get(frame))
                        .copied()
                        .unwrap_or(0.0);
                    channel[frame] = input + offset;
                }
            }
        }
        fn fault(&self) -> Option<DeviceError> {
            None
        }
    }

    fn run(device: &mut dyn Device, input: &[f32], events: &[Event]) -> Vec<f32> {
        let mut output = vec![0.0_f32; input.len()];
        let mut events_out = EventList::new();
        {
            let inputs: [&[f32]; 1] = [input];
            let mut out_slices: [&mut [f32]; 1] = [&mut output];
            let mut block = ProcessBlock {
                frames: input.len(),
                inputs: &inputs,
                key: &[],
                outputs: &mut out_slices,
                events_in: events,
                events_out: &mut events_out,
                transport: TransportInfo::default(),
            };
            device.process(&mut block);
        }
        output
    }

    #[test]
    fn normalised_and_plain_are_inverses() {
        let info = param();
        for step in 0..=10 {
            let normalized = f64::from(step) / 10.0;
            let plain = info.to_plain(normalized);
            assert!((info.to_normalized(plain) - normalized).abs() < 1e-12);
        }
    }

    #[test]
    fn a_degenerate_range_does_not_produce_a_nan() {
        let info = ParamInfo {
            min_plain: 1.0,
            max_plain: 1.0,
            ..param()
        };
        assert!(info.to_plain(0.5).is_finite());
        assert!(info.to_normalized(1.0).is_finite());
    }

    #[test]
    fn an_inactive_device_renders_silence_rather_than_the_previous_block() {
        let mut device = Offset::new();
        let output = run(&mut device, &[1.0, 1.0, 1.0, 1.0], &[]);
        assert_eq!(output, vec![0.0; 4]);
    }

    #[test]
    fn activation_is_refused_for_values_that_are_not_a_stream() {
        let mut device = Offset::new();
        let bad = Activation {
            sample_rate: 0.0,
            max_block_frames: 512,
        };
        assert_eq!(
            device.activate(bad),
            Err(DeviceError::ImplausibleActivation(bad))
        );
        assert!(!device.is_active());
    }

    #[test]
    fn a_parameter_event_lands_inside_the_block() {
        let mut device = Offset::new();
        device
            .activate(Activation {
                sample_rate: 48_000.0,
                max_block_frames: 512,
            })
            .expect("plausible");
        let output = run(
            &mut device,
            &[0.0; 4],
            &[Event::ParamValue {
                sample_offset: 0,
                id: ParamId(7),
                normalized: 1.0,
            }],
        );
        // Normalised 1.0 over −1..1 is +1.0.
        assert_eq!(output, vec![1.0; 4]);
    }

    #[test]
    fn state_round_trips() {
        let mut device = Offset::new();
        device.set_param(ParamId(7), 0.25).expect("param exists");
        let saved = device.save_state().expect("saves");
        device.set_param(ParamId(7), 0.9).expect("param exists");
        device.load_state(&saved).expect("loads");
        assert!((device.param_value(ParamId(7)).expect("param exists") - 0.25).abs() < 1e-12);
    }

    #[test]
    fn an_unknown_parameter_names_itself() {
        let device = Offset::new();
        let error = device.param_value(ParamId(99)).expect_err("no such param");
        assert!(error.to_string().contains("#99"), "{error}");
    }

    #[test]
    fn passthrough_is_unity_and_clears_the_channels_with_no_input() {
        let input = [0.5_f32, -0.25, 0.75, 1.0];
        let mut left = vec![9.0_f32; 4];
        let mut right = vec![9.0_f32; 4];
        let mut events_out = EventList::new();
        let inputs: [&[f32]; 1] = [&input];
        let mut out_slices: [&mut [f32]; 2] = [&mut left, &mut right];
        let mut block = ProcessBlock {
            frames: 4,
            inputs: &inputs,
            key: &[],
            outputs: &mut out_slices,
            events_in: &[],
            events_out: &mut events_out,
            transport: TransportInfo::default(),
        };
        block.passthrough();
        assert_eq!(left, input.to_vec());
        assert_eq!(
            right,
            vec![0.0; 4],
            "an output with no input must be silent"
        );
    }

    #[test]
    fn silencing_does_not_touch_the_scratch_past_the_block() {
        let mut channel = vec![9.0_f32; 8];
        let mut events_out = EventList::new();
        let mut out_slices: [&mut [f32]; 1] = [&mut channel];
        let mut block = ProcessBlock {
            frames: 4,
            inputs: &[],
            key: &[],
            outputs: &mut out_slices,
            events_in: &[],
            events_out: &mut events_out,
            transport: TransportInfo::default(),
        };
        block.silence_outputs();
        assert_eq!(channel, vec![0.0, 0.0, 0.0, 0.0, 9.0, 9.0, 9.0, 9.0]);
    }

    #[test]
    fn the_event_list_counts_what_it_drops_rather_than_growing() {
        let mut list = EventList::new();
        for index in 0..(MAX_BLOCK_EVENTS + 3) {
            let accepted = list.push(Event::ParamValue {
                sample_offset: 0,
                id: ParamId(1),
                normalized: 0.0,
            });
            assert_eq!(accepted, index < MAX_BLOCK_EVENTS);
        }
        assert_eq!(list.len(), MAX_BLOCK_EVENTS);
        assert_eq!(list.overflowed(), 3);
    }

    #[test]
    fn clearing_keeps_the_overflow_count() {
        let mut list = EventList::new();
        for _ in 0..(MAX_BLOCK_EVENTS + 1) {
            list.push(Event::NoteChoke {
                sample_offset: 0,
                channel: 0,
                key: 60,
            });
        }
        list.clear();
        assert!(list.is_empty());
        assert_eq!(
            list.overflowed(),
            1,
            "a counter that resets every block can only ever report none"
        );
    }

    #[test]
    fn sorting_is_stable_so_last_one_wins_still_means_something() {
        let mut list = EventList::new();
        list.push(Event::ParamValue {
            sample_offset: 8,
            id: ParamId(1),
            normalized: 0.1,
        });
        list.push(Event::ParamValue {
            sample_offset: 0,
            id: ParamId(1),
            normalized: 0.2,
        });
        list.push(Event::ParamValue {
            sample_offset: 0,
            id: ParamId(1),
            normalized: 0.3,
        });
        list.sort();
        let offsets: Vec<u32> = list.as_slice().iter().map(Event::sample_offset).collect();
        assert_eq!(offsets, vec![0, 0, 8]);
        match list.as_slice()[1] {
            Event::ParamValue { normalized, .. } => assert!((normalized - 0.3).abs() < 1e-12),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_domain_is_derived_from_the_ports_rather_than_declared() {
        use wavelyne_project::track::Domain;
        let audio = BusLayout {
            inputs: vec![BusInfo {
                name: "In".into(),
                channels: 2,
                kind: BusKind::Main,
                active: true,
            }],
            outputs: vec![BusInfo {
                name: "Out".into(),
                channels: 2,
                kind: BusKind::Main,
                active: true,
            }],
            note_inputs: 0,
            note_outputs: 0,
        };
        assert_eq!(audio.domain(), Domain::Audio);

        let instrument = BusLayout {
            inputs: Vec::new(),
            note_inputs: 1,
            ..audio.clone()
        };
        assert_eq!(instrument.domain(), Domain::Instrument);

        let note_device = BusLayout {
            inputs: Vec::new(),
            outputs: Vec::new(),
            note_inputs: 1,
            note_outputs: 1,
        };
        assert_eq!(note_device.domain(), Domain::Note);
    }

    #[test]
    fn an_implausible_channel_count_is_refused_before_it_is_allocated_for() {
        let layout = BusLayout {
            inputs: vec![BusInfo {
                name: "In".into(),
                channels: 65_535,
                kind: BusKind::Main,
                active: true,
            }],
            outputs: Vec::new(),
            note_inputs: 0,
            note_outputs: 0,
        };
        assert!(!layout.is_plausible());
    }

    #[test]
    fn the_badge_is_the_format_name_and_not_a_translated_word() {
        assert_eq!(PluginFormat::Vst3.badge(), "VST3");
        assert_eq!(PluginFormat::Clap.badge(), "CLAP");
        assert_eq!(PluginFormat::Clap.extension(), Some("clap"));
        assert_eq!(PluginFormat::Stock.extension(), None);
    }
    /// ⛔⛔ **A NOTE'S OWN EXPRESSION, IN EACH FORMAT'S UNITS** — TASK-618: CLAP's as they
    /// are, VST 3's tuning over ±120 semitones normalised, and a NaN at rest.
    #[test]
    fn a_notes_own_expression_lands_in_each_formats_units() {
        use NoteExpressionKind::{Brightness, Pan, Pressure, Tuning};
        assert_eq!(Tuning.vst3_normalized(0.0), 0.5, "in tune is the middle");
        assert_eq!(Tuning.vst3_normalized(12.0), 0.5 + 12.0 / 240.0);
        assert_eq!(Tuning.vst3_normalized(-120.0), 0.0);
        assert_eq!(
            Tuning.vst3_normalized(500.0),
            1.0,
            "past the range is its end"
        );
        assert_eq!(Pan.vst3_normalized(0.25), 0.25);
        assert_eq!(
            Brightness.vst3_normalized(f64::NAN),
            0.5,
            "a NaN is the timbre at rest"
        );
        assert_eq!(Pressure.clamp(f64::NAN), 0.0);
        assert_eq!(Pressure.clamp(2.0), 1.0);
        assert_eq!(Tuning.clamp(-0.5), -0.5);
        for kind in NoteExpressionKind::ALL {
            assert_eq!(NoteExpressionKind::from_wire(kind.wire()), Some(kind));
            assert_eq!(kind.clamp(kind.rest()), kind.rest());
        }
        assert_eq!(NoteExpressionKind::from_wire(0), None);
        assert_eq!(NoteExpressionKind::from_wire(5), None);
    }

    /// ⛔ **A note's own pressure is MIDI's poly aftertouch for a MIDI-only CLAP; the other
    /// three have no MIDI 1.0 form and are left out** — TASK-618.
    #[test]
    fn only_a_notes_pressure_has_a_midi_form() {
        let expression = |kind, value| Event::NoteExpression {
            sample_offset: 3,
            channel: 2,
            key: 61,
            kind,
            value,
        };
        assert_eq!(
            expression(NoteExpressionKind::Pressure, 1.0).poly_pressure_bytes(),
            Some([0xA2, 61, 127])
        );
        assert_eq!(
            expression(NoteExpressionKind::Pressure, f64::NAN).poly_pressure_bytes(),
            Some([0xA2, 61, 0])
        );
        for kind in [
            NoteExpressionKind::Brightness,
            NoteExpressionKind::Tuning,
            NoteExpressionKind::Pan,
        ] {
            assert_eq!(
                expression(kind, 0.7).poly_pressure_bytes(),
                None,
                "{kind:?}"
            );
        }
        // ⚠ Never a wheel: a note's own pressure is not the channel's.
        let pressure = expression(NoteExpressionKind::Pressure, 0.5);
        assert_eq!(pressure.midi_bytes(), None);
        assert_eq!(pressure.vst3_controller(), None);
        assert_eq!(pressure.sample_offset(), 3);
    }

    /// ⛔⛔ **THE TRACK'S WHEELS AS A PLUGIN TAKES THEM** — TASK-381: as MIDI's
    /// own bytes for a CLAP, and as `IMidiMapping`'s controller numbers for a
    /// VST 3.
    #[test]
    fn the_wheels_translate_to_midi_bytes_and_vst3_controller_numbers() {
        let bend = |value| Event::PitchBend {
            sample_offset: 0,
            channel: 0,
            value,
        };
        assert_eq!(bend(0.0).midi_bytes(), Some([0xE0, 0x00, 0x40]), "centre");
        assert_eq!(bend(1.0).midi_bytes(), Some([0xE0, 0x7F, 0x7F]), "full up");
        assert_eq!(
            bend(-1.0).midi_bytes(),
            Some([0xE0, 0x00, 0x00]),
            "full down"
        );
        assert_eq!(
            bend(f64::NAN).midi_bytes(),
            Some([0xE0, 0x00, 0x40]),
            "a NaN bends nothing"
        );
        let wheel = Event::Controller {
            sample_offset: 0,
            channel: 2,
            controller: 1,
            value: 1.0,
        };
        assert_eq!(wheel.midi_bytes(), Some([0xB2, 1, 127]));
        let pressure = Event::ChannelPressure {
            sample_offset: 0,
            channel: 0,
            value: 0.5,
        };
        assert_eq!(pressure.midi_bytes(), Some([0xD0, 64, 0]));

        assert_eq!(wheel.vst3_controller(), Some((1, 1.0)));
        assert_eq!(pressure.vst3_controller(), Some((VST3_AFTERTOUCH, 0.5)));
        // ⛔ R3-7: the wheel's fourteen bits over 16,383 — the centre, 8,192,
        // is a hair over a half, as MIDI has it (this read 0.5 when the
        // wheel was a second scale; see
        // `every_wheel_position_reaches_a_plugin_as_the_wheel_it_was`).
        assert_eq!(
            bend(0.0).vst3_controller(),
            Some((VST3_PITCH_BEND, 8_192.0 / 16_383.0))
        );
        assert_eq!(bend(-1.0).vst3_controller(), Some((VST3_PITCH_BEND, 0.0)));
        assert_eq!(bend(1.0).vst3_controller(), Some((VST3_PITCH_BEND, 1.0)));
        let note = Event::NoteOn {
            sample_offset: 0,
            channel: 0,
            key: 60,
            velocity: 1.0,
        };
        assert_eq!(note.midi_bytes(), None);
        assert_eq!(note.vst3_controller(), None);
    }

    /// ⛔⛔ **EVERY WHEEL POSITION REACHES A PLUGIN AS THE WHEEL IT WAS** —
    /// R3-7, the M3 review of 2026-10-31.
    ///
    /// ▶ The door reads a bend as `(raw − 8192) / 8192` and this wrote it back
    /// as `round((v + 1) / 2 × 16383)` — two scales — so a wheel pushed full up
    /// reached a CLAP as `0x7E 0x7F` and a VST 3 as 0.99994, and positions all
    /// along the wheel landed a step off. ⛔ All 16,384 positions, at three
    /// ranges, through the door's own arithmetic (`wavelyne_audio::midi`'s
    /// `bend` and `graph::note_message`, held to it by
    /// `every_wheel_position_reaches_a_device_on_the_wheels_own_scale`), and
    /// the `f64` `src-tauri`'s `hosting::as_event` makes of it: MIDI's bytes
    /// for a CLAP, and `kPitchBend` at `raw / 16,383` for a VST 3.
    #[test]
    fn every_wheel_position_reaches_a_plugin_as_the_wheel_it_was() {
        let mut parted = Vec::new();
        for range in [2_u8, 12, 48] {
            for raw in 0..16_384_u16 {
                let bytes = [
                    0xE0,
                    u8::try_from(raw & 0x7F).unwrap_or(0),
                    u8::try_from(raw >> 7).unwrap_or(0),
                ];
                // ⚠ The door: the wheel in semitones, then where it is.
                let normalised = (f32::from(raw) - 8_192.0) / 8_192.0;
                let semitones = normalised * f32::from(range);
                let position = (semitones / f32::from(range)).clamp(-1.0, 1.0);
                let event = Event::PitchBend {
                    sample_offset: 0,
                    channel: 0,
                    value: f64::from(position),
                };
                let vst3 = event.vst3_controller();
                if event.midi_bytes() != Some(bytes)
                    || vst3 != Some((VST3_PITCH_BEND, f64::from(raw) / 16_383.0))
                {
                    parted.push(format!(
                        "±{range} at {raw}: {:?} and {vst3:?}",
                        event.midi_bytes()
                    ));
                }
            }
        }
        assert!(
            parted.is_empty(),
            "⛔ {} wheel positions reached a plugin somewhere else, first {:?}",
            parted.len(),
            parted.iter().take(4).collect::<Vec<_>>()
        );
    }
}

#[cfg(test)]
mod transport_tests {
    use super::TransportInfo;

    fn at(beats: f64, numerator: u16, denominator: u16) -> TransportInfo {
        TransportInfo {
            playing: true,
            recording: false,
            looping: false,
            position_beats: beats,
            position_seconds: 0.0,
            tempo: 120.0,
            time_sig_numerator: numerator,
            time_sig_denominator: denominator,
            loop_start_beats: 0.0,
            loop_end_beats: 0.0,
            loop_start_seconds: 0.0,
            loop_end_seconds: 0.0,
        }
    }

    /// ⛔ **A bar does not always start at zero**, and `barPositionMusic` and
    /// CLAP's `bar_start` both said it did.
    ///
    /// ⚠ In 7/8 a bar is three and a half beats, not seven — the denominator
    /// scales, because a beat is a quarter note.
    #[test]
    fn the_bar_starts_where_the_meter_says_it_does() {
        assert!(
            (at(9.5, 4, 4).bar_start_beats() - 8.0).abs() < 1e-9,
            "bar 3 of four-four"
        );
        assert!(
            (at(4.0, 7, 8).bar_start_beats() - 3.5).abs() < 1e-9,
            "bar 2 of seven-eight"
        );
        assert!(
            (at(1.0, 4, 4).bar_start_beats() - 0.0).abs() < 1e-9,
            "still in the first bar"
        );
    }

    /// ⛔ **And the bar NUMBER counts with it**, which CLAP sends as an integer.
    #[test]
    fn the_bar_number_counts_from_zero() {
        assert_eq!(at(0.0, 4, 4).bar_number(), 0);
        assert_eq!(at(9.5, 4, 4).bar_number(), 2, "bar 3, counting from zero");
        assert_eq!(at(4.0, 7, 8).bar_number(), 1);
    }

    /// ⛔⛔ **A METER OF NO BEATS IS AN INFINITE LOOP IN EVERY BAR SUM.**
    ///
    /// ⚠ `Context::time_sig` is a bare tuple that has never been through
    /// `TimeSignature::new`'s clamps, so this end has to defend itself. A
    /// non-finite position is the same class.
    #[test]
    fn a_nonsense_meter_answers_zero_rather_than_dividing() {
        assert!(at(4.0, 0, 4).beats_per_bar().is_none());
        assert!(at(4.0, 4, 0).beats_per_bar().is_none());
        assert!((at(4.0, 0, 4).bar_start_beats() - 0.0).abs() < f64::EPSILON);
        assert_eq!(at(4.0, 0, 4).bar_number(), 0);
        assert!((at(f64::NAN, 4, 4).bar_start_beats() - 0.0).abs() < f64::EPSILON);
        assert_eq!(at(f64::INFINITY, 4, 4).bar_number(), 0);
    }
}
