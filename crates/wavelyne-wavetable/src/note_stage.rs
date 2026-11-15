//! ⛔ **The note stage: what happens to the notes before the voices hear them** (TASK-670, with
//! TASK-672's keyboard).
//!
//! ▶ The engine hands every block's events to its [`NoteStage`] first and plays what comes out.
//! The stage reads the transport (`event::Transport`: tempo, the beat the block starts on,
//! whether it rolls) and the synth's controls, so a pattern lands sample-accurately on the song's
//! grid; it writes into a bounded buffer and says when it ran out of room
//! ([`crate::event::EventBuffer::overflowed`]).
//!
//! ## [`NoteSequencer`] — the synth's own, three stages in a row
//!
//! 1. **The keyboard** ([`keyboard`]): the twelve keys of the *Key Switch Octave* pick the
//!    pattern and the clip (and sound nothing); every other key is moved by the *Transpose* and,
//!    if asked, snapped to the *Scale* — and remembered, so its Off and its per-note expression
//!    reach the note it became.
//! 2. **The clip sequencer** ([`clips`]), when on: keys in its span start the chosen clip.
//! 3. **The arpeggiator** ([`arp`]), when on: keys in its range become its chord — the clip's
//!    notes included, so a clip can be arpeggiated.
//!
//! Every stage keeps time with one [`clock::Clock`] locked to the transport. ⛔ **At its defaults
//! the stage is exactly a wire** (the arpeggiator and the clips off, no transpose, no scale, no
//! key switch): every event passes as it came, so an old project sounds as it did.
//!
//! ⚠ **A stage that holds notes past the block** (an arpeggio's steps) keeps them itself and
//! emits each in the block it falls in; it lets every note up on an all-off.

pub mod arp;
pub mod clips;
pub mod clock;
pub mod keyboard;

use crate::event::{EventBuffer, NoteEvent, TimedEvent, Transport};
use crate::params::{self, sequencing as seq, tuning};
use crate::state::{Arpeggios, Clips};

/// ⛔⛔ **What turns the played notes into the notes the voices hear.**
pub trait NoteStage: Send {
    /// Size anything it keeps. Off the audio thread.
    fn prepare(&mut self, rate: f64, max_block: usize);
    /// Forget every held note and pattern position. ⚠ May be called on the audio thread:
    /// allocates nothing.
    fn reset(&mut self);
    /// ⛔ **One block**: `input` (in time order, frames within `frames`) to `output`, in time
    /// order, under `transport`, with the synth's controls as they stand (`params`, the whole
    /// table). The audio thread: no allocation.
    fn process(
        &mut self,
        input: &[TimedEvent],
        output: &mut EventBuffer,
        frames: usize,
        transport: &Transport,
        params: &[f64],
    );
    /// For handing a stage its patterns off the audio thread: the device downcasts. `self`.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;
}

/// ⛔ Every event, unchanged.
#[derive(Clone, Copy, Debug, Default)]
pub struct PassThrough;

impl NoteStage for PassThrough {
    fn prepare(&mut self, _rate: f64, _max_block: usize) {}

    fn reset(&mut self) {}

