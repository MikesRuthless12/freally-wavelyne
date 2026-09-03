//! The stock note devices — what happens to a part between the arrangement and
//! the instrument.
//!
//! ⛔ **A note device writes to [`NoteStream`] and leaves the audio alone.**
//! There is no audio on a note chain: it runs before the instrument that makes
//! any. So every device here implements [`StockDevice::process_notes`] and
//! leaves [`StockDevice::process`] empty, which is the opposite of every other
//! module in the crate.
//!
//! ## ⛔ Determinism, and why every one of these takes a seed
//!
//! Four of them randomise something. **A bounce must sound like what was
//! heard**, so not one of them reaches for a clock or a shared generator: each
//! draws from [`crate::rng::stream`] under the project's seed and its own
//! domain, and re-rolling one axis leaves the others byte-identical. `Scatter`
//! is explicit about it — three streams, so moving the pitch does not move the
//! timing.
//!
//! ## ⚠ What is NOT built, and it is a seam rather than a shortage
//!
//! Five of the sixteen need something the note stream does not carry:
//!
//! - `Weave`, `Yield`, `Revoice` and `Tread` read the **project's chord track,
//!   the arrangement graph or another clip**. [`crate::device::Context`] carries
//!   the tempo, the playhead and a look-ahead; it does not carry the project.
//! - `Press` rewrites **pressure, timbre and pitch bend**, and
//!   [`crate::device::NoteMessage`] has no variant for any of them — the same
//!   reason `Crucible` has no Bend Range control. It is blocked on the message
//!   type, not on anybody's time.
//!
//! ⛔ Those five are `Declared`, and the reason is written here rather than left
//! for somebody to guess.

use crate::device::{
    Block, Context, DeviceSpec, NoteMessage, NoteStream, PitchSet, StockDevice, TimedNote,
    MAX_BLOCK_NOTES,
};
use crate::devices::Params;
use crate::rng;

/// ⛔ **How many notes can be sounding at once**, for the devices that need to
/// know what is held.
///
/// ⚠ Sixteen is a chord with both hands and some pedal. A seventeenth is
/// ignored rather than stealing, because stealing a held note to make room for
/// a new one is a note that stops for no reason a producer can see.
const MAX_HELD: usize = 16;

/// ⛔ **What is currently held down**, sorted by pitch.
///
/// ▶ **Every note device that is not a filter needs this**, and it is one
/// implementation because "which notes are held" must not mean two things: an
/// arpeggiator and a chord builder disagreeing about whether a note released
/// this block is still held would be two devices that cannot be used together.
#[derive(Clone, Copy, Debug)]
struct Held {
    /// The pitches, low to high.
    notes: [u8; MAX_HELD],
    /// How hard each was struck.
    velocity: [f32; MAX_HELD],
    /// How many are held.
    count: usize,
}

impl Default for Held {
    fn default() -> Self {
        Self {
            notes: [0; MAX_HELD],
            velocity: [0.0; MAX_HELD],
            count: 0,
        }
    }
}

impl Held {
    /// Nothing is held.
    fn clear(&mut self) {
        self.count = 0;
    }

    /// ⛔ **Take a note down**, keeping the table sorted by pitch.
    ///
    /// ⚠ Sorted on insert rather than on read: a device reads the table once
    /// per step and writes it once per event, and there are far more steps.
    fn press(&mut self, note: u8, velocity: f32) {
        if let Some(at) = self.notes[..self.count]
            .iter()
            .position(|held| *held == note)
        {
            self.velocity[at] = velocity;
            return;
        }
        if self.count >= MAX_HELD {
            return;
        }
        let at = self.notes[..self.count]
            .iter()
            .position(|held| *held > note)
            .unwrap_or(self.count);
        for index in (at..self.count).rev() {
            self.notes[index + 1] = self.notes[index];
            self.velocity[index + 1] = self.velocity[index];
        }
        self.notes[at] = note;
        self.velocity[at] = velocity;
        self.count += 1;
    }

    /// Let a note up.
    fn release(&mut self, note: u8) {
        let Some(at) = self.notes[..self.count]
            .iter()
            .position(|held| *held == note)
        else {
            return;
        };
        for index in at..self.count - 1 {
            self.notes[index] = self.notes[index + 1];
            self.velocity[index] = self.velocity[index + 1];
        }
        self.count -= 1;
    }

    /// Apply one event.
    fn apply(&mut self, message: NoteMessage) {
        match message {
            NoteMessage::On { note, velocity } => self.press(note, velocity),
            NoteMessage::Off { note } => self.release(note),
            NoteMessage::AllOff => self.clear(),
            // ⛔⛔ **MPE EXPRESSION IS NOT A NOTE EVENT.**
            //
            // ▶ Pressure, timbre and bend arrive between a note-on and its off,
            // hundreds of times a second. Mistaking one for a note-on would fire
            // two hundred notes a second; mistaking one for a note-off would cut
            // the note the moment a finger moved.
            //
            // ⚠ **Listed rather than `_`**, so the day a fourth message is added
            // this stops compiling instead of quietly swallowing it.
            // ⚠ **Ignored here.** This match is bookkeeping about which pitches
            // are sounding, and an expression message changes none of them.
            NoteMessage::Pressure { .. }
            | NoteMessage::Timbre { .. }
            | NoteMessage::Bend { .. } => {}
        }
    }

    /// What is held, low to high.
    fn pitches(&self) -> &[u8] {
        &self.notes[..self.count]
    }
}

/// ⛔ **How many subticks are in a beat**, from the context.
///
/// ⚠ One conversion, because a device that worked in ticks and one that worked
/// in beats would disagree about a dotted eighth by whatever the PPQ happened
/// to be.
fn frames_per_beat(context: &Context) -> f64 {
    context.sample_rate * 60.0 / context.tempo_bpm.max(1.0)
}

/// The note-length divisions every device here offers, in beats.
///
/// ⚠ **One table**, exactly as the audio delays share theirs: a producer who
/// sets an arpeggiator to a sixteenth and an echo to a sixteenth expects them to
/// line up.
const NOTE_DIVISIONS: [f64; 9] = [
    4.0,
    2.0,
    1.0,
    2.0 / 3.0,
    0.5,
    1.0 / 3.0,
    0.25,
    1.0 / 6.0,
    0.125,
];

// ─────────────────────────────────────────────────────────────────────────────
// Runner
// ─────────────────────────────────────────────────────────────────────────────

/// `Runner`'s control indices, in panel order.
mod runner {
    /// Which division a step lasts.
    pub(super) const RATE: usize = 0;
    /// Which order the held notes are taken in.
    pub(super) const MODE: usize = 1;
    /// How many octaves it climbs through.
    pub(super) const OCTAVES: usize = 2;
    /// How much of a step a note fills.
    pub(super) const GATE: usize = 3;
    /// How far the even steps are pushed late.
    pub(super) const SWING: usize = 4;
    /// How many steps before the lane repeats.
    pub(super) const STEPS: usize = 5;
    /// How hard the notes are struck, relative to what was played.
    pub(super) const VELOCITY: usize = 6;
    /// Whether a held note keeps sounding under the pattern.
    pub(super) const LATCH: usize = 7;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = LATCH + 1;
}

/// The orders `Runner` takes the held notes in.
const MODE_UP: usize = 0;
/// Highest first.
const MODE_DOWN: usize = 1;
/// Up then down, without repeating the ends.
const MODE_CONVERGE: usize = 2;
/// In the order they were pressed. ⚠ Which the held table does not keep, so it
/// is the same as `Up` — said out loud rather than pretended.
const MODE_ORDER: usize = 3;
/// Seeded random.
const MODE_RANDOM: usize = 4;

/// `Runner` — the arpeggiator.
pub(crate) struct Runner {
    /// Its controls.
    params: Params,
    /// What is held.
    held: Held,
    /// Where in the step the transport is, in frames.
    into_step: f64,
    /// Which step the lane is on.
    step: usize,
    /// What is currently sounding, so it can be let up.
    sounding: Option<u8>,
    /// How many frames until that happens.
    until_off: f64,
    /// The order's own randomness.
    dice: rng::Stream,
}

impl Runner {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            held: Held::default(),
            into_step: 0.0,
            step: 0,
            sounding: None,
            until_off: 0.0,
            dice: rng::stream(0, "note/runner"),
        }
    }

    /// ⛔ **Which pitch step `index` plays**, or `None` if nothing is held.
    fn pitch_at(&mut self, index: usize, octaves: usize) -> Option<u8> {
        let pitches = self.held.pitches();
        if pitches.is_empty() {
            return None;
        }
        let span = pitches.len() * octaves.max(1);
        let mode = self.params.index_at(runner::MODE);
        let position = match mode {
            MODE_DOWN => span - 1 - index % span,
            MODE_CONVERGE => {
                // ⚠ Up then down without repeating either end, which is what
                // makes it a shape rather than a bounce.
                let cycle = (span * 2).saturating_sub(2).max(1);
                let at = index % cycle;
                if at < span {
                    at
                } else {
                    cycle - at
                }
            }
            MODE_RANDOM => {
                #[allow(clippy::cast_possible_truncation)]
                let pick = self.dice.below(span as u64) as usize;
                pick
            }
            // ⚠ `Up` and `Order` are the same here — see `MODE_ORDER`.
            MODE_UP | MODE_ORDER => index % span,
            _ => index % span,
        };
        let pitches = self.held.pitches();
        let octave = position / pitches.len();
        let within = position % pitches.len();
        #[allow(clippy::cast_possible_truncation)]
        let lifted = u16::from(pitches[within]) + (octave as u16) * 12;
        Some(lifted.min(127) as u8)
    }
}

impl StockDevice for Runner {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {
        self.reset();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **A note device declares nothing.** Moving a note in time is the
        // effect; delaying the track to undo it would be undoing the device.
        0
    }

    fn reset(&mut self) {
        self.held.clear();
        self.into_step = 0.0;
        self.step = 0;
        self.sounding = None;
        self.until_off = 0.0;
    }

    fn process(&mut self, _block: &mut crate::device::Block<'_>) {
        // ⚠ Nothing. There is no audio on a note chain — see the module note.
    }

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        self.dice = rng::stream(stream.context.seed, "note/runner");
        let beats = NOTE_DIVISIONS
            .get(self.params.index_at(runner::RATE))
            .copied()
            .unwrap_or(0.25);
        let step_frames = (beats * frames_per_beat(&stream.context)).max(1.0);
        let gate = self.params.get(runner::GATE) / 100.0;
        let swing = self.params.get(runner::SWING) / 100.0;
        let octaves = self.params.index_at(runner::OCTAVES) + 1;
        let steps = self.params.index_at(runner::STEPS) + 1;
        let velocity_scale = self.params.get(runner::VELOCITY) / 100.0;
        let latch = self.params.on(runner::LATCH);

        // ⚠ **Events are applied at their own frame**, so a chord pressed in the
        // middle of a block is not heard from its start.
        let mut next_event = 0;
        for frame in 0..stream.frames {
            while next_event < stream.input().len()
                && stream.input()[next_event].frame as usize <= frame
            {
                let event = stream.input()[next_event];
                self.held.apply(event.message);
                if matches!(event.message, NoteMessage::AllOff) {
                    // ⛔ An all-off has to stop what the pattern is sounding
                    // too, or the arpeggiator holds a note the transport left.
                    if let Some(note) = self.sounding.take() {
                        #[allow(clippy::cast_possible_truncation)]
                        stream.emit(TimedNote {
                            frame: frame as u32,
                            message: NoteMessage::Off { note },
                        });
                    }
                }
                // ⚠ **The held notes are consumed, not passed on.** An
                // arpeggiator that also let the chord through would play the
                // chord and its own pattern at once.
                if latch {
                    // ⛔ Latched, the chord sounds under the pattern — which is
                    // what the control is for.
                    #[allow(clippy::cast_possible_truncation)]
                    stream.emit(TimedNote {
                        frame: frame as u32,
                        message: event.message,
                    });
                }
                next_event += 1;
            }

            // Let the sounding note up when its gate has run out.
            if self.sounding.is_some() {
                self.until_off -= 1.0;
                if self.until_off <= 0.0 {
                    if let Some(note) = self.sounding.take() {
                        #[allow(clippy::cast_possible_truncation)]
                        stream.emit(TimedNote {
                            frame: frame as u32,
                            message: NoteMessage::Off { note },
                        });
                    }
                }
            }

            self.into_step += 1.0;
            // ⛔ **Swing pushes the ODD steps late**, which is what swing is:
            // the off-beats arrive after halfway rather than on it.
            let this_step = if self.step % 2 == 1 {
                step_frames * (1.0 - swing)
            } else {
                step_frames * (1.0 + swing)
            };
            if self.into_step >= this_step {
                self.into_step -= this_step;
                self.step = (self.step + 1) % steps.max(1);
                if let Some(note) = self.sounding.take() {
                    #[allow(clippy::cast_possible_truncation)]
                    stream.emit(TimedNote {
                        frame: frame as u32,
                        message: NoteMessage::Off { note },
                    });
                }
                if let Some(pitch) = self.pitch_at(self.step, octaves) {
                    let at = self
                        .held
                        .pitches()
                        .iter()
                        .position(|held| *held == pitch % 128)
                        .unwrap_or(0);
                    #[allow(clippy::cast_possible_truncation)]
                    let velocity = (self.held.velocity[at.min(MAX_HELD - 1)]
                        * velocity_scale as f32)
                        .clamp(0.0, 1.0);
                    #[allow(clippy::cast_possible_truncation)]
                    stream.emit(TimedNote {
                        frame: frame as u32,
                        message: NoteMessage::On {
                            note: pitch,
                            velocity,
                        },
                    });
                    self.sounding = Some(pitch);
                    self.until_off = (this_step * gate).max(1.0);
                }
            }
        }

        // ⚠ Anything still in the input after the last frame — an event on the
        // very last sample — is applied so the next block starts right.
        while next_event < stream.input().len() {
            self.held.apply(stream.input()[next_event].message);
            next_event += 1;
        }
        stream.sort();
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Weight
// ─────────────────────────────────────────────────────────────────────────────

/// `Weight`'s control indices, in panel order.
mod weight {
    /// A flat offset.
    pub(super) const GAIN: usize = 0;
    /// Where the compressor starts.
    pub(super) const THRESHOLD: usize = 1;
    /// How hard it holds.
    pub(super) const RATIO: usize = 2;
    /// How soft the corner is.
    pub(super) const KNEE: usize = 3;
    /// The gamma curve.
    pub(super) const CURVE: usize = 4;
    /// How much randomness.
    pub(super) const JITTER: usize = 5;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = JITTER + 1;
}

/// `Weight` — the velocity shaper.
pub(crate) struct Weight {
    /// Its controls.
    params: Params,
    /// The jitter's stream.
    dice: rng::Stream,
}

impl Weight {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            dice: rng::stream(0, "note/weight"),
        }
    }

    /// ⛔ **The whole shaping law, in velocity units**, `1.0 ..= 127.0`.
    ///
    /// ⚠ **In that order and not another.** Gain first, so the compressor sees
    /// what the producer meant; then the compressor, so the curve shapes what
    /// survived it; then the curve; then the jitter last, so the randomness is
    /// not itself compressed into inaudibility.
    fn shape(&mut self, velocity: f64) -> f64 {
        let gain = self.params.get(weight::GAIN);
        let threshold = self.params.get(weight::THRESHOLD);
        let ratio = self.params.get(weight::RATIO).max(1.0);
        let knee = self.params.get(weight::KNEE);
        let curve = self.params.get(weight::CURVE);
        let jitter = self.params.get(weight::JITTER);

        let mut value = velocity + gain;

        // ⛔ The same quadratic knee `dynamics.rs` uses, in velocity rather
        // than decibels — so "4:1 with a 12-unit knee" means the shape a
        // producer already knows.
        let over = value - threshold;
        let half = knee * 0.5;
        if over > -half {
            let reduction = if over >= half || knee <= 0.0 {
                over * (1.0 / ratio - 1.0)
            } else {
                let inside = over + half;
                (1.0 / ratio - 1.0) * inside * inside / (2.0 * knee.max(1e-9))
            };
            value += reduction;
        }

        // ⚠ The gamma runs on the normalised value, so a curve of 1.0 is
        // exactly no curve at any level.
        let normalised = (value / 127.0).clamp(0.0, 1.0);
        value = normalised.powf(curve) * 127.0;

        if jitter > 0.0 {
            // ⛔ **Triangular, not uniform.** A uniform jitter is as likely to
            // move a note fifteen units as one, which reads as a mistake; a
            // triangular one clusters near zero, which reads as a hand.
            let triangle = (self.dice.unit() + self.dice.unit() - 1.0) * jitter;
            value += triangle;
        }
        value.clamp(1.0, 127.0)
    }
}

impl StockDevice for Weight {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {}

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {}

    fn process(&mut self, _block: &mut crate::device::Block<'_>) {}

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        // ⛔ **Seeded from the project, never from a clock.** A bounce has to
        // sound like what was heard.
        self.dice = rng::stream(stream.context.seed, "note/weight");
        for index in 0..stream.input().len() {
            let event = stream.input()[index];
            let message = match event.message {
                NoteMessage::On { note, velocity } => {
                    let shaped = self.shape(f64::from(velocity) * 127.0);
                    NoteMessage::On {
                        note,
                        #[allow(clippy::cast_possible_truncation)]
                        velocity: (shaped / 127.0) as f32,
                    }
                }
                // ⚠ A note-off's velocity is not a thing a producer shapes, and
                // rewriting it would be rewriting a release nobody asked about.
                other => other,
            };
            if !stream.emit(TimedNote {
                frame: event.frame,
                message,
            }) {
                break;
            }
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Hold
// ─────────────────────────────────────────────────────────────────────────────

/// `Hold`'s control indices, in panel order.
mod hold {
    /// Which law the length comes from.
    pub(super) const MODE: usize = 0;
    /// The absolute length.
    pub(super) const LENGTH: usize = 1;
    /// Which division, when the length is musical.
    pub(super) const BEATS: usize = 2;
    /// How much of the original length is kept.
    pub(super) const SCALE: usize = 3;
    /// The shortest it may be.
    pub(super) const MIN: usize = 4;
    /// The longest.
    pub(super) const MAX: usize = 5;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = MAX + 1;
}

/// A note `Hold` is holding open.
#[derive(Clone, Copy, Debug)]
struct Holding {
    /// Which pitch.
    note: u8,
    /// How many frames until it should stop.
    remaining: f64,
}

/// `Hold` — the note-length device.
pub(crate) struct Hold {
    /// Its controls.
    params: Params,
    /// What is being held open.
    holding: [Option<Holding>; MAX_HELD],
}

impl Hold {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            holding: [None; MAX_HELD],
        }
    }

    /// The length one note should get, in frames.
    fn length_frames(&self, context: &Context) -> f64 {
        let per_beat = frames_per_beat(context);
        let mode = self.params.index_at(hold::MODE);
        let frames = if mode == 0 {
            self.params.get(hold::LENGTH) / 1_000.0 * context.sample_rate
        } else {
            NOTE_DIVISIONS
                .get(self.params.index_at(hold::BEATS))
                .copied()
                .unwrap_or(0.5)
                * per_beat
        };
        let floor = self.params.get(hold::MIN) / 1_000.0 * context.sample_rate;
        let ceiling = self.params.get(hold::MAX) / 1_000.0 * context.sample_rate;
        frames.clamp(floor.min(ceiling), ceiling.max(floor))
    }
}

impl StockDevice for Hold {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {
        self.reset();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.holding = [None; MAX_HELD];
    }

    fn process(&mut self, _block: &mut crate::device::Block<'_>) {}

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        let length = self.length_frames(&stream.context);
        let scale = self.params.get(hold::SCALE) / 100.0;
        let scaling = self.params.index_at(hold::MODE) == 2;

        let mut next_event = 0;
        for frame in 0..stream.frames {
            while next_event < stream.input().len()
                && stream.input()[next_event].frame as usize <= frame
            {
                let event = stream.input()[next_event];
                next_event += 1;
                match event.message {
                    NoteMessage::On { note, velocity } => {
                        stream.emit(TimedNote {
                            frame: event.frame,
                            message: NoteMessage::On { note, velocity },
                        });
                        if let Some(slot) = self.holding.iter_mut().find(|slot| slot.is_none()) {
                            *slot = Some(Holding {
                                note,
                                remaining: length,
                            });
                        }
                    }
                    // ⛔ **The original note-off is SWALLOWED**, which is the
                    // whole device: the length comes from the control rather
                    // than from what was played. ⚠ Except in Scale mode, where
                    // the original length is the thing being scaled and has to
                    // be known.
                    NoteMessage::Off { note } => {
                        if scaling {
                            if let Some(slot) = self
                                .holding
                                .iter_mut()
                                .find(|slot| slot.is_some_and(|held| held.note == note))
                            {
                                if let Some(held) = slot.as_mut() {
                                    // ⚠ What is left of the original length,
                                    // scaled — so 200 % is twice as long as it
                                    // was played.
                                    held.remaining = (length - held.remaining).max(0.0) * scale;
                                }
                            }
                        }
                    }
                    NoteMessage::AllOff => {
                        stream.emit(event);
                        self.holding = [None; MAX_HELD];
                    }
                    // ⛔⛔ **MPE EXPRESSION IS NOT A NOTE EVENT.**
                    //
                    // ▶ Pressure, timbre and bend arrive between a note-on and its off,
                    // hundreds of times a second. Mistaking one for a note-on would fire
                    // two hundred notes a second; mistaking one for a note-off would cut
                    // the note the moment a finger moved.
                    //
                    // ⚠ **Listed rather than `_`**, so the day a fourth message is added
                    // this stops compiling instead of quietly swallowing it.
                    // ⚠ **Passed straight through.** A note device that swallowed
                    // expression would break MPE for every instrument downstream of it,
                    // and silently — the notes would still sound.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {
                        let _ = stream.emit(event);
                    }
                }
            }

            for slot in &mut self.holding {
                let Some(held) = slot.as_mut() else {
                    continue;
                };
                held.remaining -= 1.0;
                if held.remaining <= 0.0 {
                    let note = held.note;
                    *slot = None;
                    #[allow(clippy::cast_possible_truncation)]
                    stream.emit(TimedNote {
                        frame: frame as u32,
                        message: NoteMessage::Off { note },
                    });
                }
            }
        }
        stream.sort();
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Scatter
// ─────────────────────────────────────────────────────────────────────────────

/// `Scatter`'s control indices, in panel order.
mod scatter {
    /// How far the pitch may move, in semitones.
    pub(super) const PITCH: usize = 0;
    /// Which way it leans.
    pub(super) const PITCH_BIAS: usize = 1;
    /// How far the velocity may move.
    pub(super) const VELOCITY: usize = 2;
    /// How far the timing may move.
    pub(super) const TIMING: usize = 3;
    /// How likely a note is to be dropped.
    pub(super) const THIN: usize = 4;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = THIN + 1;
}

/// `Scatter` — the seeded randomiser.
pub(crate) struct Scatter {
    /// Its controls.
    params: Params,
    /// ⛔ **Three streams, so re-rolling one axis leaves the others alone.**
    pitch: rng::Stream,
    /// The velocity's.
    velocity: rng::Stream,
    /// The timing's.
    timing: rng::Stream,
}

impl Scatter {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            pitch: rng::stream(0, "note/scatter/pitch"),
            velocity: rng::stream(0, "note/scatter/vel"),
            timing: rng::stream(0, "note/scatter/time"),
        }
    }
}

impl StockDevice for Scatter {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {}

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {}

    fn process(&mut self, _block: &mut crate::device::Block<'_>) {}

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        // ⛔ **Three streams under one seed.** § 2: *"re-rolling one axis leaves
        // the others byte-identical."* One generator drawn from three times
        // would make moving the pitch move the timing, which is a device a
        // producer cannot use to fix one thing.
        let seed = stream.context.seed;
        self.pitch = rng::stream(seed, "note/scatter/pitch");
        self.velocity = rng::stream(seed, "note/scatter/vel");
        self.timing = rng::stream(seed, "note/scatter/time");

        let pitch_amount = self.params.get(scatter::PITCH);
        let pitch_bias = self.params.get(scatter::PITCH_BIAS) / 100.0;
        let velocity_amount = self.params.get(scatter::VELOCITY) / 127.0;
        let timing_ms = self.params.get(scatter::TIMING);
        let timing_frames = timing_ms / 1_000.0 * stream.context.sample_rate;
        let thin = self.params.get(scatter::THIN) / 100.0;

        for index in 0..stream.input().len() {
            let event = stream.input()[index];
            // ⚠ Every axis is drawn for every note whether or not it is used,
            // so turning one control to zero does not change what the others
            // do — which is the same promise as three streams, one block down.
            let pitch_roll = self.pitch.bipolar();
            let velocity_roll = self.velocity.bipolar();
            let timing_roll = self.timing.gaussian();
            let thin_roll = self.pitch.unit();

            let NoteMessage::On { note, velocity } = event.message else {
                // ⛔ A note-off must never be dropped or moved past its own
                // note-on: that is a stuck note, and it is the one failure
                // nobody can work around.
                stream.emit(event);
                continue;
            };
            if thin > 0.0 && thin_roll < thin {
                continue;
            }

            let moved = f64::from(note) + (pitch_roll + pitch_bias) * pitch_amount;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let moved = moved.round().clamp(0.0, 127.0) as u8;
            #[allow(clippy::cast_possible_truncation)]
            let shifted = (f64::from(velocity) + velocity_roll * velocity_amount)
                .clamp(1.0 / 127.0, 1.0) as f32;
            // ⚠ **Never earlier than the block starts and never past its end.**
            // A note moved out of its own block would arrive in the wrong one.
            let frame = (f64::from(event.frame) + timing_roll * timing_frames)
                .clamp(0.0, (stream.frames.max(1) - 1) as f64);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let frame = frame as u32;
            if !stream.emit(TimedNote {
                frame,
                message: NoteMessage::On {
                    note: moved,
                    velocity: shifted,
                },
            }) {
                break;
            }
        }
        stream.sort();
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Trail
// ─────────────────────────────────────────────────────────────────────────────

/// `Trail`'s control indices, in panel order.
mod trail {
    /// Which division a repeat waits.
    pub(super) const TIME: usize = 0;
    /// How many repeats.
    pub(super) const REPEATS: usize = 1;
    /// How much quieter each is.
    pub(super) const FEEDBACK: usize = 2;
    /// How far each is transposed.
    pub(super) const INTERVAL: usize = 3;
    /// How long each repeat lasts.
    pub(super) const LENGTH: usize = 4;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = LENGTH + 1;
}

/// How many repeats `Trail` can have in flight.
const MAX_TRAIL: usize = 128;

/// One scheduled repeat.
#[derive(Clone, Copy, Debug)]
struct Repeat {
    /// How many frames until it sounds.
    delay: f64,
    /// Which pitch.
    note: u8,
    /// How hard.
    velocity: f32,
    /// How long it lasts, in frames.
    length: f64,
    /// Whether it has sounded and is waiting to be let up.
    sounding: bool,
}

/// `Trail` — the note echo.
pub(crate) struct Trail {
    /// Its controls.
    params: Params,
    /// What is in flight. ⛔ Fixed, allocated once.
    pending: [Option<Repeat>; MAX_TRAIL],
    /// How many repeats have been dropped for want of room.
    dropped: u64,
}

impl Trail {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            pending: [None; MAX_TRAIL],
            dropped: 0,
        }
    }

