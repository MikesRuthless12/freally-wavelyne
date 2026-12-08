//! ⛔⛔ **`Wavelyne Voice Changer`** — Phase M13, TASK-650 (FR-220): a voice's pitch and its
//! formants moved apart in real time, snapped to a scale, or held on one note that MIDI plays;
//! drive, mix and a low-latency mode.
//!
//! ## ⛔ On M6's pitch engine, never a second
//!
//! The DSP is `wavelyne_studio::pitch::live` — TASK-412's YIN and TD-PSOLA, given a live path
//! for this device: the same pitch track, marks, grains and synthesis that move a vocal clip's
//! pitch move a voice here as it arrives. This device carries the lanes across ([`Narrowed`]),
//! tells the engine what to sing (its *steer*), and adds the drive, the mix and the output.
//!
//! ## The modes (names of ours)
//!
//! - **Shift** — the voice moved by Pitch (±24 semitones), nothing corrected. At 0 with the
//!   formants unmoved nothing is moved at all: the voice passes as it came, only late.
//! - **Snap to Scale** — the pitch heard, moved by Pitch, taken to the nearest note of the scale
//!   Root and Scale name, as fast as the voice's own periods allow: the hard-tuned sound.
//!   Chromatic (the default) is every semitone. ⛔ D14: the lines between notes are the fixed
//!   midpoints, and a voice past one is taken over once it has stayed there 80 ms
//!   ([`SNAP_CROSS_FOR`]), so a voice sitting on a line does not warble between two notes
//!   (until 2026-12-07 it was a tenth of a semitone of pitch hold, moved by the note before).
//! - **Monotone** — every syllable sung on one note whatever the voice does: the C an octave
//!   above middle C moved by Pitch, or the note MIDI holds.
//!
//! ## ⛔ MIDI
//!
//! The notes in the block (`Block::notes`) play it, the newest held key first: in **Monotone**
//! the voice sings that note (the robot played like a keyboard); in **Shift** and **Snap to
//! Scale** the key sets the interval in place of Pitch — middle C is unison, E above it a major
//! third up — so a held chord's top note makes a harmony against the dry at a Mix under 100 %.
//! The pitch wheel bends whichever it is. ⛔ **On its frame, in the voice's own time**: the engine
//! lays each grain a latency after its voice arrived and asks what to sing *there* ([`Aims`]), so
//! a key moves the voice from the frame it was struck at, not a latency's worth of voice early;
//! the Pitch and Mode controls the same. ⛔ **It hears its track's notes because it says so**
//! (`StockDevice::takes_notes`): the graph hands it what reaches the track — its clips, a
//! keyboard, a routed part — after the note devices before it, on their frames
//! (`wavelyne_audio`'s `tests/an_effect_hears_its_tracks_notes.rs`).
//!
//! ## ⛔ The project's scale
//!
//! A device cannot see the project (`Context` carries no scale), so Root and Scale are its own —
//! `Wavelyne Scale`'s labels over the crate's one table (`devices::note::SCALES`), set to the
//! song's key by the producer. ⚠ When the graph hands devices the project's scale, a *Project*
//! choice can read it; until then nothing pretends to.
//!
//! ## Formants, drive, mix, latency
//!
//! **Formant** moves the formants ±12 semitones apart from the pitch; **Formant Link** moves them
//! with it as well (a sample sped up or slowed down). **Drive** is a valve-like stage of ours on
//! the moved voice: up to 30 dB into a biased `tanh` (even harmonics from the bias) with
//! antiderivative anti-aliasing (`crate::shaper`), a DC blocker after it, half its gain given back
//! — exactly nothing at 0. **Mix** blends against the input delayed by the latency, so a harmony
//! or a double lines up. **Low Latency** trades the first milliseconds of each syllable and voices
//! under 100 Hz for 642 samples at 48 kHz instead of 1959 — declared exactly either way.
//!
//! ## Its face's readings
//!
//! [`reading`]: the pitch heard and sung (Hz), the shift and formant applied (semitones), whether
//! the voice is voiced, the held key, the latency (ms) and the note sung (MIDI).