    fn process(
        &mut self,
        input: &[TimedEvent],
        output: &mut EventBuffer,
        _frames: usize,
        _transport: &Transport,
        _params: &[f64],
    ) {
        for event in input {
            if !output.push(*event) {
                break;
            }
        }
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// ⛔ **The note stage's controls, read once a block** from the Sequencing and Tuning blocks.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// Played notes moved, in semitones.
    pub transpose: i16,
    /// The scale's key, `0 ..= 11`.
    pub root: usize,
    /// The scale ([`keyboard::SCALES`]).
    pub scale: usize,
    /// Whether played notes snap to it.
    pub snap_played: bool,
    /// Whether the clips' and the arpeggiator's notes snap to it.
    pub snap_pattern: bool,
    /// How far every second line of the swing grid moves, as a share of a line.
    pub swing: f64,
    /// The swing grid, in beats.
    pub swing_grid: f64,
    /// The first key of the key switch octave, if on.
    pub key_switch: Option<u8>,
    /// The arpeggiator on.
    pub arp: bool,
    /// The *Arp Pattern* control, `0 ..= 11`.
    pub arp_pattern: usize,
    /// Its order.
    pub arp_mode: arp::Mode,
    /// A step, in beats.
    pub arp_step: f64,
    /// Its passes.
    pub arp_octaves: usize,
    /// Their order.
    pub arp_octave_order: arp::OctaveOrder,
    /// Each pass's distance, in semitones.
    pub arp_interval: u8,
    /// The gate, as a share of a step.
    pub arp_gate: f64,
    /// Where velocity comes from.
    pub arp_velocity_mode: arp::VelocityMode,
    /// The fixed velocity or the target, `0 ..= 1`.
    pub arp_velocity: f32,
    /// The share of the way to the target each step.
    pub arp_velocity_glide: f32,
    /// A step's chance, in percent.
    pub arp_chance: f64,
    /// Each note's repeats.
    pub arp_repeats: u8,
    /// The order's rotation.
    pub arp_offset: u8,
    /// Its notes moved, in semitones.
    pub arp_transpose: i8,
    /// When it restarts.
    pub arp_restart: arp::Restart,
    /// Latch.
    pub arp_latch: bool,
    /// The keys it takes.
    pub arp_keys: (u8, u8),
    /// The velocities it takes (MIDI).
    pub arp_velocities: (u8, u8),
    /// The clip sequencer on.
    pub clips: bool,
    /// The clip, `0 ..= 11` (the control, or the key switch's pick).
    pub clip_slot: usize,
    /// The key that plays a clip as written.
    pub clip_root: u8,
    /// The keys that start it.
    pub clip_keys: (u8, u8),
    /// Its notes moved, in semitones.
    pub clip_transpose: i8,
    /// Its speed.
    pub clip_rate: f64,
    /// One per key rather than one at a time.
    pub clip_poly: bool,
    /// How it is read.
    pub clip_playback: clips::Playback,
    /// Its launch grid, in beats (zero: at once).
    pub clip_launch: f64,
    /// A new key starts it again.
    pub clip_retrigger: bool,
    /// How far the key's velocity scales the clip's, `0 ..= 1`.
    pub clip_velocity: f32,
    /// Letting the key go stops it.
    pub clip_stops: bool,
    /// Where it starts, as a share of its length.
    pub clip_start: f64,
    /// It loops.
    pub clip_loop: bool,
}

/// A control's value, or its default when the table is short.
fn value(params: &[f64], index: usize) -> f64 {
    params
        .get(index)
        .copied()
        .or_else(|| params::PARAMS.get(index).map(|param| param.default))
        .unwrap_or(0.0)
}

/// A selector's index.
fn index_of(params: &[f64], index: usize) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at = value(params, index).round().max(0.0) as usize;
    at
}

/// A whole number, clamped to `u8`.
fn byte(params: &[f64], index: usize) -> u8 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at = value(params, index).round().clamp(0.0, 255.0) as u8;
    at
}

/// A whole number of semitones.
fn semis(params: &[f64], index: usize) -> i8 {
    #[allow(clippy::cast_possible_truncation)]
    let at = value(params, index).round().clamp(-127.0, 127.0) as i8;
    at
}

