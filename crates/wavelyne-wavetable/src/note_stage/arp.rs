//! ⛔⛔ **The arpeggiator** (TASK-670).
//!
//! ▶ The keys inside its key and velocity range become a chord it plays one step at a time; the
//! rest play as they are. Each step:
//!
//! - **falls on the song's grid** ([`super::clock`]): a step lasts one of seventeen divisions
//!   (straight, dotted, triplet), swung by the keyboard's swing;
//! - **takes its note from the order** ([`Mode`]: sixteen of them — up, down, both ways with and
//!   without the ends twice, as played and reversed, random and a random walk, the chord at once,
//!   converging, diverging, a pedal under or over, or the pattern's own key lane), climbing
//!   through up to four passes an interval apart ([`OctaveOrder`]), each note repeated, the
//!   order rotated by an offset;
//! - **reads the pattern's seven lanes** ([`crate::state::arpeggios`]), each its own length:
//!   rest, note or tie; velocity; chance; octave; transpose; length; key;
//! - **gets its velocity** as played, fixed, from the lane, both, or moving toward a target a
//!   share of the way each step ([`VelocityMode`]);
//! - **sounds for the gate** (a share of the step, beyond it for a legato slide) times its
//!   length lane, held through the steps tied after it.
//!
//! **Restart** (*New Chord*, *Every Key*) starts the pattern from its first step at the key, at
//! once; *Never* keeps it on the song's grid, waiting for the next line; *Every Bar* also starts
//! the order again at every bar. **Latch** keeps the chord after the keys go up, until a new chord
//! is played. Every random draw (chance, the random orders) comes from the project's seed and the
//! step's own count, so a pass from the same place plays the same notes.

use super::clock::{swung, unswung, Clock};
use super::keyboard::{snap, Holders};
use super::Settings;
use crate::event::{EventBuffer, NoteEvent, TimedEvent};
use crate::noise::Random;
use crate::state::arpeggios::{Lane, Pattern, NOTE, TIE};

/// ⛔ The most keys the arpeggiator holds in its chord.
pub const MAX_HELD: usize = 32;

/// The most passes an octave order makes (up and down through four: 0 1 2 3 2 1).
const MAX_PASSES: usize = 6;

/// The longest one-pass order (a chord of 32 up and down with the ends twice).
const MAX_ORDER: usize = 2 * MAX_HELD;

/// The longest whole sequence.
const MAX_SEQUENCE: usize = MAX_ORDER * MAX_PASSES;

/// ⛔ The most notes it can have waiting for their Off.
const MAX_PENDING: usize = 256;

/// The beats in a bar, for *Every Bar*.
const BAR: f64 = 4.0;

/// ⛔ **The orders.** ⚠ Order is [`crate::params::sequencing::ARP_MODES`]'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Low to high.
    Up,
    /// High to low.
    Down,
    /// Up then down, the ends once.
    UpDown,
    /// Down then up, the ends once.
    DownUp,
    /// Up then down, the ends twice.
    UpDownEnds,
    /// Down then up, the ends twice.
    DownUpEnds,
    /// In the order the keys went down.
    AsPlayed,
    /// The other way.
    ReversePlayed,
    /// Any held note, each step.
    Random,
    /// One step up or down the order, each step.
    RandomWalk,
    /// Every held note at once.
    Chord,
    /// Lowest, highest, next lowest, next highest…
    Converge,
    /// From the middle outward.
    Diverge,
    /// The lowest between each of the others.
    PedalLow,
    /// The highest between each of the others.
    PedalHigh,
    /// The pattern's key lane chooses.
    Steps,
}

impl Mode {
    /// Every order, by index.
    const ALL: [Self; 16] = [
        Self::Up,
        Self::Down,
        Self::UpDown,
        Self::DownUp,
        Self::UpDownEnds,
        Self::DownUpEnds,
        Self::AsPlayed,
        Self::ReversePlayed,
        Self::Random,
        Self::RandomWalk,
        Self::Chord,
        Self::Converge,
        Self::Diverge,
        Self::PedalLow,
        Self::PedalHigh,
        Self::Steps,
    ];

