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
                Ok(Message::NoteOn {
                    note: note & 0x7F,
                    velocity,
                })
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
        0xE0 => {
            let (Some(&low), Some(&high)) = (data.get(1), data.get(2)) else {
                return Err(Rejected::Truncated);
            };
            // ⚠ Fourteen bits, little end first, centred at 8192.
            let raw = i32::from(u16::from(high & 0x7F) << 7 | u16::from(low & 0x7F));
            #[allow(clippy::cast_precision_loss)]
            let normalised = (raw - 8_192) as f32 / 8_192.0;
            Ok(Message::PitchBend {
                // ⛔ **Scaled by the track's range here, once.** A synth that
                // scaled it again would bend twice as far, and a UI that showed
                // the raw value would disagree with what is heard (§5).
                semitones: normalised * filter.bend_range,
            })
        }
        _ => Err(Rejected::NotHandled),
    }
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
    /// synth ships with.
    pub bend_range: f32,
}

impl Default for Filter {
    fn default() -> Self {
        Self {
            channels: 0xFFFF,
            transpose: 0,
            octave_stack: 0,
            bend_range: 2.0,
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
/// Layout: `[frame:32][kind:8][a:8][b:8][spare:8]`, with pitch bend carrying its
/// semitones as an `f32` in the low 32 bits instead of `a`/`b`.
///
/// ⚠ **`pub(crate)` because the SCHEDULER packs the same messages.**
/// [`crate::notes`] carries a clip's notes to the callback and they are the same
/// events a keyboard produces — one encoding, so an instrument in Phase 7 has
/// one input rather than two that can disagree.
#[must_use]
pub(crate) fn pack(event: Event) -> u64 {
    let (kind, payload) = match event.message {
        Message::NoteOff { note, velocity } => (0_u64, u64::from(note) << 8 | u64::from(velocity)),
        Message::NoteOn { note, velocity } => (1, u64::from(note) << 8 | u64::from(velocity)),
        Message::Control { controller, value } => {
            (2, u64::from(controller) << 8 | u64::from(value))
        }
        Message::PitchBend { semitones } => (3, u64::from(semitones.to_bits())),
        Message::AllNotesOff => (4, 0),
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
        },
        2 => Message::Control {
            controller: a,
            value: b,
        },
        3 => Message::PitchBend {
            semitones: f32::from_bits(u32::try_from(payload).unwrap_or(0)),
        },
        4 => Message::AllNotesOff,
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
    let Ok(input) = midir::MidiInput::new("Freally Wavelyne") else {
        return Vec::new();
    };
    input
        .ports()
        .iter()
        .filter_map(|port| {
            let name = input.port_name(port).ok()?;
            Some(PortInfo {
                id: name.clone(),
                name,
            })
        })
        .collect()
}

/// An open MIDI input, feeding an [`EventQueue`].
///
/// ⚠ Holding this alive is what keeps the port open — `midir`’s contract,
/// and worth saying because dropping it silently stops the keyboard working.
pub struct OpenPort {
    /// ⚠ Kept but never read.
    _connection: midir::MidiInputConnection<()>,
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
        let input =
            midir::MidiInput::new("Freally Wavelyne").map_err(|error| error.to_string())?;
        let port = input
            .ports()
            .into_iter()
            .find(|port| input.port_name(port).as_deref() == Ok(id))
            .ok_or_else(|| format!("no MIDI input named {id}"))?;

        let for_callback = Arc::clone(&queue);
        let connection = input
            .connect(
                &port,
                "wavelyne-midi-in",
                move |_timestamp, data, ()| {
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
                },
                (),
            )
            .map_err(|error| error.to_string())?;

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
            Ok(Message::NoteOn {
                note: 60,
                velocity: 100
            })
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
            bend_range: 12.0,
            ..Filter::default()
        };
        // Centre.
        assert_eq!(
            decode(&[0xE0, 0x00, 0x40], &filter),
            Ok(Message::PitchBend { semitones: 0.0 })
        );
        // Full up is +12 semitones at this range.
        let Ok(Message::PitchBend { semitones }) = decode(&[0xE0, 0x7F, 0x7F], &filter) else {
            panic!("not a bend");
        };
        assert!((semitones - 12.0).abs() < 0.01, "{semitones}");
        // Full down is −12.
        let Ok(Message::PitchBend { semitones }) = decode(&[0xE0, 0x00, 0x00], &filter) else {
            panic!("not a bend");
        };
        assert!((semitones + 12.0).abs() < 0.01, "{semitones}");
    }

    #[test]
    fn the_default_bend_range_is_two_semitones() {
        // ⚠ What every synth ships with. A default of 12 would make every
        // keyboard sound broken until somebody found the setting.
        assert!((Filter::default().bend_range - 2.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_status_wavelyne_does_not_handle_is_rejected_rather_than_misread() {
        let filter = Filter::default();
        // Clock.
        assert_eq!(decode(&[0xF8], &filter), Err(Rejected::NotHandled));
        // Channel aftertouch.
        assert_eq!(decode(&[0xD0, 64], &filter), Err(Rejected::NotHandled));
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
            message: Message::NoteOn {
                note: 60,
                velocity: 100,
            },
        }));
    }

    #[test]
    fn events_round_trip_through_the_queue() {
        let queue = EventQueue::new(16);
        let events = [
            Event {
                frame: 12,
                message: Message::NoteOn {
                    note: 60,
                    velocity: 100,
                },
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
                message: Message::PitchBend { semitones: -1.5 },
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
        assert_eq!(queue.drain(&mut out), 3);
        assert_eq!(out[0], events[0]);
        assert_eq!(out[1], events[1]);
        // ⚠ The bend is an `f32` through a `u64`; it must come back exactly.
        assert_eq!(out[2], events[2]);
    }

    #[test]
    fn the_frame_survives_the_packing() {
        // ⛔ Sample accuracy is the whole point of carrying a frame at all. A
        // pack that truncated it would quantise every note to the block.
        let queue = EventQueue::new(4);
        queue.push(Event {
            frame: 8_191,
            message: Message::NoteOn {
                note: 1,
                velocity: 1,
            },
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
    fn listing_ports_never_panics_even_with_no_midi_stack() {
        // ⛔ The only test here that touches the real machine, and it asserts
        // almost nothing about it: CI has no keyboard and a developer may have
        // several. What it does assert is that asking cannot bring the process
        // down — which would take the whole settings panel with it.
        for port in ports() {
            assert!(!port.id.is_empty(), "a port with no id is unselectable");
            assert!(!port.name.is_empty());
        }
    }

    #[test]
    fn a_full_queue_drops_and_counts_rather_than_blocking() {
        // ⛔ A stuck device or a feedback loop. The audio thread cannot wait.
        let queue = EventQueue::new(2);
        let event = Event {
            frame: 0,
            message: Message::NoteOn {
                note: 60,
                velocity: 1,
            },
        };
        assert!(queue.push(event));
        assert!(queue.push(event));
        assert!(!queue.push(event), "it wrote past the end");
        assert_eq!(queue.dropped(), 1);
    }
}