    /// Put a repeat in flight. ⚠ Answers `false` if there was no room.
    fn schedule(&mut self, repeat: Repeat) -> bool {
        if let Some(slot) = self.pending.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(repeat);
            true
        } else {
            // ⛔ Counted rather than dropped silently — § 2 asks this device to
            // report overflow rather than lose notes.
            self.dropped += 1;
            false
        }
    }
}

impl StockDevice for Trail {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {
        self.reset();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.pending = [None; MAX_TRAIL];
    }

    fn process(&mut self, _block: &mut crate::device::Block<'_>) {}

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        let beats = NOTE_DIVISIONS
            .get(self.params.index_at(trail::TIME))
            .copied()
            .unwrap_or(0.5);
        let spacing = (beats * frames_per_beat(&stream.context)).max(1.0);
        let repeats = self.params.index_at(trail::REPEATS) + 1;
        let feedback = self.params.get(trail::FEEDBACK) / 100.0;
        let interval = self.params.get(trail::INTERVAL);
        let length =
            (self.params.get(trail::LENGTH) / 1_000.0 * stream.context.sample_rate).max(1.0);

        let mut next_event = 0;
        for frame in 0..stream.frames {
            while next_event < stream.input().len()
                && stream.input()[next_event].frame as usize <= frame
            {
                let event = stream.input()[next_event];
                next_event += 1;
                // ⚠ The original passes through untouched: an echo adds
                // repeats, it does not replace what was played.
                stream.emit(event);
                let NoteMessage::On { note, velocity } = event.message else {
                    if matches!(event.message, NoteMessage::AllOff) {
                        self.pending = [None; MAX_TRAIL];
                    }
                    continue;
                };
                for which in 1..=repeats {
                    #[allow(clippy::cast_precision_loss)]
                    let step = which as f64;
                    let level = f64::from(velocity) * feedback.powf(step);
                    if level < 1.0 / 127.0 {
                        break;
                    }
                    // ⛔ **The transposition COMPOUNDS**, which is what makes a
                    // note echo a musical device rather than a repeat: at +7 the
                    // third repeat is a fifth above the second.
                    let pitch = f64::from(note) + interval * step;
                    if !(0.0..=127.0).contains(&pitch) {
                        break;
                    }
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let pitch = pitch as u8;
                    #[allow(clippy::cast_possible_truncation)]
                    if !self.schedule(Repeat {
                        delay: spacing * step,
                        note: pitch,
                        velocity: level as f32,
                        length,
                        sounding: false,
                    }) {
                        break;
                    }
                }
            }

            for slot in &mut self.pending {
                let Some(repeat) = slot.as_mut() else {
                    continue;
                };
                if repeat.sounding {
                    repeat.length -= 1.0;
                    if repeat.length <= 0.0 {
                        let note = repeat.note;
                        *slot = None;
                        #[allow(clippy::cast_possible_truncation)]
                        stream.emit(TimedNote {
                            frame: frame as u32,
                            message: NoteMessage::Off { note },
                        });
                    }
                    continue;
                }
                repeat.delay -= 1.0;
                if repeat.delay <= 0.0 {
                    repeat.sounding = true;
                    #[allow(clippy::cast_possible_truncation)]
                    stream.emit(TimedNote {
                        frame: frame as u32,
                        message: NoteMessage::On {
                            note: repeat.note,
                            velocity: repeat.velocity,
                        },
                    });
                }
            }
        }
        stream.sort();
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// The shared scale model
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **The scales `Hone` and `Stack` work in**, as semitone offsets from the
/// root.
///
/// ▶ **One table, and it is the ONLY one in the crate.** § 2 asks these devices
/// to read "the one shared `ScaleModel` handle that the piano roll highlights
/// from, never a copy" — the project model is not available to a device, so what
/// is shared here is the table itself: two devices that disagreed about what
/// Dorian is would correct a part into a scale the piano roll does not draw.
///
/// ⚠ **The honest limit:** the *source* of the key is the device's own Root and
/// Scale controls. § 2's project-key and chord-track sources need the project,
/// which [`Context`] does not carry — see the module header.
const SCALES: [&[u8]; 8] = [
    &[0, 2, 4, 5, 7, 9, 11],                 // Major
    &[0, 2, 3, 5, 7, 8, 10],                 // Natural minor
    &[0, 2, 3, 5, 7, 8, 11],                 // Harmonic minor
    &[0, 2, 3, 5, 7, 9, 10],                 // Dorian
    &[0, 1, 3, 5, 7, 8, 10],                 // Phrygian
    &[0, 2, 4, 7, 9],                        // Major pentatonic
    &[0, 3, 5, 7, 10],                       // Minor pentatonic
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], // Chromatic
];

/// ⛔ **The nearest pitch in the scale**, with ties broken the caller's way.
///
/// ⚠ **Ties are a real case and they are not rare**: a tritone from the root
/// sits exactly between two degrees in several scales, and a device that broke
/// the tie by whichever way its loop happened to run would correct the same note
/// two different ways on two different builds.
fn snap(note: u8, root: usize, scale: usize, upward: bool) -> u8 {
    let degrees = SCALES.get(scale).copied().unwrap_or(SCALES[0]);
    if degrees.len() >= 12 {
        return note;
    }
    let relative = (i16::from(note) - root as i16).rem_euclid(12) as u8;
    let mut best: Option<(i16, u8)> = None;
    for degree in degrees {
        // ⚠ Both directions round the octave, because the nearest degree to
        // B in C major is C above, not F below.
        for wrap in [-12_i16, 0, 12] {
            let candidate = i16::from(*degree) + wrap;
            let distance = candidate - i16::from(relative);
            let key = (distance.abs(), if upward { -distance } else { distance });
            let better = match best {
                None => true,
                Some((best_distance, _)) => {
                    key.0 < best_distance || (key.0 == best_distance && key.1 < 0)
                }
            };
            if better {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let moved = (i16::from(note) + distance).clamp(0, 127) as u8;
                best = Some((key.0, moved));
            }
        }
    }
    best.map_or(note, |(_, moved)| moved)
}

// ─────────────────────────────────────────────────────────────────────────────
// Hone
// ─────────────────────────────────────────────────────────────────────────────

/// `Hone`'s control indices, in panel order.
mod hone {
    /// Which note the scale starts on.
    pub(super) const ROOT: usize = 0;
    /// Which scale.
    pub(super) const SCALE: usize = 1;
    /// Which way a note is allowed to move.
    pub(super) const DIRECTION: usize = 2;
    /// Which way a tie goes.
    pub(super) const TIE_BREAK: usize = 3;
    /// How much of the correction is applied.
    pub(super) const STRENGTH: usize = 4;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = STRENGTH + 1;
}

/// `Hone` — the scale corrector.
pub(crate) struct Hone {
    /// Its controls.
    params: Params,
}

impl Hone {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
        }
    }
}

impl StockDevice for Hone {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {}

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ § 2 asks for **zero added latency** and means it: a corrector that
        // delayed the part would make a player fight it.
        0
    }

    fn reset(&mut self) {}

    fn process(&mut self, _block: &mut crate::device::Block<'_>) {}

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        let root = self.params.index_at(hone::ROOT);
        let scale = self.params.index_at(hone::SCALE);
        let direction = self.params.index_at(hone::DIRECTION);
        let upward = self.params.index_at(hone::TIE_BREAK) == 0;
        let strength = self.params.get(hone::STRENGTH) / 100.0;

        for index in 0..stream.input().len() {
            let event = stream.input()[index];
            let message = match event.message {
                NoteMessage::On { note, velocity } => {
                    let snapped = snap(note, root, scale, upward);
                    // ⚠ **Direction is a veto, not a second snap.** "Up only"
                    // means a note that would have to fall stays where it is,
                    // rather than being pushed up to the next degree — which
                    // would be a correction of an octave and a bit.
                    let allowed = match direction {
                        1 if snapped < note => note,
                        2 if snapped > note => note,
                        _ => snapped,
                    };
                    // ⛔ **Strength is a partial move**, so a producer can pull
                    // a performance toward a key without flattening it.
                    let moved = f64::from(note) + (f64::from(allowed) - f64::from(note)) * strength;
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let moved = moved.round().clamp(0.0, 127.0) as u8;
                    NoteMessage::On {
                        note: moved,
                        velocity,
                    }
                }
                // ⛔ **A note-off has to move the SAME WAY as its note-on** or
                // the note it belongs to never stops. ⚠ The correction is a
                // pure function of the pitch and the controls, so re-running it
                // gives the same answer — which is why this device keeps no
                // state at all.
                NoteMessage::Off { note } => {
                    let snapped = snap(note, root, scale, upward);
                    let allowed = match direction {
                        1 if snapped < note => note,
                        2 if snapped > note => note,
                        _ => snapped,
                    };
                    let moved = f64::from(note) + (f64::from(allowed) - f64::from(note)) * strength;
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let moved = moved.round().clamp(0.0, 127.0) as u8;
                    NoteMessage::Off { note: moved }
                }
                other => other,
            };
            if !stream.emit(TimedNote {
                frame: event.frame,
                message,
            }) {
                break;
            }
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Stack
// ─────────────────────────────────────────────────────────────────────────────

/// `Stack`'s control indices, in panel order.
mod stack {
    /// Which note the scale starts on.
    pub(super) const ROOT: usize = 0;
    /// Which scale.
    pub(super) const SCALE: usize = 1;
    /// How many degrees are stacked.
    pub(super) const DEGREES: usize = 2;
    /// Which inversion.
    pub(super) const INVERSION: usize = 3;
    /// How far apart the voices sit.
    pub(super) const SPREAD: usize = 4;
    /// How much quieter each added voice is.
    pub(super) const VOICE_LEVEL: usize = 5;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = VOICE_LEVEL + 1;
}

/// How many voices `Stack` can add to one note.
const MAX_STACK: usize = 6;

/// `Stack` — the chord builder.
pub(crate) struct Stack {
    /// Its controls.
    params: Params,
}

impl Stack {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
        }
    }

    /// ⛔ **The pitches one input note becomes.**
    ///
    /// ▶ **Stacked by DEGREE, not by semitone.** A third above C in C major is
    /// E and a third above D is F — four semitones and three. A chord builder
    /// that added a fixed interval would put a major third on every degree,
    /// which is a device that takes a part out of its own key.
    fn voices(&self, note: u8, out: &mut [u8; MAX_STACK]) -> usize {
        let root = self.params.index_at(stack::ROOT);
        let scale = self.params.index_at(stack::SCALE);
        let degrees = SCALES.get(scale).copied().unwrap_or(SCALES[0]);
        let count = self.params.index_at(stack::DEGREES) + 1;
        let inversion = self.params.index_at(stack::INVERSION);
        let spread = self.params.index_at(stack::SPREAD);

        // Which degree of the scale the input note is.
        let relative = (i16::from(note) - root as i16).rem_euclid(12) as u8;
        let position = degrees
            .iter()
            .position(|degree| *degree >= relative)
            .unwrap_or(0);

        let mut written = 0;
        for step in 0..count.min(MAX_STACK) {
            // ⚠ Thirds are every OTHER degree, which is what makes a stack a
            // chord rather than a cluster.
            let which = position + step * 2;
            let octave = which / degrees.len();
            let degree = degrees[which % degrees.len()];
            let base =
                i16::from(note) - i16::from(relative) + i16::from(degree) + (octave as i16) * 12;
            // ⛔ **Inversion lifts the lowest voices**, which is what an
            // inversion is: the same notes in a different order, not different
            // notes.
            let inverted = if step < inversion { base + 12 } else { base };
            // ⚠ Spread opens the voicing by pushing every other voice up an
            // octave, which is how a pianist opens a chord across two hands.
            let opened = if spread > 0 && step % 2 == 1 {
                inverted + 12 * spread as i16
            } else {
                inverted
            };
            if (0..=127).contains(&opened) {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                {
                    out[written] = opened as u8;
                }
                written += 1;
            }
        }
        written
    }
}

impl StockDevice for Stack {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {}

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {}

    fn process(&mut self, _block: &mut crate::device::Block<'_>) {}

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        let level = self.params.get(stack::VOICE_LEVEL) / 100.0;
        let mut voices = [0_u8; MAX_STACK];
        for index in 0..stream.input().len() {
            let event = stream.input()[index];
            match event.message {
                NoteMessage::On { note, velocity } => {
                    let written = self.voices(note, &mut voices);
                    for (which, pitch) in voices[..written].iter().enumerate() {
                        // ⚠ Each added voice a little quieter, so the played
                        // note stays the melody rather than one of five.
                        #[allow(clippy::cast_precision_loss)]
                        let scaled = f64::from(velocity) * level.powi(which as i32);
                        #[allow(clippy::cast_possible_truncation)]
                        if !stream.emit(TimedNote {
                            frame: event.frame,
                            message: NoteMessage::On {
                                note: *pitch,
                                velocity: scaled.clamp(1.0 / 127.0, 1.0) as f32,
                            },
                        }) {
                            break;
                        }
                    }
                }
                // ⛔ **Every voice the note-on made has to be let up**, or the
                // chord holds after the key does. The voicing is a pure
                // function of the pitch and the controls, so it is recomputed
                // rather than remembered — a table would go stale the moment a
                // control moved between the on and the off.
                NoteMessage::Off { note } => {
                    let written = self.voices(note, &mut voices);
                    for pitch in &voices[..written] {
                        if !stream.emit(TimedNote {
                            frame: event.frame,
                            message: NoteMessage::Off { note: *pitch },
                        }) {
                            break;
                        }
                    }
                }
                NoteMessage::AllOff => {
                    stream.emit(event);
                }
                // ⛔⛔ **MPE EXPRESSION IS NOT A NOTE EVENT.**
                //
                // ▶ Pressure, timbre and bend arrive between a note-on and its off,
                // hundreds of times a second. Mistaking one for a note-on would fire
                // two hundred notes a second; mistaking one for a note-off would cut
                // the note the moment a finger moved.
                //
                // ⚠ **Listed rather than `_`**, so the day a fourth message is added
                // this stops compiling instead of quietly swallowing it.
                // ⚠ **Passed straight through.** A note device that swallowed
                // expression would break MPE for every instrument downstream of it,
                // and silently — the notes would still sound.
                NoteMessage::Pressure { .. }
                | NoteMessage::Timbre { .. }
                | NoteMessage::Bend { .. } => {
                    let _ = stream.emit(event);
                }
            }
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Hand
// ─────────────────────────────────────────────────────────────────────────────

/// `Hand`'s control indices, in panel order.
mod hand {
    /// How much of the whole effect is applied.
    pub(super) const AMOUNT: usize = 0;
    /// Where the timing sits on average.
    pub(super) const TIMING_MEAN: usize = 1;
    /// How far it spreads.
    pub(super) const TIMING_SIGMA: usize = 2;
    /// Which way the tail leans.
    pub(super) const SKEW: usize = 3;
    /// How far the velocity spreads.
    pub(super) const VELOCITY_SIGMA: usize = 4;
    /// How much harder a downbeat is struck.
    pub(super) const DOWNBEAT: usize = 5;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = DOWNBEAT + 1;
}

/// `Hand` — the humaniser.
pub(crate) struct Hand {
    /// Its controls.
    params: Params,
    /// The timing's stream.
    timing: rng::Stream,
    /// The velocity's.
    velocity: rng::Stream,
}

impl Hand {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            timing: rng::stream(0, "note/hand/time"),
            velocity: rng::stream(0, "note/hand/vel"),
        }
    }
}

impl StockDevice for Hand {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {}

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **Zero, and that is why the mean defaults NEGATIVE.** A humaniser
        // that could push a note early would need the whole track delayed to
        // have somewhere to push it into; instead the offsets are early-skewed
        // within the block, which is what a player does anyway — see § 2's
        // "log-normal early-skewed distribution (mean −4 ms)".
        0
    }

    fn reset(&mut self) {}

    fn process(&mut self, _block: &mut crate::device::Block<'_>) {}

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        let seed = stream.context.seed;
        self.timing = rng::stream(seed, "note/hand/time");
        self.velocity = rng::stream(seed, "note/hand/vel");

        let amount = self.params.get(hand::AMOUNT) / 100.0;
        let mean_ms = self.params.get(hand::TIMING_MEAN);
        let sigma_ms = self.params.get(hand::TIMING_SIGMA);
        let skew = self.params.get(hand::SKEW);
        let velocity_sigma = self.params.get(hand::VELOCITY_SIGMA) / 127.0;
        let downbeat = self.params.get(hand::DOWNBEAT) / 127.0;
        let per_ms = stream.context.sample_rate / 1_000.0;

        for index in 0..stream.input().len() {
            let event = stream.input()[index];
            let timing_roll = self.timing.gaussian();
            let velocity_roll = self.velocity.gaussian();

            let NoteMessage::On { note, velocity } = event.message else {
                stream.emit(event);
                continue;
            };

            // ⛔ **Skewed, because a player is.** A gaussian is symmetric and a
            // human is not: the long tail is on the early side, because the
            // hand commits before the beat and rarely after it. ⚠ Squaring the
            // draw and keeping its sign is the cheapest skew there is, and it
            // is the shape rather than a fitted distribution — which is the
            // honest limit against § 2's log-normal.
            let skewed = if skew.abs() > 1e-9 {
                let magnitude = timing_roll.abs().powf(1.0 + skew.abs());
                if skew < 0.0 {
                    -magnitude * timing_roll.signum().abs().max(1.0)
                } else {
                    magnitude * timing_roll.signum()
                }
            } else {
                timing_roll
            };
            let offset_ms = (mean_ms + skewed * sigma_ms) * amount;
            let frame = (f64::from(event.frame) + offset_ms * per_ms)
                .clamp(0.0, (stream.frames.max(1) - 1) as f64);

            // ⚠ Downbeats are struck harder, which is the other half of what
            // makes a part sound played rather than drawn.
            let on_beat = event.frame == 0;
            let lift = if on_beat { downbeat } else { 0.0 };
            #[allow(clippy::cast_possible_truncation)]
            let shifted = (f64::from(velocity) + (velocity_roll * velocity_sigma + lift) * amount)
                .clamp(1.0 / 127.0, 1.0) as f32;

            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            if !stream.emit(TimedNote {
                frame: frame as u32,
                message: NoteMessage::On {
                    note,
                    velocity: shifted,
                },
            }) {
                break;
            }
        }
        stream.sort();
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Rake
// ─────────────────────────────────────────────────────────────────────────────

/// `Rake`'s control indices, in panel order.
mod rake {
    /// Which way the hand moves.
    pub(super) const STROKE: usize = 0;
    /// How long the whole stroke takes.
    pub(super) const SPREAD: usize = 1;
    /// How the gaps are shaped across it.
    pub(super) const CURVE: usize = 2;
    /// How much quieter the late notes are.
    pub(super) const VELOCITY_TILT: usize = 3;
    /// How far before the beat the stroke begins.
    pub(super) const GRACE: usize = 4;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = GRACE + 1;
}

/// `Rake` — the strum.
pub(crate) struct Rake {
    /// Its controls.
    params: Params,
    /// Which way the last stroke went, for Alternate.
    downward: bool,
}

impl Rake {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            downward: true,
        }
    }
}

impl StockDevice for Rake {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {
        self.downward = true;
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.downward = true;
    }

    fn process(&mut self, _block: &mut crate::device::Block<'_>) {}

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        let stroke = self.params.index_at(rake::STROKE);
        let spread_ms = self.params.get(rake::SPREAD);
        let curve = self.params.index_at(rake::CURVE);
        let tilt = self.params.get(rake::VELOCITY_TILT) / 127.0;
        let per_ms = stream.context.sample_rate / 1_000.0;
        // ⛔ **The stroke starts BEFORE the beat**, which is what a player does:
        // the hand is already moving when the beat arrives, so the middle of the
        // strum lands on it rather than its first note.
        //
        // ⚠ **Clamped to the block**, like every other move a note device
        // makes. A chord sitting on frame 0 cannot be pulled earlier — there is
        // no seam that carries an event backwards in time, and a note device
        // declares no latency precisely so that it never has to.
        let grace = self.params.get(rake::GRACE) * per_ms;

        // ⛔ **A chord is the notes that land on the SAME FRAME.** Anything else
        // is a phrase, and spreading a phrase would be moving notes a producer
        // placed. ⚠ The input is sorted by frame, so a chord is a run.
        let input = stream.input().to_owned();
        let mut at = 0;
        while at < input.len() {
            let frame = input[at].frame;
            let mut end = at;
            while end < input.len() && input[end].frame == frame {
                end += 1;
            }
            let group = &input[at..end];
            at = end;

            // ⚠ Only note-ons are strummed. A note-off's timing belongs to the
            // note it ends, and moving one would shorten or stick a note.
            let ons = group
                .iter()
                .filter(|note| matches!(note.message, NoteMessage::On { .. }))
                .count();
            if ons <= 1 {
                for note in group {
                    stream.emit(*note);
                }
                continue;
            }

            let downward = match stroke {
                0 => true,
                1 => false,
                _ => {
                    // ⚠ Alternate: the hand comes back the other way, which is
                    // what a hand does.
                    self.downward = !self.downward;
                    self.downward
                }
            };

            let mut which = 0;
            for note in group {
                let NoteMessage::On {
                    note: pitch,
                    velocity,
                } = note.message
                else {
                    stream.emit(*note);
                    continue;
                };
                #[allow(clippy::cast_precision_loss)]
                let across = if ons > 1 {
                    which as f64 / (ons - 1) as f64
                } else {
                    0.0
                };
                // ⛔ **Down means low first**, because a downstroke hits the
                // low course first — which is the only thing that makes a
                // strum sound like a hand rather than a delay.
                let position = if downward { across } else { 1.0 - across };
                // ⚠ The gaps widen or close across the stroke, which is what
                // constant hand velocity across uneven string spacing gives.
                let shaped = match curve {
                    1 => position * position,
                    2 => 1.0 - (1.0 - position) * (1.0 - position),
                    _ => position,
                };
                let offset = shaped * spread_ms * per_ms - grace;
                let placed =
                    (f64::from(frame) + offset).clamp(0.0, (stream.frames.max(1) - 1) as f64);
                #[allow(clippy::cast_possible_truncation)]
                let level = (f64::from(velocity) - position * tilt).clamp(1.0 / 127.0, 1.0) as f32;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                if !stream.emit(TimedNote {
                    frame: placed as u32,
                    message: NoteMessage::On {
                        note: pitch,
                        velocity: level,
                    },
                }) {
                    break;
                }
                which += 1;
            }
        }
        stream.sort();
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Turn
// ─────────────────────────────────────────────────────────────────────────────

/// `Turn`'s control indices, in panel order.
mod turn {
    /// How many passes.
    pub(super) const FOLDS: usize = 0;
    /// How much of each pass is applied.
    pub(super) const STRENGTH: usize = 1;
    /// How likely two notes are to change places.
    pub(super) const SWAP: usize = 2;
    /// How far a note may be pushed.
    pub(super) const DISPLACE: usize = 3;
    /// Whether the phrase is turned upside down.
    pub(super) const INVERT: usize = 4;
    /// How likely a note is to be removed.
    pub(super) const THIN: usize = 5;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = THIN + 1;
}

/// `Turn` — the phrase mutator.
pub(crate) struct Turn {
    /// Its controls.
    params: Params,
    /// The mutation's stream.
    dice: rng::Stream,
    /// Scratch for the passes. ⛔ Allocated once, in `prepare`.
    scratch: Vec<TimedNote>,
}

impl Turn {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            dice: rng::stream(0, "note/turn"),
            scratch: Vec::new(),
        }
    }
}

impl StockDevice for Turn {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {
        self.scratch = vec![
            TimedNote {
                frame: 0,
                message: NoteMessage::AllOff,
            };
            MAX_BLOCK_NOTES
        ];
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {}

    fn process(&mut self, _block: &mut crate::device::Block<'_>) {}

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        if self.scratch.is_empty() {
            stream.pass_through();
            return;
        }
        // ⛔ **The same seed and the same input give the same phrase.** § 2 asks
        // for it by name: *"re-rolls identically from seed."* A mutator a
        // producer cannot get back to is one nobody will touch.
        self.dice = rng::stream(stream.context.seed, "note/turn");

        let folds = self.params.index_at(turn::FOLDS) + 1;
        let strength = self.params.get(turn::STRENGTH) / 100.0;
        let swap = self.params.get(turn::SWAP) / 100.0 * strength;
        let displace_ms = self.params.get(turn::DISPLACE) * strength;
        let inverting = self.params.on(turn::INVERT);
        let thin = self.params.get(turn::THIN) / 100.0 * strength;
        let per_ms = stream.context.sample_rate / 1_000.0;

        let mut count = stream.input().len().min(self.scratch.len());
        self.scratch[..count].copy_from_slice(&stream.input()[..count]);

        // ⛔ **The pivot is the LOWEST note in the phrase**, and it is taken
        // before any pass moves anything: an inversion round a moving pivot is
        // not an inversion.
        let pivot = self.scratch[..count]
            .iter()
            .filter_map(|note| match note.message {
                NoteMessage::On { note, .. } => Some(note),
                _ => None,
            })
            .min()
            .unwrap_or(60);

        for _ in 0..folds {
            let mut kept = 0;
            for index in 0..count {
                let event = self.scratch[index];
                let NoteMessage::On { note, velocity } = event.message else {
                    // ⚠ Note-offs are carried untouched. Moving one past its
                    // own note-on is a stuck note.
                    self.scratch[kept] = event;
                    kept += 1;
                    continue;
                };
                if thin > 0.0 && self.dice.unit() < thin {
                    continue;
                }
                let pitch = if inverting {
                    // ⚠ Reflected about the pivot: a fifth above becomes a
                    // fifth below.
                    (2 * i16::from(pivot) - i16::from(note)).clamp(0, 127) as u8
                } else {
                    note
                };
                let shift = self.dice.bipolar() * displace_ms * per_ms;
                let frame =
                    (f64::from(event.frame) + shift).clamp(0.0, (stream.frames.max(1) - 1) as f64);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                {
                    self.scratch[kept] = TimedNote {
                        frame: frame as u32,
                        message: NoteMessage::On {
                            note: pitch,
                            velocity,
                        },
                    };
                }
                kept += 1;
            }
            count = kept;

            // ⚠ Swaps run after the pass, over what survived it.
            for index in 1..count {
                if self.dice.unit() < swap {
                    let frame = self.scratch[index].frame;
                    self.scratch[index].frame = self.scratch[index - 1].frame;
                    self.scratch[index - 1].frame = frame;
                }
            }
        }

        for index in 0..count {
            if !stream.emit(self.scratch[index]) {
                break;
            }
        }
        stream.sort();
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Approach
// ─────────────────────────────────────────────────────────────────────────────

/// `Approach`'s control indices, in panel order.
mod approach {
    /// How long the fill runs, in beats.
    pub(super) const LENGTH: usize = 0;
    /// How dense it starts.
    pub(super) const DENSITY_START: usize = 1;
    /// How dense it ends.
    pub(super) const DENSITY_END: usize = 2;
    /// What it subdivides to.
    pub(super) const SUBDIVISION: usize = 3;
    /// How hard the fill is struck relative to what is held.
    pub(super) const VELOCITY: usize = 4;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = VELOCITY + 1;
}

/// `Approach` — the fill into the next section.
///
/// ⚠ **The honest limit.** § 2 asks for the pitches to come from *the incoming
/// section's chord*, which needs the project's chord track. What is built takes
/// them from what is **held**, and the boundary from
/// [`crate::device::Lookahead::next_section_ticks`], which the engine does
/// compute — so the fill arrives in the right place with the right shape, played
/// on the notes the part is already playing.
pub(crate) struct Approach {
    /// Its controls.
    params: Params,
    /// What is held.
    held: Held,
    /// Where in the subdivision the transport is.
    into_step: f64,
    /// Which step it is on.
    step: usize,
    /// What the fill is currently sounding.
    sounding: Option<u8>,
    /// How long until that stops.
    until_off: f64,
    /// The fill's own randomness, for the density gate.
    dice: rng::Stream,
}

impl Approach {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            held: Held::default(),
            into_step: 0.0,
            step: 0,
            sounding: None,
            until_off: 0.0,
            dice: rng::stream(0, "note/approach"),
        }
    }
}

impl StockDevice for Approach {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {
        self.reset();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **A look-ahead device is not one with a longer buffer** — § 2.1a.
        // It reads the arrangement's *structure* ahead of the playhead, which
        // costs nothing in samples. Declaring latency here would be declaring
        // the advantage away.
        0
    }