    /// The order at `index`, or [`Self::Up`].
    #[must_use]
    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Self::Up)
    }
}

/// ⛔ **The order of the passes.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OctaveOrder {
    /// The lowest pass first.
    Up,
    /// The highest first.
    Down,
    /// Up then down, the ends once.
    UpDown,
    /// Down then up, the ends once.
    DownUp,
}

impl OctaveOrder {
    /// The order at `index`, or [`Self::Up`].
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Down,
            2 => Self::UpDown,
            3 => Self::DownUp,
            _ => Self::Up,
        }
    }

    /// The passes, in order, into `out`; how many.
    fn passes(self, octaves: usize, out: &mut [usize; MAX_PASSES]) -> usize {
        let octaves = octaves.clamp(1, 4);
        let mut len = 0;
        let mut put = |pass: usize| {
            if len < MAX_PASSES {
                out[len] = pass;
                len += 1;
            }
        };
        match self {
            Self::Up => (0..octaves).for_each(&mut put),
            Self::Down => (0..octaves).rev().for_each(&mut put),
            Self::UpDown => {
                (0..octaves).for_each(&mut put);
                (1..octaves.saturating_sub(1)).rev().for_each(&mut put);
            }
            Self::DownUp => {
                (0..octaves).rev().for_each(&mut put);
                (1..octaves.saturating_sub(1)).for_each(&mut put);
            }
        }
        len
    }
}

/// ⛔ **Where a step's velocity comes from.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VelocityMode {
    /// The key's.
    AsPlayed,
    /// The *Arp Velocity* control's.
    Fixed,
    /// The pattern's velocity lane's.
    Steps,
    /// The key's, scaled by the lane's.
    PlayedAndSteps,
    /// From the key's, a share of the way toward the control's each step.
    TowardTarget,
}

impl VelocityMode {
    /// The mode at `index`, or [`Self::AsPlayed`].
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Fixed,
            2 => Self::Steps,
            3 => Self::PlayedAndSteps,
            4 => Self::TowardTarget,
            _ => Self::AsPlayed,
        }
    }
}

/// ⛔ **When the pattern starts again.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restart {
    /// Never: the steps stay on the song's grid.
    Never,
    /// When a key goes down with none held.
    NewChord,
    /// At every key.
    EveryKey,
    /// On the song's grid, the order starting again at every bar.
    EveryBar,
}

impl Restart {
    /// The rule at `index`, or [`Self::NewChord`].
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Never,
            2 => Self::EveryKey,
            3 => Self::EveryBar,
            _ => Self::NewChord,
        }
    }

    /// Whether the steps sit on the song's grid rather than at the key.
    #[must_use]
    pub const fn on_grid(self) -> bool {
        matches!(self, Self::Never | Self::EveryBar)
    }
}

/// A key in the chord.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Key {
    /// Its note (after the keyboard).
    note: u8,
    /// Its velocity.
    velocity: f32,
    /// When it went down, in keys.
    order: u64,
}

/// A note waiting for its Off.
#[derive(Clone, Copy, Debug, Default)]
struct Pending {
    /// When, in (unswung) beats.
    beat: f64,
    /// Which note.
    note: u8,
}

