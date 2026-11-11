//! MIDI input: ports, per-track filtering, and getting events to the callback.
//!
//! ⛔ **The transform is pure and the port is not.** Channel filtering,
//! transposition, octave stacking and pitch-bend scaling are arithmetic on
//! bytes — testable exhaustively, with no hardware — and they are where the
//! interesting mistakes live. Opening a port is a handful of lines that need a
//! keyboard plugged in to exercise at all, so they are kept apart.
//!
//! ⚠ **Latency under one buffer** is the roadmap's requirement, and it is a
//! property of *where the timestamping happens*, not of how fast the code is.
//! `midir` delivers an event the moment the driver has it, on its own thread;
//! this pushes it into a ring with the frame it should sound on, and the audio
//! callback drains the ring for the block it is about to render. Nothing waits
//! for the next block boundary, so the worst case is the block already in
//! flight.
//!
//! ⛔ **Every message from a port is untrusted** (HANDOFF trap 3). A MIDI cable
//! carries whatever the device sends, including running status, truncated
//! messages and values a specification says cannot happen. Nothing here indexes
//! without checking and nothing panics: a malformed message is dropped and
//! counted.

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

/// The most events one block may carry.
///
/// ⚠ A block is a few milliseconds. Sixty-four events in one is a controller
/// sweeping every knob it has; more than that is a stuck device or a feedback
/// loop, and the honest answer is to drop and count rather than to grow a queue
/// on the audio thread.
pub const MAX_BLOCK_EVENTS: usize = 64;

/// The highest MIDI note.
pub const MAX_NOTE: i32 = 127;

/// What a MIDI message means, once it has been decoded.
///
/// ⚠ Deliberately small: what an instrument needs to be played. System-exclusive
/// and clock arrive with the devices that use them, in Phase 6 and Build N1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Message {
    /// A key went down.
    NoteOn {
        /// 0–127.
        note: u8,
        /// 1–127. ⚠ A note-on of velocity 0 is a note-*off*; see [`decode`].
        velocity: u8,
        /// ⛔ **Its own pan, in percent** — −100 hard left to 100 hard right,
        /// zero the middle: TASK-398C, a note's `pan` (the Pattern Rack's
        /// graph). ⚠ The arrangement's alone: MIDI 1.0 has nowhere on a
        /// note-on to put one, so [`decode`] strikes every key centred.
        pan: i8,
        /// ⛔ **Its own fine pitch, in cents** — −100 to 100, zero in tune:
        /// TASK-398C, a note's `fine`. ⚠ Zero from every cable, like `pan`.
        fine: i8,
    },
    /// A key came up.
    NoteOff {
        /// 0–127.
        note: u8,
        /// How fast it was released. ⚠ Most keyboards send 0 and mean nothing.
        velocity: u8,
    },
    /// A continuous controller moved.
    Control {
        /// Which controller.
        controller: u8,
        /// 0–127.
        value: u8,
    },
    /// The bend wheel moved, in semitones. ⚠ Already scaled by the track's
    /// bend range — see [`Filter::bend_range`].
    PitchBend {
        /// Semitones, positive is up.
        semitones: f32,
        /// ⛔ **The range it was scaled by, in whole semitones** — TASK-381.
        /// ⚠ Carried for a hosted plugin alone, which bends by its OWN range
        /// and so has to be told where the wheel IS (`semitones / range`), as
        /// MIDI's pitch-bend tells every plugin. A stock instrument reads
        /// `semitones` and never this.
        range: u8,
    },
    /// ⛔ **Channel pressure** — aftertouch over the whole keyboard, 0–127
    /// (TASK-381). ⚠ Not polyphonic aftertouch, which is one key's and is
    /// still refused at [`decode`].
    ChannelPressure {
        /// 0–127.
        value: u8,
    },
    /// ⛔⛔ **ONE NOTE'S OWN TIMBRE**, 0–127 — TASK-437T: the piano roll's Mod X, for an
    /// instrument that takes it per note (`wavelyne_dsp::registry::note_axes`), just after the
    /// note's strike. ⚠ The arrangement's alone: MIDI 1.0 has no per-note timbre (MPE spends a
    /// channel a note on it), so [`decode`] makes none.
    NoteTimbre {
        /// Which sounding note, 0–127.
        note: u8,
        /// 0–127, 0 at rest.
        value: u8,
    },
    /// ⛔⛔ **ONE NOTE'S OWN PRESSURE**, 0–127 — TASK-437T: the roll's Mod Y, the same way. ⚠ The
    /// arrangement's alone too: a keyboard's polyphonic aftertouch is still refused at
    /// [`decode`].
    NotePressure {
        /// Which sounding note, 0–127.
        note: u8,
        /// 0–127.
        value: u8,
    },
    /// ⛔ **Everything sounding stops, now.**
    ///
    /// ⛔ **A real MIDI message and a real panic button.** Controllers 120
    /// (*all sound off*) and 123 (*all notes off*) both mean this, and every
    /// keyboard has one behind a button somebody presses when a note hangs. A
    /// synth that treated it as an ordinary controller would leave the note
    /// hanging, which is exactly what the button is for.
    ///
    /// ⚠ It is also what [`crate::notes`] sends on a seek: a note that was on
    /// when the playhead moved has no *off* coming.
    AllNotesOff,
}

impl Message {
    /// ⛔ **A key, as a cable strikes it**: centred and in tune.
    #[must_use]
    pub const fn note_on(note: u8, velocity: u8) -> Self {
        Self::NoteOn {
            note,
            velocity,
            pan: 0,
            fine: 0,
        }
    }
}

/// One event, and where in the block it belongs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    /// Which frame of the block it sounds on. ⛔ Sample-accurate, like the
    /// metronome and the loop point.
    pub frame: u32,
    /// What it is.
    pub message: Message,
}

/// Why a raw message was not turned into an [`Event`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejected {
    /// Fewer bytes than the status byte requires.
    Truncated,
    /// A status Wavelyne does not act on — clock, sysex, aftertouch for now.
    NotHandled,
    /// The message was on a channel this track does not listen to.
    WrongChannel,
}