use wavelyne_studio::pitch::live::{Latency, Live, LiveSettings};

use crate::device::{Block, DeviceSpec, NoteMessage, StockDevice, READINGS};
use crate::devices::note::SCALES;
use crate::devices::{usable_rate, DryPath, Narrowed, Params, Smoothed, Wheels};
use crate::filter::DcBlocker;
use crate::level::from_db;
use crate::shaper::{Curve, Shaper};

#[cfg(test)]
mod tests;

/// `Wavelyne Voice Changer`'s control indices, in panel order.
pub(crate) mod controls {
    /// Shift, Snap to Scale or Monotone.
    pub(crate) const MODE: usize = 0;
    /// The shift, or the monotone's note from C5, in semitones.
    pub(crate) const PITCH: usize = 1;
    /// The formants moved, in semitones.
    pub(crate) const FORMANT: usize = 2;
    /// The formants moved with the pitch as well.
    pub(crate) const FORMANT_LINK: usize = 3;
    /// The scale's root, a pitch class.
    pub(crate) const ROOT: usize = 4;
    /// Which scale (`devices::note::SCALES`).
    pub(crate) const SCALE: usize = 5;
    /// The drive, in percent.
    pub(crate) const DRIVE: usize = 6;
    /// The moved voice against the dry, in percent.
    pub(crate) const MIX: usize = 7;
    /// The output level, in decibels.
    pub(crate) const OUTPUT: usize = 8;
    /// The low-latency mode.
    pub(crate) const LOW_LATENCY: usize = 9;
    /// How many controls it has.
    #[cfg(test)]
    pub(crate) const COUNT: usize = LOW_LATENCY + 1;
}

/// The Mode selector's choices.
mod mode {
    /// Moved by Pitch, nothing corrected. ⚠ What every choice but the other two reads as (see
    /// `VoiceChanger::aim`), so only the tests name it.
    #[cfg(test)]
    pub(super) const SHIFT: usize = 0;
    /// The pitch heard, moved, taken to the scale's nearest note.
    pub(super) const SNAP: usize = 1;
    /// One note whatever is sung.
    pub(super) const MONOTONE: usize = 2;
}

/// ⛔ **Where each of the face's live readings sits** ([`StockDevice::readings`]).
pub mod reading {
    /// The pitch heard, in Hz (0: none).
    pub const HEARD_HZ: usize = 0;
    /// The pitch sung, in Hz (0: none).
    pub const SUNG_HZ: usize = 1;
    /// How far the voice is moved, in semitones.
    pub const SHIFT: usize = 2;
    /// How far the formants are moved, in semitones (a link's share included).
    pub const FORMANT: usize = 3;
    /// 1 while the voice is voiced, else 0.
    pub const VOICED: usize = 4;
    /// The MIDI key held (−1: none).
    pub const KEY: usize = 5;
    /// The latency, in milliseconds.
    pub const LATENCY_MS: usize = 6;
    /// The note sung, as a MIDI number with its fraction (−1: none).
    pub const NOTE: usize = 7;
}

/// ⛔ The note Monotone sings with Pitch at 0, and the note a played key sings in it: the C an
/// octave above middle C.
const MONOTONE_HOME: f32 = 72.0;
/// ⛔ The key that is unison in Shift and Snap to Scale: middle C.
const UNISON_KEY: f32 = 60.0;
/// How many keys are remembered, newest last; a key past them pushes out the oldest.
const HELD_KEYS: usize = 16;
/// ⛔ D14: how long a voice must stay past the line between two notes before Snap to Scale takes
/// it to the other, in seconds (Wavelyne Tune's own: longer than a 5–6 Hz vibrato's swing past it).
const SNAP_CROSS_FOR: f32 = 0.08;
/// D14: a voice this far from its note (semitones) is on another note, taken at once.
const SNAP_LEAP: f32 = 1.0;
/// The most Drive puts into the stage, in decibels.
const DRIVE_DB: f64 = 30.0;
/// The stage's bias at full Drive: the asymmetry that makes even harmonics.
const DRIVE_BIAS: f64 = 0.3;

