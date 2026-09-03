//! ⛔⛔ **THE NOTES AN ARMED TRACK IS HEARING, ON THEIR WAY TO A CLIP.**
//!
//! TASK-089. ▶ **The last stage of a pipeline that had none.** A plugin emits
//! notes; `ronin-host` drains them; `proto` carries them back; `hosting.rs`
//! translates them; `mixer::Channel::notes_from` routes them to a track. And
//! until this file existed there was **no way to keep them** — a producer could
//! hear an arpeggiator through their own instrument and had nothing to edit
//! afterwards.
//!
//! ⚠ **Ronin has never recorded MIDI at all.** `record::SampleRing` is audio,
//! and `live::LiveNotes` runs the other way — a producer's keyboard *into* the
//! engine. This is the first path out of it.
//!
//! # The shape, and why it is this shape
//!
//! ⛔ **Single-producer, single-consumer, lock-free, allocation-free.** The
//! audio thread writes; the seam drains on Stop. Exactly
//! [`crate::live::LiveNotes`]'s arrangement read backwards, and it uses atomics
//! rather than `unsafe` for the reason `record::SampleRing` states.
//!
//! ⛔ **A note carries WHERE IT WAS, in subticks.** A ring of bare messages
//! would put every note of a take at the same instant: the block a note arrives
//! in is 128 to 8192 frames wide, and a bar is not. The position is computed
//! once, on the audio thread, from the span the block covers — which is the same
//! conversion `NodeKind::Instrument` already does in the other direction.
//!
//! ⚠ **Dropped notes are COUNTED, never hidden.** A take that quietly lost a
//! chord is a defect a producer finds a week later and cannot describe — the
//! rule `note_overflows` and `SampleRing::dropped` both already follow.

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

use crate::midi::Message;

/// ⛔ **How many notes one take can hold.**
///
/// ⚠ **Sixteen thousand**, which is a dense four-minute performance and about
/// 200 kB. ⛔ Bounded rather than growable because the writer is the audio
/// thread: a `Vec` that reallocated mid-take would call the allocator inside the
/// callback, which is the one thing this crate may never do.
pub const MAX_CAPTURED: usize = 16_384;

/// ⛔ **One note, and where it happened.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CapturedNote {
    /// Where it fell on the timeline, in subticks.
    pub at_subtick: u64,
    /// What it was.
    pub message: Message,
}

/// The message as one word, or `0` for something that is not a note.
///
/// ⚠ The same packing [`crate::live`] uses, and for the same reason: an
/// `AtomicU32` slot needs no `unsafe` and no lock.
const fn pack(message: Message) -> u32 {
    match message {
        Message::NoteOn { note, velocity } => 1 | ((note as u32) << 8) | ((velocity as u32) << 16),
        Message::NoteOff { note, velocity } => 2 | ((note as u32) << 8) | ((velocity as u32) << 16),
        // ⚠ Control changes and pitch bend are not notes and do not belong in a
        // note capture. ⛔ Refused at `push` rather than packed to a tag nothing
        // reads — the same decision `live::pack` makes.
        _ => 0,
    }
}

/// The inverse of [`pack`], or `None` for an empty slot.
const fn unpack(word: u32) -> Option<Message> {
    let note = ((word >> 8) & 0x7F) as u8;
    let velocity = ((word >> 16) & 0x7F) as u8;
    match word & 0xFF {
        1 => Some(Message::NoteOn { note, velocity }),
        2 => Some(Message::NoteOff { note, velocity }),
        _ => None,
    }
}

/// One slot: a position and a packed message.
#[derive(Debug)]
struct Slot {
    /// Where the note fell, in subticks.
    at: AtomicU64,
    /// The packed message. ⛔ **Written LAST and read FIRST**, so a reader that
    /// sees a message is guaranteed to see the position that goes with it.
    word: AtomicU32,
}

/// ⛔⛔ **WHAT THE ARMED TRACK HEARD, WAITING TO BECOME A CLIP.**
///
/// ⚠ **One ring, not one per channel**, because exactly one track is armed —
/// the same rule `record::Arm` already states, and the same reason
/// `ChannelStrip::armed`'s note gives. When many-armed-tracks arrives (TASK-059's
/// territory) this becomes a bank, exactly as `LiveNotes` is.
#[derive(Debug)]
pub struct NoteCapture {
    /// The waiting notes.
    slots: Box<[Slot]>,
    /// Where the next push goes. ⛔ The audio thread's.
    head: AtomicUsize,
    /// Where the next drain reads. ⛔ The seam's.
    tail: AtomicUsize,
    /// ⛔ How many have been lost for want of room, ever.
    dropped: AtomicU32,
}

impl Default for NoteCapture {
    fn default() -> Self {
        Self::new()
    }
}

impl NoteCapture {
    /// An empty capture. ⛔ Off the audio thread — this allocates.
    #[must_use]
    pub fn new() -> Self {
        Self {
            slots: (0..MAX_CAPTURED)
                .map(|_| Slot {
                    at: AtomicU64::new(0),
                    word: AtomicU32::new(0),
                })
                .collect(),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            dropped: AtomicU32::new(0),
        }
    }

    /// ⛔ **Keep one note.** The audio thread's call. Answers `false` when there
    /// was no room.
    ///
    /// ⚠ **The answer is not decoration** — see [`Self::dropped`].
    pub fn push(&self, note: CapturedNote) -> bool {
        let word = pack(note.message);
        if word == 0 {
            // ⚠ Not a note. Refused rather than stored as a tag the drain would
            // have to skip.
            return false;
        }
        let head = self.head.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Acquire);
        if head.wrapping_sub(tail) >= MAX_CAPTURED {
            self.dropped.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        let slot = &self.slots[head % MAX_CAPTURED];
        // ⛔ **Position first, message second.** The message is what the reader
        // tests, so writing it last is what makes a visible message imply a
        // written position.
        slot.at.store(note.at_subtick, Ordering::Relaxed);
        slot.word.store(word, Ordering::Release);
        self.head.store(head.wrapping_add(1), Ordering::Release);
        true
    }

