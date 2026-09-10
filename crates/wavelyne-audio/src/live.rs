//! ⛔⛔ **ONE PATH FROM A GESTURE TO AN INSTRUMENT**, and there was none.
//!
//! ▶ **Wavelyne could not sound a note.** Not from a virtual keyboard, not from a
//! hardware one. [`crate::midi`] — `ports()`, `Input::open()`, [`EventQueue`],
//! `Filter`, `decode()` — is built, tested, and **referenced by no crate outside
//! `wavelyne-audio`**: nothing in the product ever opened a MIDI port.
//! [`crate::notes::NoteBank`] carries the arrangement's notes and is filled only
//! by the playback worker, from clips.
//!
//! ⚠ **Eighth instance of this project's signature defect** — a mechanism that
//! is correct with nothing calling it — and the fourth found in one session,
//! after `Arm::set_punch`, `Context::lookahead` and `Context::seed`.
//!
//! ## ⛔ Why this is ONE queue and not two
//!
//! A virtual keyboard and a MIDI port are the same event arriving by different
//! doors. Two paths would be two behaviours: two answers to what velocity means,
//! two all-notes-off rules, two decisions about what happens while the transport
//! rolls — and the one used less would be the one that was wrong. So both push
//! [`crate::midi::Message`] into the same queue and the graph drains it in one
//! place.
//!
//! ## ⛔ Live notes are NOT the arrangement's notes, and the difference is the
//! transport
//!
//! [`crate::notes::NoteBank`] is drained **only while rolling** — a stopped
//! transport that drained its clips would play a pattern the playhead is not
//! moving through. ⚠ **A live note is the opposite: it must sound whether or not
//! the transport is running**, because pressing a key is the gesture a producer
//! uses to *audition* a sound before they record anything. So this is a separate
//! queue drained unconditionally, merged with the scheduled notes.
//!
//! ## ⚠ A live note lands at the top of its block
//!
//! It has no scheduled position — it happened *now* — so it sounds at frame
//! zero of whichever block drains it. That is up to one block of latency, about
//! three milliseconds at 128 frames, which is below what a hand can feel and is
//! the same figure every DAW's soft-thru has.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use crate::midi::Message;

/// ⛔ **How many live events one channel may have waiting.**
///
/// ⚠ A bound, and the overflow is **counted rather than hidden**: a producer
/// glissing across a keyboard can outrun one block, and a queue that silently
/// dropped the notes would leave a chord half-sounding with no way to tell.
pub const MAX_PENDING: usize = 256;

/// ⛔ **A live note event, packed into one word.**
///
/// ▶ **`u32` so the queue can be atomics rather than a lock.** A `Mutex` here
/// would be taken by the audio thread on every block — the one thing Build
/// Philosophy § 3 forbids outright — and a `Message` is three small integers
/// with a tag, which fits in sixteen bits with room to spare.
///
/// ⚠ **Zero is "nothing", not "note 0 off"**, so an untouched slot cannot be
/// mistaken for an event. The tag starts at one.
pub(crate) const fn pack(message: Message) -> u32 {
    match message {
        Message::NoteOn { note, velocity } => 1 | ((note as u32) << 8) | ((velocity as u32) << 16),
        Message::NoteOff { note, velocity } => 2 | ((note as u32) << 8) | ((velocity as u32) << 16),
        // ⚠ Everything else — control changes, pitch bend, program changes —
        // is not a note and does not belong in a note queue. It is refused at
        // `push` rather than packed to a tag nothing reads.
        _ => 0,
    }
}

/// The inverse of [`pack`], or `None` for an empty slot.
pub(crate) const fn unpack(word: u32) -> Option<Message> {
    let note = ((word >> 8) & 0x7F) as u8;
    let velocity = ((word >> 16) & 0x7F) as u8;
    match word & 0xFF {
        1 => Some(Message::NoteOn { note, velocity }),
        2 => Some(Message::NoteOff { note, velocity }),
        _ => None,
    }
}

/// ⛔ **One channel's waiting notes.**
///
/// ⚠ Single-producer, single-consumer: many threads may *call* `push`, but the
/// seam serialises them behind its own lock before they reach here — the audio
/// thread is the only reader and it never blocks.
#[derive(Debug)]
struct Queue {
    /// Packed events. ⚠ `AtomicU32` rather than `unsafe`, exactly as
    /// [`crate::record::SampleRing`] is, and for the same stated reason.
    slots: Box<[AtomicU32]>,
    /// Where the next push goes.
    head: AtomicUsize,
    /// Where the next drain reads.
    tail: AtomicUsize,
    /// ⛔ How many have been lost for want of room, ever.
    dropped: AtomicU32,
}

