//! ⛔ **The MIDI note stream** — the half of TASK-053A that was carried.
//!
//! TASK-053A split audio from MIDI and said why: *"An audio clip needs only a
//! sample player … A MIDI clip cannot sound without an instrument, and the stock
//! instruments are TASK-076–TASK-079 in Phase 7. So this task builds the **note
//! stream** — the scheduler emitting a clip's notes, transposed by the
//! placement, into the track's chain — and Phase 7 puts something at the end of
//! it. Building the note stream now is what stops Phase 7 discovering it needs a
//! scheduler as well as a synth."*
//!
//! It was not built. `playback.rs` had no `ClipContent::Midi` arm at all, so a
//! MIDI clip a producer had drawn, saved and undone reached nothing whatsoever.
//!
//! # The shape, and why it is the sample player's
//!
//! ```text
//!   wavelyne-app (the worker)                    wavelyne-audio (the callback)
//!   ──────────────────────                    ──────────────────────────
//!   walks the clips under the                 drains the events inside the
//!   project's lock and pushes  ──────────▶    span it is rendering, and
//!   NoteEvents in SUBTICKS                    hands them to what plays them
//! ```
//!
//! ⛔ **KEYED IN SUBTICKS, NOT IN FRAMES**, and that is the decision worth
//! knowing. The sample player's ring is a stream of audio and has to be in
//! frames; a note is an event on the *musical* timeline, and the callback
//! already knows where it is in subticks — `RenderPlan::set_span` pushes exactly
//! that in, per span, for automation. Keying in frames would mean the worker
//! walking the tempo map for every note and the callback holding a second copy
//! of it to place them; keying in subticks means neither, and a tempo change
//! between the push and the block cannot move a note off its beat.
//!
//! ⚠ **A loop that wraps mid-block is two spans**, and the events for each
//! are drained with that span — which is why the mechanism is the span's rather
//! than the block's.
//!
//! ⚠ **Single producer, single consumer**, exactly like `PlayRing`: the worker
//! is the only caller of [`NoteRing::push`], the callback the only caller of
//! [`NoteRing::drain_until`].
//!
//! # What is at the end of it today
//!
//! ⛔ **Nothing that makes a sound, and that is the plan.** Phase 7's
//! instruments are what a producer will hear. What this does today is keep the
//! count of notes that are sounding — which is real state, is what an instrument
//! will voice, and is the only thing that can prove the stream is alive. ⚠ A
//! ring nobody drains is trap 10 with a lock-free queue in front of it.

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

use crate::midi::{pack, unpack, Event, Message};

/// How many events one track's ring holds.
///
/// ⚠ A power of two, so the wrap is a mask rather than a modulo. 4 096 is a
/// dense bar of drums many times over, and the worker reads ahead by well under
/// a second — a ring that overflowed would drop notes, which is why
/// [`NoteRing::dropped`] exists and is never smoothed.
pub const RING_EVENTS: usize = 1 << 12;

/// ⛔ **The highest note number MIDI has.**
pub const MAX_PITCH: u8 = 127;

/// ⛔ **One thing that happens to a note, at a TIMELINE frame.**
///
/// ⛔ **[`Message`] is the shared type, and that is the point.** The live
/// keyboard path and this one carry the same messages, so an instrument in
/// Phase 7 has ONE input rather than two that can disagree about what a
/// note-on with velocity zero means. What differs is only *when*: a keyboard's
/// event is a frame inside the block it arrived in, and a scheduled one is a
/// frame on the timeline, because the worker knew the tempo map and the
/// callback does not.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteEvent {
    /// ⛔ **Where it happens on the musical timeline, in subticks.**
    ///
    /// ⚠ See the module note for why subticks rather than frames.
    pub at_subtick: u64,
    /// What happens. ⚠ Already transposed by the clip's placement.
    pub message: Message,
}

impl NoteEvent {
    /// A note beginning.
    #[must_use]
    pub fn on(at_subtick: u64, note: u8, velocity: u8) -> Self {
        Self {
            at_subtick,
            message: Message::NoteOn {
                note: note.min(MAX_PITCH),
                velocity: velocity.min(MAX_PITCH),
            },
        }
    }