    /// ⛔ **Take everything waiting.** The seam's call, on Stop.
    ///
    /// ⚠ Allocates its answer, which is correct here: this runs on the thread
    /// that is about to build a clip and commit an `Operation`.
    #[must_use]
    pub fn drain(&self) -> Vec<CapturedNote> {
        let head = self.head.load(Ordering::Acquire);
        let mut tail = self.tail.load(Ordering::Relaxed);
        let mut out = Vec::with_capacity(head.wrapping_sub(tail));
        while tail != head {
            let slot = &self.slots[tail % MAX_CAPTURED];
            let word = slot.word.load(Ordering::Acquire);
            if let Some(message) = unpack(word) {
                out.push(CapturedNote {
                    at_subtick: slot.at.load(Ordering::Relaxed),
                    message,
                });
            }
            tail = tail.wrapping_add(1);
        }
        self.tail.store(tail, Ordering::Release);
        out
    }

    /// How many notes are waiting.
    #[must_use]
    pub fn len(&self) -> usize {
        self.head
            .load(Ordering::Acquire)
            .wrapping_sub(self.tail.load(Ordering::Acquire))
    }

    /// Whether none are.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// ⛔ How many have been lost for want of room, ever.
    ///
    /// ⚠ **Never reset by [`Self::clear`].** A counter that resets each take can
    /// only ever report "none this take", which is the answer on every take
    /// including the ones that lost something.
    #[must_use]
    pub fn dropped(&self) -> u32 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// ⛔ **Forget everything waiting.**
    ///
    /// ⚠ Called when a take OPENS, not when it closes: a producer who rolled the
    /// transport before pressing Record has notes in here that belong to no
    /// take, and starting one must not sweep them into it.
    pub fn clear(&self) {
        let head = self.head.load(Ordering::Acquire);
        self.tail.store(head, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(note: u8) -> Message {
        Message::NoteOn {
            note,
            velocity: 100,
        }
    }

    #[test]
    fn a_note_comes_back_where_it_went_in() {
        let capture = NoteCapture::new();
        assert!(capture.push(CapturedNote {
            at_subtick: 4_800,
            message: on(60),
        }));

        let out = capture.drain();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].at_subtick, 4_800);
        assert_eq!(out[0].message, on(60));
    }

    /// ⛔ **THE POSITION IS THE POINT.**
    ///
    /// ⚠ A ring of bare messages would put every note of a take at the same
    /// instant — the block a note arrives in is up to 8192 frames wide and a bar
    /// is not.
    #[test]
    fn every_note_keeps_its_own_position() {
        let capture = NoteCapture::new();
        for (at, note) in [(0_u64, 60_u8), (960, 64), (1_920, 67)] {
            assert!(capture.push(CapturedNote {
                at_subtick: at,
                message: on(note),
            }));
        }
        let out = capture.drain();
        let positions: Vec<u64> = out.iter().map(|note| note.at_subtick).collect();
        assert_eq!(positions, vec![0, 960, 1_920]);
    }

    #[test]
    fn draining_twice_does_not_repeat_a_take() {
        let capture = NoteCapture::new();
        capture.push(CapturedNote {
            at_subtick: 0,
            message: on(60),
        });
        assert_eq!(capture.drain().len(), 1);
        assert!(capture.drain().is_empty());
    }

    /// ⛔ **A FULL RING REFUSES AND COUNTS**, and never overwrites a take's
    /// beginning with its end.
    #[test]
    fn a_full_capture_counts_what_it_refused() {
        let capture = NoteCapture::new();
        for _ in 0..MAX_CAPTURED {
            assert!(capture.push(CapturedNote {
                at_subtick: 0,
                message: on(60),
            }));
        }
        assert!(!capture.push(CapturedNote {
            at_subtick: 0,
            message: on(61),
        }));
        assert_eq!(capture.dropped(), 1);
        // ⛔ And the first note is still the first: a ring that overwrote would
        // silently keep the END of a take and throw away its beginning.
        assert_eq!(capture.drain().len(), MAX_CAPTURED);
    }

    /// ⚠ Control changes and pitch bend are not notes.
    #[test]
    fn something_that_is_not_a_note_is_refused_rather_than_stored() {
        let capture = NoteCapture::new();
        assert!(!capture.push(CapturedNote {
            at_subtick: 0,
            message: Message::PitchBend { semitones: 0.0 },
        }));
        assert!(capture.is_empty());
    }

    /// ⛔ **CLEARING IS FOR THE START OF A TAKE.**
    ///
    /// ⚠ A producer who rolled the transport before pressing Record has notes in
    /// here that belong to no take, and opening one must not sweep them in.
    #[test]
    fn clearing_drops_what_belonged_to_no_take() {
        let capture = NoteCapture::new();
        capture.push(CapturedNote {
            at_subtick: 0,
            message: on(60),
        });
        capture.clear();
        assert!(capture.drain().is_empty());
    }

    /// ⚠ The drop counter survives a clear, because a counter that resets each
    /// take can only ever report "none this take".
    #[test]
    fn the_drop_count_outlives_a_take() {
        let capture = NoteCapture::new();
        for _ in 0..=MAX_CAPTURED {
            capture.push(CapturedNote {
                at_subtick: 0,
                message: on(60),
            });
        }
        assert_eq!(capture.dropped(), 1);
        capture.clear();
        assert_eq!(capture.dropped(), 1);
    }
}