impl Queue {
    /// An empty queue.
    fn new() -> Self {
        Self {
            slots: (0..MAX_PENDING).map(|_| AtomicU32::new(0)).collect(),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            dropped: AtomicU32::new(0),
        }
    }
}

/// ⛔ **Every channel's live notes.**
#[derive(Debug)]
pub struct LiveNotes {
    /// One per mixer channel.
    channels: Box<[Queue]>,
}

impl LiveNotes {
    /// Room for `channels` strips.
    #[must_use]
    pub fn new(channels: usize) -> Self {
        Self {
            channels: (0..channels.max(1)).map(|_| Queue::new()).collect(),
        }
    }

    /// How many channels it covers.
    #[must_use]
    pub fn len(&self) -> usize {
        self.channels.len()
    }

    /// Whether it covers none. ⚠ Never true — there is always at least one.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.channels.is_empty()
    }

    /// ⛔ **Put a note in.** Answers `false` when there was no room.
    ///
    /// ⚠ **The answer is not decoration.** A producer glissing can outrun a
    /// block; a caller that ignored this would lose notes with nothing to show
    /// for it. Called off the audio thread — from the seam, or from the MIDI
    /// input thread.
    pub fn push(&self, channel: usize, message: Message) -> bool {
        let word = pack(message);
        if word == 0 {
            // ⚠ Not a note. Refused rather than queued as something the reader
            // would have to skip.
            return false;
        }
        let Some(queue) = self.channels.get(channel) else {
            return false;
        };
        let head = queue.head.load(Ordering::Relaxed);
        let tail = queue.tail.load(Ordering::Acquire);
        if head.wrapping_sub(tail) >= MAX_PENDING {
            queue.dropped.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        queue.slots[head % MAX_PENDING].store(word, Ordering::Relaxed);
        queue.head.store(head.wrapping_add(1), Ordering::Release);
        true
    }

    /// ⛔ **Take everything waiting for one channel.** The audio thread's call.
    ///
    /// ⚠ Writes into a caller's buffer and allocates nothing. Answers how many
    /// were written; anything past `out`'s length waits for the next block
    /// rather than being lost.
    pub fn drain(&self, channel: usize, out: &mut [Message]) -> usize {
        let Some(queue) = self.channels.get(channel) else {
            return 0;
        };
        let head = queue.head.load(Ordering::Acquire);
        let mut tail = queue.tail.load(Ordering::Relaxed);
        let mut written = 0;
        while tail != head && written < out.len() {
            let word = queue.slots[tail % MAX_PENDING].load(Ordering::Relaxed);
            if let Some(message) = unpack(word) {
                out[written] = message;
                written += 1;
            }
            tail = tail.wrapping_add(1);
        }
        queue.tail.store(tail, Ordering::Release);
        written
    }

    /// ⛔ How many notes have been lost for want of room, ever.
    #[must_use]
    pub fn dropped(&self, channel: usize) -> u32 {
        self.channels
            .get(channel)
            .map_or(0, |queue| queue.dropped.load(Ordering::Relaxed))
    }

    /// ⛔ **Forget everything waiting**, on every channel.
    ///
    /// ⚠ For a transport stop or a panic: notes already queued are gestures the
    /// producer has since abandoned, and sounding them after the stop is the
    /// stuck note this whole path has to avoid.
    pub fn clear(&self) {
        for queue in &self.channels {
            let head = queue.head.load(Ordering::Acquire);
            queue.tail.store(head, Ordering::Release);
        }
    }
}