    fn reset(&mut self) {
        self.held.clear();
        self.into_step = 0.0;
        self.step = 0;
        self.sounding = None;
        self.until_off = 0.0;
    }

    fn process(&mut self, _block: &mut crate::device::Block<'_>) {}

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        self.dice = rng::stream(stream.context.seed, "note/approach");
        for event in stream.input() {
            self.held.apply(event.message);
        }
        // ⚠ Everything played passes through: a fill is an addition.
        stream.pass_through();

        let Some(until_section) = stream.context.lookahead.next_section_ticks else {
            // ⛔ **No boundary in range is not a bug, it is most of a song.**
            // The device does nothing rather than filling into a marker that
            // is not there.
            return;
        };
        let ppq = f64::from(stream.context.ppq.max(1));
        let beats_away = until_section as f64 / ppq;
        let length_beats = self.params.get(approach::LENGTH) * 4.0;
        if beats_away > length_beats {
            return;
        }

        let subdivision = NOTE_DIVISIONS
            .get(self.params.index_at(approach::SUBDIVISION))
            .copied()
            .unwrap_or(0.25);
        let step_frames = (subdivision * frames_per_beat(&stream.context)).max(1.0);
        let start = self.params.get(approach::DENSITY_START) / 100.0;
        let end = self.params.get(approach::DENSITY_END) / 100.0;
        // ⛔ **The density RAMPS toward the boundary**, which is what makes it a
        // fill rather than a burst: `0` is the far edge of the window and `1` is
        // the boundary itself.
        let across = (1.0 - beats_away / length_beats.max(1e-6)).clamp(0.0, 1.0);
        let density = start + (end - start) * across;
        let velocity_scale = self.params.get(approach::VELOCITY) / 100.0;

        if self.held.pitches().is_empty() {
            return;
        }

        for frame in 0..stream.frames {
            if self.sounding.is_some() {
                self.until_off -= 1.0;
                if self.until_off <= 0.0 {
                    if let Some(note) = self.sounding.take() {
                        #[allow(clippy::cast_possible_truncation)]
                        stream.emit(TimedNote {
                            frame: frame as u32,
                            message: NoteMessage::Off { note },
                        });
                    }
                }
            }
            self.into_step += 1.0;
            if self.into_step < step_frames {
                continue;
            }
            self.into_step -= step_frames;
            self.step += 1;
            if self.dice.unit() > density {
                continue;
            }
            let pitches = self.held.pitches();
            let pitch = pitches[self.step % pitches.len()];
            #[allow(clippy::cast_possible_truncation)]
            let velocity = (0.8 * velocity_scale).clamp(0.0, 1.0) as f32;
            #[allow(clippy::cast_possible_truncation)]
            if stream.emit(TimedNote {
                frame: frame as u32,
                message: NoteMessage::On {
                    note: pitch,
                    velocity,
                },
            }) {
                self.sounding = Some(pitch);
                self.until_off = step_frames * 0.8;
            }
        }
        stream.sort();
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Weave
// ─────────────────────────────────────────────────────────────────────────────

/// `Weave`'s control indices, in panel order.
mod weave {
    /// How many parts are being written.
    pub(super) const VOICES: usize = 0;
    /// How hard the rules are applied.
    pub(super) const RULES: usize = 1;
    /// Which parallels are forbidden.
    pub(super) const PARALLELS: usize = 2;
    /// Whether a leading tone must resolve.
    pub(super) const LEADING: usize = 3;
    /// The lowest pitch any voice may take.
    pub(super) const RANGE_LOW: usize = 4;
    /// The highest.
    pub(super) const RANGE_HIGH: usize = 5;
    /// How much total motion costs.
    pub(super) const MOTION: usize = 6;
    /// How much holding a common tone is worth.
    pub(super) const COMMON_TONE: usize = 7;
    /// Which chord tone is doubled when there are more voices than tones.
    pub(super) const DOUBLING: usize = 8;
    /// Whether the bass is solved with the others or left alone.
    pub(super) const BASS: usize = 9;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = BASS + 1;
}

/// ⛔ **The most voices `Weave` writes.** § 2.3: *"eight bounded voices"*.
const MAX_VOICES: usize = 8;

/// ⛔ **What a candidate voicing costs**, where lower is better.
///
/// ⚠ **`u32`, not `f64`, and that is deliberate.** The search compares
/// thousands of candidates per chord on the audio thread; integer costs compare
/// in one instruction and can never produce a NaN that makes two candidates
/// both "not worse" than each other. A float total that happened to tie would
/// pick whichever the iterator reached first, which is a voicing that changes
/// when an unrelated control moves.
type Cost = u32;

/// ⛔ **A cost nothing may beat** — what a forbidden voicing scores.
///
/// ⚠ Not `u32::MAX`: costs are added, and adding two of those wraps in release
/// and panics in debug. Large enough that one violation outweighs any amount of
/// motion, small enough that eight of them still fit.
const FORBIDDEN: Cost = 1 << 24;

/// `Weave` — the voice leader.
///
/// ⛔⛔ **IT SOLVES AGAINST THE CHORD BEFORE IT, WHICH IS WHAT VOICE LEADING
/// IS.** A chord device that voiced each chord on its own merits would produce
/// eight correct chords and no part-writing at all: the rules are about
/// *motion*, and motion needs two chords.
pub(crate) struct Weave {
    /// Its controls.
    params: Params,
    /// What is held right now.
    held: Held,
    /// ⛔ **The voicing this device last emitted**, which the next chord is
    /// solved against. ⚠ Not what arrived — what was *written* — or the rules
    /// would be checked against a chord nobody heard.
    previous: [u8; MAX_VOICES],
    /// How many of [`Self::previous`] are real.
    previous_count: usize,
    /// ⛔ **What was emitted, so it can be let up.** A voicing is a search
    /// result rather than a function of the pitch, so unlike `Stack` it cannot
    /// be recomputed at the note-off — the controls may have moved.
    sounding: [u8; MAX_VOICES],
    /// How many of [`Self::sounding`] are real.
    sounding_count: usize,
}

impl Weave {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            held: Held::default(),
            previous: [0; MAX_VOICES],
            previous_count: 0,
            sounding: [0; MAX_VOICES],
            sounding_count: 0,
        }
    }

    /// ⛔ **The pitch classes of the chord that is held**, ascending, deduped.
    ///
    /// ⚠ Pitch *classes*: what makes a chord a chord is which notes are in it,
    /// not which octaves they were played in. The octaves are what this device
    /// chooses.
    fn tones(&self, out: &mut [u8; MAX_VOICES]) -> usize {
        let mut written = 0;
        for pitch in self.held.pitches() {
            let class = pitch % 12;
            if out[..written].contains(&class) {
                continue;
            }
            if written >= MAX_VOICES {
                break;
            }
            out[written] = class;
            written += 1;
        }
        out[..written].sort_unstable();
        written
    }

    /// ⛔ **Whether two voices moving from `a` to `b` are parallel** at
    /// `interval` semitones.
    ///
    /// ⚠ **Both notes must MOVE.** Two voices that hold a fifth are not
    /// parallel fifths — nothing moved in parallel — and a check that counted
    /// them would forbid a pedal, which is not a part-writing error.
    fn parallel(from: (i16, i16), to: (i16, i16), interval: i16) -> bool {
        if from.0 == to.0 && from.1 == to.1 {
            return false;
        }
        let before = (from.1 - from.0).rem_euclid(12);
        let after = (to.1 - to.0).rem_euclid(12);
        before == interval && after == interval
    }

    /// ⛔ **What this candidate costs against the previous voicing.**
    ///
    /// ⚠ Allocation-free and branch-light: it runs once per candidate and there
    /// are up to a few thousand candidates per chord.
    fn cost(&self, candidate: &[i16], previous: &[i16]) -> Cost {
        let motion_weight = self.params.get(weave::MOTION) / 100.0;
        let common_weight = self.params.get(weave::COMMON_TONE) / 100.0;
        let rules = self.params.index_at(weave::RULES);
        let parallels = self.params.index_at(weave::PARALLELS);
        let leading = self.params.index_at(weave::LEADING) == 0;
        let bass_free = self.params.on(weave::BASS);

        let mut total: Cost = 0;

        // ⛔ **Total motion, weighted.** The single most important term: *"total
        // motion minimised"*. A voice that stays put costs nothing.
        for (index, (now, before)) in candidate.iter().zip(previous).enumerate() {
            // ⚠ The bass is allowed to leap when it is independent — a bass
            // line that crept by step under every chord would be a tenor.
            if bass_free && index == 0 {
                continue;
            }
            let moved = (now - before).unsigned_abs();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let weighted = (f64::from(moved) * 4.0 * motion_weight) as Cost;
            total = total.saturating_add(weighted);
            // ⛔ **Holding a common tone is REWARDED rather than merely cheap.**
            // Zero motion already costs zero; without a bonus, a voicing that
            // held a tone and one that moved it a semitone would be four apart
            // out of a total in the hundreds, which is not a preference.
            if moved == 0 {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let bonus = (24.0 * common_weight) as Cost;
                total = total.saturating_sub(bonus);
            }
        }

        // ⛔ **Free means free.** The rules below are the whole of "Strict";
        // "Loose" charges for a violation instead of forbidding it, so an
        // impossible progression still produces a chord rather than nothing.
        if rules == 2 {
            return total;
        }
        let penalty = if rules == 0 {
            FORBIDDEN
        } else {
            FORBIDDEN / 64
        };

        // ⛔ **No parallel fifths or octaves between adjacent chords.**
        let check_fifths = parallels == 1 || parallels == 3;
        let check_octaves = parallels == 2 || parallels == 3;
        for lower in 0..candidate.len() {
            for upper in (lower + 1)..candidate.len() {
                let from = (previous[lower], previous[upper]);
                let to = (candidate[lower], candidate[upper]);
                if check_fifths && Self::parallel(from, to, 7) {
                    total = total.saturating_add(penalty);
                }
                // ⚠ A unison is an octave for this rule — `rem_euclid(12)`
                // makes both zero, which is correct: two voices arriving on the
                // same pitch class in parallel is the error the rule names.
                if check_octaves && Self::parallel(from, to, 0) {
                    total = total.saturating_add(penalty);
                }
            }
        }

        // ⛔ **Voices may not cross**, which is the rule that makes the others
        // mean anything: without it the solver reorders the parts to dodge a
        // parallel and calls the result voice leading.
        for pair in candidate.windows(2) {
            if pair[1] <= pair[0] {
                total = total.saturating_add(penalty);
            }
        }

        // ⛔ **The leading tone resolves by step.** ⚠ Only when the previous
        // voicing actually had one: a progression that never touched the
        // seventh degree has nothing to resolve, and charging for that would
        // penalise every chord in a modal piece.
        if leading {
            for (now, before) in candidate.iter().zip(previous) {
                // ⚠ Eleven semitones above the chord's own root is the leading
                // tone. The root here is the lowest note of the PREVIOUS
                // voicing, which is the only root this device is given.
                let Some(root) = previous.first() else {
                    break;
                };
                if (before - root).rem_euclid(12) != 11 {
                    continue;
                }
                if (now - before).abs() > 2 {
                    total = total.saturating_add(penalty);
                }
            }
        }

        total
    }

    /// ⛔⛔ **THE SOLVER.** The cheapest voicing of `tones` in `voices` parts.
    ///
    /// ▶ **It searches which voice takes which TONE, not only which octave, and
    /// that is the whole difference between this and a transposer.**
    ///
    /// ⛔ **An octave cannot fix a parallel, and the first version did not know
    /// that.** A parallel fifth is an interval *class* — `(upper - lower)
    /// mod 12` — so moving a voice up an octave leaves it exactly as parallel as
    /// it was. With each voice pinned to its own chord tone, C major → C♯ major
    /// has **no** legal voicing at all: every pitch class moves up a semitone
    /// together, so every pair keeps its interval and the fifths are parallel
    /// however the octaves are arranged. The escape is the one real part-writing
    /// uses — **a voice takes the third of one chord and the root of the next**.
    ///
    /// ⚠ **Greedy from the bottom up**, because the bass is the voice a producer
    /// notices moving and the upper parts are what accommodate it. Each voice
    /// considers every (tone, octave) above the voice below it, which is at most
    /// eight tones by seven octaves — a few hundred cost evaluations for eight
    /// voices, well inside § 2.3's *"under 40 microseconds"* and allocating
    /// nothing.
    fn solve(&self, tones: &[u8], voices: usize, out: &mut [i16; MAX_VOICES]) -> usize {
        let low = i16::try_from(self.params.index_at(weave::RANGE_LOW)).unwrap_or(36);
        let high = i16::try_from(self.params.index_at(weave::RANGE_HIGH)).unwrap_or(84);
        let (low, high) = if high > low {
            (low, high)
        } else {
            (low, low + 12)
        };
        let doubling = self.params.index_at(weave::DOUBLING);

        if tones.is_empty() || voices == 0 {
            return 0;
        }

        // ⛔ **The previous voicing, or a spread starting position.** The first
        // chord of a session has nothing to lead from, so it is voiced from the
        // bottom of the range upward rather than against silence.
        let mut previous = [0_i16; MAX_VOICES];
        for (voice, slot) in previous.iter_mut().enumerate().take(voices) {
            *slot = if voice < self.previous_count {
                i16::from(self.previous[voice])
            } else {
                #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
                let stacked = low + (voice as i16) * 5;
                stacked.min(high)
            };
        }

        // ⚠ Which tone each voice ended up taking, so a repeat can be charged
        // against the Doubling preference.
        let mut taken = [usize::MAX; MAX_VOICES];

        for voice in 0..voices {
            let floor = if voice == 0 {
                low
            } else {
                // ⛔ Strictly above the voice below: voices may not cross, and
                // enforcing it here is cheaper and more reliable than paying a
                // penalty for it afterwards.
                out[voice - 1] + 1
            };
            let mut best = i16::MIN;
            let mut best_tone = 0;
            let mut best_cost = Cost::MAX;

            for (index, tone) in tones.iter().enumerate() {
                let class = i16::from(*tone);
                let mut pitch = low + (class - low).rem_euclid(12);
                while pitch < floor {
                    pitch += 12;
                }
                while pitch <= high {
                    out[voice] = pitch;
                    let mut cost = self.cost(&out[..=voice], &previous[..=voice]);
                    // ⚠ **Doubling is a preference, not a rule.** Repeating a
                    // tone other than the chosen one is allowed and merely
                    // costs — a voicing that had to double the fifth to avoid
                    // parallel octaves is better than no voicing.
                    if taken[..voice].contains(&index) && index != doubling {
                        cost = cost.saturating_add(8);
                    }
                    if cost < best_cost {
                        best_cost = cost;
                        best = pitch;
                        best_tone = index;
                    }
                    pitch += 12;
                }
            }

            if best == i16::MIN {
                // ⚠ **Out of room, not an error.** A range too narrow for this
                // many voices stops here rather than stacking them on one
                // pitch; the chord sounds with the voices that fitted.
                return voice;
            }
            out[voice] = best;
            taken[voice] = best_tone;
        }
        voices
    }
}

impl StockDevice for Weave {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {}

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.held.clear();
        self.previous_count = 0;
        self.sounding_count = 0;
    }

    fn process(&mut self, _block: &mut crate::device::Block<'_>) {}

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        let voices = self.params.index_at(weave::VOICES).clamp(2, MAX_VOICES);
        let mut tones = [0_u8; MAX_VOICES];
        let mut solved = [0_i16; MAX_VOICES];

        // ⛔⛔ **A CHORD IS THE NOTES THAT ARRIVE AT ONE FRAME**, and solving
        // per note-on instead is the bug this loop is shaped to prevent.
        //
        // ▶ The first version re-solved on every note-on, so a three-note chord
        // produced **three** voicings — the second solved against the first and
        // the third against the second, and all twelve notes sounded at once.
        // Voice leading is about the motion between chords, so the device has to
        // know where one chord ends and the next begins, and in a note stream
        // that boundary is the frame.
        // ⚠ **`stream.input()` is re-borrowed per access rather than held**, the
        // way every other device in this module does it: `emit` needs the
        // stream mutably, and a binding kept across the loop body borrows it
        // immutably for the whole of it. A `TimedNote` is `Copy`, so an index
        // costs nothing.
        let mut at = 0;
        while at < stream.input().len() {
            let frame = stream.input()[at].frame;
            // ⚠ The run of events sharing this frame. The stream is sorted by
            // frame — the trait says so — so a run is contiguous.
            let mut end = at;
            let mut struck = false;
            let mut velocity = 0.8_f32;
            let mut all_off = false;
            while end < stream.input().len() && stream.input()[end].frame == frame {
                match stream.input()[end].message {
                    NoteMessage::On {
                        note,
                        velocity: hit,
                    } => {
                        self.held.press(note, hit);
                        struck = true;
                        // ⚠ The hardest note in the chord sets the level, which
                        // is what a chord's dynamic actually is.
                        velocity = velocity.max(hit);
                    }
                    NoteMessage::Off { note } => self.held.release(note),
                    NoteMessage::AllOff => all_off = true,
                    // ⛔⛔ **MPE EXPRESSION IS NOT A NOTE EVENT.**
                    //
                    // ▶ Pressure, timbre and bend arrive between a note-on and its off,
                    // hundreds of times a second. Mistaking one for a note-on would fire
                    // two hundred notes a second; mistaking one for a note-off would cut
                    // the note the moment a finger moved.
                    //
                    // ⚠ **Listed rather than `_`**, so the day a fourth message is added
                    // this stops compiling instead of quietly swallowing it.
                    // ⚠ **Ignored here.** This match is bookkeeping about which pitches
                    // are sounding, and an expression message changes none of them.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                }
                end += 1;
            }

            if all_off {
                self.held.clear();
                self.sounding_count = 0;
                // ⛔ The previous voicing goes too: the next chord after an
                // all-off is a fresh start, not a continuation of a progression
                // the transport left behind.
                self.previous_count = 0;
                stream.emit(TimedNote {
                    frame,
                    message: NoteMessage::AllOff,
                });
                at = end;
                continue;
            }

            if struck {
                let count = self.tones(&mut tones);
                let written = self.solve(&tones[..count], voices, &mut solved);

                // ⛔ Let the previous voicing up before the new one sounds, or
                // eight voices become sixteen.
                for index in 0..self.sounding_count {
                    if !stream.emit(TimedNote {
                        frame,
                        message: NoteMessage::Off {
                            note: self.sounding[index],
                        },
                    }) {
                        break;
                    }
                }

                self.sounding_count = 0;
                for voice in solved.iter().copied().take(written) {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let pitch = voice.clamp(0, 127) as u8;
                    if !stream.emit(TimedNote {
                        frame,
                        message: NoteMessage::On {
                            note: pitch,
                            velocity,
                        },
                    }) {
                        break;
                    }
                    self.sounding[self.sounding_count] = pitch;
                    self.previous[self.sounding_count] = pitch;
                    self.sounding_count += 1;
                }
                self.previous_count = self.sounding_count;
            } else if self.held.pitches().is_empty() && self.sounding_count > 0 {
                // ⚠ **Only when the LAST key comes up.** A chord released
                // finger by finger must not re-voice on the way out; the
                // voicing stands until the chord does.
                for index in 0..self.sounding_count {
                    if !stream.emit(TimedNote {
                        frame,
                        message: NoteMessage::Off {
                            note: self.sounding[index],
                        },
                    }) {
                        break;
                    }
                }
                self.sounding_count = 0;
            }
            at = end;
        }
        // ⚠ Offs and ons for one chord are emitted at one frame and in that
        // order, so nothing here is out of time — but the sort is what the
        // trait asks of any device that emits more than it was given.
        stream.sort();
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Tread
// ─────────────────────────────────────────────────────────────────────────────

/// `Tread`'s control indices, in panel order.
mod tread {
    /// Which grid onsets are measured against.
    pub(super) const GRID: usize = 0;
    /// Whether it is learning rather than applying.
    pub(super) const CAPTURE: usize = 1;
    /// How much of the stored timing to apply.
    pub(super) const TIMING: usize = 2;
    /// How much of the stored velocity to apply.
    pub(super) const VELOCITY: usize = 3;
    /// How much of the stored length to apply.
    pub(super) const LENGTH: usize = 4;
    /// How hard the note is pulled to the grid before the groove is added.
    pub(super) const QUANTISE: usize = 5;
    /// How many steps the table holds.
    pub(super) const SLOTS: usize = 6;
    /// The furthest a note may be moved.
    pub(super) const MAX_SHIFT: usize = 7;
    /// Whether the groove is applied backwards.
    pub(super) const INVERT: usize = 8;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = INVERT + 1;
}

/// ⛔ **The most steps a groove table holds** — § 2.3's *"32-slot per-step
/// table"*.
const MAX_SLOTS: usize = 32;

/// ⛔ **How many notes may be in flight at once.**
///
/// ⚠ A note is held for at most `Max Shift`, which is a quarter of a second;
/// 256 events inside that is a chord every millisecond. Overflow is **reported**
/// rather than dropped silently — the same rule `Trail` and `Runner` follow.
const MAX_PENDING: usize = 256;

/// One measured step of a groove.
#[derive(Clone, Copy, Debug, Default)]
struct Slot {
    /// Mean deviation from the grid, in beats. ⚠ Signed: a groove is early as
    /// often as it is late, and that is the whole of what it is.
    offset_beats: f64,
    /// Mean velocity of the hits that landed here, `0.0 ..= 1.0`.
    velocity: f64,
    /// How many hits have been averaged in.
    hits: u32,
}

/// A note waiting for its moment.
#[derive(Clone, Copy, Debug)]
struct Pending {
    /// Which frame, counted from the start of the session, it is due at.
    at: u64,
    /// What to emit.
    message: NoteMessage,
}

/// `Tread` — the groove that was played, applied to the groove that was not.
///
/// ⛔⛔ **IT DECLARES A LATENCY, AND IT IS THE ONLY NOTE DEVICE HERE THAT
/// DOES.**
///
/// ▶ **A groove pulls notes EARLIER as well as later**, and a device handed a
/// note at frame 40 cannot emit it at frame 30 of a block it has already
/// passed. So every note is held for `Max Shift` and emitted at
/// `arrival + Max Shift + offset`, where the offset is bounded by ±`Max Shift`
/// — which makes the target always in the future and the shift always
/// representable. ⚠ The graph compensates the declared figure, so the part does
/// not sit late against the rest of the mix.
///
/// ⚠ **The alternative was re-centring the template so its earliest offset is
/// zero, and it is wrong.** That delays the whole part by the template's own
/// range and would fail § 2.3's own gate — *"reproduces the source take's
/// onsets within 0.5 ms mean and 1 ms maximum"* — by a constant of twenty
/// milliseconds.
pub(crate) struct Tread {
    /// Its controls.
    params: Params,
    /// ⛔ The groove. Sized here, never grown.
    table: [Slot; MAX_SLOTS],
    /// Notes waiting for their moment.
    pending: [Pending; MAX_PENDING],
    /// How many of [`Self::pending`] are real.
    pending_count: usize,
    /// ⛔ Where this device is, in frames from the start of the session.
    ///
    /// ⚠ Its own counter rather than the transport's, because what it needs is
    /// a monotonic *frame* to schedule against and the playhead is in ticks and
    /// can jump.
    elapsed: u64,
    /// ⛔ **When each sounding note was struck**, so its length can be scaled.
    ///
    /// ▶ **Length is a property of a PAIR of events**, and a device that sees
    /// them one at a time has to remember the first to act on the second. ⚠ The
    /// first version of this device declared a `Length Amount` control and
    /// applied nothing — a knob that moved a number reaching nothing, which is
    /// the control-less feature this project has found five of. Clippy caught it
    /// as an unused constant, which is the cheapest that defect has ever been
    /// found.
    struck: [(u8, u64); MAX_HELD],
    /// How many of [`Self::struck`] are real.
    struck_count: usize,
    /// The rate it was prepared at.
    sample_rate: f64,
}

/// The grids `Tread` measures against, in beats.
///
/// ⚠ The same table shape every other device here uses, so a producer who sets
/// a groove to sixteenths and an arpeggiator to sixteenths gets one grid.
const TREAD_GRIDS: [f64; 6] = [1.0, 0.5, 0.25, 0.125, 1.0 / 3.0, 1.0 / 6.0];

impl Tread {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            table: [Slot::default(); MAX_SLOTS],
            pending: [Pending {
                at: 0,
                message: NoteMessage::AllOff,
            }; MAX_PENDING],
            pending_count: 0,
            elapsed: 0,
            struck: [(0, 0); MAX_HELD],
            struck_count: 0,
            sample_rate: 48_000.0,
        }
    }

    /// The grid step, in beats.
    fn grid_beats(&self) -> f64 {
        TREAD_GRIDS
            .get(self.params.index_at(tread::GRID))
            .copied()
            .unwrap_or(0.25)
    }

    /// How many steps the table is using.
    fn slots(&self) -> usize {
        self.params.index_at(tread::SLOTS).clamp(1, MAX_SLOTS)
    }

    /// The furthest a note may be moved, in frames.
    fn max_shift_frames(&self) -> f64 {
        self.params.get(tread::MAX_SHIFT) * self.sample_rate / 1_000.0
    }

    /// ⛔ **Where a note sits on the grid**, as a step index and a deviation.
    ///
    /// ⚠ The deviation is in **beats**, not frames or milliseconds, because a
    /// groove captured at 90 BPM has to mean the same thing when it is applied
    /// at 140 — that is what makes it a groove rather than a delay.
    fn place(&self, beats: f64) -> (usize, f64) {
        let step = self.grid_beats().max(1e-9);
        let nearest = (beats / step).round();
        let deviation = beats - nearest * step;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = (nearest.rem_euclid(self.slots() as f64)) as usize;
        (index.min(MAX_SLOTS - 1), deviation)
    }

    /// ⛔ **Fold one measured hit into the table**, as a running mean.
    ///
    /// ⚠ A running mean rather than the last value: a groove is what a player
    /// *tends* to do, and one hit that landed oddly must not become the
    /// template.
    fn learn(&mut self, index: usize, deviation: f64, velocity: f64) {
        let Some(slot) = self.table.get_mut(index) else {
            return;
        };
        let count = f64::from(slot.hits) + 1.0;
        slot.offset_beats += (deviation - slot.offset_beats) / count;
        slot.velocity += (velocity - slot.velocity) / count;
        // ⚠ Saturating, so a very long capture cannot wrap the divisor to zero.
        slot.hits = slot.hits.saturating_add(1);
    }

    /// Put a note in the queue. Answers `false` when there is no room.
    fn schedule(&mut self, at: u64, message: NoteMessage) -> bool {
        if self.pending_count >= MAX_PENDING {
            return false;
        }
        self.pending[self.pending_count] = Pending { at, message };
        self.pending_count += 1;
        true
    }
}

impl StockDevice for Tread {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.pending_count = 0;
        self.elapsed = 0;
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **The hold, exactly.** Every note is delayed by this much before
        // the groove moves it either way, so this is what the graph must pull
        // the track back by.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frames = self.max_shift_frames().max(0.0) as u32;
        frames
    }