/// Decodes one raw MIDI message for one track.
///
/// ⛔ **Every length is checked before it is indexed.** A MIDI port hands over
/// whatever the cable carried; a two-byte note-on is a real thing that real
/// hardware sends when it is unplugged mid-message, and indexing `data[2]` on
/// one is a panic in the middle of a session.
///
/// # Errors
/// See [`Rejected`]. ⚠ Every one of them is ordinary traffic rather than a
/// fault — a controller sending clock is not doing anything wrong.
pub fn decode(data: &[u8], filter: &Filter) -> Result<Message, Rejected> {
    let Some(&status) = data.first() else {
        return Err(Rejected::Truncated);
    };
    // ⚠ Anything below 0x80 is a data byte where a status was expected — running
    // status, which this does not implement because `midir` resolves it.
    if status < 0x80 {
        return Err(Rejected::NotHandled);
    }

    let channel = status & 0x0F;
    if !filter.listens_to(channel) {
        return Err(Rejected::WrongChannel);
    }

    match status & 0xF0 {
        0x80 => {
            let (Some(&note), Some(&velocity)) = (data.get(1), data.get(2)) else {
                return Err(Rejected::Truncated);
            };
            Ok(Message::NoteOff {
                note: note & 0x7F,
                velocity: velocity & 0x7F,
            })
        }
        0x90 => {
            let (Some(&note), Some(&velocity)) = (data.get(1), data.get(2)) else {
                return Err(Rejected::Truncated);
            };
            let velocity = velocity & 0x7F;
            // ⛔ **A note-on with velocity 0 is a note-off**, and it is not an
            // edge case: it is how the majority of keyboards ever made release a
            // key, because it lets them use running status. Treating it as a
            // note-on at silence leaves every note hanging for ever.
            if velocity == 0 {
                Ok(Message::NoteOff {
                    note: note & 0x7F,
                    velocity: 0,
                })
            } else {
                Ok(Message::note_on(note & 0x7F, velocity))
            }
        }
        0xB0 => {
            let (Some(&controller), Some(&value)) = (data.get(1), data.get(2)) else {
                return Err(Rejected::Truncated);
            };
            let controller = controller & 0x7F;
            // ⛔ **120 and 123 are not ordinary controllers.** *All sound off*
            // and *all notes off* are what a keyboard's panic button sends, and
            // a synth that filed them beside the mod wheel would leave the
            // hanging note the button was pressed to stop.
            if controller == 120 || controller == 123 {
                return Ok(Message::AllNotesOff);
            }
            Ok(Message::Control {
                controller,
                value: value & 0x7F,
            })
        }
        0xD0 => {
            let Some(&value) = data.get(1) else {
                return Err(Rejected::Truncated);
            };
            Ok(Message::ChannelPressure {
                value: value & 0x7F,
            })
        }
        0xE0 => {
            let (Some(&low), Some(&high)) = (data.get(1), data.get(2)) else {
                return Err(Rejected::Truncated);
            };
            // ⚠ Fourteen bits, little end first, centred at 8192.
            let raw = u16::from(high & 0x7F) << 7 | u16::from(low & 0x7F);
            // ⛔ **Scaled by the track's range here, once.** A synth that
            // scaled it again would bend twice as far, and a UI that showed
            // the raw value would disagree with what is heard (§5).
            Ok(bend(raw, filter.bend_range))
        }
        _ => Err(Rejected::NotHandled),
    }
}

/// ⛔ **Where the pitch wheel rests** — the middle of its fourteen bits.
const BEND_CENTRE: u16 = 8_192;

/// ⛔⛔ **A WHEEL'S FOURTEEN BITS AT A RANGE, AS A BEND** — the one place the
/// word becomes semitones, for [`decode`] and for both queues' unpacking, so
/// a bend that crossed a queue is bit-for-bit the one that was decoded.
fn bend(raw: u16, range: u8) -> Message {
    #[allow(clippy::cast_precision_loss)]
    let normalised = (f32::from(raw) - f32::from(BEND_CENTRE)) / f32::from(BEND_CENTRE);
    Message::PitchBend {
        // ⚠ A range of zero bends nothing — and is `+0.0`, never the `-0.0`
        // a wheel below centre times zero would be.
        semitones: if range == 0 {
            0.0
        } else {
            normalised * f32::from(range)
        },
        range,
    }
}

/// ⛔⛔ **A BEND AS TWENTY-TWO BITS** — the wheel's own fourteen and its range's
/// eight, which is what both queues carry (TASK-381).
///
/// ▶ **Not the semitones as an `f32`**: the live queue's word is 32 bits with
/// a tag in it, and the range has to cross as well. ⚠ The wheel's word is
/// recovered from the semitones by rounding, so a bend [`decode`] made comes
/// back exactly; one made by hand is put on the wheel's own 16,384 steps. A
/// range of zero is a wheel that bends nothing, and crosses as the centre.
#[must_use]
pub(crate) fn bend_bits(semitones: f32, range: u8) -> u32 {
    let raw = if range == 0 || !semitones.is_finite() {
        f32::from(BEND_CENTRE)
    } else {
        (semitones / f32::from(range)).mul_add(f32::from(BEND_CENTRE), f32::from(BEND_CENTRE))
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let raw = raw.round().clamp(0.0, 16_383.0) as u32;
    raw | u32::from(range) << 14
}

/// The inverse of [`bend_bits`].
#[must_use]
pub(crate) fn bend_from_bits(bits: u32) -> Message {
    let raw = u16::try_from(bits & 0x3FFF).unwrap_or(BEND_CENTRE);
    let range = u8::try_from((bits >> 14) & 0xFF).unwrap_or(0);
    bend(raw, range)
}

/// What a track does with the MIDI it receives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    /// Which channels to listen to, as a bit per channel. ⚠ `0xFFFF` is omni.
    pub channels: u16,
    /// Semitones to shift every note by.
    pub transpose: i8,
    /// ⛔ **Octaves to stack, not to shift.** `1` plays the note *and* the note
    /// an octave up — which is what a producer means by "octave" on a bass
    /// patch. Shifting is [`Filter::transpose`], and conflating the two is why
    /// this field is named `octave_stack`.
    pub octave_stack: i8,
    /// How far the bend wheel bends, in semitones. ⚠ Two is the default every
    /// synth ships with. ⚠ Whole semitones, as MIDI's own bend-range message
    /// sets it and every keyboard's menu offers it — and so a bend crosses a
    /// queue in a few bits (`bend_bits`).
    pub bend_range: u8,
}