/// ⛔⛔ **The arpeggiator's state.** Fixed arrays: nothing grows on the audio thread.
#[derive(Clone, Debug)]
pub struct Arpeggiator {
    /// The chord it plays.
    held: [Key; MAX_HELD],
    /// How many.
    held_len: usize,
    /// The keys inside its range that are down now.
    down: [u8; MAX_HELD],
    /// How many.
    down_len: usize,
    /// Keys pressed so far.
    pressed: u64,
    /// The chord in the mode's order, every pass laid out.
    sequence: [(u8, f32); MAX_SEQUENCE],
    /// How long.
    sequence_len: usize,
    /// The passes, for the chord mode.
    passes: [usize; MAX_PASSES],
    /// How many.
    passes_len: usize,
    /// Whether the chord changed since the sequence was laid out.
    dirty: bool,
    /// Whether steps are being played.
    running: bool,
    /// The next step's beat, unswung.
    next_beat: f64,
    /// The step length the steps were laid on.
    step: f64,
    /// Steps since the restart (the lanes' position, at a key's restart).
    counter: u64,
    /// Notes played since the restart (the order's position).
    played: u64,
    /// The random walk's place.
    walk: usize,
    /// The velocity moving toward its target.
    velocity_now: f32,
    /// Steps taken since the stage began: every draw's number.
    serial: u64,
    /// Notes waiting for their Off.
    pending: [Pending; MAX_PENDING],
    /// How many.
    pending_len: usize,
    /// Who holds what it sounded.
    holders: Holders,
}

impl Default for Arpeggiator {
    fn default() -> Self {
        Self {
            held: [Key::default(); MAX_HELD],
            held_len: 0,
            down: [0; MAX_HELD],
            down_len: 0,
            pressed: 0,
            sequence: [(0, 0.0); MAX_SEQUENCE],
            sequence_len: 0,
            passes: [0; MAX_PASSES],
            passes_len: 0,
            dirty: true,
            running: false,
            next_beat: 0.0,
            step: 0.25,
            counter: 0,
            played: 0,
            walk: 0,
            velocity_now: 1.0,
            serial: 0,
            pending: [Pending::default(); MAX_PENDING],
            pending_len: 0,
            holders: Holders::default(),
        }
    }
}

/// A seeded draw in `0 ..= 1`, from the seed, a stream and a number.
fn draw(seed: u64, stream: u64, serial: u64) -> f64 {
    Random::new(
        seed ^ stream.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ serial.wrapping_mul(0xD1B5_4A32_D192_ED03),
    )
    .unit()
}

impl Arpeggiator {
    /// ⛔ Forget everything. ⚠ Nothing is let up: the caller sends the all-off.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Whether it holds nothing and owes nothing.
    #[must_use]
    pub fn idle(&self) -> bool {
        self.held_len == 0 && self.down_len == 0 && self.pending_len == 0
    }

    /// ⛔ The song moved by `beats` (a locate): whatever is scheduled moves with it — and steps
    /// kept on the song's grid (`on_grid`) land on its next line again.
    pub fn rebase(&mut self, beats: f64, on_grid: bool) {
        self.next_beat += beats;
        if on_grid {
            self.next_beat = grid_ceiling(self.next_beat, self.step);
        }
        for pending in &mut self.pending[..self.pending_len] {
            pending.beat += beats;
        }
    }