    /// A note ending.
    #[must_use]
    pub fn off(at_subtick: u64, note: u8) -> Self {
        Self {
            at_subtick,
            message: Message::NoteOff {
                note: note.min(MAX_PITCH),
                velocity: 0,
            },
        }
    }

    /// Everything off, at a frame.
    #[must_use]
    pub fn all_off(at_subtick: u64) -> Self {
        Self {
            at_subtick,
            message: Message::AllNotesOff,
        }
    }
}

/// One track's note stream.
///
/// ⛔ **Single producer, single consumer**, like [`crate::player::PlayRing`].
/// The worker is the only caller of [`Self::push`] and [`Self::seek`]; the
/// callback is the only caller of [`Self::drain_until`].
#[derive(Debug)]
pub struct NoteRing {
    /// When each event happens.
    frames: Box<[AtomicU64]>,
    /// What each event is, as `midi::pack` encodes it.
    ///
    /// ⚠ **Sixty-four bits, not thirty-two.** `pack` puts the kind above the
    /// payload — a `u32` slot keeps the note and the velocity and throws the
    /// kind away, so every note-on comes back as a note-off. Written that way
    /// first, and `what_goes_in_comes_out_in_order` said so on the first run.
    ///
    /// ⚠ **Two atomics per event is safe here** and for the reason
    /// `player.rs` gives: both are stored before the `Release` store of the
    /// write cursor, so a slot the reader can see has both halves in it.
    words: Box<[AtomicU64]>,
    /// Capacity − 1, used as a mask.
    mask: usize,
    /// Monotonic write cursor. ⚠ The worker's.
    write: AtomicUsize,
    /// Monotonic read cursor. ⚠ The callback's.
    read: AtomicUsize,
    /// Bumped when the worker abandons what it has written — see `player.rs`.
    generation: AtomicU64,
    /// The write cursor the current generation begins at.
    seek_at: AtomicUsize,
    /// The generation the callback has caught up to. ⚠ The callback's.
    seen: AtomicU64,
    /// ⛔ Events the ring had no room for. ⚠ Never smoothed.
    dropped: AtomicU64,
    /// ⛔ **How many notes are sounding**, maintained by the callback.
    ///
    /// ⚠ **This is the only thing that proves the stream is alive** until Phase
    /// 7's instruments are at the end of it — see the module note.
    sounding: AtomicU32,
    /// ⛔ Which notes are down, as a bitmap of 128 pitches in four words.
    ///
    /// ⚠ A bitmap rather than a counter alone, so an *off* for a note that was
    /// never on cannot drive the count negative — which is exactly what a seek
    /// mid-note would otherwise do.
    down: [AtomicU32; 4],
}

impl NoteRing {
    /// An empty ring. ⛔ Off the audio thread.
    #[must_use]
    pub fn new() -> Self {
        let mut frames = Vec::with_capacity(RING_EVENTS);
        frames.resize_with(RING_EVENTS, || AtomicU64::new(0));
        let mut words = Vec::with_capacity(RING_EVENTS);
        words.resize_with(RING_EVENTS, || AtomicU64::new(0));
        Self {
            frames: frames.into_boxed_slice(),
            words: words.into_boxed_slice(),
            mask: RING_EVENTS - 1,
            write: AtomicUsize::new(0),
            read: AtomicUsize::new(0),
            generation: AtomicU64::new(0),
            seek_at: AtomicUsize::new(0),
            seen: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
            sounding: AtomicU32::new(0),
            down: [
                AtomicU32::new(0),
                AtomicU32::new(0),
                AtomicU32::new(0),
                AtomicU32::new(0),
            ],
        }
    }

    /// ⛔ **Pushes events, in frame order.** ⚠ The worker only.
    ///
    /// Returns how many were taken; fewer means the ring was full, which is
    /// counted by [`Self::dropped`] rather than hidden.
    pub fn push(&self, events: &[NoteEvent]) -> usize {
        let write = self.write.load(Ordering::Relaxed);
        let read = self.read.load(Ordering::Acquire);
        let room = RING_EVENTS - (write - read).min(RING_EVENTS);
        let taken = events.len().min(room);
        for (at, event) in events.iter().take(taken).enumerate() {
            let slot = (write + at) & self.mask;
            self.frames[slot].store(event.at_subtick, Ordering::Relaxed);
            // ⚠ `frame: 0`, because the timeline frame rides beside the word
            // rather than inside it — `pack`'s own frame field is 32 bits and a
            // session is longer than that many frames.
            self.words[slot].store(
                pack(Event {
                    frame: 0,
                    message: event.message,
                }),
                Ordering::Relaxed,
            );
        }
        // ⚠ Release, so the callback that sees the new cursor sees the events.
        self.write.store(write + taken, Ordering::Release);
        if taken < events.len() {
            self.dropped
                .fetch_add((events.len() - taken) as u64, Ordering::Relaxed);
        }
        taken
    }

