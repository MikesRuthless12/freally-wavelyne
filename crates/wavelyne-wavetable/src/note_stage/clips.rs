//! ⛔⛔ **The clip sequencer** (TASK-670).
//!
//! ▶ A key inside the clip span starts the chosen clip ([`crate::state::clips`]), every note
//! moved by the key's distance from the *Clip Root* (and the *Clip Transpose*); the keys outside
//! play as they are. A clip:
//!
//! - **starts at once or on the next line of the launch grid** (a sixteenth to a bar), on the
//!   song's grid ([`super::clock`]), its notes swung by the keyboard's swing;
//! - **plays at a rate** (a quarter to four times), **from a start** (a share of its length),
//!   **looped or once**;
//! - **is read as written, by random slices** (a beat each, a new one drawn at every slice) **or
//!   with a random end** (each pass cut at a slice line drawn anew) — [`Playback`], every draw
//!   from the project's seed;
//! - **is mono** (one at a time; a key over a held one moves it, or starts it again with
//!   *Retrigger*; letting go returns to the key still held) **or poly** (one per key, up to
//!   [`MAX_PLAYING`]);
//! - **stops when its key goes up**, or plays on (*Clip Stops On Release* off);
//! - **takes the key's velocity** as far as *Clip Velocity Scaling* says.

use super::clock::{swung, unswung, Clock};
use super::keyboard::{snap, Holders};
use super::Settings;
use crate::event::{EventBuffer, NoteEvent, TimedEvent};
use crate::noise::Random;
use crate::state::clips::{Clip, Clips, TICKS_PER_BEAT};

/// ⛔ The most clips playing at once (poly).
pub const MAX_PLAYING: usize = 8;

/// ⛔ The most clip notes waiting for their Off.
const MAX_PENDING: usize = 256;

/// The length of a random slice, in clip beats.
const SLICE_BEATS: f64 = 1.0;

/// ⛔ **How a clip is read.** ⚠ Order is [`crate::params::sequencing::CLIP_PLAYBACKS`]'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playback {
    /// From its start to its end.
    AsWritten,
    /// A slice drawn at random at every slice line.
    RandomSlice,
    /// Each pass cut at a slice line drawn at random.
    RandomEnd,
}

impl Playback {
    /// The reading at `index`, or [`Self::AsWritten`].
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::RandomSlice,
            2 => Self::RandomEnd,
            _ => Self::AsWritten,
        }
    }
}

/// ⛔ **One clip playing.**
#[derive(Clone, Copy, Debug, Default)]
struct Playing {
    /// Whether this slot plays.
    active: bool,
    /// The key that started it.
    key: u8,
    /// Which clip.
    clip: usize,
    /// Its notes moved by, in semitones.
    transpose: i16,
    /// The key's velocity.
    velocity: f32,
    /// The song beat it starts at (later than now while it waits for its launch line).
    start: f64,
    /// Clip beats played since its start.
    elapsed: f64,
    /// The clip beat the current chunk reads from.
    read: f64,
    /// `elapsed` at the current chunk's start.
    chunk_from: f64,
    /// `elapsed` at its end.
    chunk_to: f64,
    /// Chunks so far: every draw's number.
    chunks: u64,
    /// Its own number, for its draws.
    serial: u64,
    /// When it started, in triggers (mono's return and the oldest stolen first).
    order: u64,
}

/// A clip note waiting for its Off.
#[derive(Clone, Copy, Debug, Default)]
struct Pending {
    /// When, in song beats, unswung.
    beat: f64,
    /// Which note.
    note: u8,
    /// Which playing slot sounded it.
    slot: usize,
}

/// A trigger key held, for mono's return.
#[derive(Clone, Copy, Debug, Default)]
struct Held {
    /// The key.
    key: u8,
    /// Its velocity.
    velocity: f32,
}