impl Default for Filter {
    fn default() -> Self {
        Self {
            channels: 0xFFFF,
            transpose: 0,
            octave_stack: 0,
            bend_range: 2,
        }
    }
}

impl Filter {
    /// Does this track listen to that channel?
    #[must_use]
    pub fn listens_to(&self, channel: u8) -> bool {
        if channel > 15 {
            return false;
        }
        self.channels & (1 << channel) != 0
    }

    /// Listens to one channel only.
    #[must_use]
    pub fn on_channel(channel: u8) -> Self {
        Self {
            channels: if channel > 15 { 0 } else { 1 << channel },
            ..Self::default()
        }
    }

    /// The notes one incoming note becomes, after transpose and octave stacking.
    ///
    /// ⛔ **Out-of-range notes are dropped, not clamped.** Transposing a
    /// two-octave-up stack off the top of the keyboard and clamping would pile
    /// every one of those notes onto note 127 — so a chord played high becomes a
    /// single note hammered several times, which sounds like a stuck key.
    ///
    /// Returns how many notes were written into `out`.
    pub fn notes_for(&self, note: u8, out: &mut [u8; 4]) -> usize {
        let base = i32::from(note) + i32::from(self.transpose);
        let mut count = 0;

        // ⚠ `0..=stack`, so `octave_stack: 0` is the note by itself. A loop that
        // started at 1 would make "no stacking" mean "no note".
        let stack = i32::from(self.octave_stack);
        let (from, to) = if stack >= 0 { (0, stack) } else { (stack, 0) };
        for octave in from..=to {
            let candidate = base + octave * 12;
            if (0..=MAX_NOTE).contains(&candidate) && count < out.len() {
                out[count] = u8::try_from(candidate).unwrap_or(0);
                count += 1;
            }
        }
        count
    }
}

/// The largest event queue Wavelyne will allocate.
///
/// ⛔ Same bound and same reason as `record::MAX_RING_SAMPLES`:
/// `next_power_of_two()` wraps to zero on overflow in release, leaving `mask` at
/// `usize::MAX` over an empty array.
pub const MAX_QUEUED_EVENTS: usize = 1 << 16;

/// A lock-free queue of events, from the MIDI thread to the audio thread.
///
/// ⛔ Same shape and same reasoning as `record::SampleRing`: single producer,
/// single consumer, atomics rather than `unsafe`, and an overflow that is
/// **counted** rather than blocked on or hidden.
#[derive(Debug)]
pub struct EventQueue {
    /// ⚠ Each event packed into one `u64`, so a push is a single atomic store
    /// and cannot tear. See [`pack`].
    slots: Box<[AtomicU64]>,
    mask: usize,
    write: AtomicUsize,
    read: AtomicUsize,
    dropped: AtomicU32,
}

/// Packs an event into one word.
///
/// ⛔ **One word, so a store is atomic.** A struct written field by field can be
/// read half-updated by the audio thread — a note-on with the previous event's
/// velocity, which is a note at the wrong volume that nobody can reproduce.
///
/// Layout: `[frame:24][kind:8][payload:32]`, the payload `a << 8 | b` for a
/// note or a controller, and a pitch bend's [`bend_bits`] — its wheel and its
/// range — instead. ⛔ A note-on's own pan and fine pitch (TASK-398C) ride
/// above its note, a byte each, two's complement so the sign crosses.
///
/// ⚠ **`pub(crate)` because the SCHEDULER packs the same messages.**
/// [`crate::notes`] carries a clip's notes to the callback and they are the same
/// events a keyboard produces — one encoding, so an instrument in Phase 7 has
/// one input rather than two that can disagree.
#[must_use]
pub(crate) fn pack(event: Event) -> u64 {
    let (kind, payload) = match event.message {
        Message::NoteOff { note, velocity } => (0_u64, u64::from(note) << 8 | u64::from(velocity)),
        Message::NoteOn {
            note,
            velocity,
            pan,
            fine,
        } => (
            1,
            u64::from(fine.cast_unsigned()) << 24
                | u64::from(pan.cast_unsigned()) << 16
                | u64::from(note) << 8
                | u64::from(velocity),
        ),
        Message::Control { controller, value } => {
            (2, u64::from(controller) << 8 | u64::from(value))
        }
        Message::PitchBend { semitones, range } => (3, u64::from(bend_bits(semitones, range))),
        Message::AllNotesOff => (4, 0),
        Message::ChannelPressure { value } => (5, u64::from(value)),
        Message::NoteTimbre { note, value } => (6, u64::from(note) << 8 | u64::from(value)),
        Message::NotePressure { note, value } => (7, u64::from(note) << 8 | u64::from(value)),
    };
    u64::from(event.frame) << 40 | kind << 32 | payload
}

/// The inverse of [`pack`].
#[must_use]
pub(crate) fn unpack(word: u64) -> Event {
    let frame = u32::try_from(word >> 40).unwrap_or(0);
    let kind = (word >> 32) & 0xFF;
    let payload = word & 0xFFFF_FFFF;
    let a = u8::try_from((payload >> 8) & 0x7F).unwrap_or(0);
    let b = u8::try_from(payload & 0x7F).unwrap_or(0);
    let message = match kind {
        1 => Message::NoteOn {
            note: a,
            velocity: b,
            pan: u8::try_from((payload >> 16) & 0xFF)
                .unwrap_or(0)
                .cast_signed(),
            fine: u8::try_from((payload >> 24) & 0xFF)
                .unwrap_or(0)
                .cast_signed(),
        },
        2 => Message::Control {
            controller: a,
            value: b,
        },
        3 => bend_from_bits(u32::try_from(payload).unwrap_or(0)),
        4 => Message::AllNotesOff,
        5 => Message::ChannelPressure { value: b },
        6 => Message::NoteTimbre { note: a, value: b },
        7 => Message::NotePressure { note: a, value: b },
        _ => Message::NoteOff {
            note: a,
            velocity: b,
        },
    };
    Event { frame, message }
}