    /// ⛔ **Abandons what has been written** — the worker's half of a seek.
    ///
    /// ⚠ Nothing is cleared, exactly as in `player.rs`: clearing from the worker
    /// would race the callback reading it. The callback notices the generation
    /// and jumps its own cursor.
    pub fn seek(&self) {
        self.seek_at
            .store(self.write.load(Ordering::Relaxed), Ordering::Relaxed);
        self.generation.fetch_add(1, Ordering::Release);
    }

    /// ⛔ **Takes every event up to `until_subtick`.** ⚠ The callback only.
    ///
    /// Returns how many were written into `out`. Events past it stay for the
    /// next span, which is what keeps a note on its beat when a block covers a
    /// loop point or a tempo change.
    pub fn drain_until(&self, until_subtick: u64, out: &mut [NoteEvent]) -> usize {
        // ⛔ **A seek is one store**, and it is the first thing checked — the
        // events already in the ring are for a bar the producer has left.
        let generation = self.generation.load(Ordering::Acquire);
        if generation != self.seen.load(Ordering::Relaxed) {
            self.read
                .store(self.seek_at.load(Ordering::Relaxed), Ordering::Release);
            self.seen.store(generation, Ordering::Relaxed);
            // ⚠ **And everything sounding stops.** A note that was on when the
            // playhead moved has no *off* coming — the stuck note every DAW has
            // shipped at least once.
            self.silence();
        }

        let write = self.write.load(Ordering::Acquire);
        let mut read = self.read.load(Ordering::Relaxed);
        let mut taken = 0;
        while read < write && taken < out.len() {
            let slot = read & self.mask;
            let at = self.frames[slot].load(Ordering::Relaxed);
            if at > until_subtick {
                break;
            }
            let message = unpack(self.words[slot].load(Ordering::Relaxed)).message;
            let event = NoteEvent {
                at_subtick: at,
                message,
            };
            self.apply(event);
            out[taken] = event;
            taken += 1;
            read += 1;
        }
        self.read.store(read, Ordering::Release);
        taken
    }

    /// Keeps the sounding count in step with one event.
    fn apply(&self, event: NoteEvent) {
        let (note, down) = match event.message {
            // ⚠ **A note-on of velocity zero is a note-OFF**, and it is not an
            // edge case — see `midi::decode`. A ring that counted it as a voice
            // would leave the note sounding for ever.
            Message::NoteOn { note, velocity } if velocity > 0 => (note, true),
            Message::NoteOn { note, .. } | Message::NoteOff { note, .. } => (note, false),
            Message::AllNotesOff => {
                self.silence();
                return;
            }
            Message::Control { .. } | Message::PitchBend { .. } => return,
        };
        let pitch = usize::from(note.min(MAX_PITCH));
        let (word, bit) = (pitch / 32, 1_u32 << (pitch % 32));
        if down {
            // ⚠ **Only if it was not already down.** A pattern with two notes
            // at one pitch overlapping is legal, and counting both would leave
            // the voice sounding after the first *off*.
            if self.down[word].fetch_or(bit, Ordering::Relaxed) & bit == 0 {
                self.sounding.fetch_add(1, Ordering::Relaxed);
            }
        } else if self.down[word].fetch_and(!bit, Ordering::Relaxed) & bit != 0 {
            self.sounding.fetch_sub(1, Ordering::Relaxed);
        }
    }

    /// Everything down comes up. ⚠ See [`Message::AllNotesOff`].
    fn silence(&self) {
        for word in &self.down {
            word.store(0, Ordering::Relaxed);
        }
        self.sounding.store(0, Ordering::Relaxed);
    }