/// The keys held, in the order they were struck.
#[derive(Clone, Copy, Debug, Default)]
struct Keys {
    held: [u8; HELD_KEYS],
    count: usize,
}

impl Keys {
    /// `key` struck: the newest, wherever it was.
    fn press(&mut self, key: u8) {
        self.release(key);
        if self.count == HELD_KEYS {
            self.held.copy_within(1.., 0);
            self.count -= 1;
        }
        self.held[self.count] = key;
        self.count += 1;
    }

    /// `key` let go.
    fn release(&mut self, key: u8) {
        let mut kept = 0;
        for at in 0..self.count {
            if self.held[at] != key {
                self.held[kept] = self.held[at];
                kept += 1;
            }
        }
        self.count = kept;
    }

    /// The newest key held.
    fn newest(&self) -> Option<u8> {
        self.count.checked_sub(1).map(|at| self.held[at])
    }
}

/// What the voice is sung at, decided once per run of a block between two notes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Aim {
    /// The pitch heard times this.
    Shift(f32),
    /// The pitch heard moved by `semitones`, then taken to the nearest note whose pitch class
    /// is in `classes` (bit `n` for pitch class `n`, C = 0).
    Snap { semitones: f32, classes: u16 },
    /// This note (MIDI, with its fraction), whatever is heard.
    Monotone(f32),
}

impl Default for Aim {
    fn default() -> Self {
        Self::Shift(1.0)
    }
}

/// How many changes of aim are remembered — far more than lie within a latency of the voice.
const AIMS: usize = 64;

/// ⛔⛔ **Each aim from the point of the voice it was set at** — so a key struck at a frame moves
/// the voice from that frame on, not from a latency's worth of voice before it: the engine lays a
/// grain a latency after the voice it is cut from arrived, and asks for that point's aim.
#[derive(Clone, Copy, Debug)]
struct Aims {
    /// Where each aim starts, in samples handed to the engine since its last reset.
    from: [u64; AIMS],
    aim: [Aim; AIMS],
    /// How many have ever been set since the last reset.
    written: usize,
}

impl Default for Aims {
    fn default() -> Self {
        Self {
            from: [0; AIMS],
            aim: [Aim::default(); AIMS],
            written: 0,
        }
    }
}

impl Aims {
    /// `aim` from the voice's sample `from` on (nothing when it is the aim already).
    fn set(&mut self, from: u64, aim: Aim) {
        if self.written > 0 && self.aim[(self.written - 1) % AIMS] == aim {
            return;
        }
        let slot = self.written % AIMS;
        self.from[slot] = from;
        self.aim[slot] = aim;
        self.written += 1;
    }

    /// The aim at the voice's sample `at`: the newest set at or before it (the oldest kept, for
    /// a point older than all of them).
    fn at(&self, at: u64) -> Aim {
        let oldest = self.written.saturating_sub(AIMS);
        let mut found = Aim::default();
        for index in (oldest..self.written).rev() {
            found = self.aim[index % AIMS];
            if self.from[index % AIMS] <= at {
                break;
            }
        }
        found
    }
}

/// A MIDI note (with its fraction) as Hz.
fn hz_of(note: f32) -> f32 {
    440.0 * ((note - 69.0) / 12.0).exp2()
}

/// Hz as a MIDI note with its fraction.
fn note_of(hz: f32) -> f32 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