/// ⛔⛔ **The clip sequencer's state.** Fixed arrays: nothing grows on the audio thread.
#[derive(Clone, Debug)]
pub struct ClipPlayer {
    /// The playing slots.
    playing: [Playing; MAX_PLAYING],
    /// Clip notes waiting for their Off.
    pending: [Pending; MAX_PENDING],
    /// How many.
    pending_len: usize,
    /// Mono's held trigger keys, oldest first.
    held: [Held; 16],
    /// How many.
    held_len: usize,
    /// Triggers so far.
    triggers: u64,
    /// Who holds what it sounded.
    holders: Holders,
    /// A stretch's Ons, sized once.
    ons: EventBuffer,
}

impl Default for ClipPlayer {
    fn default() -> Self {
        Self {
            playing: [Playing::default(); MAX_PLAYING],
            pending: [Pending::default(); MAX_PENDING],
            pending_len: 0,
            held: [Held::default(); 16],
            held_len: 0,
            triggers: 0,
            holders: Holders::default(),
            ons: EventBuffer::default(),
        }
    }
}

/// A seeded draw in `0 ..= 1`.
fn draw(seed: u64, serial: u64, chunk: u64) -> f64 {
    Random::new(
        seed ^ 0xC11B_5EED
            ^ serial.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ chunk.wrapping_mul(0xBF58_476D_1CE4_E5B9),
    )
    .unit()
}

/// An Off at no particular speed.
const fn off(note: u8) -> NoteEvent {
    NoteEvent::Off {
        note,
        release_scale: 1.0,
    }
}

impl ClipPlayer {
    /// ⛔ Forget everything, keeping the room (the audio thread may ask). ⚠ Nothing is let up:
    /// the caller sends the all-off.
    pub fn reset(&mut self) {
        self.playing = [Playing::default(); MAX_PLAYING];
        self.pending_len = 0;
        self.held_len = 0;
        self.triggers = 0;
        self.holders.clear();
        self.ons.clear();
    }

    /// Whether nothing plays and nothing is owed.
    #[must_use]
    pub fn idle(&self) -> bool {
        self.pending_len == 0 && self.held_len == 0 && self.playing.iter().all(|p| !p.active)
    }

    /// ⛔ The song moved by `beats`: whatever is scheduled moves with it.
    pub fn rebase(&mut self, beats: f64) {
        for playing in &mut self.playing {
            playing.start += beats;
        }
        for pending in &mut self.pending[..self.pending_len] {
            pending.beat += beats;
        }
    }

    /// ⛔ **Let up everything it sounded**, at `frame`, and stop every clip.
    pub fn flush(&mut self, frame: u32, out: &mut EventBuffer) {
        for at in 0..self.pending_len {
            let note = self.pending[at].note;
            if self.holders.let_up(note) {
                out.push(TimedEvent::at(frame, off(note)));
            }
        }
        self.pending_len = 0;
        self.holders.clear();
        self.held_len = 0;
        for playing in &mut self.playing {
            playing.active = false;
        }
    }

    /// ⛔⛔ **One block**: `input` (in time order) to `out`.
    #[allow(clippy::too_many_arguments)]
    pub fn process(
        &mut self,
        input: &[TimedEvent],
        out: &mut EventBuffer,
        frames: usize,
        clock: &Clock,
        settings: &Settings,
        bank: &Clips,
        seed: u64,
    ) {
        let end = u32::try_from(frames).unwrap_or(u32::MAX);
        if !settings.clip_poly {
            // ⚠ Mono plays in the first slot only: what poly left playing stops.
            for slot in 1..MAX_PLAYING {
                if self.playing[slot].active {
                    self.stop(slot, 0, out);
                }
            }
        }
        let mut next = 0;
        let mut from = 0_u32;
        loop {
            while next < input.len() && input[next].frame <= from {
                self.input(input[next], out, clock, settings, bank);
                next += 1;
            }
            let to = input.get(next).map_or(end, |event| event.frame.min(end));
            self.generate(from, to, out, clock, settings, bank, seed);
            if next >= input.len() {
                break;
            }
            from = to;
        }
    }

    /// Whether `note` starts the clip.
    const fn takes(settings: &Settings, note: u8) -> bool {
        note >= settings.clip_keys.0 && note <= settings.clip_keys.1
    }

    /// The distance a key moves the clip.
    fn transpose_for(settings: &Settings, key: u8) -> i16 {
        i16::from(key) - i16::from(settings.clip_root) + i16::from(settings.clip_transpose)
    }