impl EventQueue {
    /// A queue holding at least `capacity` events.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.clamp(2, MAX_QUEUED_EVENTS).next_power_of_two();
        let mut slots = Vec::with_capacity(capacity);
        slots.resize_with(capacity, AtomicU64::default);
        Self {
            slots: slots.into_boxed_slice(),
            mask: capacity - 1,
            write: AtomicUsize::new(0),
            read: AtomicUsize::new(0),
            dropped: AtomicU32::new(0),
        }
    }

    /// How many events are waiting.
    #[must_use]
    pub fn len(&self) -> usize {
        self.write
            .load(Ordering::Acquire)
            .wrapping_sub(self.read.load(Ordering::Acquire))
    }

    /// Is it empty?
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// ⛔ Events that had nowhere to go — a stuck device, or a feedback loop.
    #[must_use]
    pub fn dropped(&self) -> u32 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// Pushes one event. ⚠ The MIDI thread. Never blocks.
    ///
    /// Returns `false` when the queue was full, and counts it.
    pub fn push(&self, event: Event) -> bool {
        let write = self.write.load(Ordering::Relaxed);
        let read = self.read.load(Ordering::Acquire);
        if write.wrapping_sub(read) >= self.slots.len() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        self.slots[write & self.mask].store(pack(event), Ordering::Relaxed);
        self.write.store(write.wrapping_add(1), Ordering::Release);
        true
    }

    /// Drains into `out`. ⛔ **The audio thread. Allocates nothing.**
    ///
    /// Returns how many events were taken.
    pub fn drain(&self, out: &mut [Event]) -> usize {
        let read = self.read.load(Ordering::Relaxed);
        let write = self.write.load(Ordering::Acquire);
        let taken = out.len().min(write.wrapping_sub(read));
        for (offset, slot) in out.iter_mut().take(taken).enumerate() {
            *slot =
                unpack(self.slots[read.wrapping_add(offset) & self.mask].load(Ordering::Relaxed));
        }
        self.read.store(read.wrapping_add(taken), Ordering::Release);
        taken
    }
}

/// A MIDI input port, as the UI lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortInfo {
    /// Stable enough to store in a preference. ⚠ `midir` has no persistent
    /// identifier, so this is the name — and two identical keyboards on one
    /// machine are genuinely indistinguishable through it. Said out loud rather
    /// than pretended otherwise.
    pub id: String,
    /// What to show a human.
    pub name: String,
}

/// Every MIDI input this machine offers.
///
/// ⛔ **Cannot fail, for the same reason `device::enumerate` cannot**: a
/// missing or broken MIDI stack is not a reason to put the settings panel behind
/// an error. An empty list is a machine with no keyboard, which is most of them.
#[must_use]
pub fn ports() -> Vec<PortInfo> {
    Lister::default().ports()
}

/// The ports one `midir` client can see.
fn ports_of(input: &midir::MidiInput) -> Vec<PortInfo> {
    named_ports(input)
        .into_iter()
        .map(|(_, name)| PortInfo {
            id: name.clone(),
            name,
        })
        .collect()
}

/// ⛔ **Every port one client sees, each under a name no other port has** —
/// see [`distinct_names`]. ⚠ Listing and opening both go through this, so the
/// name Settings ▸ MIDI shows is the name [`Connector::connect`] finds.
fn named_ports(input: &midir::MidiInput) -> Vec<(midir::MidiInputPort, String)> {
    let listed: Vec<(midir::MidiInputPort, String)> = input
        .ports()
        .into_iter()
        .filter_map(|port| {
            let name = input.port_name(&port).ok()?;
            Some((port, name))
        })
        .collect();
    let names = distinct_names(listed.iter().map(|(_, name)| name.as_str()));
    listed
        .into_iter()
        .map(|(port, _)| port)
        .zip(names)
        .collect()
}

/// ⛔⛔ **TWO PORTS WITH ONE NAME ARE TOLD APART BY A NUMBER.**
///
/// ▶ Two identical keyboards list under one name, and the name is the only
/// identity `midir` gives — so the second could never be chosen (choosing it
/// opened the first), and Settings ▸ MIDI drew two radios with one React key
/// (H2 item 18). The first keeps its name; the second is `"Name (2)"`, the
/// third `"Name (3)"`, skipping any number a real port is already called.
///
/// ⚠ **In the order the MIDI stack lists them**, which is all there is to go
/// on: two identical keyboards may swap numbers after a replug. Linux names
/// carry their ALSA address and never need a number.
#[must_use]
pub fn distinct_names<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let names: Vec<&str> = names.into_iter().collect();
    let mut out: Vec<String> = Vec::with_capacity(names.len());
    for name in &names {
        let mut candidate = (*name).to_owned();
        let mut number = 1_u32;
        while out.contains(&candidate) || (number > 1 && names.contains(&candidate.as_str())) {
            number = number.saturating_add(1);
            candidate = format!("{name} ({number})");
        }
        out.push(candidate);
    }
    out
}

/// ⛔⛔ **ONE MIDI CLIENT, KEPT, FOR LISTING THE PORTS OVER AND OVER.**
///
/// ▶ Hot-plug means asking "what is plugged in?" about once a second for as
/// long as Wavelyne runs. [`ports`] builds a fresh `midir` client each time,
/// which on macOS is a CoreMIDI client created and disposed every second, and
/// on Linux a new ALSA sequencer client. ⚠ This keeps one, because every backend
/// re-reads its device list on each `ports()` call without a new client.
///
/// ⚠ `midir::MidiInput` is `Send` on every platform (midir asserts it), so this
/// can sit behind a `Mutex` shared between threads.
#[derive(Default)]
pub struct Lister {
    /// Made on first use, and made again if the MIDI stack refused before.
    input: Option<midir::MidiInput>,
}

impl std::fmt::Debug for Lister {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Lister")
            .field("ready", &self.input.is_some())
            .finish()
    }
}

impl Lister {
    /// Every MIDI input this machine offers now. ⛔ Cannot fail — see [`ports`].
    pub fn ports(&mut self) -> Vec<PortInfo> {
        if self.input.is_none() {
            self.input = midir::MidiInput::new("Freally Wavelyne").ok();
        }
        self.input.as_ref().map(ports_of).unwrap_or_default()
    }
}