    /// ⛔ **Let up everything it sounded**, at `frame`, and stop. Its chord is forgotten.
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
        self.down_len = 0;
        self.running = false;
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
        pattern: &Pattern,
        seed: u64,
    ) {
        let end = u32::try_from(frames).unwrap_or(u32::MAX);
        // ⚠ The step length moved (an automated rate): a grid's steps realign to it.
        if (settings.arp_step - self.step).abs() > 1e-12 {
            self.step = settings.arp_step;
            if self.running && settings.arp_restart.on_grid() {
                let now = unswung(clock.beat_at(0), settings.swing_grid, settings.swing);
                self.next_beat = grid_ceiling(now, self.step);
            }
        }
        let mut next = 0;
        let mut from = 0_u32;
        loop {
            while next < input.len() && input[next].frame <= from {
                self.input(input[next], out, clock, settings);
                next += 1;
            }
            let to = input.get(next).map_or(end, |event| event.frame.min(end));
            self.generate(from, to, out, clock, settings, pattern, seed);
            if next >= input.len() {
                break;
            }
            from = to;
        }
    }

    /// Whether `note` at `velocity` is the arpeggiator's to take.
    fn takes(settings: &Settings, note: u8, velocity: f32) -> bool {
        let (low, high) = settings.arp_keys;
        let (soft, hard) = settings.arp_velocities;
        let midi = (f64::from(velocity) * 127.0).round();
        note >= low && note <= high && midi >= f64::from(soft) && midi <= f64::from(hard)
    }

    /// One played event.
    fn input(
        &mut self,
        event: TimedEvent,
        out: &mut EventBuffer,
        clock: &Clock,
        settings: &Settings,
    ) {
        match event.event {
            NoteEvent::On { note, velocity, .. } if Self::takes(settings, note, velocity) => {
                // ⚠ On the unswung timeline the steps are laid on, so a step at the key swings
                // back onto the key's own frame.
                let beat = unswung(
                    clock.beat_at(event.frame),
                    settings.swing_grid,
                    settings.swing,
                );
                let fresh = self.down_len == 0;
                if fresh {
                    // ⚠ A new chord: what was latched goes.
                    self.held_len = 0;
                }
                if self.down_len < MAX_HELD && !self.down[..self.down_len].contains(&note) {
                    self.down[self.down_len] = note;
                    self.down_len += 1;
                }
                if !self.held[..self.held_len]
                    .iter()
                    .any(|key| key.note == note)
                    && self.held_len < MAX_HELD
                {
                    self.pressed += 1;
                    self.held[self.held_len] = Key {
                        note,
                        velocity,
                        order: self.pressed,
                    };
                    self.held_len += 1;
                }
                self.dirty = true;
                let restart = match settings.arp_restart {
                    Restart::EveryKey => true,
                    Restart::NewChord => fresh,
                    Restart::Never | Restart::EveryBar => false,
                };
                if restart {
                    self.restart(beat, velocity);
                } else if !self.running {
                    self.running = true;
                    self.velocity_now = velocity;
                    self.next_beat = grid_ceiling(beat, self.step);
                    if !settings.arp_restart.on_grid() {
                        self.next_beat = beat;
                    }
                }
            }
            NoteEvent::Off { note, .. } if self.down[..self.down_len].contains(&note) => {
                if let Some(at) = self.down[..self.down_len].iter().position(|n| *n == note) {
                    self.down.copy_within(at + 1..self.down_len, at);
                    self.down_len -= 1;
                }
                if !settings.arp_latch {
                    if let Some(at) = self.held[..self.held_len]
                        .iter()
                        .position(|key| key.note == note)
                    {
                        self.held.copy_within(at + 1..self.held_len, at);
                        self.held_len -= 1;
                    }
                    self.dirty = true;
                }
                if self.held_len == 0 {
                    self.running = false;
                }
            }
            NoteEvent::AllOff => {
                self.pending_len = 0;
                self.holders.clear();
                self.held_len = 0;
                self.down_len = 0;
                self.running = false;
                out.push(event);
            }
            _ => {
                out.push(event);
            }
        }
    }

    /// ⛔ Start the pattern again at `beat`, at once.
    fn restart(&mut self, beat: f64, velocity: f32) {
        self.running = true;
        self.next_beat = beat;
        self.counter = 0;
        self.played = 0;
        self.walk = 0;
        self.velocity_now = velocity;
    }

    /// ⛔ Every step and every Off from frame `from` up to `to`, in time order.
    #[allow(clippy::too_many_arguments)]
    fn generate(
        &mut self,
        from: u32,
        to: u32,
        out: &mut EventBuffer,
        clock: &Clock,
        settings: &Settings,
        pattern: &Pattern,
        seed: u64,
    ) {
        let (grid, swing) = (settings.swing_grid, settings.swing);
        let frame_of = |beat: f64| clock.frame_of(swung(beat, grid, swing));
        // ⚠ A step more than one behind the block (nothing should leave one there) is skipped
        // forward on its own grid rather than played as a burst.
        let step = self.step.max(1e-6);
        let now = unswung(clock.beat_at(from), grid, swing);
        if self.running && self.next_beat + step < now {
            self.next_beat += ((now - self.next_beat) / step).ceil() * step;
        }
        // ⚠ Bounded: a block holds at most a few hundred steps at the shortest division.
        for _ in 0..4 * crate::event::MAX_EVENTS {
            let due = (0..self.pending_len)
                .min_by(|a, b| self.pending[*a].beat.total_cmp(&self.pending[*b].beat));
            let off_frame = due.map_or(i64::MAX, |at| frame_of(self.pending[at].beat));
            let step_frame = if self.running && self.held_len > 0 {
                frame_of(self.next_beat)
            } else {
                i64::MAX
            };
            let frame = off_frame.min(step_frame);
            if frame >= i64::from(to) {
                return;
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let at = frame.max(i64::from(from)) as u32;
            match due {
                // ⚠ An Off before a step at the same frame: a note the same pitch retriggers.
                Some(index) if off_frame <= step_frame => {
                    let note = self.pending[index].note;
                    self.pending[index] = self.pending[self.pending_len - 1];
                    self.pending_len -= 1;
                    if self.holders.let_up(note) {
                        out.push(TimedEvent::at(at, off(note)));
                    }
                }
                _ => self.step(at, out, settings, pattern, seed),
            }
        }
    }

    /// ⛔ Lay the chord out in the mode's order, every pass.
    fn lay_out(&mut self, settings: &Settings) {
        self.dirty = false;
        let len = self.held_len;
        let mut keys = self.held;
        let keys = &mut keys[..len];
        let mode = settings.arp_mode;
        if matches!(mode, Mode::AsPlayed | Mode::ReversePlayed) {
            keys.sort_unstable_by_key(|key| key.order);
            if mode == Mode::ReversePlayed {
                keys.reverse();
            }
        } else {
            keys.sort_unstable_by_key(|key| key.note);
        }
        let mut order = [Key::default(); MAX_ORDER];
        let mut count = 0;
        let mut put = |key: Key| {
            if count < MAX_ORDER {
                order[count] = key;
                count += 1;
            }
        };
        match mode {
            Mode::Down => keys.iter().rev().copied().for_each(&mut put),
            Mode::UpDown | Mode::UpDownEnds => {
                keys.iter().copied().for_each(&mut put);
                let inner = usize::from(mode == Mode::UpDown);
                if len > 1 {
                    keys[inner..len - inner]
                        .iter()
                        .rev()
                        .copied()
                        .for_each(&mut put);
                }
            }
            Mode::DownUp | Mode::DownUpEnds => {
                keys.iter().rev().copied().for_each(&mut put);
                let inner = usize::from(mode == Mode::DownUp);
                if len > 1 {
                    keys[inner..len - inner].iter().copied().for_each(&mut put);
                }
            }
            Mode::Converge => {
                let (mut low, mut high) = (0, len);
                while low < high {
                    put(keys[low]);
                    low += 1;
                    if low < high {
                        high -= 1;
                        put(keys[high]);
                    }
                }
            }
            Mode::Diverge => {
                if len > 0 {
                    let middle = (len - 1) / 2;
                    put(keys[middle]);
                    for distance in 1..len {
                        if middle + distance < len {
                            put(keys[middle + distance]);
                        }
                        if distance <= middle {
                            put(keys[middle - distance]);
                        }
                    }
                }
            }
            Mode::PedalLow | Mode::PedalHigh => {
                if mode == Mode::PedalHigh {
                    keys.reverse();
                }
                if len == 1 {
                    put(keys[0]);
                }
                for key in keys.iter().skip(1) {
                    put(keys[0]);
                    put(*key);
                }
            }
            _ => keys.iter().copied().for_each(&mut put),
        }
        self.passes_len = settings
            .arp_octave_order
            .passes(settings.arp_octaves, &mut self.passes);
        self.sequence_len = 0;
        for pass in &self.passes[..self.passes_len] {
            for key in &order[..count] {
                if self.sequence_len < MAX_SEQUENCE {
                    let shifted = usize::from(key.note) + pass * usize::from(settings.arp_interval);
                    self.sequence[self.sequence_len] =
                        (u8::try_from(shifted.min(255)).unwrap_or(255), key.velocity);
                    self.sequence_len += 1;
                }
            }
        }
    }

    /// ⛔ **One step**, at `frame`.
    fn step(
        &mut self,
        frame: u32,
        out: &mut EventBuffer,
        settings: &Settings,
        pattern: &Pattern,
        seed: u64,
    ) {
        if self.dirty {
            self.lay_out(settings);
        }
        let onset = self.next_beat;
        let step = self.step.max(1e-6);
        self.next_beat += step;
        self.serial += 1;
        let lane_at = match settings.arp_restart {
            Restart::Never => {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let k = (onset / step).round().max(0.0) as u64;
                k
            }
            Restart::EveryBar => {
                let into = onset - (onset / BAR).floor() * BAR;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let k = (into / step).round().max(0.0) as u64;
                if k == 0 {
                    self.played = 0;
                    self.walk = 0;
                }
                k
            }
            Restart::NewChord | Restart::EveryKey => {
                let k = self.counter;
                self.counter += 1;
                k
            }
        };
        let trigger = pattern.lane(Lane::Trigger);
        let value = trigger.at(lane_at);
        if value != NOTE || self.sequence_len == 0 {
            return;
        }
        // The order moves on a played step, chance or not, so a skipped note keeps the line.
        let repeats = u64::from(settings.arp_repeats.max(1));
        let place = self.played / repeats + u64::from(settings.arp_offset);
        self.played += 1;
        let chance = f64::from(settings.arp_chance)
            * f64::from(pattern.lane(Lane::Chance).at(lane_at))
            / 100.0;
        if chance < 100.0 && draw(seed, 1, self.serial) * 100.0 >= chance {
            return;
        }
        // Tied steps after this one.
        let mut ties = 0_u64;
        while ties < trigger.len() as u64 && trigger.at(lane_at + 1 + ties) == TIE {
            ties += 1;
        }
        let length_share = f64::from(pattern.lane(Lane::Length).at(lane_at)) / 100.0;
        let off_beat = onset + (ties as f64 + settings.arp_gate * length_share) * step;
        let shift = 12 * i16::from(pattern.lane(Lane::Octave).at(lane_at))
            + pattern.lane(Lane::Transpose).at(lane_at)
            + i16::from(settings.arp_transpose);
        let lane_velocity = f32::from(pattern.lane(Lane::Velocity).at(lane_at)) / 127.0;
        let len = self.sequence_len;
        // ⚠ The chord sounds every note of one pass; the others one note.
        let mut notes = [(0_u8, 0.0_f32); MAX_HELD];
        let mut count = 0;
        match settings.arp_mode {
            Mode::Chord => {
                let per_pass = len / self.passes_len.max(1);
                #[allow(clippy::cast_possible_truncation)]
                let pass = (place % self.passes_len.max(1) as u64) as usize;
                for at in 0..per_pass.min(MAX_HELD) {
                    notes[count] = self.sequence[pass * per_pass + at];
                    count += 1;
                }
            }
            Mode::Random => {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let at = ((draw(seed, 2, self.serial) * len as f64) as usize).min(len - 1);
                notes[0] = self.sequence[at];
                count = 1;
            }
            Mode::RandomWalk => {
                if self.played > 1 {
                    let up = draw(seed, 3, self.serial) >= 0.5;
                    self.walk = if up {
                        (self.walk + 1) % len
                    } else {
                        (self.walk + len - 1) % len
                    };
                }
                notes[0] = self.sequence[self.walk.min(len - 1)];
                count = 1;
            }
            Mode::Steps => {
                let key = pattern.lane(Lane::Key).at(lane_at);
                let per_pass = len / self.passes_len.max(1);
                #[allow(clippy::cast_possible_truncation)]
                let at = if key > 0 {
                    usize::try_from(key - 1).unwrap_or(0) % per_pass.max(1)
                } else {
                    (place % len as u64) as usize
                };
                notes[0] = self.sequence[at.min(len - 1)];
                count = 1;
            }
            _ => {
                #[allow(clippy::cast_possible_truncation)]
                let at = (place % len as u64) as usize;
                notes[0] = self.sequence[at];
                count = 1;
            }
        }
        let velocity_for = |key_velocity: f32, now: f32| -> f32 {
            let level = settings.arp_velocity;
            match settings.arp_velocity_mode {
                VelocityMode::AsPlayed => key_velocity,
                VelocityMode::Fixed => level,
                VelocityMode::Steps => lane_velocity,
                VelocityMode::PlayedAndSteps => key_velocity * lane_velocity,
                VelocityMode::TowardTarget => now,
            }
        };
        let now = self.velocity_now;
        self.velocity_now += (settings.arp_velocity - now) * settings.arp_velocity_glide;
        for (note, key_velocity) in &notes[..count] {
            let pitch = i16::from(*note) + shift;
            let Ok(pitch) = u8::try_from(pitch) else {
                continue;
            };
            if pitch > 127 {
                continue;
            }
            let pitch = if settings.snap_pattern {
                snap(pitch, settings.root, settings.scale)
            } else {
                pitch
            };
            let velocity = velocity_for(*key_velocity, now).clamp(0.0, 1.0);
            if velocity <= 0.0 || self.pending_len >= MAX_PENDING {
                continue;
            }
            if out.push(TimedEvent::at(
                frame,
                NoteEvent::On {
                    note: pitch,
                    velocity,
                    pan: 0.0,
                    fine: 0.0,
                },
            )) {
                self.holders.hold(pitch);
                self.pending[self.pending_len] = Pending {
                    beat: off_beat,
                    note: pitch,
                };
                self.pending_len += 1;
            }
        }
    }
}