    /// ⛔ Start (or start again) slot `slot` for `key`.
    fn launch(
        &mut self,
        slot: usize,
        key: u8,
        velocity: f32,
        beat: f64,
        settings: &Settings,
        bank: &Clips,
    ) {
        let grid = settings.clip_launch;
        let start = if grid > 0.0 {
            (beat / grid - 1e-9).ceil() * grid
        } else {
            beat
        };
        self.triggers += 1;
        let clip = settings.clip_slot.min(bank.clips.len() - 1);
        let length = bank.clips[clip].beats();
        let offset = (settings.clip_start * length).clamp(0.0, length);
        self.playing[slot] = Playing {
            active: true,
            key,
            clip,
            transpose: Self::transpose_for(settings, key),
            velocity,
            start,
            elapsed: 0.0,
            read: offset,
            chunk_from: 0.0,
            chunk_to: 0.0,
            chunks: 0,
            serial: self.triggers,
            order: self.triggers,
        };
        self.first_chunk(slot, settings, length, offset);
    }

    /// The first chunk of a slot just launched.
    fn first_chunk(&mut self, slot: usize, settings: &Settings, length: f64, offset: f64) {
        let playing = &mut self.playing[slot];
        playing.chunk_from = 0.0;
        match settings.clip_playback {
            Playback::AsWritten => {
                playing.read = offset;
                playing.chunk_to = (length - offset).max(0.0);
            }
            Playback::RandomSlice | Playback::RandomEnd => {
                playing.chunks = 0;
                playing.chunk_to = 0.0;
            }
        }
    }

    /// ⛔ Stop slot `slot` at `frame`: its sounding notes let up.
    fn stop(&mut self, slot: usize, frame: u32, out: &mut EventBuffer) {
        self.playing[slot].active = false;
        let mut at = 0;
        while at < self.pending_len {
            if self.pending[at].slot == slot {
                let note = self.pending[at].note;
                self.pending[at] = self.pending[self.pending_len - 1];
                self.pending_len -= 1;
                if self.holders.let_up(note) {
                    out.push(TimedEvent::at(frame, off(note)));
                }
            } else {
                at += 1;
            }
        }
    }

    /// One played event.
    fn input(
        &mut self,
        event: TimedEvent,
        out: &mut EventBuffer,
        clock: &Clock,
        settings: &Settings,
        bank: &Clips,
    ) {
        match event.event {
            NoteEvent::On { note, velocity, .. } if Self::takes(settings, note) => {
                let beat = unswung(
                    clock.beat_at(event.frame),
                    settings.swing_grid,
                    settings.swing,
                );
                if settings.clip_poly {
                    // ⚠ The same key again restarts its own; otherwise a free slot, or the
                    // oldest.
                    let slot = self
                        .playing
                        .iter()
                        .position(|p| p.active && p.key == note)
                        .or_else(|| self.playing.iter().position(|p| !p.active))
                        .unwrap_or_else(|| {
                            (0..MAX_PLAYING)
                                .min_by_key(|at| self.playing[*at].order)
                                .unwrap_or(0)
                        });
                    if self.playing[slot].active {
                        self.stop(slot, event.frame, out);
                    }
                    self.launch(slot, note, velocity, beat, settings, bank);
                } else {
                    if self.held_len < self.held.len() {
                        self.held[self.held_len] = Held {
                            key: note,
                            velocity,
                        };
                        self.held_len += 1;
                    }
                    let playing = self.playing[0];
                    if playing.active && !settings.clip_retrigger {
                        // ⚠ Mono, no retrigger: the clip carries on, moved to the new key.
                        self.playing[0].key = note;
                        self.playing[0].transpose = Self::transpose_for(settings, note);
                        self.playing[0].velocity = velocity;
                    } else {
                        if playing.active {
                            self.stop(0, event.frame, out);
                        }
                        self.launch(0, note, velocity, beat, settings, bank);
                    }
                }
            }
            NoteEvent::Off { note, .. } if Self::takes(settings, note) => {
                if settings.clip_poly {
                    if settings.clip_stops {
                        if let Some(slot) =
                            self.playing.iter().position(|p| p.active && p.key == note)
                        {
                            self.stop(slot, event.frame, out);
                        }
                    }
                } else {
                    if let Some(at) = self.held[..self.held_len]
                        .iter()
                        .position(|h| h.key == note)
                    {
                        self.held.copy_within(at + 1..self.held_len, at);
                        self.held_len -= 1;
                    }
                    let playing = self.playing[0];
                    if playing.active && playing.key == note {
                        if let Some(back) = self.held[..self.held_len].last().copied() {
                            // ⚠ Back to the key still held, the clip carrying on.
                            self.playing[0].key = back.key;
                            self.playing[0].transpose = Self::transpose_for(settings, back.key);
                            self.playing[0].velocity = back.velocity;
                        } else if settings.clip_stops {
                            self.stop(0, event.frame, out);
                        }
                    }
                }
            }
            NoteEvent::AllOff => {
                self.pending_len = 0;
                self.holders.clear();
                self.held_len = 0;
                for playing in &mut self.playing {
                    playing.active = false;
                }
                out.push(event);
            }
            _ => {
                out.push(event);
            }
        }
    }