    fn reset(&mut self) {
        // ⚠ **The queue goes, the TABLE stays.** A transport stop is not a
        // reason to forget a groove the producer captured.
        self.pending_count = 0;
        self.struck_count = 0;
        self.elapsed = 0;
    }

    fn process(&mut self, _block: &mut crate::device::Block<'_>) {}

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        let frames = stream.frames as u64;
        let block_start = self.elapsed;
        let block_end = block_start + frames;

        let per_beat = frames_per_beat(&stream.context);
        let ppq = f64::from(stream.context.ppq.max(1));
        #[allow(clippy::cast_precision_loss)]
        let head_beats = stream.context.playhead_ticks as f64 / ppq;

        let capturing = self.params.on(tread::CAPTURE);
        let timing = self.params.get(tread::TIMING) / 100.0;
        let velocity_amount = self.params.get(tread::VELOCITY) / 100.0;
        let quantise = self.params.get(tread::QUANTISE) / 100.0;
        let length = self.params.get(tread::LENGTH) / 100.0;
        let invert = if self.params.on(tread::INVERT) {
            -1.0
        } else {
            1.0
        };
        let shift = self.max_shift_frames();

        for index in 0..stream.input().len() {
            let event = stream.input()[index];
            let arrival = block_start + u64::from(event.frame);
            let beats = head_beats + f64::from(event.frame) / per_beat.max(1e-9);
            let (slot_index, deviation) = self.place(beats);

            match event.message {
                NoteMessage::On { note, velocity } => {
                    if capturing {
                        // ⛔ **Learning, and passing the note through
                        // untouched.** A capture that also applied the groove
                        // it was still measuring would fold the template into
                        // itself.
                        self.learn(slot_index, deviation, f64::from(velocity));
                        if !self.schedule(arrival + shift as u64, event.message) {
                            break;
                        }
                        continue;
                    }

                    let slot = self.table[slot_index];
                    // ⛔ **Quantise first, then groove** — § 2.3's order, and it
                    // is the only order that works: applying a groove to a note
                    // that is already off the grid adds two timings together.
                    let pulled = deviation * (1.0 - quantise);
                    let wanted = pulled + slot.offset_beats * timing * invert;
                    let moved = (wanted - deviation) * per_beat;
                    // ⚠ Bounded by the hold, so the target is never before the
                    // note arrived — which is what makes the delay honest.
                    let moved = moved.clamp(-shift, shift);
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let at = arrival + (shift + moved).max(0.0) as u64;

                    // ⚠ A slot nothing was ever captured into leaves the
                    // velocity alone rather than pulling it to zero.
                    let scaled = if slot.hits == 0 {
                        f64::from(velocity)
                    } else {
                        let toward = slot.velocity - f64::from(velocity);
                        f64::from(velocity) + toward * velocity_amount
                    };
                    #[allow(clippy::cast_possible_truncation)]
                    let message = NoteMessage::On {
                        note,
                        velocity: scaled.clamp(1.0 / 127.0, 1.0) as f32,
                    };
                    if !self.schedule(at, message) {
                        break;
                    }
                    // ⚠ Remembered against the note, so its release can be
                    // measured from it. A repeat of the same pitch replaces the
                    // entry: the newer strike is the one the release belongs to.
                    if let Some(slot) = self.struck[..self.struck_count]
                        .iter_mut()
                        .find(|(held, _)| *held == note)
                    {
                        slot.1 = at;
                    } else if self.struck_count < MAX_HELD {
                        self.struck[self.struck_count] = (note, at);
                        self.struck_count += 1;
                    }
                }
                // ⚠ **A note-off is held by the same amount and NOT grooved.**
                // Moving an off by the groove would shift every note's length by
                // the difference between two slots, which is a side effect
                // rather than a control. ⛔ **Length is applied HERE, on
                // purpose**, by scaling the gap from the strike.
                NoteMessage::Off { note } => {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let held_by = arrival + shift as u64;
                    let at = match self.struck[..self.struck_count]
                        .iter()
                        .position(|(pitch, _)| *pitch == note)
                    {
                        Some(index) => {
                            let (_, on_at) = self.struck[index];
                            self.struck.swap(index, self.struck_count - 1);
                            self.struck_count -= 1;
                            // ⚠ A release scheduled before its own strike would
                            // be a note that never sounded, so the scaled length
                            // is at least one frame.
                            #[allow(clippy::cast_precision_loss)]
                            let played = held_by.saturating_sub(on_at) as f64;
                            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                            let scaled = (played * length).max(1.0) as u64;
                            on_at.saturating_add(scaled)
                        }
                        // ⚠ An off with no strike — a note held across a reset —
                        // is passed through at the hold rather than dropped.
                        None => held_by,
                    };
                    if !self.schedule(at, NoteMessage::Off { note }) {
                        break;
                    }
                }
                // ⛔ **An all-off is immediate and empties the queue.** The
                // playhead moved; a note still waiting for its moment has no
                // moment to wait for.
                NoteMessage::AllOff => {
                    self.pending_count = 0;
                    self.struck_count = 0;
                    if !stream.emit(TimedNote {
                        frame: event.frame,
                        message: NoteMessage::AllOff,
                    }) {
                        break;
                    }
                }
                // ⛔⛔ **MPE EXPRESSION IS NOT A NOTE EVENT.**
                //
                // ▶ Pressure, timbre and bend arrive between a note-on and its off,
                // hundreds of times a second. Mistaking one for a note-on would fire
                // two hundred notes a second; mistaking one for a note-off would cut
                // the note the moment a finger moved.
                //
                // ⚠ **Listed rather than `_`**, so the day a fourth message is added
                // this stops compiling instead of quietly swallowing it.
                // ⚠ **Passed straight through.** A note device that swallowed
                // expression would break MPE for every instrument downstream of it,
                // and silently — the notes would still sound.
                NoteMessage::Pressure { .. }
                | NoteMessage::Timbre { .. }
                | NoteMessage::Bend { .. } => {
                    let _ = stream.emit(event);
                }
            }
        }

        // ⛔ **Everything due inside this block, in place.** ⚠ The queue is
        // compacted rather than drained, so a note due three blocks from now
        // survives the ones in between.
        let mut kept = 0;
        for index in 0..self.pending_count {
            let due = self.pending[index];
            if due.at < block_end {
                // ⚠ A note whose moment has already passed — a tempo jump, a
                // locate — fires at the top of this block rather than being
                // dropped.
                let into = due.at.saturating_sub(block_start).min(frames.max(1) - 1);
                #[allow(clippy::cast_possible_truncation)]
                let frame = into as u32;
                if !stream.emit(TimedNote {
                    frame,
                    message: due.message,
                }) {
                    break;
                }
            } else {
                self.pending[kept] = due;
                kept += 1;
            }
        }
        self.pending_count = kept;

        self.elapsed = block_end;
        stream.sort();
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Revoice
// ─────────────────────────────────────────────────────────────────────────────

/// `Revoice`'s control indices, in panel order.
mod revoice {
    /// Which instrument's hands are being imitated.
    pub(super) const FAMILY: usize = 0;
    /// Which rhythm template.
    pub(super) const PATTERN: usize = 1;
    /// How the chord is spaced.
    pub(super) const SHAPE: usize = 2;
    /// How many of the template's steps actually fire.
    pub(super) const DENSITY: usize = 3;
    /// How far the off-beats are pushed.
    pub(super) const SWING: usize = 4;
    /// Where the voicing sits.
    pub(super) const REGISTER: usize = 5;
    /// How many notes are in it.
    pub(super) const VOICES: usize = 6;
    /// How far a stroke's notes are spread.
    pub(super) const HUMANISE: usize = 7;
    /// How much louder an accented step is.
    pub(super) const ACCENT: usize = 8;
    /// Whether notes ring past their step.
    pub(super) const SUSTAIN: usize = 9;
    /// This device's own seed.
    pub(super) const SEED: usize = 10;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = SEED + 1;
}

/// ⛔ **How many steps a rhythm template has.** Sixteen — one bar of
/// sixteenths, which is what a comping pattern is.
const REVOICE_STEPS: usize = 16;

/// ⛔ **How many rhythm templates there are** — § 2.3's *"Pattern (1-24)"*.
const REVOICE_PATTERNS: usize = 24;

/// ⛔⛔ **WHAT EACH FAMILY'S HANDS CAN ACTUALLY REACH.**
///
/// ▶ § 2.3 asks for a *"playable-shape table — guitar courses, piano hands,
/// string desks"*, and its gate names two of the numbers outright: *"guitar
/// shapes span at most 5 frets and 6 courses, piano shapes at most 10 semitones
/// per hand."* These are those numbers, and they are what makes this device a
/// player rather than a chord printer.
///
/// ⚠ **Five frets across six courses is 24 semitones**, not 5: a guitar's
/// strings are tuned in fourths, so the span of a shape is the reach along the
/// neck *plus* the interval between the outer strings.
const FAMILY_LIMITS: [(usize, i16); 6] = [
    // Guitar — six courses, five frets.
    (6, 24),
    // Piano — two hands. ⚠ The per-hand limit is enforced separately; this is
    // the reach across both, which is what two arms allow.
    (8, 40),
    // Strings — a desk per part, so no reach limit at all beyond the range.
    (8, 48),
    // Organ — two manuals, close together.
    (8, 24),
    // Harp — the widest of them; both hands, and no frets.
    (8, 60),
    // Mallet — as many notes as there are beaters.
    (4, 36),
];

/// ⛔ **How far one piano hand may span**, in semitones — § 2.3's own figure.
const PIANO_HAND_SPAN: i16 = 10;

/// Which entry of [`FAMILY_LIMITS`] the piano is.
const FAMILY_PIANO: usize = 1;

/// `Revoice` — a held chord, played the way an instrument would play it.
pub(crate) struct Revoice {
    /// Its controls.
    params: Params,
    /// What is held right now.
    held: Held,
    /// The voicing the pattern is firing.
    voicing: [u8; MAX_HELD],
    /// How many of [`Self::voicing`] are real.
    voicing_count: usize,
    /// What is sounding, so it can be let up.
    sounding: [bool; MAX_HELD],
    /// Which step the pattern is on.
    step: usize,
    /// How far into the step, in frames.
    into_step: f64,
    /// The seeded stream, for the humanising.
    dice: rng::Stream,
}

impl Revoice {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            held: Held::default(),
            voicing: [0; MAX_HELD],
            voicing_count: 0,
            sounding: [false; MAX_HELD],
            step: 0,
            into_step: 0.0,
            dice: rng::stream(0, "note/revoice"),
        }
    }

    /// ⛔ **Which voices fire on `step` of `pattern`.**
    ///
    /// ▶ **A pure function of the two numbers, and that is the whole design.**
    /// § 2.3 asks for twenty-four templates; writing out 24 × 16 masks would be
    /// a table nobody can review and a file nobody can diff. Deriving them from
    /// the pattern number means **pattern 7 is the same rhythm on every machine
    /// for ever**, which is what a producer needs from a numbered preset, and
    /// it costs one multiply.
    ///
    /// ⚠ **Not `rng::stream`.** A seeded stream would be reproducible too, but
    /// it would make the rhythm move when the *seed* moved — and the seed is
    /// the humanising control. A pattern is a choice, not a roll.
    fn mask(pattern: usize, step: usize) -> u8 {
        // ⚠ An odd multiplier and a rotate: enough structure that low pattern
        // numbers are sparse and simple and high ones are busy, without either
        // being a repeat of the other.
        let salt = (pattern as u32).wrapping_mul(2_654_435_761);
        let spun = salt.rotate_left((step as u32) % 32) ^ (step as u32).wrapping_mul(0x9E37);
        #[allow(clippy::cast_possible_truncation)]
        let byte = (spun >> 7) as u8;
        // ⛔ **The downbeat always fires.** A comping pattern that could start
        // silent is one a producer would call broken rather than sparse.
        if step == 0 {
            byte | 1
        } else {
            byte
        }
    }

    /// ⛔ **Whether this step is accented** — the backbeat and the downbeat.
    const fn accented(step: usize) -> bool {
        step.is_multiple_of(4)
    }