impl Default for LiveNotes {
    fn default() -> Self {
        Self::new(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_goes_in_and_comes_out_intact() {
        let live = LiveNotes::new(2);
        assert!(live.push(
            0,
            Message::NoteOn {
                note: 60,
                velocity: 100
            }
        ));
        assert!(live.push(
            0,
            Message::NoteOff {
                note: 60,
                velocity: 0
            }
        ));

        let mut out = [Message::NoteOff {
            note: 0,
            velocity: 0,
        }; 8];
        assert_eq!(live.drain(0, &mut out), 2);
        assert_eq!(
            out[0],
            Message::NoteOn {
                note: 60,
                velocity: 100
            }
        );
        assert_eq!(
            out[1],
            Message::NoteOff {
                note: 60,
                velocity: 0
            }
        );
    }

    #[test]
    fn a_channel_only_hears_its_own() {
        // ⚠ The failure this catches is a queue shared across strips, which
        // sounds every armed instrument at once.
        let live = LiveNotes::new(3);
        live.push(
            2,
            Message::NoteOn {
                note: 64,
                velocity: 90,
            },
        );

        let mut out = [Message::NoteOff {
            note: 0,
            velocity: 0,
        }; 8];
        assert_eq!(live.drain(0, &mut out), 0);
        assert_eq!(live.drain(1, &mut out), 0);
        assert_eq!(live.drain(2, &mut out), 1);
        assert_eq!(
            out[0],
            Message::NoteOn {
                note: 64,
                velocity: 90
            }
        );
    }

    #[test]
    fn draining_twice_does_not_sound_a_note_twice() {
        let live = LiveNotes::new(1);
        live.push(
            0,
            Message::NoteOn {
                note: 60,
                velocity: 100,
            },
        );
        let mut out = [Message::NoteOff {
            note: 0,
            velocity: 0,
        }; 8];
        assert_eq!(live.drain(0, &mut out), 1);
        assert_eq!(live.drain(0, &mut out), 0, "the note sounded twice");
    }

    #[test]
    fn what_does_not_fit_this_block_waits_for_the_next() {
        // ⚠ Not dropped: a chord larger than the scratch is ordinary, and the
        // rest of it belongs three milliseconds later rather than nowhere.
        let live = LiveNotes::new(1);
        for note in 60..68_u8 {
            live.push(0, Message::NoteOn { note, velocity: 80 });
        }
        let mut out = [Message::NoteOff {
            note: 0,
            velocity: 0,
        }; 3];
        assert_eq!(live.drain(0, &mut out), 3);
        assert_eq!(live.drain(0, &mut out), 3);
        assert_eq!(live.drain(0, &mut out), 2);
        assert_eq!(live.drain(0, &mut out), 0);
        assert_eq!(live.dropped(0), 0, "nothing should have been dropped");
    }

    #[test]
    fn a_full_queue_counts_what_it_loses_rather_than_hiding_it() {
        // ⛔ A producer glissing can outrun a block. Losing notes silently is
        // the one failure they cannot diagnose.
        let live = LiveNotes::new(1);
        for index in 0..MAX_PENDING {
            #[allow(clippy::cast_possible_truncation)]
            let note = (index % 128) as u8;
            assert!(live.push(0, Message::NoteOn { note, velocity: 80 }));
        }
        assert!(!live.push(
            0,
            Message::NoteOn {
                note: 60,
                velocity: 80
            }
        ));
        assert_eq!(live.dropped(0), 1);
    }

    #[test]
    fn a_message_that_is_not_a_note_is_refused_rather_than_queued() {
        // ⚠ A control change is not a note. Packing it to a tag nothing reads
        // would put an event in the queue that the drain has to skip, which is
        // a reader that can be wrong.
        let live = LiveNotes::new(1);
        assert!(!live.push(
            0,
            Message::Control {
                controller: 74,
                value: 64
            }
        ));
        let mut out = [Message::NoteOff {
            note: 0,
            velocity: 0,
        }; 4];
        assert_eq!(live.drain(0, &mut out), 0);
    }

    #[test]
    fn clearing_forgets_what_was_waiting() {
        // ⚠ A transport stop: queued notes are gestures the producer has since
        // abandoned, and sounding them afterwards is a stuck note.
        let live = LiveNotes::new(2);
        live.push(
            0,
            Message::NoteOn {
                note: 60,
                velocity: 100,
            },
        );
        live.push(
            1,
            Message::NoteOn {
                note: 62,
                velocity: 100,
            },
        );
        live.clear();
        let mut out = [Message::NoteOff {
            note: 0,
            velocity: 0,
        }; 8];
        assert_eq!(live.drain(0, &mut out), 0);
        assert_eq!(live.drain(1, &mut out), 0);
    }

    #[test]
    fn a_channel_it_does_not_have_is_ignored_rather_than_panicking() {
        // ⚠ It arrives from the seam, which reads a channel index from a
        // projection that may have changed since. A panic here is on the audio
        // thread's side of the seam.
        let live = LiveNotes::new(1);
        assert!(!live.push(
            9,
            Message::NoteOn {
                note: 60,
                velocity: 100
            }
        ));
        let mut out = [Message::NoteOff {
            note: 0,
            velocity: 0,
        }; 4];
        assert_eq!(live.drain(9, &mut out), 0);
        assert_eq!(live.dropped(9), 0);
    }
}