/// The pitch classes of `scale` (an index into `SCALES`) on `root`, as bits. ⚠ Also what the
/// face draws as the scale's keys (TASK-654, `crate::devices::m13b_curves`).
pub(crate) fn classes(root: usize, scale: usize) -> u16 {
    SCALES
        .get(scale)
        .copied()
        .unwrap_or(SCALES[0])
        .iter()
        .fold(0, |bits, degree| {
            bits | 1 << ((root + usize::from(*degree)) % 12)
        })
}

/// ⛔ Snap to Scale's memory: the note it sings, and a crossing to another note with the clock
/// (in samples) it began at.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Snapped {
    note: Option<f32>,
    crossing: Option<(f32, u64)>,
}

/// ⛔⛔ **The note Snap to Scale sings for `note` at clock `at`** (samples), `state` carried from
/// reading to reading; `cross_for` is [`SNAP_CROSS_FOR`] in samples.
///
/// ⛔ **D14 (the legal check of 2026-12-07, c1; Wavelyne Tune's rule since 2026-12-05):** the
/// lines between notes are always the fixed midpoints ([`nearest_note`]), never moved by the
/// note sung before (EP 2,747,074 B1 claims that). A voice past a line is taken to the new note
/// once it has stayed there for [`SNAP_CROSS_FOR`]; a voice [`SNAP_LEAP`] or more from its note
/// is on another note, taken at once; a note the scale no longer has is let go at once.
fn snap(note: f32, classes: u16, state: &mut Snapped, at: u64, cross_for: u64) -> f32 {
    if classes & 0x0fff == 0 || !note.is_finite() {
        *state = Snapped::default();
        return note;
    }
    #[allow(clippy::cast_possible_truncation)]
    let allowed = |n: f32| classes & (1 << (n as i32).rem_euclid(12)) != 0;
    let nearest = nearest_note(note, classes);
    let sung = match state.note {
        Some(was) if was == nearest => {
            state.crossing = None;
            was
        }
        Some(was) if allowed(was) && (note - was).abs() < SNAP_LEAP => {
            let since = match state.crossing {
                Some((to, from)) if to == nearest => from,
                _ => at,
            };
            if at.saturating_sub(since) >= cross_for {
                state.crossing = None;
                nearest
            } else {
                state.crossing = Some((nearest, since));
                was
            }
        }
        _ => {
            state.crossing = None;
            nearest
        }
    };
    state.note = Some(sung);
    sung
}

/// ⛔ **The nearest note to `note` whose pitch class is in `classes`** (a tie goes up): the lines
/// between notes are the fixed midpoints.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn nearest_note(note: f32, classes: u16) -> f32 {
    let allowed = |n: i32| classes & (1 << n.rem_euclid(12)) != 0;
    let below = note.floor() as i32;
    let mut best = f32::NAN;
    for n in (below - 6)..=(below + 7) {
        let candidate = n as f32;
        if allowed(n)
            && (best.is_nan()
                || (candidate - note).abs() < (best - note).abs()
                || ((candidate - note).abs() == (best - note).abs() && candidate > best))
        {
            best = candidate;
        }
    }
    best
}

/// ⛔ **The drive stage, one channel** — see the module note.
#[derive(Clone, Copy, Debug)]
struct Drive {
    shaper: Shaper,
    /// ⛔ **The bias alone, through the same law the same way**, taken off what the stage puts
    /// out — so silence stays silence exactly, even while the Drive knob (and with it the bias)
    /// glides: a resting value worked out apart would differ from the anti-aliased one by the
    /// glide's slope.
    rest: Shaper,
    blocker: DcBlocker,
    /// Whether it ran on the last sample, so a stage coming on is primed rather than clicking.
    on: bool,
}

impl Drive {
    fn new(sample_rate: f64) -> Self {
        Self {
            shaper: Shaper::new(Curve::Tanh),
            rest: Shaper::new(Curve::Tanh),
            blocker: DcBlocker::new(5.0, sample_rate),
            on: false,
        }
    }