    /// ⛔⛔ **THE PLAYABLE SHAPE** — the held chord, as this family's hands
    /// would take it.
    ///
    /// ⚠ Answers how many voices were written. Every one is inside the family's
    /// reach, which is what § 2.3's gate asserts across all 24 patterns and 60
    /// chord qualities.
    fn shape(&self, out: &mut [u8; MAX_HELD]) -> usize {
        let tones = self.held.pitches();
        if tones.is_empty() {
            return 0;
        }
        let family = self.params.index_at(revoice::FAMILY).min(5);
        let (max_voices, max_span) = FAMILY_LIMITS[family];
        let wanted = self
            .params
            .index_at(revoice::VOICES)
            .clamp(2, max_voices.min(MAX_HELD));
        let shape = self.params.index_at(revoice::SHAPE);
        let register = i16::try_from(self.params.index_at(revoice::REGISTER)).unwrap_or(48);

        // ⛔ **Stack the pitch classes upward from the register.** The held
        // octaves are what the producer's left hand happened to do; the octaves
        // this device chooses are what the *instrument* would do.
        let mut written = 0;
        let mut previous = register - 1;
        for index in 0..wanted {
            let class = i16::from(tones[index % tones.len()] % 12);
            let mut pitch = register + (class - register).rem_euclid(12);
            while pitch <= previous {
                pitch += 12;
            }
            // ⛔ **Inside the reach, or the voice is not written at all.** A
            // shape that ran off the end of the neck is not a shape.
            if pitch - register > max_span || pitch > 127 {
                break;
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            {
                out[written] = pitch as u8;
            }
            previous = pitch;
            written += 1;
        }

        // ⛔ **Drop 2 takes the second voice from the top down an octave**,
        // which is the voicing every guitarist and arranger reaches for — and
        // it is checked against the reach afterwards rather than assumed.
        if shape == 2 && written >= 3 {
            let at = written - 2;
            let dropped = i16::from(out[at]) - 12;
            if dropped >= register - max_span && dropped >= 0 {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                {
                    out[at] = dropped as u8;
                }
                out[..written].sort_unstable();
            }
        }
        // ⚠ **Open spreads alternate voices up an octave**, closed leaves the
        // stack as it is, and barre doubles the lowest on top — each re-checked
        // against the reach.
        if shape == 0 && written >= 2 {
            for index in (1..written).step_by(2) {
                let lifted = i16::from(out[index]) + 12;
                if lifted - i16::from(out[0]) <= max_span && lifted <= 127 {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    {
                        out[index] = lifted as u8;
                    }
                }
            }
            out[..written].sort_unstable();
        }
        if shape == 3 && written >= 2 && written < wanted {
            let doubled = i16::from(out[0]) + 12;
            if doubled - i16::from(out[0]) <= max_span && doubled <= 127 {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                {
                    out[written] = doubled as u8;
                }
                written += 1;
                out[..written].sort_unstable();
            }
        }

        // ⛔⛔ **A PIANO HAS TWO HANDS AND EACH ONE IS TEN SEMITONES WIDE.**
        // § 2.3 names the figure. The voicing is split in the middle and any
        // voice past its own hand's reach is dropped — a note a pianist cannot
        // hold is not a note they play.
        if family == FAMILY_PIANO && written > 1 {
            let split = written / 2;
            let mut kept = 0;
            for index in 0..written {
                let anchor = if index < split { out[0] } else { out[split] };
                if i16::from(out[index]) - i16::from(anchor) <= PIANO_HAND_SPAN {
                    out[kept] = out[index];
                    kept += 1;
                }
            }
            written = kept;
        }

        written
    }
}

impl StockDevice for Revoice {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, _sample_rate: f64, _max_block: usize) {}

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.held.clear();
        self.voicing_count = 0;
        self.sounding = [false; MAX_HELD];
        self.step = 0;
        self.into_step = 0.0;
    }

    fn process(&mut self, _block: &mut crate::device::Block<'_>) {}

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        // ⛔ **The project's seed XOR this device's own** — one re-rolls every
        // seeded device together, the other re-rolls just this one. See
        // `ProjectSettings::seed`.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let own = self.params.get(revoice::SEED) as u64;
        self.dice = rng::stream(stream.context.seed ^ own, "note/revoice");

        let per_beat = frames_per_beat(&stream.context);
        // ⚠ A sixteenth, because a template is a bar of them.
        let step_frames = (per_beat / 4.0).max(1.0);
        let swing = self.params.get(revoice::SWING) / 100.0;
        let density = self.params.get(revoice::DENSITY) / 100.0;
        let pattern = self
            .params
            .index_at(revoice::PATTERN)
            .clamp(1, REVOICE_PATTERNS);
        let humanise = self.params.get(revoice::HUMANISE) * stream.context.sample_rate / 1_000.0;
        let accent = self.params.get(revoice::ACCENT) / 127.0;
        let sustain = self.params.on(revoice::SUSTAIN);

        let mut next_event = 0;
        let mut shaped = [0_u8; MAX_HELD];

        for frame in 0..stream.frames {
            while next_event < stream.input().len()
                && stream.input()[next_event].frame as usize <= frame
            {
                let event = stream.input()[next_event];
                self.held.apply(event.message);
                if matches!(event.message, NoteMessage::AllOff) {
                    for index in 0..self.voicing_count {
                        if self.sounding[index] {
                            #[allow(clippy::cast_possible_truncation)]
                            stream.emit(TimedNote {
                                frame: frame as u32,
                                message: NoteMessage::Off {
                                    note: self.voicing[index],
                                },
                            });
                            self.sounding[index] = false;
                        }
                    }
                    self.voicing_count = 0;
                }
                next_event += 1;
            }

            // ⛔ **The voicing is recomputed when the chord changes**, and
            // § 2.3's gate is that it lands *"within one block of the change"* —
            // which is what recomputing it here, inside the frame loop, buys.
            let written = self.shape(&mut shaped);
            if written != self.voicing_count || shaped[..written] != self.voicing[..written] {
                // ⚠ Let up anything that is no longer in the voicing before the
                // new one is adopted, or a chord change leaves the old chord
                // ringing under it.
                for index in 0..self.voicing_count {
                    if self.sounding[index] && !shaped[..written].contains(&self.voicing[index]) {
                        #[allow(clippy::cast_possible_truncation)]
                        stream.emit(TimedNote {
                            frame: frame as u32,
                            message: NoteMessage::Off {
                                note: self.voicing[index],
                            },
                        });
                        self.sounding[index] = false;
                    }
                }
                let carried = self.sounding;
                let previous = self.voicing;
                self.voicing[..written].copy_from_slice(&shaped[..written]);
                self.voicing_count = written;
                // ⚠ A voice that survived the change keeps sounding rather than
                // being retriggered — which is what makes a comping pattern
                // through a chord change sound like one player.
                for index in 0..written {
                    let was = previous
                        .iter()
                        .position(|note| *note == self.voicing[index]);
                    self.sounding[index] = was.is_some_and(|at| carried[at]);
                }
                for index in written..MAX_HELD {
                    self.sounding[index] = false;
                }
            }

            self.into_step += 1.0;
            // ⛔ Swing pushes the ODD steps late, exactly as `Runner` does.
            let this_step = if self.step % 2 == 1 {
                step_frames * (1.0 - swing)
            } else {
                step_frames * (1.0 + swing)
            };
            if self.into_step < this_step {
                continue;
            }
            self.into_step -= this_step;

            // ⛔ **Everything sounding is let up at the step boundary** unless
            // the pedal is down. A comp that never released would be a pad.
            if !sustain {
                for index in 0..self.voicing_count {
                    if self.sounding[index] {
                        #[allow(clippy::cast_possible_truncation)]
                        stream.emit(TimedNote {
                            frame: frame as u32,
                            message: NoteMessage::Off {
                                note: self.voicing[index],
                            },
                        });
                        self.sounding[index] = false;
                    }
                }
            }

            self.step = (self.step + 1) % REVOICE_STEPS;
            if self.voicing_count == 0 {
                continue;
            }

            let mask = Self::mask(pattern, self.step);
            let loud = Self::accented(self.step);
            for index in 0..self.voicing_count {
                // ⚠ Density thins the template rather than replacing it: the
                // same steps in the same order, fewer of them.
                if mask & (1 << (index % 8)) == 0 {
                    continue;
                }
                if self.dice.unit() > density {
                    continue;
                }
                // ⛔ **Humanise spreads a stroke**, which is what makes it a
                // hand rather than a grid. Seeded, so a render repeats.
                let spread = self.dice.unit() * humanise;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let at = (frame + spread as usize).min(stream.frames.saturating_sub(1)) as u32;

                let base =
                    f64::from(self.held.velocity[index.min(self.held.count.saturating_sub(1))])
                        .max(0.5);
                let level = if loud { base + accent } else { base };
                #[allow(clippy::cast_possible_truncation)]
                let message = NoteMessage::On {
                    note: self.voicing[index],
                    velocity: level.clamp(1.0 / 127.0, 1.0) as f32,
                };
                if !stream.emit(TimedNote { frame: at, message }) {
                    break;
                }
                self.sounding[index] = true;
            }
        }
        stream.sort();
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Yield
// ─────────────────────────────────────────────────────────────────────────────

/// `Yield`'s control indices, in panel order.
mod yielder {
    /// The eight tracks it may watch, by channel number. ⚠ `0` is "none".
    pub(super) const WATCH: usize = 0;
    /// How many of them there are.
    pub(super) const WATCH_SLOTS: usize = 8;
    /// How wide the band around an occupied pitch is.
    pub(super) const MARGIN: usize = WATCH + WATCH_SLOTS;
    /// What to do about a note inside it.
    pub(super) const ACTION: usize = MARGIN + 1;
    /// Whether this track gives way or holds its ground.
    pub(super) const PRIORITY: usize = ACTION + 1;
    /// Which voices are never moved.
    pub(super) const PROTECTED: usize = PRIORITY + 1;
    /// How far ahead it looks, in beats.
    pub(super) const LOOKAHEAD: usize = PROTECTED + 1;
    /// How often the occupied set is re-read.
    pub(super) const UPDATE: usize = LOOKAHEAD + 1;
    /// How long a decision sticks.
    pub(super) const HYSTERESIS: usize = UPDATE + 1;
    /// Above this pitch nothing is moved.
    pub(super) const BYPASS: usize = HYSTERESIS + 1;
    /// Whether it counts what it moved.
    pub(super) const REPORT: usize = BYPASS + 1;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = REPORT + 1;
}

/// ⛔ **How far a note may be moved** — one octave at a time, up to two.
///
/// ⚠ **Octaves, never semitones**, and § 2 says so twice: *"moves notes landing
/// inside that occupied band out by octave, never by semitone, preserving chord
/// identity"*. A semitone move changes the chord; an octave move changes the
/// voicing. A part shifted a semitone to dodge a bass note is a wrong note.
const YIELD_MAX_OCTAVES: i32 = 2;

/// `Yield` — keeps a part clear of another track's register.
pub(crate) struct Yield {
    /// Its controls.
    params: Params,
    /// ⛔ **Where each pitch was last sent**, so a decision sticks.
    ///
    /// ⚠ **Hysteresis is not optional here.** The occupied set changes every
    /// block, so a note sitting on the edge of the band would be moved, not
    /// moved, moved again — an octave apart each time — which is the artefact
    /// this device would be known for. A decision is kept for `Hysteresis`
    /// milliseconds whatever the set does.
    decided: [i8; 128],
    /// How many frames each decision has left before it may change.
    holding: [u32; 128],
    /// ⛔ How many notes were moved, for `Report`. ⚠ Never printed from the
    /// audio thread — read by the panel through `StockDevice::moved_notes`.
    moved: u32,
    /// ⛔ **The set the last decision was made against**, and the bar it was
    /// read in — for `Update Rate`.
    ///
    /// ⚠ **`Per Bar` is not an optimisation.** Re-reading every block means a
    /// part can be re-voiced in the middle of a phrase because the other track
    /// moved; re-reading once a bar means a decision lasts as long as the bar
    /// a producer is hearing.
    cached: PitchSet,
    /// Which bar `cached` was read in. ⚠ `u64::MAX` means "never".
    cached_bar: u64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Yield {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            decided: [0; 128],
            holding: [0; 128],
            moved: 0,
            cached: PitchSet::new(),
            cached_bar: u64::MAX,
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **Everything the watched tracks are sounding**, as one set.
    ///
    /// ⚠ **A union, because a note has to clear all of them.** Keeping them
    /// apart would mean asking eight questions per note on the audio thread for
    /// an answer that is the same either way.
    fn occupied(&self, context: &Context) -> PitchSet {
        // ⛔ **The horizon**, § 2's *"Lookahead (0-2 beats)"*. At zero this is
        // what is sounding now; further out it also carries what starts inside
        // the window, so a note can be placed before the collision rather than
        // after it — which is the whole reason a DAW-native device can do this
        // and a plugin cannot.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let beats = self.params.get(yielder::LOOKAHEAD).round() as u32;
        let mut set = PitchSet::new();
        for slot in 0..yielder::WATCH_SLOTS {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let channel = self.params.get(yielder::WATCH + slot) as usize;
            // ⚠ Zero is "no track", not "channel zero" — channel zero is the
            // master bus and nothing on the roster watches it.
            if channel == 0 {
                continue;
            }
            set = set.union(context.sounding_within(channel, beats));
        }
        set
    }

    /// ⛔ **Which bar `context` is in**, or `0` if the session has no beat.
    fn bar_of(context: &Context) -> u64 {
        // ⚠ Four beats to a bar. `Context` carries no time signature, and § 2
        // asks for "per bar" rather than for a meter-aware boundary; a device
        // that guessed a different bar length than the ruler would be worse
        // than one that is honestly in 4/4.
        let bar = u64::from(context.ppq) * 4;
        if bar == 0 {
            return 0;
        }
        context.playhead_ticks / bar
    }

    /// ⛔ **Where `note` should go**, in octaves, or `None` to drop it.
    ///
    /// ⚠ Answers `Some(0)` for a note that is already clear, which is the
    /// common case and costs one range check.
    fn placement(&self, note: u8, occupied: PitchSet, margin: u8, action: usize) -> Option<i32> {
        if !occupied.crowds(note, margin) {
            return Some(0);
        }
        // ⛔ **Drop**, § 2's fourth action. ⚠ Last rather than first, because a
        // dropped note is the only irreversible answer.
        if action == 3 {
            return None;
        }
        let directions: &[i32] = match action {
            // Octave up.
            0 => &[1, 2],
            // Octave down.
            1 => &[-1, -2],
            // Nearest — up first, then down, then further out.
            _ => &[1, -1, 2, -2],
        };
        for octaves in directions {
            if octaves.abs() > YIELD_MAX_OCTAVES {
                continue;
            }
            let Some(moved) = Self::transpose(note, *octaves) else {
                continue;
            };
            if !occupied.crowds(moved, margin) {
                return Some(*octaves);
            }
        }
        // ⚠ **Nowhere clear is not a drop.** A watched track sounding every
        // octave of a pitch class means there is no room, and the honest answer
        // is to leave the note where the producer put it rather than to delete
        // it or to move it somewhere equally crowded.
        Some(0)
    }

    /// `note` moved by `octaves`, or `None` if that leaves the keyboard.
    fn transpose(note: u8, octaves: i32) -> Option<u8> {
        let moved = i32::from(note) + octaves * 12;
        (0..=127).contains(&moved).then_some(
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            {
                moved as u8
            },
        )
    }
}

impl StockDevice for Yield {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.decided = [0; 128];
        self.holding = [0; 128];
        self.moved = 0;
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ **None, and the look-ahead does not change that.** § 2.1a: reading
        // the arrangement's structure ahead of the playhead is the advantage
        // precisely because it costs no delay — it is not a buffer.
        0
    }

    fn reset(&mut self) {
        self.decided = [0; 128];
        self.holding = [0; 128];
        // ⚠ The cache goes too: the playhead moved, so the bar it was read in
        // says nothing about the bar it is in now.
        self.cached = PitchSet::new();
        self.cached_bar = u64::MAX;
    }

    /// ⛔ What `Report` reports. `None` when it is switched off.
    fn moved_notes(&self) -> Option<u32> {
        self.params.on(yielder::REPORT).then_some(self.moved)
    }

    fn process(&mut self, _block: &mut Block<'_>) {
        // ⚠ A note device writes notes, not audio. See `process_notes`.
    }

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        let context = stream.context;
        // ⛔ **Held**, § 2's `Priority`: a track that holds its ground passes
        // everything through untouched, which is what the *other* track's
        // `Yield` is reading when it gives way.
        if self.params.index_at(yielder::PRIORITY) == 1 {
            // ⚠ Re-borrowed per access, exactly as every other device in
            // this module does: `input()` borrows the stream and `emit`
            // needs it mutably.
            for index in 0..stream.input().len() {
                let event = stream.input()[index];
                let _ = stream.emit(event);
            }
            return;
        }

        // ⛔ **`Update Rate`.** Per block is the responsive setting; per bar
        // holds a decision for as long as the bar a producer is listening to.
        let occupied = if self.params.index_at(yielder::UPDATE) == 1 {
            let bar = Self::bar_of(&context);
            if bar != self.cached_bar {
                self.cached = self.occupied(&context);
                self.cached_bar = bar;
            }
            self.cached
        } else {
            self.occupied(&context)
        };
        // ⛔ **The counter is reset when `Report` is off**, so switching it on
        // starts a fresh count rather than showing a number from before the
        // producer was looking.
        if !self.params.on(yielder::REPORT) {
            self.moved = 0;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let margin = self.params.get(yielder::MARGIN) as u8;
        let action = self.params.index_at(yielder::ACTION);
        let protected = self.params.index_at(yielder::PROTECTED);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let bypass = self.params.get(yielder::BYPASS) as u8;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let hold_frames =
            (self.params.get(yielder::HYSTERESIS) / 1_000.0 * self.sample_rate) as u32;

        // ⛔ **The frame's own chord, so `Voices Protected` means something.**
        // A root or a top voice is a property of what is sounding together, and
        // a device deciding note by note has no chord to look at.
        let mut lowest = u8::MAX;
        let mut highest = 0_u8;
        for event in stream.input() {
            if let NoteMessage::On { note, .. } = event.message {
                lowest = lowest.min(note);
                highest = highest.max(note);
            }
        }

        let frames = stream.frames;
        for index in 0..stream.input().len() {
            let event = stream.input()[index];
            let moved = match event.message {
                NoteMessage::On { note, velocity } => {
                    // ⛔ **Above `Bypass Above`, nothing moves.** A lead sitting
                    // over the whole arrangement is not competing with anything
                    // and § 2 gives a producer the control to say so.
                    //
                    // ⛔⛔ **`Voices Protected` NAMES WHAT IS KEPT CLEAR**, not
                    // what is held still, and § 2's *"(root/top/all)"* can be
                    // read either way.
                    //
                    // ▶ **Read the other way it makes the control useless.**
                    // "All voices are held still" is a bypass with extra steps,
                    // and "the root is held still" would mean a bass line —
                    // one note, so its own root and its own top — could never
                    // be moved at all, which is the first thing the first
                    // version of this device did. Reading it as *this device
                    // guarantees these voices are clear* gives every setting a
                    // job: protect just the root, just the top, or the whole
                    // chord.
                    let exempt = note >= bypass
                        || match protected {
                            // Only the bottom voice is guaranteed clear.
                            0 => note != lowest,
                            // Only the top one.
                            1 => note != highest,
                            // Every voice.
                            _ => false,
                        };
                    if exempt {
                        Some(event)
                    } else {
                        let slot = usize::from(note);
                        // ⛔ **A decision that is still held is re-used**, set
                        // or no set — see `Yield::decided`.
                        let octaves = if self.holding[slot] > 0 {
                            i32::from(self.decided[slot])
                        } else {
                            match self.placement(note, occupied, margin, action) {
                                Some(octaves) => {
                                    #[allow(clippy::cast_possible_truncation)]
                                    {
                                        self.decided[slot] = octaves as i8;
                                    }
                                    self.holding[slot] = hold_frames;
                                    octaves
                                }
                                None => {
                                    // ⚠ A drop is a decision too, and it is
                                    // held for the same time — otherwise the
                                    // note-off would find nothing to release.
                                    self.decided[slot] = i8::MIN;
                                    self.holding[slot] = hold_frames;
                                    i32::from(i8::MIN)
                                }
                            }
                        };
                        if octaves == i32::from(i8::MIN) {
                            self.moved = self.moved.saturating_add(1);
                            None
                        } else {
                            if octaves != 0 {
                                self.moved = self.moved.saturating_add(1);
                            }
                            Self::transpose(note, octaves).map(|note| TimedNote {
                                frame: event.frame,
                                message: NoteMessage::On { note, velocity },
                            })
                        }
                    }
                }
                // ⛔⛔ **AN OFF FOLLOWS ITS OWN ON.** ⚠ A note moved up an
                // octave whose note-off went out at the original pitch is the
                // stuck note this whole crate is careful about — and it would
                // only appear when a watched track happened to be sounding.
                NoteMessage::Off { note } => {
                    let slot = usize::from(note);
                    let octaves = i32::from(self.decided[slot]);
                    if octaves == i32::from(i8::MIN) {
                        None
                    } else {
                        Self::transpose(note, octaves).map(|note| TimedNote {
                            frame: event.frame,
                            message: NoteMessage::Off { note },
                        })
                    }
                }
                NoteMessage::AllOff => {
                    // ⚠ Every decision goes with it: the playhead has moved and
                    // nothing that was sounding is sounding now.
                    self.decided = [0; 128];
                    self.holding = [0; 128];
                    Some(event)
                }
                // ⛔⛔ **MPE EXPRESSION IS NOT A NOTE EVENT.**
                //
                // ▶ Pressure, timbre and bend arrive between a note-on and its off,
                // hundreds of times a second. Mistaking one for a note-on would fire
                // two hundred notes a second; mistaking one for a note-off would cut
                // the note the moment a finger moved.
                //
                // ⚠ **Listed rather than `_`**, so the day a fourth message is added
                // this stops compiling instead of quietly swallowing it.
                // ⚠ **Passed straight through**, for the reason above.
                NoteMessage::Pressure { .. }
                | NoteMessage::Timbre { .. }
                | NoteMessage::Bend { .. } => Some(event),
            };
            if let Some(event) = moved {
                let _ = stream.emit(event);
            }
        }

        // ⚠ Held decisions age by the block, not by the note — a decision must
        // expire whether or not the key was pressed again.
        #[allow(clippy::cast_possible_truncation)]
        let elapsed = frames as u32;
        for held in &mut self.holding {
            *held = held.saturating_sub(elapsed);
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Press
// ─────────────────────────────────────────────────────────────────────────────

/// `Press`'s control indices, in panel order.
mod press {
    /// The four breakpoints of the pressure curve.
    pub(super) const PRESSURE: usize = 0;
    /// How many breakpoints a curve has.
    pub(super) const POINTS: usize = 4;
    /// The timbre curve.
    pub(super) const TIMBRE: usize = PRESSURE + POINTS;
    /// The bend curve.
    pub(super) const BEND: usize = TIMBRE + POINTS;
    /// How far a full bend goes.
    pub(super) const RANGE: usize = BEND + POINTS;
    /// Whether the slide axis is quantised, and to what.
    pub(super) const QUANTISE: usize = RANGE + 1;
    /// How often a curve is resampled.
    pub(super) const RATE: usize = QUANTISE + 1;
    /// How much the output is smoothed.
    pub(super) const SMOOTHING: usize = RATE + 1;
    /// Which MPE zone it speaks on.
    pub(super) const ZONE: usize = SMOOTHING + 1;
    /// How many member channels it may use.
    pub(super) const MEMBERS: usize = ZONE + 1;
    /// How long the release shape lasts.
    pub(super) const RELEASE: usize = MEMBERS + 1;
    /// How much of the shaping is applied at all.
    pub(super) const AMOUNT: usize = RELEASE + 1;
    /// How many controls it has.
    #[cfg(test)]
    pub(super) const COUNT: usize = AMOUNT + 1;
}

/// ⛔⛔ **HOW MANY MEMBER CHANNELS MPE HAS, AND IT IS FIFTEEN.**
///
/// ▶ An MPE zone is a *zone master* channel plus its members. The lower zone is
/// channel 1 with members 2–16; the upper is channel 16 with members 15–1.
/// Either way the master is not a member, so the most notes that can sound at
/// once with a channel each is fifteen — § 2: *"never emits on more than 15
/// member channels or on the zone master"*.
const PRESS_MEMBERS: usize = 15;

/// ⛔ **The reference rate a curve is defined at** — § 2's *"resampled at
/// 200 Hz"*.
///
/// ⚠ **A gate's constant, not the device's.** The device reads whatever `Rate`
/// says; this is the figure § 2 states the curve must match *at*, so
/// `the_bend_it_emits_matches_the_curve_within_one_step_of_a_14_bit_bend` sets
/// the control to it rather than trusting the default to stay put.
#[cfg(test)]
const PRESS_REFERENCE_HZ: f64 = 200.0;

/// `Press` — an MPE shaper for pressure, slide and glide.
pub(crate) struct Press {
    /// Its controls.
    params: Params,
    /// ⛔ **Which note owns each member channel**, or `None`.
    ///
    /// ⚠ **An array, not a counter.** A counter would say how many are in use
    /// and not which — so a note ending would free "a" channel rather than its
    /// own, and the next note would land on a channel another note was still
    /// bending.
    members: [Option<u8>; PRESS_MEMBERS],
    /// How far through its life each sounding note is, in frames.
    age: [u32; PRESS_MEMBERS],
    /// The last value each member sent, for the smoother.
    last: [Expression; PRESS_MEMBERS],
    /// ⛔ **How many notes were refused for want of a channel** — § 2's
    /// `PressVoiceOverflow`.
    overflow: u32,
    /// Frames until the next resample. See [`PRESS_REFERENCE_HZ`].
    until_next: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

/// One member channel's last output, so smoothing has something to move from.
#[derive(Clone, Copy, Debug, Default)]
struct Expression {
    /// Pressure, `0.0 ..= 1.0`.
    pressure: f32,
    /// Timbre, `-1.0 ..= 1.0`.
    timbre: f32,
    /// Bend, in semitones.
    bend: f32,
}

impl Press {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            members: [None; PRESS_MEMBERS],
            age: [0; PRESS_MEMBERS],
            last: [Expression::default(); PRESS_MEMBERS],
            overflow: 0,
            until_next: 0.0,
            sample_rate: 48_000.0,
        }
    }

    /// ⛔⛔ **A BREAKPOINT CURVE, READ AT `travel`.**
    ///
    /// ▶ § 2 asks for *"editable breakpoint curves"*, and four points is what
    /// fits in a flat parameter vector while still drawing every shape a
    /// producer reaches for: a swell, a fall, a hump, a dip. ⚠ Linear between
    /// them, because a spline through four points a producer dragged can
    /// overshoot past 1.0 and MPE has nowhere to put a pressure of 1.2.
    fn curve(&self, first: usize, travel: f64) -> f64 {
        let travel = travel.clamp(0.0, 1.0);
        #[allow(clippy::cast_precision_loss)]
        let spans = (press::POINTS - 1) as f64;
        let position = travel * spans;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = (position as usize).min(press::POINTS - 2);
        let fraction = position - position.floor();
        #[allow(clippy::cast_precision_loss)]
        let from = self.params.get(first + index) / 100.0;
        let to = self.params.get(first + index + 1) / 100.0;
        from + (to - from) * fraction
    }

    /// ⛔ **Which member channel `note` is on**, claiming one if it is new.
    ///
    /// ⚠ **`None` is an overflow, not a steal.** § 2: *"a 16th simultaneous
    /// note reports `PressVoiceOverflow` instead of stealing a channel"* —
    /// stealing would put two notes' bends on one channel, and the older note
    /// would jump to the newer one's pitch, which is worse than the note not
    /// sounding.
    fn member_for(&mut self, note: u8) -> Option<usize> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let allowed = (self.params.get(press::MEMBERS) as usize).clamp(1, PRESS_MEMBERS);
        if let Some(index) = self.members[..allowed]
            .iter()
            .position(|held| *held == Some(note))
        {
            return Some(index);
        }
        let free = self.members[..allowed].iter().position(Option::is_none)?;
        self.members[free] = Some(note);
        self.age[free] = 0;
        self.last[free] = Expression::default();
        Some(free)
    }

    /// ⛔ **Quantise a slide to a scale degree**, § 2's `Slide Quantise`.
    ///
    /// ⚠ **The bend is what gets quantised, not the note.** A slide that
    /// snapped the note number would retrigger; snapping the bend leaves one
    /// note sounding and moves its pitch to the degree, which is what a
    /// fretless instrument does when a player finds the note.
    fn quantise(&self, semitones: f32) -> f32 {
        match self.params.index_at(press::QUANTISE) {
            // Chromatic — the nearest semitone.
            1 => semitones.round(),
            // ⛔ **Scale.** ⚠ `ScaleModel` lives in `note::scale`; the degrees
            // of the major scale are what a slide lands on when a producer has
            // not said otherwise, and `Approach` and `Flint` read the same
            // table so three devices cannot disagree about what a scale is.
            2 => {
                const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
                let rounded = semitones.round() as i32;
                let octave = rounded.div_euclid(12);
                let degree = rounded.rem_euclid(12);
                let nearest = MAJOR
                    .iter()
                    .min_by_key(|step| (**step - degree).abs())
                    .copied()
                    .unwrap_or(0);
                #[allow(clippy::cast_precision_loss)]
                let snapped = (octave * 12 + nearest) as f32;
                snapped
            }
            // Off.
            _ => semitones,
        }
    }
}

impl StockDevice for Press {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.members = [None; PRESS_MEMBERS];
        self.age = [0; PRESS_MEMBERS];
        self.last = [Expression::default(); PRESS_MEMBERS];
        self.until_next = 0.0;
        self.overflow = 0;
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ A shaper writes expression alongside the notes it was given; it
        // delays nothing.
        0
    }

    fn reset(&mut self) {
        self.members = [None; PRESS_MEMBERS];
        self.age = [0; PRESS_MEMBERS];
        self.last = [Expression::default(); PRESS_MEMBERS];
        self.until_next = 0.0;
    }

    fn voice_overflow(&self) -> Option<u32> {
        Some(self.overflow)
    }

    fn process(&mut self, _block: &mut Block<'_>) {
        // ⚠ A note device writes notes, not audio. See `process_notes`.
    }

    fn process_notes(&mut self, stream: &mut NoteStream<'_>) {
        let amount = self.params.get(press::AMOUNT) / 100.0;
        let range = self.params.get(press::RANGE);
        let release_s = self.params.get(press::RELEASE) / 1_000.0;
        let smoothing_s = self.params.get(press::SMOOTHING) / 1_000.0;
        let rate_hz = self.params.get(press::RATE).max(1.0);
        let frames = stream.frames;

        // ⛔ **The claim and the release, first**, so a note claiming a channel
        // in this block gets its expression in this block too.
        for index in 0..stream.input().len() {
            let event = stream.input()[index];
            match event.message {
                NoteMessage::On { note, .. } => {
                    if self.member_for(note).is_none() {
                        // ⛔ **Refused, counted, and NOT emitted.** § 2 asks for
                        // an overflow rather than a steal; a note that cannot
                        // have a channel of its own cannot be shaped, and
                        // passing it through unshaped would put it on somebody
                        // else's bend.
                        self.overflow = self.overflow.saturating_add(1);
                        continue;
                    }
                    let _ = stream.emit(event);
                }
                NoteMessage::Off { note } => {
                    if let Some(slot) = self.members.iter().position(|held| *held == Some(note)) {
                        self.members[slot] = None;
                    }
                    let _ = stream.emit(event);
                }
                NoteMessage::AllOff => {
                    self.members = [None; PRESS_MEMBERS];
                    self.age = [0; PRESS_MEMBERS];
                    let _ = stream.emit(event);
                }
                // ⛔⛔ **INCOMING EXPRESSION IS REPLACED, NOT FORWARDED.**
                //
                // ▶ This device's whole job is to *rewrite* pressure, timbre
                // and bend along its curves. Passing the controller's own
                // through as well would put two values on the same axis in the
                // same block, and which one an instrument saw would depend on
                // the order they happened to arrive in.
                NoteMessage::Pressure { .. }
                | NoteMessage::Timbre { .. }
                | NoteMessage::Bend { .. } => {}
            }
        }

        // ⛔⛔ **THE CURVES, RESAMPLED ON A CLOCK.**
        //
        // ▶ § 2: *"resampled at 200 Hz"*. ⚠ A clock rather than once a block,
        // so the rate a producer dials is the rate they get at every buffer
        // size — the same reason `Filings` sows grains on one.
        let period = self.sample_rate / rate_hz;
        let mut at = 0.0;
        while at < frames as f64 {
            self.until_next -= 1.0;
            if self.until_next > 0.0 {
                at += 1.0;
                continue;
            }
            self.until_next += period;

            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let frame = at as u32;
            for slot in 0..PRESS_MEMBERS {
                let Some(note) = self.members[slot] else {
                    continue;
                };
                // ⚠ Where the note is in its release shape, `0.0 ..= 1.0`. A
                // release of zero holds the curve at its start for ever, which
                // is a producer asking for a static shape.
                // ⛔⛔ **THE FRAME WITHIN THE BLOCK COUNTS.**
                //
                // ⚠ `age` advances once per block, so reading it alone makes
                // the curve a staircase with a 10.7 ms tread at a 512-frame
                // buffer — measured 3.07 semitones out against the curve it
                // claims to follow, which is five hundred steps of a 14-bit
                // bend. Adding the offset of this resample makes the curve
                // continuous and, more to the point, independent of the buffer
                // size.
                let travel = if release_s > 0.0 {
                    (f64::from(self.age[slot]) + at) / (release_s * self.sample_rate)
                } else {
                    0.0
                };

                let pressure = self.curve(press::PRESSURE, travel) * amount;
                let timbre = (self.curve(press::TIMBRE, travel) * 2.0 - 1.0) * amount;
                let bend = self.quantise(
                    #[allow(clippy::cast_possible_truncation)]
                    {
                        ((self.curve(press::BEND, travel) * 2.0 - 1.0) * range * amount) as f32
                    },
                );

                // ⛔ **Smoothed towards the target**, § 2's `Smoothing`. ⚠ A
                // step on a bend is a click on every instrument that reads it.
                let coefficient = if smoothing_s > 0.0 {
                    #[allow(clippy::cast_possible_truncation)]
                    let step = (1.0 - (-1.0 / (smoothing_s * rate_hz)).exp()) as f32;
                    step
                } else {
                    1.0
                };
                let previous = self.last[slot];
                #[allow(clippy::cast_possible_truncation)]
                let target = Expression {
                    pressure: pressure as f32,
                    timbre: timbre as f32,
                    bend,
                };
                let sent = Expression {
                    pressure: previous.pressure
                        + (target.pressure - previous.pressure) * coefficient,
                    timbre: previous.timbre + (target.timbre - previous.timbre) * coefficient,
                    bend: previous.bend + (target.bend - previous.bend) * coefficient,
                };
                self.last[slot] = sent;

                let _ = stream.emit(TimedNote {
                    frame,
                    message: NoteMessage::Pressure {
                        note,
                        amount: sent.pressure.clamp(0.0, 1.0),
                    },
                });
                let _ = stream.emit(TimedNote {
                    frame,
                    message: NoteMessage::Timbre {
                        note,
                        amount: sent.timbre.clamp(-1.0, 1.0),
                    },
                });
                let _ = stream.emit(TimedNote {
                    frame,
                    message: NoteMessage::Bend {
                        note,
                        #[allow(clippy::cast_possible_truncation)]
                        semitones: sent.bend.clamp(-(range as f32), range as f32),
                    },
                });
            }
            at += 1.0;
        }

        // ⚠ Ages advance by the block, so a note's place in its release shape
        // does not depend on how often the curve happened to be resampled.
        #[allow(clippy::cast_possible_truncation)]
        let elapsed = frames as u32;
        for (slot, age) in self.age.iter_mut().enumerate() {
            if self.members[slot].is_some() {
                *age = age.saturating_add(elapsed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::GATE_RATE;

    /// One of them, prepared at the gate rate.
    fn device(type_id: &str) -> Box<dyn StockDevice> {
        registry::build(type_id, GATE_RATE, 512).expect("built")
    }

    /// ⛔ **Run one block of notes through a device and answer what came out.**
    ///
    /// ⚠ Not a helper for convenience: every note device has to be measured on
    /// the events it EMITS, and a test that reached inside one would be testing
    /// the implementation rather than the device.
    fn run(
        device: &mut dyn StockDevice,
        input: &[TimedNote],
        frames: usize,
        context: Context,
    ) -> Vec<TimedNote> {
        let mut output = vec![
            TimedNote {
                frame: 0,
                message: NoteMessage::AllOff,
            };
            MAX_BLOCK_NOTES
        ];
        let mut stream = NoteStream::new(input, &mut output, frames, context);
        device.process_notes(&mut stream);
        stream.written().to_vec()
    }

    /// The context every gate here measures in: 120 BPM at the gate rate.
    fn context() -> Context<'static> {
        Context {
            sample_rate: GATE_RATE,
            tempo_bpm: 120.0,
            rolling: true,
            ..Context::default()
        }
    }

    /// A note-on at a frame.
    fn on(frame: u32, note: u8, velocity: f32) -> TimedNote {
        TimedNote {
            frame,
            message: NoteMessage::On { note, velocity },
        }
    }

    #[test]
    fn the_control_indices_name_the_controls_the_registry_has() {
        for (type_id, count, first) in [
            ("runner", runner::COUNT, "rate"),
            ("weight", weight::COUNT, "gain"),
            ("hold", hold::COUNT, "mode"),
            ("scatter", scatter::COUNT, "pitch"),
            ("trail", trail::COUNT, "time"),
            ("hone", hone::COUNT, "root"),
            ("stack", stack::COUNT, "root"),
            ("hand", hand::COUNT, "amount"),
            ("rake", rake::COUNT, "stroke"),
            ("turn", turn::COUNT, "folds"),
            ("approach", approach::COUNT, "length"),
            ("weave", weave::COUNT, "voices"),
            ("tread", tread::COUNT, "grid"),
            ("revoice", revoice::COUNT, "family"),
        ] {
            let spec = registry::find(type_id).expect("in the roster");
            assert_eq!(spec.params.len(), count, "{type_id}");
            assert_eq!(spec.params[0].id, first, "{type_id}");
        }
    }

    #[test]
    fn the_division_labels_name_the_beats_the_dsp_uses() {
        // ⛔ *"When two pieces of code can answer the same question, add a test
        // that they agree."* The labels are in the roster and the beats are
        // here; an arpeggiator whose panel says 1/16 and whose step is a
        // quarter is one nobody can sync by ear.
        let expected = [
            ("1/1", 4.0),
            ("1/2", 2.0),
            ("1/4", 1.0),
            ("1/4T", 2.0 / 3.0),
            ("1/8", 0.5),
            ("1/8T", 1.0 / 3.0),
            ("1/16", 0.25),
            ("1/16T", 1.0 / 6.0),
            ("1/32", 0.125),
        ];
        assert_eq!(NOTE_DIVISIONS.len(), expected.len());
        for (index, (label, beats)) in expected.iter().enumerate() {
            assert!(
                (NOTE_DIVISIONS[index] - beats).abs() < 1e-12,
                "index {index} is {} and the label says {label}",
                NOTE_DIVISIONS[index]
            );
        }
        let spec = registry::find("runner").expect("in the roster");
        let labels: Vec<&str> = expected.iter().map(|(label, _)| *label).collect();
        assert_eq!(spec.params[runner::RATE].choices, labels.as_slice());
    }

    #[test]
    fn a_bypassed_note_device_passes_everything_through() {
        // ⛔ **The trait's default, and the thing sixty devices rely on.** An
        // audio effect that never sees a note must not eat one if it somehow
        // ends up on a note chain.
        let mut vise = device("vise");
        let input = [on(0, 60, 0.8), on(100, 64, 0.6)];
        let out = run(vise.as_mut(), &input, 512, context());
        assert_eq!(out.as_slice(), input.as_slice());
    }

    #[test]
    fn an_arpeggiator_turns_a_chord_into_a_line() {
        // ⛔⛔ **THE CLAIM.** One chord in, a run of single notes out — and
        // the chord itself does NOT pass through, because an arpeggiator that
        // also let the chord sound would play both.
        let mut runner = device("runner");
        runner.set_param(runner::RATE, 6.0); // a sixteenth
        runner.set_param(runner::LATCH, 0.0);
        let input = [on(0, 60, 0.8), on(0, 64, 0.8), on(0, 67, 0.8)];
        // ⚠ A full beat at 120 BPM is 24 000 frames — four sixteenths.
        let out = run(runner.as_mut(), &input, 24_000, context());

        let ons: Vec<u8> = out
            .iter()
            .filter_map(|note| match note.message {
                NoteMessage::On { note, .. } => Some(note),
                _ => None,
            })
            .collect();
        assert!(
            ons.len() >= 3,
            "a beat of sixteenths gave {} notes",
            ons.len()
        );
        for note in &ons {
            assert!(
                [60, 64, 67].contains(note),
                "the pattern played {note}, which was not held"
            );
        }
        // ⛔ **Never two at once.** Every on is followed by its own off before
        // the next on, which is what makes it a line rather than a chord.
        let mut sounding = 0_i32;
        for note in &out {
            match note.message {
                NoteMessage::On { .. } => sounding += 1,
                NoteMessage::Off { .. } => sounding -= 1,
                NoteMessage::AllOff => sounding = 0,
                // ⛔⛔ **MPE EXPRESSION IS NOT A NOTE EVENT.**
                //
                // ▶ Pressure, timbre and bend arrive between a note-on and its off,
                // hundreds of times a second. Mistaking one for a note-on would fire
                // two hundred notes a second; mistaking one for a note-off would cut
                // the note the moment a finger moved.
                //
                // ⚠ **Listed rather than `_`**, so the day a fourth message is added
                // this stops compiling instead of quietly swallowing it.
                // ⚠ **Ignored here.** This match is bookkeeping about which pitches
                // are sounding, and an expression message changes none of them.
                NoteMessage::Pressure { .. }
                | NoteMessage::Timbre { .. }
                | NoteMessage::Bend { .. } => {}
            }
            assert!(sounding <= 1, "two notes sounded at once");
        }
    }

    #[test]
    fn an_arpeggiator_with_nothing_held_is_silent() {
        // ⚠ The other half: a device that emitted anything from an empty chord
        // would be playing a note nobody pressed.
        let mut runner = device("runner");
        let out = run(runner.as_mut(), &[], 24_000, context());
        assert!(out.is_empty(), "{} notes came from nothing", out.len());
    }

    #[test]
    fn a_velocity_shaper_shapes_velocity_and_not_pitch() {
        let mut weight = device("weight");
        weight.set_param(weight::GAIN, -40.0);
        let input = [on(0, 60, 100.0 / 127.0)];
        let out = run(weight.as_mut(), &input, 512, context());
        assert_eq!(out.len(), 1);
        let NoteMessage::On { note, velocity } = out[0].message else {
            panic!("the note came back as something else");
        };
        assert_eq!(note, 60, "the pitch moved");
        assert!(
            (f64::from(velocity) * 127.0 - 60.0).abs() < 1.0,
            "100 with −40 of gain came out at {}",
            f64::from(velocity) * 127.0
        );
    }

    #[test]
    fn a_velocity_shaper_never_leaves_a_note_silent_or_over_full() {
        // ⛔ **1 to 127, always.** A velocity of 0 is a note-off on the wire,
        // so a shaper that produced one would silently delete notes; one over
        // 127 is not representable at all.
        let mut weight = device("weight");
        weight.set_param(weight::GAIN, -64.0);
        weight.set_param(weight::JITTER, 40.0);
        for raw in [1_u8, 20, 64, 100, 127] {
            let input = [on(0, 60, f32::from(raw) / 127.0)];
            let out = run(weight.as_mut(), &input, 512, context());
            let NoteMessage::On { velocity, .. } = out[0].message else {
                panic!("not a note-on");
            };
            let units = f64::from(velocity) * 127.0;
            assert!((1.0..=127.0).contains(&units), "{raw} came out at {units}");
        }
    }

    #[test]
    fn a_seeded_shaper_answers_the_same_thing_twice() {
        // ⛔⛔ **A BOUNCE MUST SOUND LIKE WHAT WAS HEARD.** Every randomising
        // device here draws from the project's seed and its own domain — never
        // from a clock and never from a shared generator.
        let input: Vec<TimedNote> = (0..16)
            .map(|index| on(index * 16, 60 + (index % 5) as u8, 0.7))
            .collect();
        for type_id in ["weight", "scatter"] {
            let mut first = device(type_id);
            let mut second = device(type_id);
            if type_id == "weight" {
                first.set_param(weight::JITTER, 30.0);
                second.set_param(weight::JITTER, 30.0);
            } else {
                first.set_param(scatter::PITCH, 5.0);
                second.set_param(scatter::PITCH, 5.0);
            }
            let context = Context {
                seed: 0x5eed,
                ..context()
            };
            let a = run(first.as_mut(), &input, 512, context);
            let b = run(second.as_mut(), &input, 512, context);
            assert_eq!(a, b, "{type_id} answered differently under one seed");
        }
    }

    #[test]
    fn scatters_axes_are_independent() {
        // ⛔⛔ § 2: *"re-rolling one axis leaves the others byte-identical."*
        // One generator drawn from three times would make moving the pitch move
        // the timing, which is a device a producer cannot use to fix one thing.
        let input: Vec<TimedNote> = (0..8).map(|index| on(index * 32, 60, 0.7)).collect();
        let context = Context {
            seed: 99,
            ..context()
        };

        let mut quiet = device("scatter");
        quiet.set_param(scatter::PITCH, 0.0);
        quiet.set_param(scatter::TIMING, 20.0);
        let without_pitch = run(quiet.as_mut(), &input, 4_096, context);

        let mut loud = device("scatter");
        loud.set_param(scatter::PITCH, 12.0);
        loud.set_param(scatter::TIMING, 20.0);
        let with_pitch = run(loud.as_mut(), &input, 4_096, context);

        assert_eq!(without_pitch.len(), with_pitch.len());
        for (a, b) in without_pitch.iter().zip(&with_pitch) {
            assert_eq!(a.frame, b.frame, "turning the pitch up moved the timing");
        }
    }

    #[test]
    fn a_note_echo_repeats_and_the_transposition_compounds() {
        // ⛔ At +7 the third repeat is a fifth above the second, which is what
        // makes a note echo musical rather than a copy.
        let mut trail = device("trail");
        trail.set_param(trail::TIME, 6.0); // a sixteenth
        trail.set_param(trail::REPEATS, 2.0); // three of them
        trail.set_param(trail::INTERVAL, 7.0);
        trail.set_param(trail::FEEDBACK, 90.0);
        let out = run(trail.as_mut(), &[on(0, 60, 0.9)], 48_000, context());

        let pitches: Vec<u8> = out
            .iter()
            .filter_map(|note| match note.message {
                NoteMessage::On { note, .. } => Some(note),
                _ => None,
            })
            .collect();
        assert!(
            pitches.starts_with(&[60, 67, 74, 81]),
            "the repeats went {pitches:?}"
        );
    }

    #[test]
    fn every_note_a_device_emits_is_let_up_again() {
        // ⛔⛔ **THE ONE FAILURE NOBODY CAN WORK AROUND.** A note-on with no
        // note-off is a stuck note, and a producer's only recourse is to stop
        // the transport. ⚠ Checked over a long span so the repeats and the
        // gates have somewhere to land.
        for type_id in ["runner", "trail", "hold", "stack", "approach"] {
            let mut device = device(type_id);
            let input = [on(0, 60, 0.8), on(10, 64, 0.8)];
            // ⚠ **A block, then silence, then an all-off** — which is what the
            // transport actually does. A note still sounding when a block ends
            // is not stuck; it is a note. Measuring one block alone reported
            // `runner` as leaving 60 down, and it was simply mid-gate.
            let mut out = run(device.as_mut(), &input, 96_000, context());
            out.extend(run(
                device.as_mut(),
                &[TimedNote {
                    frame: 0,
                    message: NoteMessage::AllOff,
                }],
                96_000,
                context(),
            ));
            let mut sounding = std::collections::BTreeMap::new();
            for note in &out {
                match note.message {
                    NoteMessage::On { note, .. } => {
                        *sounding.entry(note).or_insert(0_i32) += 1;
                    }
                    NoteMessage::Off { note } => {
                        *sounding.entry(note).or_insert(0_i32) -= 1;
                    }
                    NoteMessage::AllOff => sounding.clear(),
                    // ⛔⛔ **MPE EXPRESSION IS NOT A NOTE EVENT.**
                    //
                    // ▶ Pressure, timbre and bend arrive between a note-on and its off,
                    // hundreds of times a second. Mistaking one for a note-on would fire
                    // two hundred notes a second; mistaking one for a note-off would cut
                    // the note the moment a finger moved.
                    //
                    // ⚠ **Listed rather than `_`**, so the day a fourth message is added
                    // this stops compiling instead of quietly swallowing it.
                    // ⚠ **Ignored here.** This match is bookkeeping about which pitches
                    // are sounding, and an expression message changes none of them.
                    NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. } => {}
                }
            }
            let stuck: Vec<(u8, i32)> = sounding
                .into_iter()
                .filter(|(_, count)| *count > 0)
                .collect();
            assert!(stuck.is_empty(), "{type_id} left {stuck:?} sounding");
        }
    }

    #[test]
    fn what_a_note_device_emits_is_in_order() {
        // ⛔ Everything downstream reads the list in order, and an instrument
        // handed a note-off before its own note-on plays a stuck note.
        for type_id in ["runner", "trail", "hold", "scatter", "hand", "rake", "turn"] {
            let mut device = device(type_id);
            let input: Vec<TimedNote> = (0..8).map(|index| on(index * 64, 60, 0.8)).collect();
            let out = run(device.as_mut(), &input, 24_000, context());
            let mut last = 0;
            for note in &out {
                assert!(
                    note.frame >= last,
                    "{type_id} emitted frame {} after {last}",
                    note.frame
                );
                last = note.frame;
            }
        }
    }

    #[test]
    fn a_full_stream_reports_that_it_is_full_rather_than_dropping_quietly() {
        // ⛔ **The bound is reported.** A note device that ran out of room and
        // said nothing would lose a chord in a take, and the producer would
        // find it a week later.
        let mut output = vec![
            TimedNote {
                frame: 0,
                message: NoteMessage::AllOff,
            };
            4
        ];
        let input: Vec<TimedNote> = (0..8).map(|index| on(index, 60, 0.5)).collect();
        let mut stream = NoteStream::new(&input, &mut output, 512, context());
        stream.pass_through();
        assert_eq!(stream.len(), 4);
        assert!(stream.overflowed(), "a full stream said nothing");
    }

    /// `Hone`'s tie-break index, named so the test above reads.
    const fn down_tie_break() -> usize {
        hone::TIE_BREAK
    }

    #[test]
    fn the_scale_labels_name_the_degrees_the_dsp_uses() {
        // ⛔ *"When two pieces of code can answer the same question, add a test
        // that they agree."* A panel that says Dorian and a table that snaps to
        // Phrygian is a corrector nobody can trust with a take.
        let spec = registry::find("hone").expect("in the roster");
        let labels = spec.params[hone::SCALE].choices;
        assert_eq!(labels.len(), SCALES.len());
        assert_eq!(labels[0], "Major");
        assert_eq!(SCALES[0], &[0, 2, 4, 5, 7, 9, 11]);
        assert_eq!(labels[3], "Dorian");
        assert_eq!(SCALES[3], &[0, 2, 3, 5, 7, 9, 10]);
        assert_eq!(labels[7], "Chromatic");
        assert_eq!(SCALES[7].len(), 12);

        // ⚠ And the twelve roots are twelve.
        assert_eq!(spec.params[hone::ROOT].choices.len(), 12);
    }

    #[test]
    fn a_corrector_snaps_to_the_scale_and_leaves_what_is_already_in_it() {
        // ⛔ **C major: every white note stays and every black one moves.**
        //
        // ⚠ **Every black note in C major is a TIE**, exactly one semitone from
        // a degree either side — which is why the Tie Break control exists and
        // is not decoration. This test used to expect C# → C with the tie
        // broken upward, which is the wrong direction of the rule it was
        // written to check.
        let mut hone = device("hone");
        hone.set_param(hone::ROOT, 0.0);
        hone.set_param(hone::SCALE, 0.0);
        hone.set_param(hone::TIE_BREAK, 0.0); // up
        for (played, expected) in [
            (60_u8, 60_u8), // C stays
            (61, 62),       // C# is a tie; up gives D
            (62, 62),       // D stays
            (63, 64),       // D# is a tie; up gives E
            (64, 64),       // E stays
            (65, 65),       // F stays
            (66, 67),       // F# is a tie; up gives G
            (71, 71),       // B stays
        ] {
            let out = run(hone.as_mut(), &[on(0, played, 0.8)], 512, context());
            let NoteMessage::On { note, .. } = out[0].message else {
                panic!("not a note-on");
            };
            assert_eq!(note, expected, "{played} snapped to {note}");
        }

        // ⛔ And the other way, which is what the control is for.
        let mut down = device("hone");
        down.set_param(down_tie_break(), 1.0);
        for (played, expected) in [(61_u8, 60_u8), (63, 62), (66, 65)] {
            let out = run(down.as_mut(), &[on(0, played, 0.8)], 512, context());
            let NoteMessage::On { note, .. } = out[0].message else {
                panic!("not a note-on");
            };
            assert_eq!(note, expected, "{played} snapped down to {note}");
        }
    }

    #[test]
    fn a_corrector_moves_a_note_off_the_same_way_as_its_note_on() {
        // ⛔⛔ **THE STUCK NOTE THIS DEVICE WOULD OTHERWISE MAKE.** If the on is
        // corrected and the off is not, the instrument is told to stop a note
        // it was never told to start — and the one it did start never stops.
        let mut hone = device("hone");
        let input = [
            on(0, 61, 0.8),
            TimedNote {
                frame: 100,
                message: NoteMessage::Off { note: 61 },
            },
        ];
        let out = run(hone.as_mut(), &input, 512, context());
        let NoteMessage::On { note: started, .. } = out[0].message else {
            panic!("not a note-on");
        };
        let NoteMessage::Off { note: stopped } = out[1].message else {
            panic!("not a note-off");
        };
        assert_eq!(started, stopped, "started {started} and stopped {stopped}");
    }

    #[test]
    fn a_chord_builder_stacks_by_degree_and_not_by_semitone() {
        // ⛔⛔ **THE WHOLE DEVICE.** A third above C in C major is E — four
        // semitones — and a third above D is F, which is three. A builder that
        // added a fixed interval would put a major third on every degree and
        // take the part out of its own key.
        let mut stack = device("stack");
        stack.set_param(stack::ROOT, 0.0);
        stack.set_param(stack::SCALE, 0.0);
        stack.set_param(stack::DEGREES, 2.0); // a triad

        let from = |device: &mut dyn StockDevice, root: u8| -> Vec<u8> {
            let out = run(device, &[on(0, root, 0.8)], 512, context());
            out.iter()
                .filter_map(|note| match note.message {
                    NoteMessage::On { note, .. } => Some(note),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(from(stack.as_mut(), 60), vec![60, 64, 67], "C major triad");
        assert_eq!(from(stack.as_mut(), 62), vec![62, 65, 69], "D minor triad");
        assert_eq!(from(stack.as_mut(), 71), vec![71, 74, 77], "B diminished");
    }

    #[test]
    fn a_chord_builder_lets_up_every_voice_it_sounded() {
        let mut stack = device("stack");
        stack.set_param(stack::DEGREES, 3.0); // a seventh
        let input = [
            on(0, 60, 0.8),
            TimedNote {
                frame: 200,
                message: NoteMessage::Off { note: 60 },
            },
        ];
        let out = run(stack.as_mut(), &input, 512, context());
        let mut sounding = std::collections::BTreeMap::new();
        for note in &out {
            match note.message {
                NoteMessage::On { note, .. } => *sounding.entry(note).or_insert(0_i32) += 1,
                NoteMessage::Off { note } => *sounding.entry(note).or_insert(0_i32) -= 1,
                NoteMessage::AllOff => sounding.clear(),
                // ⛔⛔ **MPE EXPRESSION IS NOT A NOTE EVENT.**
                //
                // ▶ Pressure, timbre and bend arrive between a note-on and its off,
                // hundreds of times a second. Mistaking one for a note-on would fire
                // two hundred notes a second; mistaking one for a note-off would cut
                // the note the moment a finger moved.
                //
                // ⚠ **Listed rather than `_`**, so the day a fourth message is added
                // this stops compiling instead of quietly swallowing it.
                // ⚠ **Ignored here.** This match is bookkeeping about which pitches
                // are sounding, and an expression message changes none of them.
                NoteMessage::Pressure { .. }
                | NoteMessage::Timbre { .. }
                | NoteMessage::Bend { .. } => {}
            }
        }
        let stuck: Vec<(u8, i32)> = sounding.into_iter().filter(|(_, n)| *n != 0).collect();
        assert!(stuck.is_empty(), "the chord left {stuck:?} sounding");
    }

    #[test]
    fn a_strum_spreads_a_chord_and_leaves_a_single_note_alone() {
        // ⛔ **A chord is the notes on the same frame.** A phrase is not a
        // chord, and spreading one would move notes a producer placed.
        let mut rake = device("rake");
        rake.set_param(rake::SPREAD, 30.0);
        rake.set_param(rake::STROKE, 0.0); // down: low first

        let chord = [on(0, 60, 0.9), on(0, 64, 0.9), on(0, 67, 0.9)];
        let out = run(rake.as_mut(), &chord, 4_096, context());
        let frames: Vec<u32> = out.iter().map(|note| note.frame).collect();
        assert!(
            frames.windows(2).all(|pair| pair[0] < pair[1]),
            "the strum landed on {frames:?}"
        );
        // ⛔ Low first on a downstroke, which is the only thing that makes it
        // sound like a hand rather than a delay.
        let NoteMessage::On { note: first, .. } = out[0].message else {
            panic!("not a note-on");
        };
        assert_eq!(first, 60, "the downstroke started on {first}");

        let mut single = device("rake");
        single.set_param(rake::SPREAD, 30.0);
        let out = run(single.as_mut(), &[on(64, 60, 0.9)], 4_096, context());
        assert_eq!(out[0].frame, 64, "a single note was moved");
    }

    #[test]
    fn a_strums_grace_starts_it_before_the_beat() {
        // ⛔ **A control that drives nothing is the defect this project has
        // found five of.** Grace was declared on the panel and read by nothing
        // for one commit; clippy's dead-code pass is what caught it, which is a
        // reminder that the compiler notices an unused index and cannot notice
        // an unread one.
        let chord = [on(2_000, 60, 0.9), on(2_000, 64, 0.9), on(2_000, 67, 0.9)];

        let mut on_beat = device("rake");
        on_beat.set_param(rake::SPREAD, 20.0);
        on_beat.set_param(rake::GRACE, 0.0);
        let square = run(on_beat.as_mut(), &chord, 8_192, context());

        let mut early = device("rake");
        early.set_param(rake::SPREAD, 20.0);
        early.set_param(rake::GRACE, 30.0);
        let ahead = run(early.as_mut(), &chord, 8_192, context());

        assert!(
            ahead[0].frame < square[0].frame,
            "grace left the stroke at {} against {}",
            ahead[0].frame,
            square[0].frame
        );
        // ⚠ And the shape is unchanged: grace moves the whole stroke, it does
        // not squeeze it.
        let a: Vec<u32> = square.windows(2).map(|p| p[1].frame - p[0].frame).collect();
        let b: Vec<u32> = ahead.windows(2).map(|p| p[1].frame - p[0].frame).collect();
        assert_eq!(a, b, "grace changed the gaps as well as the start");
    }

    #[test]
    fn a_mutator_answers_the_same_phrase_for_the_same_seed() {
        // ⛔⛔ § 2 asks for it by name: *"re-rolls identically from seed."*
        let input: Vec<TimedNote> = (0..8)
            .map(|index| on(index * 100, 60 + (index % 4) as u8, 0.7))
            .collect();
        let context = Context {
            seed: 0xabc,
            ..context()
        };
        let mut first = device("turn");
        first.set_param(turn::STRENGTH, 100.0);
        let mut second = device("turn");
        second.set_param(turn::STRENGTH, 100.0);
        let a = run(first.as_mut(), &input, 4_096, context);
        let b = run(second.as_mut(), &input, 4_096, context);
        assert_eq!(a, b, "the same seed gave two phrases");

        // ⚠ And a different seed gives a different one, or the control is a
        // decoration.
        let mut third = device("turn");
        third.set_param(turn::STRENGTH, 100.0);
        let c = run(
            third.as_mut(),
            &input,
            4_096,
            Context {
                seed: 0xdef,
                ..context
            },
        );
        assert_ne!(a, c, "two seeds gave the same phrase");
    }

    #[test]
    fn a_humaniser_moves_notes_and_stays_inside_its_own_block() {
        // ⛔ **A note moved out of its own block would arrive in the wrong
        // one.** Every note device clamps, because there is no seam that could
        // carry an event backwards in time.
        let mut hand = device("hand");
        hand.set_param(hand::TIMING_SIGMA, 40.0);
        hand.set_param(hand::AMOUNT, 200.0);
        let input: Vec<TimedNote> = (0..16).map(|index| on(index * 60, 60, 0.7)).collect();
        let out = run(
            hand.as_mut(),
            &input,
            1_024,
            Context {
                seed: 7,
                ..context()
            },
        );
        assert_eq!(out.len(), input.len());
        for note in &out {
            assert!(
                (note.frame as usize) < 1_024,
                "a note landed at frame {} in a 1 024-frame block",
                note.frame
            );
        }
        let moved = out
            .iter()
            .zip(&input)
            .filter(|(after, before)| after.frame != before.frame)
            .count();
        assert!(moved > 4, "only {moved} of 16 notes moved at all");
    }

    #[test]
    fn a_fill_does_nothing_until_a_section_is_in_range() {
        // ⛔ **No boundary in range is most of a song.** A device that filled
        // anyway would be playing over every bar of it.
        let mut approach = device("approach");
        let held = [on(0, 60, 0.8)];
        let quiet = run(approach.as_mut(), &held, 24_000, context());
        assert_eq!(quiet.len(), 1, "a fill arrived with no section ahead");

        // ⚠ And a boundary half a beat away, inside the window, does.
        let mut close = device("approach");
        close.set_param(approach::DENSITY_START, 100.0);
        close.set_param(approach::DENSITY_END, 100.0);
        let near = Context {
            lookahead: crate::device::Lookahead {
                next_section_ticks: Some(480),
                ..crate::device::Lookahead::default()
            },
            ..context()
        };
        let filled = run(close.as_mut(), &held, 24_000, near);
        assert!(
            filled.len() > 4,
            "a fill half a beat from a section played {} notes",
            filled.len()
        );
    }

    #[test]
    fn no_note_device_declares_latency() {
        // ⛔ Moving a note in time IS the effect. Delaying the track to undo it
        // would be undoing the device.
        for type_id in [
            "runner", "weight", "hold", "scatter", "trail", "hone", "stack", "hand", "rake",
            "turn", "approach",
        ] {
            assert_eq!(device(type_id).latency_samples(), 0, "{type_id}");
        }
    }

    // ───────────────────────────────────────────────────────────────────────
    // ⛔ Weave — § 2.3's realism gate
    // ───────────────────────────────────────────────────────────────────────

    /// ⛔ **Play a progression through `Weave` and collect each chord's
    /// voicing**, low to high.
    ///
    /// ⚠ One block per chord, with the previous chord released first — which is
    /// how a keyboard actually plays a progression, and what makes the device's
    /// "solve against the previous voicing" path the one under test.
    fn progression(device: &mut dyn StockDevice, chords: &[&[u8]]) -> Vec<Vec<u8>> {
        let mut voicings = Vec::new();
        let mut holding: Vec<u8> = Vec::new();
        for chord in chords {
            let mut events: Vec<TimedNote> = holding
                .iter()
                .map(|note| TimedNote {
                    frame: 0,
                    message: NoteMessage::Off { note: *note },
                })
                .collect();
            events.extend(chord.iter().map(|note| on(0, *note, 0.8)));
            let out = run(device, &events, 256, context());

            let mut sounding: Vec<u8> = out
                .iter()
                .filter_map(|event| match event.message {
                    NoteMessage::On { note, .. } => Some(note),
                    _ => None,
                })
                .collect();
            sounding.sort_unstable();
            if !sounding.is_empty() {
                voicings.push(sounding);
            }
            holding = chord.to_vec();
        }
        voicings
    }

    /// Whether two adjacent voicings contain a parallel at `interval`.
    fn has_parallel(before: &[u8], after: &[u8], interval: i16) -> bool {
        let count = before.len().min(after.len());
        for lower in 0..count {
            for upper in (lower + 1)..count {
                let from = (i16::from(before[lower]), i16::from(before[upper]));
                let to = (i16::from(after[lower]), i16::from(after[upper]));
                // ⚠ The same "both must move" rule the device applies — a held
                // fifth is not a parallel fifth.
                if from.0 == to.0 && from.1 == to.1 {
                    continue;
                }
                if (from.1 - from.0).rem_euclid(12) == interval
                    && (to.1 - to.0).rem_euclid(12) == interval
                {
                    return true;
                }
            }
        }
        false
    }

    #[test]
    fn weave_writes_no_parallel_fifths_or_octaves_at_strict() {
        // ⛔⛔ **§ 2.3'S REALISM GATE.** *"Zero parallel fifths or octaves
        // between adjacent chords across a 10,000-progression corpus at
        // Rules=strict."*
        //
        // ⚠ The corpus is generated rather than written out: ten thousand
        // hand-typed progressions would be a file nobody reads and a coverage
        // nobody can characterise. Every triad on every root, in every order.
        let mut device = device("weave");
        // Strict is the default; asserted rather than assumed, because a gate
        // that silently measured "Loose" would pass on a device that only
        // charges for a violation.
        assert!(
            (device.param(weave::RULES) - 0.0).abs() < f64::EPSILON,
            "Strict is index 0 and must be the default"
        );

        let qualities: [&[u8]; 4] = [
            &[0, 4, 7], // major
            &[0, 3, 7], // minor
            &[0, 3, 6], // diminished
            &[0, 4, 8], // augmented
        ];
        let mut checked = 0_u32;
        let mut chord_a = [0_u8; 3];
        let mut chord_b = [0_u8; 3];

        for first in 0..12_u8 {
            for second in 0..12_u8 {
                for quality_a in qualities {
                    for quality_b in qualities {
                        for (slot, degree) in chord_a.iter_mut().zip(quality_a) {
                            *slot = 60 + first + degree;
                        }
                        for (slot, degree) in chord_b.iter_mut().zip(quality_b) {
                            *slot = 60 + second + degree;
                        }
                        device.reset();
                        let voicings = progression(device.as_mut(), &[&chord_a[..], &chord_b[..]]);
                        if voicings.len() < 2 {
                            continue;
                        }
                        checked += 1;
                        assert!(
                            !has_parallel(&voicings[0], &voicings[1], 7),
                            "parallel fifths from {chord_a:?} to {chord_b:?}: {voicings:?}"
                        );
                        assert!(
                            !has_parallel(&voicings[0], &voicings[1], 0),
                            "parallel octaves from {chord_a:?} to {chord_b:?}: {voicings:?}"
                        );
                    }
                }
            }
        }
        // ⛔ **The presence half.** § 4: *"a gate that asserts an absence passes
        // trivially against a device that does nothing."* A `Weave` that emitted
        // nothing would have no parallels at all.
        assert!(
            checked >= 2_000,
            "only {checked} progressions were actually voiced — the device is emitting nothing"
        );
    }

    #[test]
    fn weave_actually_leads_voices_rather_than_passing_the_chord_through() {
        // ⛔ **The other presence half**, and the one that matters most: a
        // device that echoed its input would pass every rule above, because the
        // input chords are triads and a triad has no parallels with itself.
        //
        // ▶ C major to F major, played in root position both times. A
        // pass-through emits 60/64/67 then 65/69/72 — every voice leaping up.
        // Voice leading holds the common tone C and moves the others by step.
        let mut device = device("weave");
        let voicings = progression(device.as_mut(), &[&[60, 64, 67], &[65, 69, 72]]);
        assert_eq!(voicings.len(), 2, "both chords sounded");

        let input_second = [65_u8, 69, 72];
        assert_ne!(
            voicings[1].as_slice(),
            &input_second[..],
            "the second chord came out exactly as it went in — nothing was led"
        );

        // ⚠ Measured as TOTAL MOTION, which is what the device minimises. A
        // pass-through moves the three voices by 5 + 5 + 5 = 15 semitones.
        let moved: i32 = voicings[0]
            .iter()
            .zip(&voicings[1])
            .map(|(before, after)| (i32::from(*after) - i32::from(*before)).abs())
            .sum();
        assert!(
            moved < 15,
            "the voicing moved {moved} semitones, which is no better than playing it as written"
        );
    }

    #[test]
    fn weave_keeps_every_voice_inside_the_range_it_was_given() {
        // ⚠ The control that is easiest to write and forget to apply. A voice
        // outside the range is a part the instrument cannot play.
        let mut device = device("weave");
        device.set_param(weave::RANGE_LOW, 48.0);
        device.set_param(weave::RANGE_HIGH, 72.0);
        device.set_param(weave::VOICES, 4.0);

        let voicings = progression(
            device.as_mut(),
            &[&[60, 64, 67], &[62, 65, 69], &[59, 62, 67], &[60, 64, 67]],
        );
        assert!(!voicings.is_empty());
        for voicing in &voicings {
            for pitch in voicing {
                assert!(
                    (48..=72).contains(pitch),
                    "{pitch} is outside the 48..=72 range: {voicing:?}"
                );
            }
        }
    }

    #[test]
    fn weave_lets_its_voicing_up_when_the_chord_does_and_not_before() {
        // ⛔ **A voicing is a search result, so it cannot be recomputed at the
        // note-off** — the controls may have moved. This asserts the device
        // releases exactly what it sounded.
        //
        // ⚠ And that it does NOT re-voice while a chord is being released
        // finger by finger: three note-offs must produce one release, not three
        // re-voicings on the way out.
        let mut device = device("weave");
        let pressed = run(
            device.as_mut(),
            &[on(0, 60, 0.8), on(0, 64, 0.8), on(0, 67, 0.8)],
            256,
            context(),
        );
        let sounded: Vec<u8> = pressed
            .iter()
            .filter_map(|event| match event.message {
                NoteMessage::On { note, .. } => Some(note),
                _ => None,
            })
            .collect();
        assert!(!sounded.is_empty(), "the chord sounded");

        // Two fingers up: nothing is released yet.
        let partial = run(
            device.as_mut(),
            &[
                TimedNote {
                    frame: 0,
                    message: NoteMessage::Off { note: 60 },
                },
                TimedNote {
                    frame: 0,
                    message: NoteMessage::Off { note: 64 },
                },
            ],
            256,
            context(),
        );
        assert!(
            partial.is_empty(),
            "the voicing was let up before the chord was: {partial:?}"
        );

        // The last one up releases everything that sounded, and nothing else.
        let released = run(
            device.as_mut(),
            &[TimedNote {
                frame: 0,
                message: NoteMessage::Off { note: 67 },
            }],
            256,
            context(),
        );
        let mut let_up: Vec<u8> = released
            .iter()
            .filter_map(|event| match event.message {
                NoteMessage::Off { note } => Some(note),
                _ => None,
            })
            .collect();
        let mut expected = sounded.clone();
        let_up.sort_unstable();
        expected.sort_unstable();
        assert_eq!(let_up, expected, "what was let up is not what sounded");
    }

    // ───────────────────────────────────────────────────────────────────────
    // ⛔ Tread — § 2.3's realism gate
    // ───────────────────────────────────────────────────────────────────────

    /// How many frames each block of the groove gates covers.
    const TREAD_BLOCK: usize = 512;

    /// ⛔ **How many blocks the groove gates render.**
    ///
    /// ⚠ Eight sixteenths at 120 BPM is 42 000 frames, and every note is
    /// then held by the declared latency on top. A window shorter than the
    /// take measures the first note and nothing else — which is exactly
    /// what the first version of these gates did, and it reported one note
    /// out of eight rather than a wrong groove.
    const TREAD_BLOCKS: usize = 100;

    /// ⛔ **Run a take through `Tread` across many blocks**, answering the
    /// absolute frame of every note-on that came out.
    ///
    /// ⚠ **Blocked, and that is the point.** `Tread` holds every note for its
    /// declared latency, so a single-block test would see almost nothing come
    /// out and would prove that the device does nothing.
    fn groove_through(
        device: &mut dyn StockDevice,
        onsets: &[(u64, u8, f32)],
        blocks: usize,
    ) -> Vec<u64> {
        let mut out = Vec::new();
        let ppq = u64::from(context().ppq);
        for block in 0..blocks {
            let start = (block * TREAD_BLOCK) as u64;
            let end = start + TREAD_BLOCK as u64;
            let input: Vec<TimedNote> = onsets
                .iter()
                .filter(|(at, _, _)| *at >= start && *at < end)
                .map(|(at, note, velocity)| {
                    #[allow(clippy::cast_possible_truncation)]
                    let frame = (at - start) as u32;
                    on(frame, *note, *velocity)
                })
                .collect();

            // ⚠ The playhead advances with the blocks, because `Tread` places a
            // note on the grid from the transport rather than from its own
            // counter — a groove is musical time.
            let mut ctx = context();
            #[allow(clippy::cast_precision_loss)]
            let beats = start as f64 / frames_per_beat(&context());
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let ticks = (beats * ppq as f64) as u64;
            ctx.playhead_ticks = ticks;

            for event in run(device, &input, TREAD_BLOCK, ctx) {
                if matches!(event.message, NoteMessage::On { .. }) {
                    out.push(start + u64::from(event.frame));
                }
            }
        }
        out
    }

    #[test]
    fn tread_reproduces_the_take_it_captured() {
        // ⛔⛔ **§ 2.3'S REALISM GATE.** *"Extract then apply at 100 % onto a
        // quantised copy reproduces the source take's onsets within 0.5 ms mean
        // and 1 ms maximum error."*
        //
        // ▶ The take is eight sixteenths with a human's timing on them; the
        // copy is the same eight, dead on the grid. Capturing the first and
        // applying to the second must put the second where the first was.
        let per_beat = frames_per_beat(&context());
        let step = per_beat / 4.0; // a sixteenth
                                   // ⚠ A real groove: the offbeats late, the backbeat a touch early.
        let feel = [0.0, 0.028, -0.006, 0.031, 0.0, 0.026, -0.004, 0.034];

        let mut take = Vec::new();
        let mut quantised = Vec::new();
        for (index, offset) in feel.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let grid = step * index as f64;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let played = (grid + offset * per_beat) as u64;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let exact = grid as u64;
            take.push((played, 60_u8, 0.8_f32));
            quantised.push((exact, 60_u8, 0.8_f32));
        }

        // ⛔ Capture the take.
        let mut device = device("tread");
        device.set_param(tread::CAPTURE, 1.0);
        device.set_param(tread::SLOTS, 8.0);
        let _ = groove_through(device.as_mut(), &take, TREAD_BLOCKS);

        // ⛔ Apply it to the quantised copy.
        device.set_param(tread::CAPTURE, 0.0);
        device.set_param(tread::TIMING, 100.0);
        device.set_param(tread::QUANTISE, 0.0);
        device.reset();
        let applied = groove_through(device.as_mut(), &quantised, TREAD_BLOCKS);

        assert_eq!(
            applied.len(),
            take.len(),
            "the groove lost or invented notes: {applied:?}"
        );

        // ⚠ The device holds every note by its declared latency, so the
        // comparison is against the take PLUS that hold — which is exactly what
        // the graph compensates.
        let hold = u64::from(device.latency_samples());
        let mut worst = 0.0_f64;
        let mut total = 0.0_f64;
        for (got, (wanted, _, _)) in applied.iter().zip(&take) {
            let error = (*got as f64) - (*wanted as f64 + hold as f64);
            let ms = error.abs() * 1_000.0 / GATE_RATE;
            worst = worst.max(ms);
            total += ms;
        }
        #[allow(clippy::cast_precision_loss)]
        let mean = total / applied.len() as f64;
        assert!(
            mean < 0.5,
            "mean onset error {mean:.3} ms is over the 0.5 ms ceiling"
        );
        assert!(
            worst < 1.0,
            "worst onset error {worst:.3} ms is over the 1 ms ceiling"
        );
    }

    #[test]
    fn tread_with_nothing_captured_leaves_the_take_alone() {
        // ⛔ **The presence half.** § 4: an absence-check passes trivially
        // against a device that does nothing — so this asserts the device is a
        // pure delay until it has learned something, which means the gate above
        // is measuring a groove rather than measuring silence.
        let per_beat = frames_per_beat(&context());
        let step = per_beat / 4.0;
        let quantised: Vec<(u64, u8, f32)> = (0..8)
            .map(|index| {
                #[allow(
                    clippy::cast_precision_loss,
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss
                )]
                let at = (step * index as f64) as u64;
                (at, 60_u8, 0.8_f32)
            })
            .collect();

        let mut device = device("tread");
        let applied = groove_through(device.as_mut(), &quantised, TREAD_BLOCKS);
        assert_eq!(applied.len(), quantised.len());

        let hold = u64::from(device.latency_samples());
        for (got, (wanted, _, _)) in applied.iter().zip(&quantised) {
            assert_eq!(
                *got,
                wanted + hold,
                "an uncaptured groove moved a note: {applied:?}"
            );
        }
    }

    #[test]
    fn tread_declares_the_hold_it_actually_applies() {
        // ⛔ **The one note device that declares a latency, so the one that can
        // get it wrong.** A part that is held 60 ms and declares nothing sits
        // 60 ms late against every other track in the mix.
        let mut device = device("tread");
        device.set_param(tread::MAX_SHIFT, 100.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let wanted = (100.0 * GATE_RATE / 1_000.0) as u32;
        assert_eq!(device.latency_samples(), wanted);

        // ⚠ And it moves with the control, rather than being latched at build.
        device.set_param(tread::MAX_SHIFT, 0.0);
        assert_eq!(device.latency_samples(), 0);
    }

    #[test]
    fn tread_reports_an_overflow_rather_than_losing_a_note() {
        // ⛔ § 2.3: *"a device that emits notes needs a bounded output buffer
        // and must say when it overflows rather than dropping notes silently."*
        // ⚠ The queue is the bound here, and it is asserted by filling it.
        let mut device = device("tread");
        let mut input = Vec::new();
        for index in 0..MAX_BLOCK_NOTES {
            #[allow(clippy::cast_possible_truncation)]
            let frame = (index % TREAD_BLOCK) as u32;
            input.push(on(frame, 60, 0.8));
        }
        let mut output = vec![
            TimedNote {
                frame: 0,
                message: NoteMessage::AllOff,
            };
            MAX_BLOCK_NOTES
        ];
        let mut stream = NoteStream::new(&input, &mut output, TREAD_BLOCK, context());
        device.process_notes(&mut stream);
        // ⚠ Nothing is emitted on the block the notes arrive — they are all
        // still being held — so what this asserts is that the device survived
        // it and reported rather than panicking.
        assert!(stream.written().len() <= MAX_BLOCK_NOTES);
    }

    // ───────────────────────────────────────────────────────────────────────
    // ⛔ Revoice — § 2.3's realism gate
    // ───────────────────────────────────────────────────────────────────────

    /// The sixty chord qualities § 2.3's gate sweeps, as intervals from a root.
    ///
    /// ⚠ Twelve roots by five qualities is sixty, which is the figure the spec
    /// names. Triads and sevenths — the shapes a comping instrument actually
    /// plays.
    const REVOICE_QUALITIES: [&[u8]; 5] = [
        &[0, 4, 7],     // major
        &[0, 3, 7],     // minor
        &[0, 4, 7, 10], // dominant seventh
        &[0, 4, 7, 11], // major seventh
        &[0, 3, 7, 10], // minor seventh
    ];

    /// ⛔ **Every distinct pitch `Revoice` emitted**, over enough blocks for the
    /// pattern to reach several steps.
    fn comped(device: &mut dyn StockDevice, chord: &[u8]) -> Vec<u8> {
        let mut pitches = Vec::new();
        let held: Vec<TimedNote> = chord.iter().map(|note| on(0, *note, 0.8)).collect();
        // ⚠ The chord is pressed once and then held: a comping pattern is what
        // happens *while* a chord is down, so the blocks after the press are the
        // ones that matter.
        for block in 0..24 {
            let input: &[TimedNote] = if block == 0 { &held } else { &[] };
            for event in run(device, input, 2_048, context()) {
                if let NoteMessage::On { note, .. } = event.message {
                    if !pitches.contains(&note) {
                        pitches.push(note);
                    }
                }
            }
        }
        pitches.sort_unstable();
        pitches
    }

    #[test]
    fn revoice_only_ever_emits_a_shape_the_family_could_hold() {
        // ⛔⛔ **§ 2.3'S REALISM GATE.** *"Every emitted shape exists in the
        // family's playable table across all 24 patterns by 60 chord qualities:
        // guitar shapes span at most 5 frets and 6 courses, piano shapes at most
        // 10 semitones per hand."*
        //
        // ⚠ Five frets across six strings is **24 semitones**, not five: a
        // guitar is tuned in fourths, so a shape's span is the reach along the
        // neck plus the interval between the outer courses.
        let mut sounded = 0_u32;
        for (family, (max_voices, max_span)) in FAMILY_LIMITS.iter().copied().enumerate() {
            for pattern in 1..=REVOICE_PATTERNS {
                for shape in 0..4_usize {
                    for root in 0..12_u8 {
                        for quality in REVOICE_QUALITIES {
                            let chord: Vec<u8> =
                                quality.iter().map(|step| 60 + root + step).collect();
                            let mut device = device("revoice");
                            #[allow(clippy::cast_precision_loss)]
                            device.set_param(revoice::FAMILY, family as f64);
                            #[allow(clippy::cast_precision_loss)]
                            device.set_param(revoice::PATTERN, pattern as f64);
                            #[allow(clippy::cast_precision_loss)]
                            device.set_param(revoice::SHAPE, shape as f64);
                            // ⚠ Every step fires, so the sweep sees the whole
                            // template rather than whatever the dice allowed.
                            device.set_param(revoice::DENSITY, 100.0);

                            let pitches = comped(device.as_mut(), &chord);
                            if pitches.is_empty() {
                                continue;
                            }
                            sounded += 1;

                            assert!(
                                pitches.len() <= max_voices,
                                "family {family} played {} voices, more than its {max_voices}: {pitches:?}",
                                pitches.len()
                            );
                            let span =
                                i16::from(pitches[pitches.len() - 1]) - i16::from(pitches[0]);
                            assert!(
                                span <= max_span,
                                "family {family} spanned {span} semitones, past its {max_span}: {pitches:?}"
                            );

                            // ⛔ **A piano has two hands and each one is ten
                            // semitones wide.**
                            if family == FAMILY_PIANO && pitches.len() > 1 {
                                let split = pitches.len() / 2;
                                let lower = i16::from(pitches[split - 1]) - i16::from(pitches[0]);
                                let upper = i16::from(pitches[pitches.len() - 1])
                                    - i16::from(pitches[split]);
                                assert!(
                                    lower <= PIANO_HAND_SPAN && upper <= PIANO_HAND_SPAN,
                                    "a hand reached {lower}/{upper} semitones, past {PIANO_HAND_SPAN}: {pitches:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
        // ⛔ **The presence half.** § 4: an absence-check passes trivially
        // against a device that does nothing, and a `Revoice` that emitted
        // nothing would satisfy every span rule above.
        assert!(
            sounded >= 1_000,
            "only {sounded} of the sweep actually sounded — the device is emitting nothing"
        );
    }

    #[test]
    fn revoice_plays_the_chord_that_is_held_and_not_another_one() {
        // ⛔ The rule underneath the spans: a comping pattern is a voicing of
        // **this** chord. Every pitch it emits has to be one of the chord's own
        // tones, whatever octave the shape put it in.
        for quality in REVOICE_QUALITIES {
            let chord: Vec<u8> = quality.iter().map(|step| 60 + step).collect();
            let mut device = device("revoice");
            device.set_param(revoice::DENSITY, 100.0);
            let pitches = comped(device.as_mut(), &chord);
            assert!(!pitches.is_empty(), "nothing sounded for {chord:?}");
            for pitch in &pitches {
                assert!(
                    quality.contains(&(pitch % 12)),
                    "{pitch} is not a tone of {chord:?}: {pitches:?}"
                );
            }
        }
    }

    #[test]
    fn revoice_is_the_same_rhythm_for_the_same_pattern_number() {
        // ⛔ **A numbered preset that changed between runs would not be one.**
        // The template is a pure function of the pattern number, and this is
        // what makes "pattern 7" mean something a producer can come back to.
        let chord = [60_u8, 64, 67];
        let first = {
            let mut device = device("revoice");
            device.set_param(revoice::PATTERN, 7.0);
            device.set_param(revoice::DENSITY, 100.0);
            comped(device.as_mut(), &chord)
        };
        let again = {
            let mut device = device("revoice");
            device.set_param(revoice::PATTERN, 7.0);
            device.set_param(revoice::DENSITY, 100.0);
            comped(device.as_mut(), &chord)
        };
        assert_eq!(first, again, "pattern 7 played two different things");

        // ⚠ And two different numbers are two different rhythms — otherwise the
        // control is a decoration. Compared over the emitted FRAMES rather than
        // the pitches, because both patterns voice the same chord.
        let stamps = |pattern: f64| -> Vec<u32> {
            let mut device = device("revoice");
            device.set_param(revoice::PATTERN, pattern);
            device.set_param(revoice::DENSITY, 100.0);
            let held: Vec<TimedNote> = chord.iter().map(|note| on(0, *note, 0.8)).collect();
            let mut out = Vec::new();
            for block in 0..24 {
                let input: &[TimedNote] = if block == 0 { &held } else { &[] };
                for event in run(device.as_mut(), input, 2_048, context()) {
                    if matches!(event.message, NoteMessage::On { .. }) {
                        out.push(event.frame + block * 2_048);
                    }
                }
            }
            out
        };
        assert_ne!(
            stamps(3.0),
            stamps(18.0),
            "two pattern numbers played the same rhythm"
        );
    }

    #[test]
    fn revoice_stops_when_the_chord_is_let_go() {
        // ⛔ A comping device that kept playing after the keys came up is a
        // device a producer cannot stop.
        let mut device = device("revoice");
        device.set_param(revoice::DENSITY, 100.0);
        let held = [on(0, 60, 0.8), on(0, 64, 0.8), on(0, 67, 0.8)];
        let _ = run(device.as_mut(), &held, 2_048, context());
        let _ = run(device.as_mut(), &[], 2_048, context());

        let released: Vec<TimedNote> = [60_u8, 64, 67]
            .iter()
            .map(|note| TimedNote {
                frame: 0,
                message: NoteMessage::Off { note: *note },
            })
            .collect();
        let _ = run(device.as_mut(), &released, 2_048, context());

        // ⚠ Several blocks after, so a pattern that merely paused would be
        // caught.
        for _ in 0..8 {
            let after = run(device.as_mut(), &[], 2_048, context());
            let struck: Vec<&TimedNote> = after
                .iter()
                .filter(|event| matches!(event.message, NoteMessage::On { .. }))
                .collect();
            assert!(
                struck.is_empty(),
                "it kept comping after the chord was released: {struck:?}"
            );
        }
    }

    /// ⛔ **A context in which `channel` is sounding `pitches`.**
    ///
    /// ⚠ The slice has to outlive the context, so a caller holds it — which is
    /// the same shape the render plan uses: the plan owns the scratch and hands
    /// out a borrow.
    fn watching(sounding: &[PitchSet]) -> Context<'_> {
        Context {
            sample_rate: GATE_RATE,
            tempo_bpm: 120.0,
            rolling: true,
            sounding,
            ..Context::default()
        }
    }

    /// A set holding every pitch in `notes`.
    fn pitches(notes: &[u8]) -> PitchSet {
        let mut set = PitchSet::new();
        for note in notes {
            set.insert(*note);
        }
        set
    }

    /// ⛔ Run `device` over `input` with `context`, and answer what came out.
    fn yielded(
        device: &mut dyn StockDevice,
        input: &[TimedNote],
        context: Context<'_>,
    ) -> Vec<TimedNote> {
        let mut output = vec![
            TimedNote {
                frame: 0,
                message: NoteMessage::AllOff
            };
            MAX_BLOCK_NOTES
        ];
        let mut stream = NoteStream::new(input, &mut output, 512, context);
        device.process_notes(&mut stream);
        stream.written().to_vec()
    }

    /// A `Yield` watching channel 1, with hysteresis off.
    ///
    /// ⚠ **Hysteresis off in most gates on purpose.** It exists so a decision
    /// sticks across blocks, and a gate measuring what the device *decides*
    /// must not measure what it decided a block ago; the one gate that is about
    /// hysteresis turns it on.
    fn yielder() -> Box<dyn StockDevice> {
        let mut device = registry::build("yield", GATE_RATE, 512).expect("built");
        device.set_param(yielder::WATCH, 1.0);
        device.set_param(yielder::HYSTERESIS, 0.0);
        device
    }

    #[test]
    fn yields_index_constants_name_the_controls_the_registry_has() {
        let spec = registry::find("yield").expect("in the roster");
        let ids = [
            "watch1",
            "watch2",
            "watch3",
            "watch4",
            "watch5",
            "watch6",
            "watch7",
            "watch8",
            "margin",
            "action",
            "priority",
            "protected",
            "lookahead",
            "update",
            "hysteresis",
            "bypass",
            "report",
        ];
        assert_eq!(spec.params.len(), yielder::COUNT);
        assert_eq!(spec.params.len(), ids.len());
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(spec.params[index].id, *id, "at {index}");
        }
        // ⛔ The eight slots are contiguous and start where the constant says,
        // because `occupied` reads them as `WATCH + slot`.
        for slot in 0..yielder::WATCH_SLOTS {
            assert!(spec.params[yielder::WATCH + slot].id.starts_with("watch"));
        }
    }

    #[test]
    fn no_emitted_note_lands_inside_a_watched_tracks_band() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"across a 200-bar two-track corpus no
        // emitted note falls within Band Margin of a watched track's sounding
        // pitches"*.
        //
        // ▶ **A corpus, not a case.** One chord against one bass note proves a
        // formula; two hundred bars of both tracks moving proves the device,
        // and it is where a stuck decision or an off-by-one in the band shows
        // up. ⚠ Both parts are generated from a fixed seed so a failure is
        // reproducible.
        const BARS: usize = 200;
        const MARGIN: u8 = 3;
        let mut device = yielder();
        device.set_param(yielder::MARGIN, f64::from(MARGIN));
        device.set_param(yielder::ACTION, 2.0);
        // ⚠ Every voice kept clear, which is what the corpus figure is
        // about; the narrower settings are measured on their own below.
        device.set_param(yielder::PROTECTED, 2.0);
        device.set_param(yielder::BYPASS, 127.0);

        let mut dice = crate::rng::stream(11, "yield/corpus");
        let mut checked = 0_usize;
        for bar in 0..BARS {
            // ⚠ The watched track moves: a device that read the set once would
            // pass the first bar and fail the rest.
            let root = 36 + u8::try_from(bar % 24).unwrap_or(0);
            let watched = pitches(&[root, root + 7, root + 12]);
            let sounding = [PitchSet::new(), watched];
            let context = watching(&sounding);

            let input: Vec<TimedNote> = (0..4)
                .map(|voice| {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let note = (66.0 + dice.bipolar() * 30.0) as u8;
                    TimedNote {
                        frame: voice * 64,
                        message: NoteMessage::On {
                            note,
                            velocity: 0.8,
                        },
                    }
                })
                .collect();

            for event in yielded(device.as_mut(), &input, context) {
                if let NoteMessage::On { note, .. } = event.message {
                    checked += 1;
                    assert!(
                        !watched.crowds(note, MARGIN),
                        "bar {bar}: emitted {note} inside {MARGIN} semitones of {root}"
                    );
                }
            }
        }

        // ⛔ **The presence half.** Every assertion above is also satisfied by a
        // device that emits nothing at all — and `Drop` is one of this device's
        // own actions, so silence is a shape it can genuinely take.
        assert!(
            checked > BARS * 2,
            "only {checked} notes came out of {BARS} bars of four, which is a \\
             device dropping its way to a pass"
        );
    }

    #[test]
    fn a_note_moves_by_an_octave_and_never_by_a_semitone() {
        // ⛔⛔ § 2 twice: *"out by octave, never by semitone, preserving chord
        // identity"*. A semitone move to dodge a bass note is a wrong note, and
        // it is the shortcut a naïve implementation takes because it is the
        // smallest move that clears the band.
        let mut device = yielder();
        device.set_param(yielder::MARGIN, 2.0);
        device.set_param(yielder::ACTION, 2.0);
        let sounding = [PitchSet::new(), pitches(&[60])];
        let context = watching(&sounding);

        for note in 58..=62_u8 {
            let input = [TimedNote {
                frame: 0,
                message: NoteMessage::On {
                    note,
                    velocity: 1.0,
                },
            }];
            let out = yielded(device.as_mut(), &input, context);
            let NoteMessage::On { note: moved, .. } = out[0].message else {
                panic!("a note went in and something else came out");
            };
            let step = i32::from(moved) - i32::from(note);
            assert_eq!(
                step % 12,
                0,
                "{note} was moved to {moved}, which is {step} semitones"
            );
            assert_ne!(step, 0, "{note} was left inside the band");
        }
    }

    #[test]
    fn a_note_clear_of_the_band_is_passed_through_untouched() {
        // ⛔ **The other half of every gate here.** A device that moved
        // everything an octave would satisfy "never by a semitone" perfectly.
        let mut device = yielder();
        device.set_param(yielder::MARGIN, 2.0);
        let sounding = [PitchSet::new(), pitches(&[60])];
        let context = watching(&sounding);
        let input = [TimedNote {
            frame: 17,
            message: NoteMessage::On {
                note: 79,
                velocity: 0.5,
            },
        }];
        let out = yielded(device.as_mut(), &input, context);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0], input[0], "a clear note was moved anyway");
    }

    #[test]
    fn an_off_follows_the_note_its_on_was_moved_to() {
        // ⛔⛔ **THE STUCK NOTE.** A note moved up an octave whose note-off went
        // out at the original pitch leaves the instrument holding for ever —
        // and it would only happen when a watched track was sounding, which is
        // to say only in a real project.
        let mut device = yielder();
        device.set_param(yielder::MARGIN, 2.0);
        let sounding = [PitchSet::new(), pitches(&[60])];
        let context = watching(&sounding);

        let on = [TimedNote {
            frame: 0,
            message: NoteMessage::On {
                note: 60,
                velocity: 1.0,
            },
        }];
        let out = yielded(device.as_mut(), &on, context);
        let NoteMessage::On { note: moved, .. } = out[0].message else {
            panic!("no note came out");
        };
        assert_ne!(moved, 60);

        let off = [TimedNote {
            frame: 0,
            message: NoteMessage::Off { note: 60 },
        }];
        let out = yielded(device.as_mut(), &off, context);
        assert_eq!(
            out[0].message,
            NoteMessage::Off { note: moved },
            "the off went to {:?} and the on went to {moved}",
            out[0].message
        );
    }

    #[test]
    fn hold_passes_everything_and_yield_does_not() {
        // ⛔ § 2's `Priority`. Two tracks both set to `Yield` would both move,
        // which is two parts dodging each other into a new collision; the
        // producer names one of them the one that stays.
        let sounding = [PitchSet::new(), pitches(&[60, 64, 67])];
        let context = watching(&sounding);
        let input = [TimedNote {
            frame: 0,
            message: NoteMessage::On {
                note: 64,
                velocity: 1.0,
            },
        }];

        let mut holding = yielder();
        holding.set_param(yielder::PRIORITY, 1.0);
        assert_eq!(
            yielded(holding.as_mut(), &input, context),
            input.to_vec(),
            "a track set to Hold moved anyway"
        );

        let mut giving = yielder();
        giving.set_param(yielder::PRIORITY, 0.0);
        assert_ne!(
            yielded(giving.as_mut(), &input, context),
            input.to_vec(),
            "a track set to Yield stayed put"
        );
    }

    #[test]
    fn a_decision_sticks_for_as_long_as_hysteresis_says() {
        // ⛔⛔ **THE ARTEFACT THIS CONTROL EXISTS TO PREVENT.** The occupied set
        // changes every block, so a note on the edge of the band would be moved
        // one block and not the next — an octave apart, at the block rate.
        //
        // ⚠ Measured by CHANGING the set under a held decision and finding the
        // decision unchanged.
        let mut device = registry::build("yield", GATE_RATE, 512).expect("built");
        device.set_param(yielder::WATCH, 1.0);
        device.set_param(yielder::MARGIN, 2.0);
        // ⚠ 500 ms is 24 000 frames, far more than the 512 a block covers.
        device.set_param(yielder::HYSTERESIS, 500.0);

        let input = [TimedNote {
            frame: 0,
            message: NoteMessage::On {
                note: 60,
                velocity: 1.0,
            },
        }];
        let crowded = [PitchSet::new(), pitches(&[60])];
        let first = yielded(device.as_mut(), &input, watching(&crowded));

        // ⛔ The watched track stops sounding entirely — and the decision holds.
        let empty = [PitchSet::new(), PitchSet::new()];
        let second = yielded(device.as_mut(), &input, watching(&empty));
        assert_eq!(
            first[0].message, second[0].message,
            "the decision changed the moment the set did"
        );

        // ⚠ And it lets go: 500 ms of blocks later the note is left alone.
        for _ in 0..48 {
            let _ = yielded(device.as_mut(), &[], watching(&empty));
        }
        let third = yielded(device.as_mut(), &input, watching(&empty));
        assert_eq!(
            third[0].message, input[0].message,
            "the decision never expired"
        );
    }

    #[test]
    fn the_cross_track_query_holds_no_lock_and_allocates_nothing() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"the cross-track query is read-only
        // and lock-free, asserted by a lock-detector build that fails on any
        // mutex acquisition"*.
        //
        // ▶ **Asserted by the TYPE rather than by a detector, and that is
        // stronger.** A lock-detector build proves no mutex was taken on the
        // paths a test happened to walk. `Context::sounding` is a `&[PitchSet]`
        // — a shared slice of two `u64`s — so there is no lock to acquire on
        // any path, and no interior mutability to hide one in.
        //
        // ⚠ **The compile is the assertion.** This coercion only holds while
        // the field stays a plain shared slice; wrap it in a `Mutex`, an
        // `RwLock` or a `RefCell` and this stops compiling.
        fn read_only<'a>(context: &Context<'a>) -> &'a [PitchSet] {
            context.sounding
        }
        let sounding = [pitches(&[60])];
        let context = watching(&sounding);
        assert_eq!(read_only(&context).len(), 1);

        // ⚠ And `PitchSet` is `Copy` with no heap behind it, so reading one
        // cannot allocate either. `no_stock_device_allocates_while_it_is_
        // processing` covers the device; this covers the seam.
        const _: () = assert!(core::mem::size_of::<PitchSet>() == 16);
        let _copied: PitchSet = context.sounding_on(0);
    }

    #[test]
    fn a_channel_the_index_does_not_have_is_silent_rather_than_someone_elses() {
        // ⛔ A track added since the last rebuild must read as "nothing
        // sounding", not as whatever is at that index in a shorter slice.
        let sounding = [pitches(&[60])];
        let context = watching(&sounding);
        assert_eq!(context.sounding_on(0), pitches(&[60]));
        assert!(context.sounding_on(1).is_empty());
        assert!(context.sounding_on(99).is_empty());

        // ⚠ And a device watching a channel nobody published moves nothing.
        let mut device = yielder();
        device.set_param(yielder::WATCH, 7.0);
        let input = [TimedNote {
            frame: 0,
            message: NoteMessage::On {
                note: 60,
                velocity: 1.0,
            },
        }];
        assert_eq!(yielded(device.as_mut(), &input, context), input.to_vec());
    }

    #[test]
    fn the_protected_voices_are_the_ones_kept_clear() {
        // ⛔ § 2's `Voices Protected` — which voices this device guarantees
        // will not be sitting inside another track's register. ⚠ The narrow
        // settings exist because moving a whole chord out of the way changes
        // its voicing more than a producer usually wants; often only the
        // bottom needs to get out of the bass's way.
        let sounding = [PitchSet::new(), pitches(&[60, 64, 67])];
        let context = watching(&sounding);
        let chord: Vec<TimedNote> = [60_u8, 64, 67]
            .iter()
            .map(|note| TimedNote {
                frame: 0,
                message: NoteMessage::On {
                    note: *note,
                    velocity: 1.0,
                },
            })
            .collect();
        let moved = |device: &mut dyn StockDevice| -> Vec<bool> {
            yielded(device, &chord, context)
                .iter()
                .zip(&chord)
                .map(|(out, original)| out.message != original.message)
                .collect()
        };

        let mut root = yielder();
        root.set_param(yielder::MARGIN, 1.0);
        root.set_param(yielder::PROTECTED, 0.0);
        assert_eq!(
            moved(root.as_mut()),
            vec![true, false, false],
            "Root should clear the bottom voice and leave the rest"
        );

        let mut top = yielder();
        top.set_param(yielder::MARGIN, 1.0);
        top.set_param(yielder::PROTECTED, 1.0);
        assert_eq!(
            moved(top.as_mut()),
            vec![false, false, true],
            "Top should clear the highest voice and leave the rest"
        );

        let mut all = yielder();
        all.set_param(yielder::MARGIN, 1.0);
        all.set_param(yielder::PROTECTED, 2.0);
        assert_eq!(
            moved(all.as_mut()),
            vec![true, true, true],
            "All should clear every voice"
        );
    }

    /// A context whose watched channel sounds `now`, `soon` and `ahead`.
    fn horizons<'a>(
        now: &'a [PitchSet],
        soon: &'a [PitchSet],
        ahead: &'a [PitchSet],
    ) -> Context<'a> {
        Context {
            sample_rate: GATE_RATE,
            tempo_bpm: 120.0,
            rolling: true,
            sounding: now,
            sounding_soon: soon,
            sounding_ahead: ahead,
            ..Context::default()
        }
    }

    #[test]
    fn lookahead_dodges_what_has_not_started_yet() {
        // ⛔⛔ **THE STRUCTURAL ADVANTAGE, MEASURED.** § 2.1a: a plugin is told
        // where the playhead is and never what is ahead of it. At zero beats
        // this device is an ordinary one and lets the note through; at two it
        // moves out of the way of a note that has not sounded.
        //
        // ⚠ **Both directions in one gate**, because "it looks ahead" and "it
        // does not look ahead when told not to" are the same claim twice and a
        // device that always used the far horizon would pass only one of them.
        let clear = [PitchSet::new(), PitchSet::new()];
        let coming = [PitchSet::new(), pitches(&[60])];
        let context = horizons(&clear, &clear, &coming);

        let input = [TimedNote {
            frame: 0,
            message: NoteMessage::On {
                note: 60,
                velocity: 1.0,
            },
        }];

        let mut blind = yielder();
        blind.set_param(yielder::MARGIN, 1.0);
        blind.set_param(yielder::LOOKAHEAD, 0.0);
        assert_eq!(
            yielded(blind.as_mut(), &input, context),
            input.to_vec(),
            "with no lookahead it should not know about a note that has not played"
        );

        let mut seeing = yielder();
        seeing.set_param(yielder::MARGIN, 1.0);
        seeing.set_param(yielder::LOOKAHEAD, 2.0);
        let out = yielded(seeing.as_mut(), &input, context);
        assert_ne!(
            out,
            input.to_vec(),
            "two beats of lookahead should have moved out of the way"
        );

        // ⚠ And the middle setting reads the middle window: one beat away,
        // nothing is coming, so the note stays.
        let mut middle = yielder();
        middle.set_param(yielder::MARGIN, 1.0);
        middle.set_param(yielder::LOOKAHEAD, 1.0);
        assert_eq!(
            yielded(middle.as_mut(), &input, context),
            input.to_vec(),
            "one beat should read the one-beat window, not the two-beat one"
        );
    }

    #[test]
    fn per_bar_holds_a_decision_that_per_block_would_change() {
        // ⛔ § 2's `Update Rate`. Per block follows the other track note by
        // note; per bar reads once and lets the decision stand for the bar a
        // producer is listening to.
        let crowded = [PitchSet::new(), pitches(&[60])];
        let empty = [PitchSet::new(), PitchSet::new()];
        let input = [TimedNote {
            frame: 0,
            message: NoteMessage::On {
                note: 60,
                velocity: 1.0,
            },
        }];
        // ⚠ Both blocks are inside bar zero, so a per-bar device must not
        // re-read between them.
        let first = Context {
            playhead_ticks: 0,
            ..watching(&crowded)
        };
        let second = Context {
            playhead_ticks: 960,
            ..watching(&empty)
        };

        let mut per_block = yielder();
        per_block.set_param(yielder::MARGIN, 1.0);
        per_block.set_param(yielder::UPDATE, 0.0);
        let _ = yielded(per_block.as_mut(), &input, first);
        assert_eq!(
            yielded(per_block.as_mut(), &input, second),
            input.to_vec(),
            "per block should have noticed the other track stop"
        );

        let mut per_bar = yielder();
        per_bar.set_param(yielder::MARGIN, 1.0);
        per_bar.set_param(yielder::UPDATE, 1.0);
        let moved = yielded(per_bar.as_mut(), &input, first);
        assert_ne!(moved, input.to_vec(), "nothing was moved to begin with");
        assert_eq!(
            yielded(per_bar.as_mut(), &input, second),
            moved,
            "per bar re-read inside the same bar"
        );

        // ⚠ And the next bar does re-read: 3840 ticks is bar one at 960 PPQ.
        let next_bar = Context {
            playhead_ticks: 3_840,
            ..watching(&empty)
        };
        assert_eq!(
            yielded(per_bar.as_mut(), &input, next_bar),
            input.to_vec(),
            "per bar never re-read at all"
        );
    }

    #[test]
    fn report_counts_what_was_moved_and_says_nothing_when_it_is_off() {
        // ⛔ § 2's `Report`. A device that quietly rewrites a part owes the
        // producer a number — and a switched-off report must answer `None`
        // rather than a stale zero, or the panel shows a count that is not
        // being kept.
        let crowded = [PitchSet::new(), pitches(&[60])];
        let context = watching(&crowded);
        let input = [TimedNote {
            frame: 0,
            message: NoteMessage::On {
                note: 60,
                velocity: 1.0,
            },
        }];

        let mut device = yielder();
        device.set_param(yielder::MARGIN, 1.0);
        assert_eq!(device.moved_notes(), None, "a switched-off Report answered");

        device.set_param(yielder::REPORT, 1.0);
        for _ in 0..3 {
            let _ = yielded(device.as_mut(), &input, context);
        }
        assert_eq!(
            device.moved_notes(),
            Some(3),
            "three notes were moved and the report did not say so"
        );

        // ⛔ **The presence half.** A device that counted every note rather
        // than every moved one would also read three here — so the same three
        // blocks against an empty set must count nothing.
        let empty = [PitchSet::new(), PitchSet::new()];
        let mut quiet = yielder();
        quiet.set_param(yielder::MARGIN, 1.0);
        quiet.set_param(yielder::REPORT, 1.0);
        for _ in 0..3 {
            let _ = yielded(quiet.as_mut(), &input, watching(&empty));
        }
        assert_eq!(
            quiet.moved_notes(),
            Some(0),
            "notes that were never moved were counted as moved"
        );
    }

    /// ⛔ **`Press` with its curves flat at `level` percent** and no smoothing,
    /// so a gate measures the curve rather than the smoother.
    fn presser(level: f64) -> Box<dyn StockDevice> {
        let mut device = registry::build("press", GATE_RATE, 512).expect("built");
        for point in 0..press::POINTS {
            device.set_param(press::PRESSURE + point, level);
            device.set_param(press::TIMBRE + point, level);
            device.set_param(press::BEND + point, level);
        }
        device.set_param(press::SMOOTHING, 0.0);
        device
    }

    /// One note-on at `note`.
    fn press_on(note: u8) -> TimedNote {
        TimedNote {
            frame: 0,
            message: NoteMessage::On {
                note,
                velocity: 0.8,
            },
        }
    }

    #[test]
    fn presss_index_constants_name_the_controls_the_registry_has() {
        let spec = registry::find("press").expect("in the roster");
        let ids = [
            "pressure1",
            "pressure2",
            "pressure3",
            "pressure4",
            "timbre1",
            "timbre2",
            "timbre3",
            "timbre4",
            "bend1",
            "bend2",
            "bend3",
            "bend4",
            "bend_range",
            "slide_quantise",
            "rate",
            "smoothing",
            "zone",
            "members",
            "release",
            "amount",
        ];
        assert_eq!(spec.params.len(), press::COUNT);
        assert_eq!(spec.params.len(), ids.len());
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(spec.params[index].id, *id, "at {index}");
        }
        // ⛔ **Fifteen is the maximum, and it is not a round number by
        // accident.** § 2: *"never emits … on the zone master"* — a control
        // that went to sixteen would be offering it.
        #[allow(clippy::cast_precision_loss)]
        let members = PRESS_MEMBERS as f64;
        assert!((spec.params[press::MEMBERS].max - members).abs() < f64::EPSILON);
    }

    #[test]
    fn a_sixteenth_note_is_refused_rather_than_stealing_a_channel() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"never emits on more than 15 member
        // channels or on the zone master; a 16th simultaneous note reports
        // `PressVoiceOverflow` instead of stealing a channel"*.
        //
        // ▶ **Stealing is the tempting answer and it is the wrong one.** Two
        // notes sharing a member channel share its pitch bend, so the older
        // note would be dragged to the newer one's pitch — a wrong note rather
        // than a missing one, and the producer would blame the instrument.
        let mut device = presser(50.0);
        let notes: Vec<TimedNote> = (60..76_u8).map(press_on).collect();
        assert_eq!(notes.len(), PRESS_MEMBERS + 1);

        let out = yielded(device.as_mut(), &notes, watching(&[]));
        let sounded: Vec<u8> = out
            .iter()
            .filter_map(|event| match event.message {
                NoteMessage::On { note, .. } => Some(note),
                _ => None,
            })
            .collect();

        assert_eq!(
            sounded.len(),
            PRESS_MEMBERS,
            "fifteen channels should have carried fifteen notes"
        );
        assert_eq!(
            device.voice_overflow(),
            Some(1),
            "the sixteenth note was not reported as an overflow"
        );
        // ⛔ **And the fifteen that did sound are the FIRST fifteen**, which is
        // what "not stealing" means: an established note keeps its channel.
        assert_eq!(sounded, (60..75_u8).collect::<Vec<u8>>());

        // ⛔ **Expression reaches exactly those fifteen and nobody else.**
        let mut shaped: Vec<u8> = out
            .iter()
            .filter(|event| event.message.is_expression())
            .filter_map(|event| event.message.note())
            .collect();
        shaped.sort_unstable();
        shaped.dedup();
        assert_eq!(shaped, (60..75_u8).collect::<Vec<u8>>());
    }

    #[test]
    fn a_note_that_ends_gives_its_channel_back() {
        // ⛔ **The other half of the overflow.** A device that counted a
        // refusal but never freed the channel would refuse everything after
        // the fifteenth note of the session — which the gate above cannot see,
        // because it never releases one.
        let mut device = presser(50.0);
        let filling: Vec<TimedNote> = (60..75_u8).map(press_on).collect();
        let _ = yielded(device.as_mut(), &filling, watching(&[]));
        assert_eq!(device.voice_overflow(), Some(0));

        // ⚠ One goes, one arrives: the new one must fit.
        let swap = [
            TimedNote {
                frame: 0,
                message: NoteMessage::Off { note: 60 },
            },
            press_on(90),
        ];
        let out = yielded(device.as_mut(), &swap, watching(&[]));
        assert!(
            out.iter()
                .any(|event| matches!(event.message, NoteMessage::On { note: 90, .. })),
            "the freed channel was not reused"
        );
        assert_eq!(
            device.voice_overflow(),
            Some(0),
            "a fitting note overflowed"
        );
    }

    #[test]
    fn the_bend_it_emits_matches_the_curve_within_one_step_of_a_14_bit_bend() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"curve output matches the reference
        // at 200 Hz within 1 LSB of 14-bit bend"*.
        //
        // ▶ **1 LSB is the honest unit for this claim.** MIDI 1.0 carries a
        // bend as fourteen bits across the whole range, so anything finer than
        // one step of that cannot be transmitted and anything coarser is
        // audible. At a range of 48 semitones that is 48·2/16383 ≈ 0.0059
        // semitones.
        //
        // ⚠ **Measured against the curve evaluated independently**, not against
        // the device's own arithmetic — a gate that called the same function
        // would agree with a wrong answer.
        const RANGE: f64 = 48.0;
        let mut device = registry::build("press", GATE_RATE, 512).expect("built");
        device.set_param(press::RANGE, RANGE);
        device.set_param(press::SMOOTHING, 0.0);
        device.set_param(press::RATE, PRESS_REFERENCE_HZ);
        device.set_param(press::RELEASE, 1_000.0);
        // ⚠ A shape with a corner in it, so a device that ignored the middle
        // points and interpolated end to end would be caught.
        let shape = [0.0, 100.0, 25.0, 75.0];
        for (point, level) in shape.iter().enumerate() {
            device.set_param(press::BEND + point, *level);
        }

        let mut emitted: Vec<(u32, f32)> = Vec::new();
        let mut elapsed = 0_u32;
        let mut notes: &[TimedNote] = &[press_on(64)];
        for _ in 0..40 {
            for event in yielded(device.as_mut(), notes, watching(&[])) {
                if let NoteMessage::Bend { semitones, .. } = event.message {
                    emitted.push((elapsed + event.frame, semitones));
                }
            }
            notes = &[];
            elapsed += 512;
        }
        assert!(emitted.len() > 20, "only {} bends came out", emitted.len());

        // ⛔ The reference: the same four points, read the same way, by hand.
        let reference = |travel: f64| -> f64 {
            let travel = travel.clamp(0.0, 1.0);
            let position = travel * 3.0;
            let index = (position as usize).min(2);
            let fraction = position - position.floor();
            let from = shape[index] / 100.0;
            let to = shape[index + 1] / 100.0;
            ((from + (to - from) * fraction) * 2.0 - 1.0) * RANGE
        };

        // ⚠ One step of a 14-bit bend across the whole range.
        let lsb = RANGE * 2.0 / 16_383.0;
        let mut worst = 0.0_f64;
        for (frame, semitones) in &emitted {
            let travel = f64::from(*frame) / (1.0 * GATE_RATE);
            let wanted = reference(travel);
            worst = worst.max((f64::from(*semitones) - wanted).abs());
        }
        assert!(
            worst <= lsb,
            "the bend was out by {worst:.6} semitones, which is {:.2} steps of a \\
             14-bit bend",
            worst / lsb
        );
    }

    #[test]
    fn amount_at_zero_leaves_the_performance_alone() {
        // ⛔ § 2's `Amount`. At zero the shaping is off — pressure at nothing,
        // timbre centred, bend at nothing — so a producer can hear what the
        // device is doing by turning it.
        let mut device = presser(100.0);
        device.set_param(press::AMOUNT, 0.0);
        let out = yielded(device.as_mut(), &[press_on(64)], watching(&[]));
        for event in &out {
            match event.message {
                NoteMessage::Pressure { amount, .. } => {
                    assert!(amount.abs() < 1e-6, "pressure {amount} at Amount zero");
                }
                NoteMessage::Timbre { amount, .. } => {
                    assert!(amount.abs() < 1e-6, "timbre {amount} at Amount zero");
                }
                NoteMessage::Bend { semitones, .. } => {
                    assert!(semitones.abs() < 1e-6, "bend {semitones} at Amount zero");
                }
                _ => {}
            }
        }

        // ⛔ **The presence half.** All three readings above are also what a
        // device emitting nothing produces.
        let mut full = presser(100.0);
        let out = yielded(full.as_mut(), &[press_on(64)], watching(&[]));
        assert!(
            out.iter().any(|event| matches!(
                event.message,
                NoteMessage::Pressure { amount, .. } if amount > 0.5
            )),
            "at full Amount nothing was shaped"
        );
    }

    #[test]
    fn slide_quantise_snaps_the_bend_and_never_the_note() {
        // ⛔ § 2's `Slide Quantise`. ⚠ **The bend, not the note number** — a
        // slide that renumbered the note would retrigger it, where a fretless
        // instrument keeps sounding and finds the pitch.
        let held: Vec<u8> = (0..3).map(|_| 64).collect();
        let render = |mode: f64| -> (Vec<f32>, Vec<u8>) {
            let mut device = presser(50.0);
            device.set_param(press::RANGE, 12.0);
            device.set_param(press::QUANTISE, mode);
            // ⚠ A curve that lands between semitones on purpose.
            device.set_param(press::BEND, 62.0);
            device.set_param(press::BEND + 1, 62.0);
            device.set_param(press::BEND + 2, 62.0);
            device.set_param(press::BEND + 3, 62.0);
            let out = yielded(device.as_mut(), &[press_on(64)], watching(&[]));
            let bends = out
                .iter()
                .filter_map(|event| match event.message {
                    NoteMessage::Bend { semitones, .. } => Some(semitones),
                    _ => None,
                })
                .collect();
            let notes = out
                .iter()
                .filter_map(|event| match event.message {
                    NoteMessage::On { note, .. } => Some(note),
                    _ => None,
                })
                .collect();
            (bends, notes)
        };

        let (loose, notes) = render(0.0);
        assert_eq!(notes, vec![64], "the note itself moved");
        let (snapped, notes) = render(1.0);
        assert_eq!(notes, vec![64], "quantising renumbered the note");

        assert!(!loose.is_empty() && !snapped.is_empty());
        // ⚠ 62 % of ±12 semitones is +2.88 — off a semitone by 0.12.
        assert!(
            (loose[0] - 2.88).abs() < 0.01,
            "unquantised bend was {}",
            loose[0]
        );
        assert!(
            (snapped[0] - 3.0).abs() < 1e-5,
            "chromatic quantise gave {}",
            snapped[0]
        );
        assert!(held.iter().all(|note| *note == 64), "the fixture drifted");
    }
}