impl Settings {
    /// ⛔ **The controls as they stand.**
    #[must_use]
    pub fn read(params: &[f64]) -> Self {
        let s = |field: usize| seq::index(field);
        let t = |field: usize| tuning::index(field);
        let on = |index: usize| value(params, index) >= 0.5;
        let percent = |index: usize| value(params, index) / 100.0;
        let scale = index_of(params, t(tuning::SCALE)).min(keyboard::CHROMATIC);
        let snap = index_of(params, t(tuning::SCALE_SNAP));
        let snapping = scale != keyboard::CHROMATIC;
        let switch = index_of(params, s(seq::KEY_SWITCH));
        let division = index_of(params, s(seq::ARP_RATE)).min(seq::DIVISION_BEATS.len() - 1);
        let rate = index_of(params, s(seq::CLIP_RATE)).min(seq::CLIP_RATE_FACTORS.len() - 1);
        let launch = index_of(params, s(seq::CLIP_LAUNCH)).min(seq::CLIP_LAUNCH_BEATS.len() - 1);
        let grid = index_of(params, t(tuning::SWING_GRID)).min(tuning::SWING_GRID_BEATS.len() - 1);
        #[allow(clippy::cast_possible_truncation)]
        Self {
            transpose: i16::from(semis(params, t(tuning::TRANSPOSE))),
            root: index_of(params, t(tuning::ROOT)) % 12,
            scale,
            snap_played: snapping && snap != 2,
            snap_pattern: snapping && snap != 1,
            swing: percent(t(tuning::SWING)),
            swing_grid: tuning::SWING_GRID_BEATS[grid],
            key_switch: (switch > 0 && switch < seq::KEY_SWITCH_OCTAVES.len())
                .then(|| u8::try_from((switch - 1) * 12).unwrap_or(u8::MAX)),
            arp: on(s(seq::ARP)),
            arp_pattern: (index_of(params, s(seq::ARP_PATTERN)).max(1) - 1).min(seq::BANK - 1),
            arp_mode: arp::Mode::from_index(index_of(params, s(seq::ARP_MODE))),
            arp_step: seq::DIVISION_BEATS[division],
            arp_octaves: index_of(params, s(seq::ARP_OCTAVES)).clamp(1, 4),
            arp_octave_order: arp::OctaveOrder::from_index(index_of(
                params,
                s(seq::ARP_OCTAVE_ORDER),
            )),
            arp_interval: byte(params, s(seq::ARP_INTERVAL)).clamp(1, 24),
            arp_gate: percent(s(seq::ARP_GATE)),
            arp_velocity_mode: arp::VelocityMode::from_index(index_of(
                params,
                s(seq::ARP_VELOCITY_MODE),
            )),
            arp_velocity: percent(s(seq::ARP_VELOCITY)) as f32,
            arp_velocity_glide: percent(s(seq::ARP_VELOCITY_GLIDE)) as f32,
            arp_chance: value(params, s(seq::ARP_CHANCE)).clamp(0.0, 100.0),
            arp_repeats: byte(params, s(seq::ARP_REPEATS)).max(1),
            arp_offset: byte(params, s(seq::ARP_OFFSET)),
            arp_transpose: semis(params, s(seq::ARP_TRANSPOSE)),
            arp_restart: arp::Restart::from_index(index_of(params, s(seq::ARP_RESTART))),
            arp_latch: on(s(seq::ARP_LATCH)),
            arp_keys: (
                byte(params, s(seq::ARP_KEY_LOW)),
                byte(params, s(seq::ARP_KEY_HIGH)),
            ),
            arp_velocities: (
                byte(params, s(seq::ARP_VELOCITY_LOW)),
                byte(params, s(seq::ARP_VELOCITY_HIGH)),
            ),
            clips: on(s(seq::CLIPS)),
            clip_slot: (index_of(params, s(seq::CLIP_SLOT)).max(1) - 1).min(seq::BANK - 1),
            clip_root: byte(params, s(seq::CLIP_ROOT)).min(127),
            clip_keys: (
                byte(params, s(seq::CLIP_KEY_LOW)),
                byte(params, s(seq::CLIP_KEY_HIGH)),
            ),
            clip_transpose: semis(params, s(seq::CLIP_TRANSPOSE)),
            clip_rate: seq::CLIP_RATE_FACTORS[rate],
            clip_poly: index_of(params, s(seq::CLIP_POLYPHONY)) == 1,
            clip_playback: clips::Playback::from_index(index_of(params, s(seq::CLIP_PLAYBACK))),
            clip_launch: seq::CLIP_LAUNCH_BEATS[launch],
            clip_retrigger: on(s(seq::CLIP_RETRIGGER)),
            clip_velocity: percent(s(seq::CLIP_VELOCITY)) as f32,
            clip_stops: on(s(seq::CLIP_STOPS)),
            clip_start: percent(s(seq::CLIP_START)).clamp(0.0, 1.0),
            clip_loop: on(s(seq::CLIP_LOOP)),
        }
    }

    /// Whether the keyboard leaves every played note as it is.
    #[must_use]
    pub const fn keyboard_is_plain(&self) -> bool {
        self.transpose == 0 && !self.snap_played && self.key_switch.is_none()
    }
}