/// ⛔⛔ **IS THIS LISTED PORT THE ONE THAT WAS CHOSEN?**
///
/// ▶ **By name, because that is all `midir` gives.** See [`PortInfo::id`].
/// ⚠ **And ALSA's name carries addresses that can move.** On Linux a port
/// reads `"Keystation 49:Keystation 49 MIDI 1 20:0"`. The trailing
/// `client:port` pair is handed out when the device is plugged in, so the same
/// keyboard can come back from a re-plug as `24:0`. An exact match would call
/// that keyboard gone for ever. So an exact match wins, and failing that two
/// names that differ only in that trailing pair are the same device.
///
/// ⚠ Windows and macOS names carry no such suffix, so only the exact rule
/// applies there, which is correct.
#[must_use]
pub fn same_port(chosen: &str, listed: &str) -> bool {
    chosen == listed || {
        let (chosen, listed) = (without_address(chosen), without_address(listed));
        chosen.is_some() && chosen == listed
    }
}

/// The name with an ALSA-style trailing ` <client>:<port>` removed, or `None`
/// when it has none.
fn without_address(name: &str) -> Option<&str> {
    let (stem, address) = name.rsplit_once(' ')?;
    let (client, port) = address.split_once(':')?;
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    (digits(client) && digits(port) && !stem.is_empty()).then_some(stem)
}

/// ⛔⛔ **AN OPEN MIDI INPUT, HANDING EVERY MESSAGE TO A CALLBACK.**
///
/// ⚠ **Holding this alive is what keeps the port open**, which is `midir`'s
/// contract. Dropping it closes the port, and once the drop returns the
/// callback has stopped being called on the backends Wavelyne ships.
pub struct Connection {
    /// ⚠ Kept but never read.
    _connection: midir::MidiInputConnection<()>,
}

impl std::fmt::Debug for Connection {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Connection").finish_non_exhaustive()
    }
}

/// ⛔⛔ **OPENS A PORT BY NAME AND HANDS EVERY MESSAGE TO `on_message`.**
///
/// ⛔ **`on_message` runs on `midir`'s thread**, one call per message. It must
/// not block, lock or allocate: it is a real-time thread, and a keyboard held
/// down behind a slow callback is late notes.
///
/// ⛔ **No clock, no sysex and no active sensing reach it.** They are ignored
/// in the driver ([`midir::Ignore::All`]) rather than decoded and thrown away:
/// a controller sending clock 24 times a beat would otherwise wake this
/// thread for nothing, and a sysex dump would be copied just to be dropped.
///
/// # Errors
/// The port is gone, busy, or the MIDI stack refused. ⚠ All ordinary: a
/// keyboard unplugged between listing and opening is a race nobody can win,
/// and on Windows another application holding the port is the common case.
pub fn connect(
    id: &str,
    on_message: impl FnMut(&[u8]) + Send + 'static,
) -> Result<Connection, String> {
    Connector::default().connect(id, on_message)
}

/// ⛔⛔ **OPENS PORTS, AND KEEPS THE CLIENT FROM AN ATTEMPT THAT FAILED.**
///
/// ▶ H2 item 18: [`connect`] made a new `midir` client for every attempt, and
/// the hot-plug watcher retries a port that would not open once a second — so
/// a keyboard held by another application cost a CoreMIDI client, or an ALSA
/// sequencer client, created and destroyed every second for as long as it
/// stayed held. `midir` hands the client back from a failed connect
/// (`ConnectError::into_inner`), so this keeps it for the next try.
///
/// ⚠ A successful connect consumes the client — that is `midir`'s contract —
/// so the next open after one makes a new one. That is once per port opened,
/// not once per second.
#[derive(Default)]
pub struct Connector {
    /// The client a failed attempt gave back.
    spare: Option<midir::MidiInput>,
    /// How many clients this has made, ever.
    made: u32,
}

impl std::fmt::Debug for Connector {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Connector")
            .field("spare", &self.spare.is_some())
            .field("made", &self.made)
            .finish()
    }
}

impl Connector {
    /// How many `midir` clients this has made, ever.
    #[must_use]
    pub fn made(&self) -> u32 {
        self.made
    }

    /// ⛔ **Opens a port by name** — exactly [`connect`], reusing the client a
    /// failed attempt left behind.
    ///
    /// # Errors
    /// See [`connect`].
    pub fn connect(
        &mut self,
        id: &str,
        mut on_message: impl FnMut(&[u8]) + Send + 'static,
    ) -> Result<Connection, String> {
        let mut input = match self.spare.take() {
            Some(input) => input,
            None => {
                let input = midir::MidiInput::new("Freally Wavelyne")
                    .map_err(|error| error.to_string())?;
                self.made = self.made.saturating_add(1);
                input
            }
        };
        input.ignore(midir::Ignore::All);
        let listed = named_ports(&input);
        // ⚠ The exact name first, then the same device at a new ALSA address.
        // See [`same_port`].
        let found = listed
            .iter()
            .find(|(_, name)| name == id)
            .or_else(|| listed.iter().find(|(_, name)| same_port(id, name)))
            .map(|(port, _)| port.clone());
        let Some(port) = found else {
            self.spare = Some(input);
            return Err(format!("no MIDI input named {id}"));
        };
        // ⛔ **`midir`'s timestamp is dropped here, and that is a known
        // limit** (H2 item 17): a live note sounds, and is recorded, at the top
        // of the block that drains it. Using the time needs the graph to place
        // live notes within a block, which it does not — see `live.rs`, "A
        // live note lands at the top of its block".
        match input.connect(
            &port,
            "wavelyne-midi-in",
            move |_timestamp, data, ()| on_message(data),
            (),
        ) {
            Ok(connection) => Ok(Connection {
                _connection: connection,
            }),
            Err(error) => {
                let reason = error.to_string();
                self.spare = Some(error.into_inner());
                Err(reason)
            }
        }
    }
}

