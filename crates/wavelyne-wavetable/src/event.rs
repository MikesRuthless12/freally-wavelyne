//! ⛔ **What the engine is told, and when** — its own note events, converted once at the
//! device's seam from `wavelyne_dsp::device::NoteMessage` (this crate cannot name that type),
//! and the transport a block plays under.

/// ⛔ **The most events one block carries** into the engine, after the note stage. ⚠ Twice
/// `wavelyne_dsp::device::MAX_BLOCK_NOTES`, so an arpeggiator doubling a block's notes still
/// fits; past it, [`EventBuffer::push`] answers `false` and [`EventBuffer::overflowed`] says so.
pub const MAX_EVENTS: usize = 512;

/// One thing that happens to the notes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoteEvent {
    /// A note begins.
    On {
        /// MIDI note number.
        note: u8,
        /// `0 ..= 1`.
        velocity: f32,
        /// Its own pan, `-1 ..= 1` (a step's), inside the voice's.
        pan: f32,
        /// Its own fine pitch, in semitones.
        fine: f32,
    },
    /// A note ends.
    Off {
        /// MIDI note number.
        note: u8,
        /// ⛔ How much longer its release rings (`wavelyne_dsp::device::release_stretch` of
        /// its release velocity); exactly `1.0` when nobody said.
        release_scale: f32,
    },
    /// ⛔ Everything stops (the playhead moved): every voice released.
    AllOff,
    /// MPE's Z for one note, `0 ..= 1`.
    Pressure {
        /// Which sounding note.
        note: u8,
        /// How hard.
        amount: f32,
    },
    /// MPE's Y for one note, `-1 ..= 1`.
    Timbre {
        /// Which sounding note.
        note: u8,
        /// Where the finger is.
        amount: f32,
    },
    /// MPE's X: one note's own bend, in semitones.
    Bend {
        /// Which sounding note.
        note: u8,
        /// How far.
        semitones: f32,
    },
    /// The pitch wheel.
    WheelBend {
        /// ⛔ In semitones, already scaled by the controller's range at the MIDI door — what
        /// the oscillators bend by.
        semitones: f32,
        /// Where the wheel is, `-1 ..= 1` — what the matrix reads as a source.
        position: f32,
    },
    /// The mod wheel, `0 ..= 1`.
    ModWheel(f32),
    /// Channel pressure, `0 ..= 1`.
    ChannelPressure(f32),
}

/// An event at its frame in the block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimedEvent {
    /// How many frames into the block.
    pub frame: u32,
    /// What.
    pub event: NoteEvent,
}

impl TimedEvent {
    /// An event at `frame`.
    #[must_use]
    pub const fn at(frame: u32, event: NoteEvent) -> Self {
        Self { frame, event }
    }
}

/// ⛔ **A bounded list of events that never grows** — what the note stage writes into.
#[derive(Clone, Debug)]
pub struct EventBuffer {
    /// The room, sized once.
    events: Vec<TimedEvent>,
    /// How much is used.
    len: usize,
    /// Whether anything was refused for want of room.
    overflowed: bool,
}

impl Default for EventBuffer {
    fn default() -> Self {
        Self::with_capacity(MAX_EVENTS)
    }
}

impl EventBuffer {
    /// Room for `capacity` events. ⚠ Allocates: off the audio thread.
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            events: vec![TimedEvent::at(0, NoteEvent::AllOff); capacity],
            len: 0,
            overflowed: false,
        }
    }

    /// Empty it, keeping the room.
    pub fn clear(&mut self) {
        self.len = 0;
        self.overflowed = false;
    }

    /// ⛔ Put one in. Answers `false`, and remembers it, when there is no room.
    pub fn push(&mut self, event: TimedEvent) -> bool {
        let Some(slot) = self.events.get_mut(self.len) else {
            self.overflowed = true;
            return false;
        };
        *slot = event;
        self.len += 1;
        true
    }

    /// What is in it.
    #[must_use]
    pub fn as_slice(&self) -> &[TimedEvent] {
        &self.events[..self.len]
    }

    /// How many.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether it is empty.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Whether anything was refused since the last [`Self::clear`].
    #[must_use]
    pub const fn overflowed(&self) -> bool {
        self.overflowed
    }

    /// ⛔ In time order, keeping the order of events at one frame (a stable sort, in place —
    /// an insertion sort, which allocates nothing and is fast on the nearly-sorted lists a note
    /// stage writes).
    pub fn sort(&mut self) {
        let events = &mut self.events[..self.len];
        for at in 1..events.len() {
            let mut back = at;
            while back > 0 && events[back - 1].frame > events[back].frame {
                events.swap(back - 1, back);
                back -= 1;
            }
        }
    }
}

/// ⛔ **Where the song is during a block** — what a tempo-synced LFO, an arpeggiator or a clip
/// sequencer reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transport {
    /// Samples per second.
    pub sample_rate: f64,
    /// Beats per minute.
    pub tempo_bpm: f64,
    /// Where the block starts, in beats from the song's start.
    pub beat: f64,
    /// Whether the transport is rolling.
    pub rolling: bool,
    /// ⛔ The project's seed, which every random draw in the engine starts from.
    pub seed: u64,
}

impl Default for Transport {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            tempo_bpm: 120.0,
            beat: 0.0,
            rolling: false,
            seed: 0,
        }
    }
}

impl Transport {
    /// How many beats one sample is.
    #[must_use]
    pub fn beats_per_sample(&self) -> f64 {
        self.tempo_bpm.max(1.0) / 60.0 / self.sample_rate.max(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_buffer_refuses_and_says_so() {
        let mut buffer = EventBuffer::with_capacity(2);
        assert!(buffer.push(TimedEvent::at(0, NoteEvent::AllOff)));
        assert!(buffer.push(TimedEvent::at(1, NoteEvent::AllOff)));
        assert!(!buffer.push(TimedEvent::at(2, NoteEvent::AllOff)));
        assert!(buffer.overflowed());
        assert_eq!(buffer.len(), 2);
        buffer.clear();
        assert!(!buffer.overflowed());
        assert!(buffer.is_empty());
    }

    #[test]
    fn sorting_keeps_the_order_at_one_frame() {
        let mut buffer = EventBuffer::with_capacity(8);
        let on = |note: u8| NoteEvent::On {
            note,
            velocity: 1.0,
            pan: 0.0,
            fine: 0.0,
        };
        for (frame, note) in [(5, 1), (2, 2), (5, 3), (0, 4), (2, 5)] {
            buffer.push(TimedEvent::at(frame, on(note)));
        }
        buffer.sort();
        let notes: Vec<u8> = buffer
            .as_slice()
            .iter()
            .map(|event| match event.event {
                NoteEvent::On { note, .. } => note,
                _ => 0,
            })
            .collect();
        assert_eq!(notes, [4, 2, 5, 1, 3]);
    }
}