    fn reset(&mut self) {
        self.shaper.reset();
        self.rest.reset();
        self.blocker.reset();
        self.on = false;
    }

    /// `x` through the stage at `amount` (0…1); exactly `x` at 0.
    fn run(&mut self, x: f64, amount: f64) -> f64 {
        if amount <= 0.0 {
            self.on = false;
            return x;
        }
        let gain = from_db(DRIVE_DB * amount);
        let bias = DRIVE_BIAS * amount;
        let into = gain.mul_add(x, bias);
        if !self.on {
            self.shaper.prime(into);
            self.rest.prime(bias);
            self.on = true;
        }
        let shaped = self.shaper.process(into) - self.rest.process(bias);
        self.blocker.process(shaped) / gain.sqrt()
    }
}

/// `Wavelyne Voice Changer`.
pub(crate) struct VoiceChanger {
    params: Params,
    /// ⛔ M6's pitch engine, live. Built in `prepare`, at the host's rate.
    engine: Live,
    sample_rate: f64,
    /// The lanes carried to the engine and back.
    lanes: Narrowed,
    /// Each channel's input, delayed by the latency, for the Mix.
    dry: [DryPath; 2],
    /// A piece of each channel's delayed input, sized at `prepare`.
    held_dry: [Vec<f64>; 2],
    drive: [Drive; 2],
    drive_amount: Smoothed,
    mix: Smoothed,
    output: Smoothed,
    keys: Keys,
    wheels: Wheels,
    /// Each aim from the point of the voice it was set at.
    aims: Aims,
    /// How many samples the engine has been handed since its last reset.
    clock: u64,
    /// Snap to Scale's memory, carried from reading to reading.
    snapped: Snapped,
    /// [`SNAP_CROSS_FOR`] in samples at this rate.
    cross_for: u64,
}