/// An Off at no particular speed.
const fn off(note: u8) -> NoteEvent {
    NoteEvent::Off {
        note,
        release_scale: 1.0,
    }
}

/// ⛔ The first line of a `step`-beat grid at or after `beat`.
fn grid_ceiling(beat: f64, step: f64) -> f64 {
    let step = step.max(1e-6);
    (beat / step - 1e-9).ceil() * step
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_passes_go_in_their_order() {
        let mut out = [0; MAX_PASSES];
        let mut passes = |order: OctaveOrder, octaves: usize| {
            let len = order.passes(octaves, &mut out);
            out[..len].to_vec()
        };
        assert_eq!(passes(OctaveOrder::Up, 3), [0, 1, 2]);
        assert_eq!(passes(OctaveOrder::Down, 3), [2, 1, 0]);
        assert_eq!(passes(OctaveOrder::UpDown, 4), [0, 1, 2, 3, 2, 1]);
        assert_eq!(passes(OctaveOrder::DownUp, 4), [3, 2, 1, 0, 1, 2]);
        assert_eq!(passes(OctaveOrder::UpDown, 1), [0]);
        assert_eq!(passes(OctaveOrder::UpDown, 2), [0, 1]);
    }

    #[test]
    fn the_grid_ceiling_keeps_a_line_it_is_on() {
        assert_eq!(grid_ceiling(1.0, 0.25), 1.0);
        assert_eq!(grid_ceiling(1.01, 0.25), 1.25);
        assert_eq!(grid_ceiling(0.0, 0.25), 0.0);
    }
}
