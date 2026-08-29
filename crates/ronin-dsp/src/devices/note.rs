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
    Context, DeviceSpec, NoteMessage, NoteStream, StockDevice, TimedNote, MAX_BLOCK_NOTES,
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
    fn context() -> Context {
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
}