impl VoiceChanger {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let mut device = Self {
            params: Params::new(spec),
            engine: Live::new(48_000.0),
            sample_rate: 48_000.0,
            lanes: Narrowed::new(),
            dry: [DryPath::default(), DryPath::default()],
            held_dry: [Vec::new(), Vec::new()],
            drive: [Drive::new(48_000.0); 2],
            drive_amount: Smoothed::glide(0.0),
            mix: Smoothed::glide(1.0),
            output: Smoothed::glide(1.0),
            keys: Keys::default(),
            wheels: Wheels::default(),
            aims: Aims::default(),
            clock: 0,
            snapped: Snapped::default(),
            cross_for: 0,
        };
        device.prepare(48_000.0, 512);
        device
    }

    /// The latency mode the Low Latency switch names.
    fn latency_mode(&self) -> Latency {
        if self.params.on(controls::LOW_LATENCY) {
            Latency::Low
        } else {
            Latency::Normal
        }
    }

    /// The key that plays it, bent by the wheel, as a MIDI note with its fraction.
    fn key(&self) -> Option<f32> {
        self.keys
            .newest()
            .map(|key| f32::from(key) + self.wheels.bend)
    }

    /// ⛔ **What the voice is sung at now.** ⚠ A shift by nothing is a ratio of exactly 1, which
    /// the engine lays as no move at all: the dry passes, bit for bit, unless the formants move.
    #[allow(clippy::cast_possible_truncation)]
    fn aim(&self) -> Aim {
        let pitch = self.params.get(controls::PITCH) as f32;
        let shift = self
            .key()
            .map_or(pitch + self.wheels.bend, |key| key - UNISON_KEY);
        match self.params.index_at(controls::MODE) {
            mode::SNAP => Aim::Snap {
                semitones: shift,
                classes: classes(
                    self.params.index_at(controls::ROOT),
                    self.params.index_at(controls::SCALE),
                ),
            },
            mode::MONOTONE => Aim::Monotone(
                self.key()
                    .unwrap_or(MONOTONE_HOME + pitch + self.wheels.bend),
            ),
            // Shift.
            _ => Aim::Shift((shift / 12.0).exp2()),
        }
    }

    /// One note or wheel taken in.
    fn hear(&mut self, message: NoteMessage) {
        match message {
            NoteMessage::On { note, velocity, .. } => {
                if velocity > 0.0 {
                    self.keys.press(note);
                } else {
                    self.keys.release(note);
                }
            }
            NoteMessage::Off { note, .. } => self.keys.release(note),
            NoteMessage::AllOff => self.keys = Keys::default(),
            NoteMessage::Channel(expression) => {
                self.wheels.hear(expression);
            }
            // ⚠ Not a note event (`NoteMessage::is_expression`): one voice is moved by one key,
            // so a note's own pressure, timbre and bend move nothing here; nor does the pedal.
            NoteMessage::Pressure { .. }
            | NoteMessage::Timbre { .. }
            | NoteMessage::Bend { .. }
            | NoteMessage::ChangePedal => {}
        }
    }

    /// `from..to` of the block's lanes through the engine, the drive, the mix and the output —
    /// sung as the controls and the keys stand now.
    #[allow(clippy::cast_possible_truncation)]
    fn run(&mut self, lanes: &mut [&mut [f64]; 2], from: usize, to: usize) {
        let aim = self.aim();
        self.aims.set(self.clock, aim);
        self.clock += (to - from) as u64;
        self.engine.set(&LiveSettings {
            formant_semitones: self.params.get(controls::FORMANT) as f32,
            link: self.params.on(controls::FORMANT_LINK),
        });
        let mut snapped = self.snapped;
        let cross_for = self.cross_for;
        let aims = &self.aims;
        let mut steer = |heard: f32, at: u64| match aims.at(at) {
            Aim::Shift(ratio) => heard * ratio,
            Aim::Snap { semitones, classes } => {
                let note = snap(
                    note_of(heard) + semitones,
                    classes,
                    &mut snapped,
                    at,
                    cross_for,
                );
                hz_of(note)
            }
            Aim::Monotone(note) => hz_of(note),
        };
        let piece = self.held_dry[0].len().max(1);
        let mut start = from;
        while start < to {
            let end = (start + piece).min(to);
            // The dry, delayed by the latency, before the engine overwrites the lanes.
            for ((path, held), lane) in self.dry.iter_mut().zip(&mut self.held_dry).zip(&*lanes) {
                for (slot, x) in held.iter_mut().zip(&lane[start..end]) {
                    *slot = path.tick(if x.is_finite() { *x } else { 0.0 });
                }
            }
            let [left, right] = &mut *lanes;
            let engine = &mut self.engine;
            self.lanes.run(
                &mut left[start..end],
                &mut right[start..end],
                |left, right| engine.process(left, right, &mut steer),
            );
            for at in start..end {
                let (drive, mix, gain) = (
                    self.drive_amount.advance(),
                    self.mix.advance(),
                    self.output.advance(),
                );
                for (channel, (stage, held)) in
                    self.drive.iter_mut().zip(&self.held_dry).enumerate()
                {
                    let lane: &mut [f64] = if channel == 0 { left } else { right };
                    let wet = stage.run(lane[at], drive);
                    let dry = held[at - start];
                    let mixed = if mix >= 1.0 {
                        wet
                    } else if mix <= 0.0 {
                        dry
                    } else {
                        dry.mul_add(1.0 - mix, wet * mix)
                    };
                    lane[at] = mixed * gain;
                }
            }
            start = end;
        }
        self.snapped = snapped;
    }

    /// The smoothed controls' targets.
    fn aim_smoothers(&mut self) {
        self.drive_amount
            .set(self.params.get(controls::DRIVE) / 100.0);
        self.mix.set(self.params.get(controls::MIX) / 100.0);
        self.output.set(from_db(self.params.get(controls::OUTPUT)));
    }
}