/// ⛔ A choice two things can make — a control and the key switch: the control wins when it
/// moves, the key switch when it is played.
#[derive(Clone, Copy, Debug, Default)]
struct Choice {
    /// The control as it was last block, or `None` before the first.
    seen: Option<usize>,
    /// What is chosen.
    chosen: usize,
}

impl Choice {
    /// The control reads `control`: if it moved, it is the choice.
    fn follow(&mut self, control: usize) {
        if self.seen != Some(control) {
            self.seen = Some(control);
            self.chosen = control;
        }
    }
}

/// ⛔⛔ **The synth's note stage**: the keyboard, the clip sequencer and the arpeggiator.
///
/// ⚠ Not Handscore's `Sequencer` (`scripts/one-clock.test.mjs`, TASK-366): it keeps no time of
/// its own — its [`clock::Clock`] is the transport's, anchored to the host's playhead and
/// counting frames from there, as `wavelyne_dsp::devices::note`'s step clock does.
#[derive(Clone, Debug)]
pub struct NoteSequencer {
    /// The beat clock.
    clock: clock::Clock,
    /// Per played key, the note it became.
    map: keyboard::NoteMap,
    /// How many keys are down through the keyboard.
    keys_down: u32,
    /// The key switch keys down.
    switches: [bool; 128],
    /// The pattern chosen.
    pattern: Choice,
    /// The clip chosen.
    clip: Choice,
    /// The arpeggiator.
    arp: arp::Arpeggiator,
    /// The clip sequencer.
    clips: clips::ClipPlayer,
    /// After the keyboard.
    first: EventBuffer,
    /// After the clips.
    second: EventBuffer,
    /// The bank of patterns (`ARPS`).
    patterns: Arpeggios,
    /// The bank of clips (`CLIP`).
    bank: Clips,
}

impl Default for NoteSequencer {
    fn default() -> Self {
        Self {
            clock: clock::Clock::default(),
            map: keyboard::NoteMap::default(),
            keys_down: 0,
            switches: [false; 128],
            pattern: Choice::default(),
            clip: Choice::default(),
            arp: arp::Arpeggiator::default(),
            clips: clips::ClipPlayer::default(),
            first: EventBuffer::default(),
            second: EventBuffer::default(),
            patterns: Arpeggios::default(),
            bank: Clips::default(),
        }
    }
}

impl NoteSequencer {
    /// ⛔ The arpeggiator's bank. Off the audio thread.
    pub fn set_patterns(&mut self, patterns: Arpeggios) {
        self.patterns = patterns;
    }

    /// ⛔ The clip bank. Off the audio thread: the one it replaces is handed back to be dropped
    /// there.
    pub fn set_clips(&mut self, bank: Clips) -> Clips {
        std::mem::replace(&mut self.bank, bank)
    }

    /// The arpeggiator's bank.
    #[must_use]
    pub const fn patterns(&self) -> &Arpeggios {
        &self.patterns
    }

    /// The clip bank.
    #[must_use]
    pub const fn clips(&self) -> &Clips {
        &self.bank
    }