    /// ⛔ **How many notes are sounding right now.**
    #[must_use]
    pub fn sounding(&self) -> u32 {
        self.sounding.load(Ordering::Relaxed)
    }

    /// Whether one pitch is down.
    #[must_use]
    pub fn is_down(&self, pitch: u8) -> bool {
        let pitch = usize::from(pitch.min(MAX_PITCH));
        self.down[pitch / 32].load(Ordering::Relaxed) & (1 << (pitch % 32)) != 0
    }

    /// ⛔ Events the ring had no room for. ⚠ Never smoothed.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// How many events are waiting.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.write
            .load(Ordering::Acquire)
            .saturating_sub(self.read.load(Ordering::Relaxed))
    }

    /// How much room there is.
    #[must_use]
    pub fn room(&self) -> usize {
        RING_EVENTS - self.pending().min(RING_EVENTS)
    }
}

impl Default for NoteRing {
    fn default() -> Self {
        Self::new()
    }
}

/// Every track's note stream, indexed by the slot its graph node names.
///
/// ⛔ **It outlives the render plan**, exactly as [`crate::player::PlayerBank`]
/// does and for the same reason: a fader move rebuilds the plan, and a note
/// that was on must not be forgotten by the rebuild.
#[derive(Debug)]
pub struct NoteBank {
    rings: Box<[NoteRing]>,
}

impl NoteBank {
    /// A bank with `slots` streams. ⛔ Off the audio thread.
    #[must_use]
    pub fn new(slots: usize) -> Self {
        let mut rings = Vec::with_capacity(slots);
        rings.resize_with(slots, NoteRing::new);
        Self {
            rings: rings.into_boxed_slice(),
        }
    }