    /// ⛔ Every clip note and every Off from frame `from` up to `to`, in time order.
    #[allow(clippy::too_many_arguments)]
    fn generate(
        &mut self,
        from: u32,
        to: u32,
        out: &mut EventBuffer,
        clock: &Clock,
        settings: &Settings,
        bank: &Clips,
        seed: u64,
    ) {
        let (grid, swing) = (settings.swing_grid, settings.swing);
        // ⚠ The clip is laid on the unswung timeline: the stretch heard is read back to it, so
        // every note it sounds swings to a frame inside the stretch.
        let (begin, end) = (
            unswung(clock.beat_at(from), grid, swing),
            unswung(clock.beat_at(to), grid, swing),
        );
        // ⚠ The stretch's Ons wait in `ons` while its Offs go out, so that sorted by frame (the
        // stage sorts once, stably) an Off comes before an On at one frame: a note the same pitch
        // retriggers.
        self.ons.clear();
        for slot in 0..MAX_PLAYING {
            if self.playing[slot].active {
                self.advance(slot, begin, end, clock, settings, bank, seed);
            }
        }
        // The Offs due in the stretch.
        let mut at = 0;
        while at < self.pending_len {
            let frame = clock.frame_of(swung(self.pending[at].beat, grid, swing));
            if frame < i64::from(to) {
                let note = self.pending[at].note;
                self.pending[at] = self.pending[self.pending_len - 1];
                self.pending_len -= 1;
                if self.holders.let_up(note) {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let frame = frame.max(i64::from(from)) as u32;
                    out.push(TimedEvent::at(frame, off(note)));
                }
            } else {
                at += 1;
            }
        }
        for on in self.ons.as_slice() {
            out.push(*on);
        }
    }