    /// ⛔ The keyboard: `input` into `first`.
    fn keyboard(&mut self, input: &[TimedEvent], settings: &Settings) {
        self.first.clear();
        for event in input {
            let moved = match event.event {
                NoteEvent::On {
                    note,
                    velocity,
                    pan,
                    fine,
                } => {
                    if let Some(base) = settings.key_switch {
                        if note >= base && note - base < 12 {
                            // ⛔ A key switch picks; it sounds nothing.
                            let pick = usize::from(note - base);
                            self.pattern.chosen = pick.min(seq::BANK - 1);
                            self.clip.chosen = pick.min(seq::BANK - 1);
                            self.switches[usize::from(note & 0x7F)] = true;
                            continue;
                        }
                    }
                    let shifted = (i16::from(note) + settings.transpose).clamp(0, 127);
                    let shifted = u8::try_from(shifted).unwrap_or(note);
                    let to = if settings.snap_played {
                        keyboard::snap(shifted, settings.root, settings.scale)
                    } else {
                        shifted
                    };
                    self.map.press(note, to);
                    self.keys_down += 1;
                    NoteEvent::On {
                        note: to,
                        velocity,
                        pan,
                        fine,
                    }
                }
                NoteEvent::Off {
                    note,
                    release_scale,
                } => {
                    let at = usize::from(note & 0x7F);
                    if self.switches[at] {
                        self.switches[at] = false;
                        continue;
                    }
                    let to = match self.map.release(note) {
                        Some(to) => {
                            self.keys_down = self.keys_down.saturating_sub(1);
                            to
                        }
                        None => note,
                    };
                    NoteEvent::Off {
                        note: to,
                        release_scale,
                    }
                }
                NoteEvent::Pressure { note, amount } => NoteEvent::Pressure {
                    note: self.map.of(note).unwrap_or(note),
                    amount,
                },
                NoteEvent::Timbre { note, amount } => NoteEvent::Timbre {
                    note: self.map.of(note).unwrap_or(note),
                    amount,
                },
                NoteEvent::Bend { note, semitones } => NoteEvent::Bend {
                    note: self.map.of(note).unwrap_or(note),
                    semitones,
                },
                NoteEvent::AllOff => {
                    self.map.clear();
                    self.keys_down = 0;
                    self.switches = [false; 128];
                    NoteEvent::AllOff
                }
                other => other,
            };
            self.first.push(TimedEvent::at(event.frame, moved));
        }
        self.first.sort();
    }
}

/// Copy every event of `from` into `to`.
fn copy(from: &EventBuffer, to: &mut EventBuffer) {
    for event in from.as_slice() {
        if !to.push(*event) {
            break;
        }
    }
}

impl NoteStage for NoteSequencer {
    fn prepare(&mut self, _rate: f64, _max_block: usize) {
        self.reset();
    }

    fn reset(&mut self) {
        self.clock.reset();
        self.map.clear();
        self.keys_down = 0;
        self.switches = [false; 128];
        self.arp.reset();
        self.clips.reset();
        self.first.clear();
        self.second.clear();
    }

    fn process(
        &mut self,
        input: &[TimedEvent],
        output: &mut EventBuffer,
        frames: usize,
        transport: &Transport,
        params: &[f64],
    ) {
        let read = Settings::read(params);
        let jump = self.clock.begin(transport);
        if jump != 0.0 {
            self.arp.rebase(jump, read.arp_restart.on_grid());
            self.clips.rebase(jump);
        }
        // ⛔ At its defaults, a wire.
        let wire = read.keyboard_is_plain()
            && !read.arp
            && !read.clips
            && self.keys_down == 0
            && !self.switches.iter().any(|down| *down)
            && self.arp.idle()
            && self.clips.idle();
        if wire {
            copy_slice(input, output);
            self.clock.end(frames);
            return;
        }
        // ⚠ The controls first, so a key switch played in this block wins over them.
        self.pattern.follow(read.arp_pattern);
        self.clip.follow(read.clip_slot);
        self.keyboard(input, &read);
        let settings = Settings {
            arp_pattern: self.pattern.chosen,
            clip_slot: self.clip.chosen,
            ..read
        };
        let seed = transport.seed;
        self.second.clear();
        if settings.clips {
            self.clips.process(
                self.first.as_slice(),
                &mut self.second,
                frames,
                &self.clock,
                &settings,
                &self.bank,
                seed,
            );
            self.second.sort();
        } else {
            if !self.clips.idle() {
                self.clips.flush(0, &mut self.second);
            }
            copy(&self.first, &mut self.second);
        }
        if settings.arp {
            let pattern = self.patterns.pattern(settings.arp_pattern);
            self.arp.process(
                self.second.as_slice(),
                output,
                frames,
                &self.clock,
                &settings,
                &pattern,
                seed,
            );
            output.sort();
        } else {
            if !self.arp.idle() {
                self.arp.flush(0, output);
            }
            copy(&self.second, output);
        }
        self.clock.end(frames);
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// Copy a slice of events into `to`.
fn copy_slice(from: &[TimedEvent], to: &mut EventBuffer) {
    for event in from {
        if !to.push(*event) {
            break;
        }
    }
}

#[cfg(test)]
mod tests;