    /// How many streams it holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.rings.len()
    }

    /// Is it empty?
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rings.is_empty()
    }

    /// One stream. ⚠ `None` for a slot this bank does not have.
    #[must_use]
    pub fn ring(&self, slot: usize) -> Option<&NoteRing> {
        self.rings.get(slot)
    }

    /// How many notes are sounding on one track.
    #[must_use]
    pub fn sounding(&self, slot: usize) -> u32 {
        self.rings.get(slot).map_or(0, NoteRing::sounding)
    }

    /// Abandons every stream. ⚠ The worker's half of a seek, across all tracks.
    pub fn seek_all(&self) {
        for ring in &self.rings {
            ring.seek();
        }
    }

    /// ⛔ Every event dropped since the bank was made, across every track.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.rings.iter().map(NoteRing::dropped).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(at: u64, pitch: u8) -> NoteEvent {
        NoteEvent::on(at, pitch, 100)
    }

    fn off(at: u64, pitch: u8) -> NoteEvent {
        NoteEvent::off(at, pitch)
    }

    /// The note one event names, or `None` for anything else.
    fn note_of(event: NoteEvent) -> Option<u8> {
        match event.message {
            Message::NoteOn { note, .. } | Message::NoteOff { note, .. } => Some(note),
            _ => None,
        }
    }

    #[test]
    fn what_goes_in_comes_out_in_order() {
        let ring = NoteRing::new();
        assert_eq!(ring.push(&[on(10, 60), off(20, 60)]), 2);
        let mut out = [on(0, 0); 4];
        assert_eq!(ring.drain_until(100, &mut out), 2);
        assert_eq!(out[0], on(10, 60));
        assert_eq!(out[1], off(20, 60));
    }

    #[test]
    fn an_event_after_the_block_waits_for_the_next_one() {
        // ⛔ **This is what makes a note sample-accurate rather than
        // block-accurate.** Draining everything in the ring would put every
        // note in a block at its first frame, which at 128 frames is 2.7 ms of
        // jitter on every hit — audible on anything percussive.
        let ring = NoteRing::new();
        ring.push(&[on(10, 60), on(300, 62)]);
        let mut out = [on(0, 0); 8];
        assert_eq!(ring.drain_until(128, &mut out), 1);
        assert_eq!(note_of(out[0]), Some(60));
        assert_eq!(ring.drain_until(512, &mut out), 1);
        assert_eq!(note_of(out[0]), Some(62));
    }

    #[test]
    fn the_sounding_count_follows_the_events() {
        let ring = NoteRing::new();
        let mut out = [on(0, 0); 8];
        assert_eq!(ring.sounding(), 0);

        ring.push(&[on(0, 60), on(0, 64)]);
        ring.drain_until(0, &mut out);
        assert_eq!(ring.sounding(), 2);
        assert!(ring.is_down(60));
        assert!(!ring.is_down(61));

        ring.push(&[off(10, 60)]);
        ring.drain_until(10, &mut out);
        assert_eq!(ring.sounding(), 1);
        assert!(!ring.is_down(60));
    }

    #[test]
    fn one_pitch_twice_over_does_not_count_twice() {
        // ⛔ **A pattern with two notes at one pitch overlapping is legal**, and
        // counting both would leave the voice sounding after the first *off* —
        // a note that never stops, which is the bug every DAW has shipped once.
        let ring = NoteRing::new();
        let mut out = [on(0, 0); 8];
        ring.push(&[on(0, 60), on(5, 60), off(10, 60)]);
        ring.drain_until(20, &mut out);
        assert_eq!(ring.sounding(), 0);
    }

    #[test]
    fn an_off_for_a_note_that_was_never_on_changes_nothing() {
        // ⚠ Which is what a seek into the middle of a note produces. Without
        // the bitmap this drives the count below zero, and an unsigned counter
        // below zero is four billion voices.
        let ring = NoteRing::new();
        let mut out = [on(0, 0); 8];
        ring.push(&[off(0, 60)]);
        ring.drain_until(10, &mut out);
        assert_eq!(ring.sounding(), 0);
    }

    #[test]
    fn everything_stops_on_an_all_off() {
        let ring = NoteRing::new();
        let mut out = [on(0, 0); 8];
        ring.push(&[on(0, 60), on(0, 62), NoteEvent::all_off(5)]);
        ring.drain_until(10, &mut out);
        assert_eq!(ring.sounding(), 0);
        assert!(!ring.is_down(62));
    }

    #[test]
    fn a_seek_abandons_the_events_and_silences_what_was_sounding() {
        // ⛔ **The stuck note.** A note that was on when the playhead moved has
        // no *off* coming: the events that carried it are for a bar the producer
        // has left.
        let ring = NoteRing::new();
        let mut out = [on(0, 0); 8];
        ring.push(&[on(0, 60)]);
        ring.drain_until(10, &mut out);
        assert_eq!(ring.sounding(), 1);

        ring.push(&[off(1_000, 60)]);
        ring.seek();
        ring.push(&[on(0, 72)]);
        assert_eq!(ring.drain_until(10, &mut out), 1);
        assert_eq!(
            note_of(out[0]),
            Some(72),
            "the abandoned events were played"
        );
        assert_eq!(ring.sounding(), 1, "the old note is still sounding");
        assert!(!ring.is_down(60));
        assert!(ring.is_down(72));
    }

    #[test]
    fn every_field_survives_the_round_trip() {
        // ⚠ The event is packed into one word beside its frame. A field that
        // lost its top bits would be a velocity that quietly wrapped.
        let ring = NoteRing::new();
        let event = NoteEvent::on(1_234_567_890, 127, 127);
        ring.push(&[event]);
        let mut out = [on(0, 0); 2];
        assert_eq!(ring.drain_until(u64::MAX, &mut out), 1);
        assert_eq!(out[0], event);
    }

    #[test]
    fn a_full_ring_takes_what_fits_and_says_so() {
        // ⛔ Never smoothed: a dropped note is a note a producer wrote and did
        // not hear, and this number is how anybody finds out.
        let ring = NoteRing::new();
        let full: Vec<NoteEvent> = (0..RING_EVENTS + 10).map(|at| on(at as u64, 60)).collect();
        assert_eq!(ring.push(&full), RING_EVENTS);
        assert_eq!(ring.dropped(), 10);
        assert_eq!(ring.room(), 0);
    }

    #[test]
    fn a_bank_answers_for_a_slot_it_does_not_have() {
        // ⚠ A plan built against a larger project asks for a slot that is not
        // there; it must render silence rather than panic.
        let bank = NoteBank::new(2);
        assert!(bank.ring(9).is_none());
        assert_eq!(bank.sounding(9), 0);
        assert_eq!(bank.len(), 2);
        assert!(!bank.is_empty());
    }
}