    /// ⛔ Slot `slot`'s notes between song beats `begin` and `end`.
    #[allow(clippy::too_many_arguments)]
    fn advance(
        &mut self,
        slot: usize,
        begin: f64,
        end: f64,
        clock: &Clock,
        settings: &Settings,
        bank: &Clips,
        seed: u64,
    ) {
        let rate = settings.clip_rate.max(1e-6);
        let playing = self.playing[slot];
        let from_beat = begin.max(playing.start);
        if end <= from_beat {
            return;
        }
        let clip: &Clip = &bank.clips[playing.clip.min(bank.clips.len() - 1)];
        let length = clip.beats().max(1.0 / f64::from(TICKS_PER_BEAT));
        let slices = (length / SLICE_BEATS).ceil().max(1.0);
        let target = playing.elapsed + (end - from_beat) * rate;
        let mut state = playing;
        // ⚠ Bounded: a stretch crosses at most a few hundred chunks at the shortest clip.
        for _ in 0..1_024 {
            if state.elapsed >= target - 1e-12 {
                break;
            }
            if state.elapsed >= state.chunk_to - 1e-12 {
                // ⛔ The next chunk.
                let first_pass = state.chunks == 0 && state.elapsed == 0.0;
                let finished_once = !first_pass && settings.clip_playback == Playback::AsWritten;
                if finished_once && !settings.clip_loop {
                    state.active = false;
                    break;
                }
                state.chunk_from = state.elapsed;
                match settings.clip_playback {
                    Playback::AsWritten => {
                        state.read = 0.0;
                        state.chunk_to = state.elapsed + length;
                    }
                    Playback::RandomSlice => {
                        // ⚠ Once through: as many slices as the clip has, then it ends.
                        if !settings.clip_loop && state.chunks as f64 >= slices {
                            state.active = false;
                            break;
                        }
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let pick = (draw(seed, state.serial, state.chunks) * slices) as u64;
                        state.read = (pick as f64 * SLICE_BEATS).min(length - 1e-9);
                        state.chunk_to = state.elapsed + SLICE_BEATS.min(length - state.read);
                    }
                    Playback::RandomEnd => {
                        if state.chunks > 0 && !settings.clip_loop {
                            state.active = false;
                            break;
                        }
                        let cut = (draw(seed, state.serial, state.chunks) * slices).floor() + 1.0;
                        state.read = 0.0;
                        state.chunk_to = state.elapsed + (cut * SLICE_BEATS).min(length);
                    }
                }
                state.chunks += 1;
                continue;
            }
            let stop = target.min(state.chunk_to);
            let read_from = state.read + (state.elapsed - state.chunk_from);
            let read_to = state.read + (stop - state.chunk_from);
            for note in clip.notes() {
                let at = f64::from(note.start) / f64::from(TICKS_PER_BEAT);
                if at < read_from - 1e-12 || at >= read_to - 1e-12 {
                    continue;
                }
                let elapsed_at = state.chunk_from + (at - state.read);
                let on_beat = from_beat + (elapsed_at - playing.elapsed) / rate;
                let off_beat = on_beat + f64::from(note.length) / f64::from(TICKS_PER_BEAT) / rate;
                self.sound(
                    slot,
                    note.pitch,
                    note.velocity,
                    &state,
                    (on_beat, off_beat),
                    clock,
                    settings,
                );
            }
            state.elapsed = stop;
        }
        self.playing[slot] = state;
    }

    /// ⛔ Sound one clip note for slot `slot` (into the stretch's Ons).
    #[allow(clippy::too_many_arguments)]
    fn sound(
        &mut self,
        slot: usize,
        pitch: u8,
        velocity: u8,
        playing: &Playing,
        (on_beat, off_beat): (f64, f64),
        clock: &Clock,
        settings: &Settings,
    ) {
        let Ok(pitch) = u8::try_from(i16::from(pitch) + playing.transpose) else {
            return;
        };
        if pitch > 127 || self.pending_len >= MAX_PENDING {
            return;
        }
        let pitch = if settings.snap_pattern {
            snap(pitch, settings.root, settings.scale)
        } else {
            pitch
        };
        let scaling = settings.clip_velocity;
        let velocity = (f32::from(velocity) / 127.0 * (1.0 - scaling + scaling * playing.velocity))
            .clamp(0.0, 1.0);
        let frame = clock.frame_of(swung(on_beat, settings.swing_grid, settings.swing));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let frame = frame.max(0) as u32;
        if velocity > 0.0
            && self.ons.push(TimedEvent::at(
                frame,
                NoteEvent::On {
                    note: pitch,
                    velocity,
                    pan: 0.0,
                    fine: 0.0,
                },
            ))
        {
            self.holders.hold(pitch);
            self.pending[self.pending_len] = Pending {
                beat: off_beat,
                note: pitch,
                slot,
            };
            self.pending_len += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_readings_are_numbered_as_the_selector_lists_them() {
        assert_eq!(Playback::from_index(0), Playback::AsWritten);
        assert_eq!(Playback::from_index(2), Playback::RandomEnd);
        assert_eq!(Playback::from_index(9), Playback::AsWritten);
        assert_eq!(crate::params::sequencing::CLIP_PLAYBACKS.len(), 3);
    }
}