/// An open MIDI input, feeding an [`EventQueue`].
///
/// ⚠ Holding this alive is what keeps the port open — `midir`’s contract,
/// and worth saying because dropping it silently stops the keyboard working.
pub struct OpenPort {
    /// ⚠ Kept but never read.
    _connection: Connection,
    queue: Arc<EventQueue>,
}

impl std::fmt::Debug for OpenPort {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // ⚠ `MidiInputConnection` is not `Debug`; written out so anything
        // holding an `OpenPort` can still derive it.
        formatter
            .debug_struct("OpenPort")
            .field("queued", &self.queue.len())
            .field("dropped", &self.queue.dropped())
            .finish_non_exhaustive()
    }
}

impl OpenPort {
    /// The queue the audio callback drains.
    #[must_use]
    pub fn queue(&self) -> &Arc<EventQueue> {
        &self.queue
    }

    /// Opens a port by name and starts feeding `queue`.
    ///
    /// ⛔ **The filter is applied on the MIDI thread, not in the callback.**
    /// A keyboard sending on a channel this track ignores should cost the audio
    /// thread nothing at all — not even the branch that discards it.
    ///
    /// # Errors
    /// The port is gone, or the MIDI stack refused. ⚠ Both are ordinary: a
    /// keyboard unplugged between listing and opening is a race nobody can win.
    pub fn open(id: &str, filter: Filter, queue: Arc<EventQueue>) -> Result<Self, String> {
        let for_callback = Arc::clone(&queue);
        // ⚠ Through [`connect`], so there is one way a port is opened.
        let connection = connect(id, move |data| {
            // ⛔ **This is `midir`’s thread, and it is a real-time one.**
            // Decode, filter, push. No allocation, no logging, no lock.
            //
            // ⚠ `frame: 0` — the event sounds at the top of the next
            // block. Placing it *within* the block needs the device
            // clock, which arrives with TASK-035’s stream reporting; the
            // error is bounded by one buffer, which is the roadmap’s
            // requirement, and this is where it would be improved.
            if let Ok(message) = decode(data, &filter) {
                for_callback.push(Event { frame: 0, message });
            }
        })?;

        Ok(Self {
            _connection: connection,
            queue,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_on_decodes() {
        let filter = Filter::default();
        assert_eq!(
            decode(&[0x90, 60, 100], &filter),
            Ok(Message::note_on(60, 100))
        );
    }

    #[test]
    fn a_note_on_at_velocity_zero_is_a_note_off() {
        // ⛔ Not an edge case: it is how the majority of keyboards ever made
        // release a key, because it lets them use running status. Treating it
        // as a note-on at silence leaves every note hanging for ever.
        let filter = Filter::default();
        assert_eq!(
            decode(&[0x90, 60, 0], &filter),
            Ok(Message::NoteOff {
                note: 60,
                velocity: 0
            })
        );
    }

    #[test]
    fn a_truncated_message_is_rejected_rather_than_panicking() {
        // ⛔ Real hardware sends these when it is unplugged mid-message.
        // Indexing `data[2]` on one is a panic in the middle of a session.
        let filter = Filter::default();
        assert_eq!(decode(&[0x90, 60], &filter), Err(Rejected::Truncated));
        assert_eq!(decode(&[0x90], &filter), Err(Rejected::Truncated));
        assert_eq!(decode(&[], &filter), Err(Rejected::Truncated));
    }

    #[test]
    fn a_message_on_another_channel_is_ignored() {
        let filter = Filter::on_channel(0);
        assert_eq!(
            decode(&[0x91, 60, 100], &filter),
            Err(Rejected::WrongChannel)
        );
        assert!(decode(&[0x90, 60, 100], &filter).is_ok());
    }

    #[test]
    fn omni_listens_to_every_channel() {
        let filter = Filter::default();
        for channel in 0..16_u8 {
            assert!(filter.listens_to(channel), "channel {channel}");
        }
    }

    #[test]
    fn pitch_bend_is_centred_and_scaled_by_the_tracks_range() {
        let filter = Filter {
            bend_range: 12,
            ..Filter::default()
        };
        // Centre.
        assert_eq!(
            decode(&[0xE0, 0x00, 0x40], &filter),
            Ok(Message::PitchBend {
                semitones: 0.0,
                range: 12
            })
        );
        // Full up is +12 semitones at this range.
        let Ok(Message::PitchBend { semitones, range }) = decode(&[0xE0, 0x7F, 0x7F], &filter)
        else {
            panic!("not a bend");
        };
        assert!((semitones - 12.0).abs() < 0.01, "{semitones}");
        assert_eq!(range, 12, "the range did not travel with the bend");
        // Full down is −12.
        let Ok(Message::PitchBend { semitones, .. }) = decode(&[0xE0, 0x00, 0x00], &filter) else {
            panic!("not a bend");
        };
        assert!((semitones + 12.0).abs() < 0.01, "{semitones}");
    }

    #[test]
    fn the_default_bend_range_is_two_semitones() {
        // ⚠ What every synth ships with. A default of 12 would make every
        // keyboard sound broken until somebody found the setting.
        assert_eq!(Filter::default().bend_range, 2);
    }

    /// ⛔⛔ **EVERY BEND A WHEEL CAN SEND CROSSES A QUEUE EXACTLY** — TASK-381.
    /// The queues carry the wheel's word and the range rather than the `f32`,
    /// so this walks all 16,384 positions at three ranges and wants each back
    /// bit for bit.
    #[test]
    fn every_bend_a_wheel_can_send_crosses_the_queues_exactly() {
        for range in [0_u8, 2, 12, 48] {
            let filter = Filter {
                bend_range: range,
                ..Filter::default()
            };
            for raw in 0..16_384_u16 {
                let data = [0xE0, (raw & 0x7F) as u8, (raw >> 7) as u8];
                let Ok(Message::PitchBend { semitones, range }) = decode(&data, &filter) else {
                    panic!("not a bend");
                };
                let back = bend_from_bits(bend_bits(semitones, range));
                let Message::PitchBend {
                    semitones: crossed,
                    range: kept,
                } = back
                else {
                    panic!("not a bend");
                };
                assert_eq!(
                    (crossed.to_bits(), kept),
                    (semitones.to_bits(), range),
                    "the wheel at {raw} and ±{range} came back as {crossed}"
                );
            }
        }
    }

    /// ⛔ **Channel pressure is decoded — TASK-381 — and polyphonic aftertouch
    /// is still refused**, rather than misread as the whole keyboard's.
    #[test]
    fn channel_pressure_is_decoded_and_poly_aftertouch_is_not() {
        let filter = Filter::default();
        assert_eq!(
            decode(&[0xD0, 64], &filter),
            Ok(Message::ChannelPressure { value: 64 })
        );
        assert_eq!(decode(&[0xD0], &filter), Err(Rejected::Truncated));
        assert_eq!(decode(&[0xA0, 60, 64], &filter), Err(Rejected::NotHandled));
    }

    #[test]
    fn a_status_wavelyne_does_not_handle_is_rejected_rather_than_misread() {
        let filter = Filter::default();
        // Clock.
        assert_eq!(decode(&[0xF8], &filter), Err(Rejected::NotHandled));
        // Polyphonic aftertouch.
        assert_eq!(decode(&[0xA0, 60, 64], &filter), Err(Rejected::NotHandled));
    }

    #[test]
    fn no_stacking_plays_exactly_one_note() {
        // ⚠ A loop starting at 1 would make "no stacking" mean "no note".
        let filter = Filter::default();
        let mut out = [0_u8; 4];
        assert_eq!(filter.notes_for(60, &mut out), 1);
        assert_eq!(out[0], 60);
    }

    #[test]
    fn octave_stacking_plays_the_note_and_the_octave() {
        // ⛔ Stack, not shift. `1` plays 60 AND 72 — what a producer means by
        // "octave" on a bass patch.
        let filter = Filter {
            octave_stack: 1,
            ..Filter::default()
        };
        let mut out = [0_u8; 4];
        assert_eq!(filter.notes_for(60, &mut out), 2);
        assert_eq!(&out[..2], &[60, 72]);
    }

    #[test]
    fn a_downward_stack_plays_the_note_and_the_octave_below() {
        let filter = Filter {
            octave_stack: -1,
            ..Filter::default()
        };
        let mut out = [0_u8; 4];
        assert_eq!(filter.notes_for(60, &mut out), 2);
        assert_eq!(&out[..2], &[48, 60]);
    }

    #[test]
    fn transpose_shifts_and_stacking_still_applies() {
        let filter = Filter {
            transpose: 7,
            octave_stack: 1,
            ..Filter::default()
        };
        let mut out = [0_u8; 4];
        assert_eq!(filter.notes_for(60, &mut out), 2);
        assert_eq!(&out[..2], &[67, 79]);
    }

    #[test]
    fn a_note_transposed_off_the_keyboard_is_dropped_not_clamped() {
        // ⛔ Clamping would pile every out-of-range note onto 127, so a chord
        // played high becomes one note hammered several times — which sounds
        // exactly like a stuck key.
        let filter = Filter {
            transpose: 60,
            octave_stack: 2,
            ..Filter::default()
        };
        let mut out = [0_u8; 4];
        let count = filter.notes_for(120, &mut out);
        // 120 + 60 = 180, off the top: nothing survives.
        assert_eq!(count, 0, "{:?}", &out[..count]);
    }

    #[test]
    fn a_note_transposed_below_zero_is_dropped_too() {
        let filter = Filter {
            transpose: -60,
            ..Filter::default()
        };
        let mut out = [0_u8; 4];
        assert_eq!(filter.notes_for(10, &mut out), 0);
    }

    #[test]
    fn an_absurd_queue_capacity_is_bounded_rather_than_overflowing() {
        // ⛔ Same trap as `record::SampleRing`: `next_power_of_two()` wraps to
        // zero on overflow in release, leaving `mask` at `usize::MAX` over an
        // empty array — an out-of-bounds index on the first push.
        let queue = EventQueue::new(usize::MAX);
        assert!(queue.is_empty());
        assert!(queue.push(Event {
            frame: 0,
            message: Message::note_on(60, 100),
        }));
    }

    #[test]
    fn events_round_trip_through_the_queue() {
        let queue = EventQueue::new(16);
        let events = [
            Event {
                frame: 12,
                message: Message::note_on(60, 100),
            },
            Event {
                frame: 300,
                message: Message::Control {
                    controller: 74,
                    value: 64,
                },
            },
            Event {
                frame: 511,
                message: Message::PitchBend {
                    semitones: -1.5,
                    range: 2,
                },
            },
            Event {
                frame: 512,
                message: Message::ChannelPressure { value: 99 },
            },
        ];
        for event in events {
            assert!(queue.push(event));
        }

        let mut out = [Event {
            frame: 0,
            message: Message::NoteOff {
                note: 0,
                velocity: 0,
            },
        }; 8];
        assert_eq!(queue.drain(&mut out), 4);
        assert_eq!(out[0], events[0]);
        assert_eq!(out[1], events[1]);
        // ⚠ The bend crosses as its wheel and its range; it must come back
        // exactly.
        assert_eq!(out[2], events[2]);
        assert_eq!(out[3], events[3]);
    }

    #[test]
    fn the_frame_survives_the_packing() {
        // ⛔ Sample accuracy is the whole point of carrying a frame at all. A
        // pack that truncated it would quantise every note to the block.
        let queue = EventQueue::new(4);
        queue.push(Event {
            frame: 8_191,
            message: Message::note_on(1, 1),
        });
        let mut out = [Event {
            frame: 0,
            message: Message::NoteOff {
                note: 0,
                velocity: 0,
            },
        }; 1];
        queue.drain(&mut out);
        assert_eq!(out[0].frame, 8_191);
    }

    #[test]
    fn a_notes_own_pan_and_fine_pitch_cross_a_word_exactly() {
        // ⛔ TASK-398C: the scheduler's ring carries `pack`'s words, so a
        // note-on's pan and fine pitch must come back as they went in — the
        // sign above all: a note tuned flat or panned left that came back
        // sharp or right would be the opposite of what the graph shows.
        let cases = [
            (127, 127, -100, -100),
            (0, 1, 100, 1),
            (64, 100, i8::MIN, i8::MAX),
            (36, 90, -1, i8::MIN),
            (42, 64, 0, 0),
        ];
        for (note, velocity, pan, fine) in cases {
            let event = Event {
                frame: 4_095,
                message: Message::NoteOn {
                    note,
                    velocity,
                    pan,
                    fine,
                },
            };
            assert_eq!(unpack(pack(event)), event, "{event:?} did not cross");
        }
        // ⚠ And a cable's key is centred and in tune: `decode` makes no other.
        assert_eq!(
            decode(&[0x90, 60, 100], &Filter::default()),
            Ok(Message::note_on(60, 100))
        );
    }

    #[test]
    fn a_notes_own_timbre_and_pressure_and_its_release_cross_a_word_exactly() {
        // ⛔ TASK-437T: the roll's per-note Mod X and Mod Y, and a note-off's release velocity,
        // ride the scheduler's ring as they went in.
        for message in [
            Message::NoteTimbre { note: 0, value: 0 },
            Message::NoteTimbre {
                note: 127,
                value: 127,
            },
            Message::NotePressure {
                note: 61,
                value: 40,
            },
            Message::NoteOff {
                note: 62,
                velocity: 20,
            },
        ] {
            let event = Event {
                frame: 4_095,
                message,
            };
            assert_eq!(unpack(pack(event)), event, "{event:?} did not cross");
        }
        // ⚠ And no cable makes one: polyphonic aftertouch is still refused.
        assert_eq!(
            decode(&[0xA0, 60, 100], &Filter::default()),
            Err(Rejected::NotHandled)
        );
    }

    #[test]
    fn listing_ports_never_panics_even_with_no_midi_stack() {
        // ⛔ The only test here that touches the real machine, and it asserts
        // almost nothing about it: CI has no keyboard and a developer may have
        // several. What it does assert is that asking cannot bring the process
        // down — which would take the whole settings panel with it.
        for port in ports() {
            assert!(!port.id.is_empty(), "a port with no id is unselectable");
            assert!(!port.name.is_empty());
        }
        // ⚠ And no two ports share one — see `distinct_names`.
        let listed = ports();
        let unique: std::collections::BTreeSet<&str> =
            listed.iter().map(|port| port.id.as_str()).collect();
        assert_eq!(unique.len(), listed.len(), "two ports share an id");
    }

    /// ⛔⛔ **TWO IDENTICAL KEYBOARDS CAN BOTH BE CHOSEN.**
    ///
    /// ▶ H2 item 18: both listed under one name, the second could never be
    /// opened, and Settings ▸ MIDI drew two radios with one React key.
    #[test]
    fn two_ports_with_one_name_are_told_apart_by_a_number() {
        assert_eq!(
            distinct_names(["MPK mini 3", "Launchkey 25", "MPK mini 3", "MPK mini 3"]),
            vec![
                "MPK mini 3",
                "Launchkey 25",
                "MPK mini 3 (2)",
                "MPK mini 3 (3)"
            ],
        );
        // ⚠ A number a real port is already called is skipped, not reused.
        assert_eq!(
            distinct_names(["Keys", "Keys", "Keys (2)"]),
            vec!["Keys", "Keys (3)", "Keys (2)"],
        );
        // ⚠ Names that were already distinct are untouched.
        assert_eq!(distinct_names(["A", "B"]), vec!["A", "B"]);
        assert!(distinct_names([]).is_empty());
    }

    /// ⛔⛔ **A PORT THAT WILL NOT OPEN DOES NOT COST A CLIENT PER TRY.**
    ///
    /// ▶ H2 item 18: the hot-plug watcher retries once a second, and every
    /// try made a new `midir` client — a CoreMIDI or ALSA sequencer client
    /// created and destroyed every second for as long as another application
    /// held the keyboard. ⚠ On a machine with no MIDI stack at all no client
    /// can be made, and none is: the bound still holds.
    #[test]
    fn a_port_that_will_not_open_reuses_one_client() {
        let mut connector = Connector::default();
        for _ in 0..5 {
            let opened = connector.connect("⛔ no such MIDI input, H2", |_| {});
            assert!(opened.is_err(), "a port that does not exist opened");
        }
        assert!(
            connector.made() <= 1,
            "⛔ five failed tries made {} clients",
            connector.made()
        );
    }

    /// ⛔⛔ **A KEYBOARD RE-PLUGGED ON LINUX IS STILL THE KEYBOARD THAT WAS
    /// CHOSEN.**
    ///
    /// ▶ ALSA names a port `"<client>:<port> <client id>:<port id>"`, and the ids
    /// are handed out at plug-in time. An exact match would call the same
    /// keyboard, back at `24:0`, a device that never came back.
    #[test]
    fn a_keyboard_back_at_a_new_alsa_address_is_the_same_keyboard() {
        assert!(same_port(
            "Keystation 49:Keystation 49 MIDI 1 20:0",
            "Keystation 49:Keystation 49 MIDI 1 24:0"
        ));
        // ⚠ The exact name, which is all Windows and macOS ever need.
        assert!(same_port("MPK mini 3", "MPK mini 3"));
    }

    /// ⛔ **And two different devices are never the same one.**
    #[test]
    fn a_different_keyboard_is_never_mistaken_for_the_chosen_one() {
        assert!(!same_port(
            "Keystation 49:Keystation 49 MIDI 1 20:0",
            "Launchkey 25:Launchkey 25 MIDI 1 20:0"
        ));
        assert!(!same_port("MPK mini 3", "MPK mini 3 MIDI 2"));
        // ⚠ A name that merely ENDS in numbers is not an ALSA address.
        assert!(!same_port("Synth 1:2", "Synth 3:4 extra"));
        assert!(!same_port("", "anything"));
        // ⚠ Two bare addresses share no stem, so they are not one device.
        assert!(!same_port(" 20:0", " 24:0"));
    }

    #[test]
    fn a_full_queue_drops_and_counts_rather_than_blocking() {
        // ⛔ A stuck device or a feedback loop. The audio thread cannot wait.
        let queue = EventQueue::new(2);
        let event = Event {
            frame: 0,
            message: Message::note_on(60, 1),
        };
        assert!(queue.push(event));
        assert!(queue.push(event));
        assert!(!queue.push(event), "it wrote past the end");
        assert_eq!(queue.dropped(), 1);
    }
}