impl StockDevice for VoiceChanger {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    /// ⛔ Monotone's held key, and the interval a key sets in Shift and Snap to Scale.
    fn takes_notes(&self) -> bool {
        true
    }

    #[allow(clippy::cast_possible_truncation)]
    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        let rate = usable_rate(sample_rate);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let cross_for = (f64::from(SNAP_CROSS_FOR) * rate).round() as u64;
        self.cross_for = cross_for;
        self.sample_rate = rate;
        self.engine = Live::new(rate as f32);
        self.engine.set_latency(self.latency_mode());
        let longest = Live::latency_of(rate as f32, Latency::Normal)
            .max(Live::latency_of(rate as f32, Latency::Low));
        let latency = self.engine.latency();
        for path in &mut self.dry {
            path.prepare(longest + 1);
            path.set_delay(latency);
        }
        self.held_dry = [vec![0.0; max_block.max(1)], vec![0.0; max_block.max(1)]];
        self.drive = [Drive::new(rate); 2];
        for smoothed in [&mut self.drive_amount, &mut self.mix, &mut self.output] {
            smoothed.prepare(rate);
        }
        self.aim_smoothers();
        self.settle();
        self.reset();
    }

    fn settle(&mut self) {
        // ⚠ Off the audio thread, before a sample is heard: every glide stands where its
        // control is.
        self.drive_amount
            .jump(self.params.get(controls::DRIVE) / 100.0);
        self.mix.jump(self.params.get(controls::MIX) / 100.0);
        self.output.jump(from_db(self.params.get(controls::OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        if index == controls::LOW_LATENCY && self.engine.mode() != self.latency_mode() {
            // ⚠ A ring reset and a new delay, never a new ring: nothing allocated. The engine
            // starts afresh, and so do its clock and the dry beside it.
            self.engine.set_latency(self.latency_mode());
            for path in &mut self.dry {
                path.set_delay(self.engine.latency());
                path.reset();
            }
            self.aims = Aims::default();
            self.clock = 0;
        }
        self.aim_smoothers();
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    #[allow(clippy::cast_possible_truncation)]
    fn latency_samples(&self) -> u32 {
        u32::try_from(self.engine.latency()).unwrap_or(u32::MAX)
    }

    fn reset(&mut self) {
        self.engine.reset();
        for path in &mut self.dry {
            path.reset();
        }
        for stage in &mut self.drive {
            stage.reset();
        }
        self.keys = Keys::default();
        self.aims = Aims::default();
        self.clock = 0;
        self.snapped = Snapped::default();
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }
        let notes = block.notes;
        let mut at = 0;
        for note in notes {
            let frame = usize::try_from(note.frame).unwrap_or(frames).min(frames);
            if frame > at {
                self.run(&mut block.lanes, at, frame);
                at = frame;
            }
            self.hear(note.message);
        }
        if at < frames {
            self.run(&mut block.lanes, at, frames);
        }
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        let now = self.engine.reading();
        let semitones = |ratio: f32| {
            if ratio > 0.0 {
                12.0 * ratio.log2()
            } else {
                0.0
            }
        };
        out[reading::HEARD_HZ] = now.heard_hz;
        out[reading::SUNG_HZ] = now.sung_hz;
        out[reading::SHIFT] = if now.heard_hz > 0.0 {
            semitones(now.sung_hz / now.heard_hz)
        } else {
            0.0
        };
        out[reading::FORMANT] = semitones(now.formant);
        out[reading::VOICED] = if now.voiced { 1.0 } else { 0.0 };
        out[reading::KEY] = self.keys.newest().map_or(-1.0, f32::from);
        out[reading::LATENCY_MS] =
            (self.engine.latency() as f64 * 1_000.0 / self.sample_rate) as f32;
        out[reading::NOTE] = if now.sung_hz > 0.0 {
            note_of(now.sung_hz)
        } else {
            -1.0
        };
        true
    }
}
