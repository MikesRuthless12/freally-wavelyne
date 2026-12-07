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
//! # What is at the end of it
//!
//! ⛔ **An instrument.** Since Phase 7 the graph's `NodeKind::Instrument` drains
//! each track's ring and hands the events to the instrument on that strip, which
//! is what a producer hears. ⚠ The ring also keeps the count of notes that are
//! sounding — real state, drained even from a track with no instrument on it,
//! and the only thing that can prove the stream is alive. A ring nobody drains
//! is trap 10 with a lock-free queue in front of it.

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

/// ⛔⛔ **AN EVENT THAT BELONGS TO WHATEVER PASS IS PLAYING** — R1 (review
/// item 1). See [`NoteRing::push_lap`].
///
/// ⚠ What [`NoteRing::push`] stamps, and what [`NoteRing::drain_until`]
/// drains as: a caller that knows nothing of loops — a bounce, a test, the
/// worker before it has followed a transport — keeps exactly the behaviour it
/// had.
pub const ANY_LAP: u64 = u64::MAX;

/// ⛔ **One thing that happens to a note, at a TIMELINE frame.**
///
/// ⛔ **[`Message`] is the shared type, and that is the point.** The live
/// keyboard path and this one carry the same messages, so an instrument in
/// Phase 7 has ONE input rather than two that can disagree about what a
/// note-on with velocity zero means. What differs is only *when*: a keyboard's
/// event is a frame inside the block it arrived in, and a scheduled one is a
/// frame on the timeline, because the worker knew the tempo map and the
/// callback does not.
#[derive(Debug, Clone, Copy)]
pub struct NoteEvent {
    /// ⛔ **Where it happens on the musical timeline, in subticks.**
    ///
    /// ⚠ See the module note for why subticks rather than frames.
    pub at_subtick: u64,
    /// What happens. ⚠ Already transposed by the clip's placement.
    pub message: Message,
    /// ⛔⛔ **Which note of the song this is** — [`note_tag`] of its clip and its note, or
    /// [`NO_TAG`]. The ring keeps the tag of each note it has down, and that is what the Sheets
    /// reader follows: the notes the engine is actually playing, never a tick or a tempo (Avid
    /// US 7,790,975 B2; the owner's "Follow the played notes", 2026-12-06).
    pub tag: u64,
}

/// ⛔ **Two events are equal when they happen at the same moment and say the same thing**: the
/// tag names which note of the song it is, not what happens, so it is left out — an event the
/// worker tags is still the note-on a test or a peer expects.
impl PartialEq for NoteEvent {
    fn eq(&self, other: &Self) -> bool {
        self.at_subtick == other.at_subtick && self.message == other.message
    }
}

/// No note of the song: a key played by hand, a release, a wheel.
pub const NO_TAG: u64 = 0;

/// ⛔ **The one tag of a note of the song**: FNV-1a over its clip's id and its own, kept to
/// 53 bits so the page holds it exactly as a number, and never [`NO_TAG`]. ⛔ The worker tags
/// what it plays and the sheet tags what it engraves with this same function, so a note the
/// engine plays is found on the sheet by its identity alone.
#[must_use]
pub fn note_tag(clip: &[u8], note: &[u8]) -> u64 {
    const MASK: u64 = (1 << 53) - 1;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in clip.iter().chain(note) {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    (hash & MASK).max(1)
}

impl NoteEvent {
    /// A note beginning, centred and in tune.
    #[must_use]
    pub fn on(at_subtick: u64, note: u8, velocity: u8) -> Self {
        Self::on_with(at_subtick, note, velocity, 0, 0)
    }

    /// ⛔ **A note beginning at its own pan and fine pitch** — TASK-398C, a
    /// step's `pan` (percent) and `fine` (cents), on its note-on: see
    /// [`Message::NoteOn`].
    #[must_use]
    pub fn on_with(at_subtick: u64, note: u8, velocity: u8, pan: i8, fine: i8) -> Self {
        Self {
            at_subtick,
            message: Message::NoteOn {
                note: note.min(MAX_PITCH),
                velocity: velocity.min(MAX_PITCH),
                pan,
                fine,
            },
            tag: NO_TAG,
        }
    }

    /// A note ending.
    #[must_use]
    pub fn off(at_subtick: u64, note: u8) -> Self {
        Self::off_with(at_subtick, note, 0)
    }

    /// ⛔ **A note ending at its own release velocity** — TASK-437T: see
    /// [`Message::NoteOff`]. ⚠ 0 is the release nobody gave.
    #[must_use]
    pub fn off_with(at_subtick: u64, note: u8, velocity: u8) -> Self {
        Self {
            at_subtick,
            message: Message::NoteOff {
                note: note.min(MAX_PITCH),
                velocity: velocity.min(MAX_PITCH),
            },
            tag: NO_TAG,
        }
    }

    /// ⛔ This event as the note of the song `tag` names — see [`note_tag`].
    #[must_use]
    pub const fn tagged(mut self, tag: u64) -> Self {
        self.tag = tag;
        self
    }

    /// Everything off, at a frame.
    #[must_use]
    pub fn all_off(at_subtick: u64) -> Self {
        Self {
            at_subtick,
            message: Message::AllNotesOff,
            tag: NO_TAG,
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
    /// ⛔⛔ **WHICH PASS OF THE LOOP EACH EVENT BELONGS TO** — R1 (review
    /// item 1), beside `frames` and `words`.
    ///
    /// ▶ The worker has to push the loop's START before the transport wraps to
    /// it — pushed after, the first notes of every repeat are late or gone —
    /// and those events have SMALLER subticks than the pre-wrap ones queued in
    /// front of them. By subtick alone the pre-wrap drain would take them early
    /// and the post-wrap drain could never reach past the pre-wrap leftovers.
    /// So each event names its pass — the transport's own count of wraps,
    /// `Transport::laps` — and a span drains only its own: an earlier pass is
    /// over and skipped, a later one waits. See [`Self::drain_lap`].
    laps: Box<[AtomicU64]>,
    /// ⛔⛔ **PITCHES OWED A NOTE-OFF** — R1 (review item 8), a bitmap like
    /// `down`.
    ///
    /// ▶ A seek, a loop wrap and a rolling locate each leave the notes the
    /// ARRANGEMENT started without their offs, and CRPA4 answered with an
    /// all-notes-off — which also cut every key the producer was holding on the
    /// keyboard or a MIDI port, on every wrap of a loop. Those pitches are
    /// released by name instead, from what this ring itself had down; the
    /// all-off is kept for Stop. See [`Self::release`].
    releasing: [AtomicU32; 4],
    /// Each event's [`NoteEvent::tag`], beside `frames` and `words`.
    tags: Box<[AtomicU64]>,
    /// ⛔⛔ **The tag of the note down at each pitch** ([`NO_TAG`] when none, or when the note
    /// is not the song's) — what the Sheets reader underlines. ⚠ Written by the callback as it
    /// applies an event, read by the page's poll: a snapshot, never a queue.
    held: Box<[AtomicU64]>,
    /// The last note of the song this ring started, and how many it has started: the page
    /// turns once the last note of its page has started.
    last: AtomicU64,
    starts: AtomicU64,
}

impl NoteRing {
    /// An empty ring. ⛔ Off the audio thread.
    #[must_use]
    pub fn new() -> Self {
        let mut frames = Vec::with_capacity(RING_EVENTS);
        frames.resize_with(RING_EVENTS, || AtomicU64::new(0));
        let mut words = Vec::with_capacity(RING_EVENTS);
        words.resize_with(RING_EVENTS, || AtomicU64::new(0));
        let mut laps = Vec::with_capacity(RING_EVENTS);
        laps.resize_with(RING_EVENTS, || AtomicU64::new(ANY_LAP));
        let mut tags = Vec::with_capacity(RING_EVENTS);
        tags.resize_with(RING_EVENTS, || AtomicU64::new(NO_TAG));
        let mut held = Vec::with_capacity(usize::from(MAX_PITCH) + 1);
        held.resize_with(usize::from(MAX_PITCH) + 1, || AtomicU64::new(NO_TAG));
        Self {
            tags: tags.into_boxed_slice(),
            held: held.into_boxed_slice(),
            last: AtomicU64::new(NO_TAG),
            starts: AtomicU64::new(0),
            frames: frames.into_boxed_slice(),
            words: words.into_boxed_slice(),
            laps: laps.into_boxed_slice(),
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
            releasing: [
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
    ///
    /// ⚠ Stamped [`ANY_LAP`]: they belong to whatever pass is playing.
    pub fn push(&self, events: &[NoteEvent]) -> usize {
        self.push_lap(events, ANY_LAP)
    }

    /// ⛔⛔ **Pushes events that belong to one pass of the loop** — R1 (review
    /// item 1). `lap` is the transport's count of wraps at that pass
    /// (`Transport::laps`), or [`ANY_LAP`].
    ///
    /// ⚠ Within one call the events are in subtick order; across calls the
    /// passes must not go backwards. The worker keeps both.
    pub fn push_lap(&self, events: &[NoteEvent], lap: u64) -> usize {
        let write = self.write.load(Ordering::Relaxed);
        let read = self.read.load(Ordering::Acquire);
        let room = RING_EVENTS - (write - read).min(RING_EVENTS);
        let taken = events.len().min(room);
        for (at, event) in events.iter().take(taken).enumerate() {
            let slot = (write + at) & self.mask;
            self.frames[slot].store(event.at_subtick, Ordering::Relaxed);
            // ⚠ Stored before the `Release` of the cursor, like the other two.
            self.laps[slot].store(lap, Ordering::Relaxed);
            self.tags[slot].store(event.tag, Ordering::Relaxed);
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
    ///
    /// ⚠ **After a seek, what the ring had down is released first** — CRPA4,
    /// by pitch since R1; see [`Self::drain_lap`].
    pub fn drain_until(&self, until_subtick: u64, out: &mut [NoteEvent]) -> usize {
        self.drain_lap(until_subtick, ANY_LAP, out)
    }

    /// ⛔⛔ **Takes every event of pass `lap` up to `until_subtick`** — R1
    /// (review item 1). ⚠ The callback only.
    ///
    /// An event of an EARLIER pass is skipped: that pass is over, and the wrap
    /// that ended it released whatever it left sounding. An event of a LATER
    /// pass waits, whatever its subtick. [`ANY_LAP`] on either side matches
    /// everything.
    ///
    /// ⚠ **Any note-offs owed come first**, at subtick 0 — before any span, so
    /// frame 0 — see [`Self::release`]. A seek owes one for every pitch the
    /// ring had down.
    pub fn drain_lap(&self, until_subtick: u64, lap: u64, out: &mut [NoteEvent]) -> usize {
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
            // ⛔⛔ **AND THE INSTRUMENT IS TOLD** — CRPA4. ▶ Clearing this
            // ring's count reached no voice, so the voices a seek abandoned
            // kept ringing. ⛔ R1 (review item 8): told BY PITCH, not with an
            // all-off, which also cut the keys the producer was holding.
            self.release();
        }
        let mut taken = self.emit_releases(out);

        let write = self.write.load(Ordering::Acquire);
        let mut read = self.read.load(Ordering::Relaxed);
        while read < write && taken < out.len() {
            let slot = read & self.mask;
            let belongs = self.laps[slot].load(Ordering::Relaxed);
            if lap != ANY_LAP && belongs != ANY_LAP {
                if belongs < lap {
                    // ⚠ A pass that is over. Nothing of it sounds any more — the
                    // wrap released it — so it is stepped over, not applied.
                    read += 1;
                    continue;
                }
                if belongs > lap {
                    break;
                }
            }
            let at = self.frames[slot].load(Ordering::Relaxed);
            if at > until_subtick {
                break;
            }
            let message = unpack(self.words[slot].load(Ordering::Relaxed)).message;
            let event = NoteEvent {
                at_subtick: at,
                message,
                tag: self.tags[slot].load(Ordering::Relaxed),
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
            Message::NoteOn { note, velocity, .. } if velocity > 0 => (note, true),
            Message::NoteOn { note, .. } | Message::NoteOff { note, .. } => (note, false),
            Message::AllNotesOff => {
                self.silence();
                return;
            }
            Message::Control { .. }
            | Message::PitchBend { .. }
            | Message::ChannelPressure { .. }
            | Message::NoteTimbre { .. }
            | Message::NotePressure { .. } => return,
        };
        let pitch = usize::from(note.min(MAX_PITCH));
        let (word, bit) = (pitch / 32, 1_u32 << (pitch % 32));
        // ⛔ The note of the song at this pitch now: this one, or none.
        self.held[pitch].store(if down { event.tag } else { NO_TAG }, Ordering::Relaxed);
        if down && event.tag != NO_TAG {
            self.last.store(event.tag, Ordering::Relaxed);
            self.starts.fetch_add(1, Ordering::Relaxed);
        }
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

    /// ⛔⛔ **Owes a note-off to every pitch this ring has down** — R1 (review
    /// item 8). ⚠ The callback only; the next drain writes them first.
    ///
    /// ▶ For a loop wrap and a rolling locate — `RenderPlan::set_span` — and a
    /// seek. Each leaves the notes the ARRANGEMENT started without their offs.
    /// ⛔ It releases nothing else: a key held by hand never passed through
    /// this ring, so it keeps sounding across the wrap, which is the point.
    pub fn release(&self) {
        for (down, owed) in self.down.iter().zip(&self.releasing) {
            owed.fetch_or(down.swap(0, Ordering::Relaxed), Ordering::Relaxed);
        }
        self.sounding.store(0, Ordering::Relaxed);
        self.let_go();
    }

    /// Nothing of the song is held: a release or a silence lets every tag go.
    fn let_go(&self) {
        for tag in &*self.held {
            tag.store(NO_TAG, Ordering::Relaxed);
        }
    }

    /// ⛔⛔ **The notes of the song this ring is playing**, by tag, into `out` (the page's
    /// poll; never the audio thread).
    pub fn playing(&self, out: &mut Vec<u64>) {
        for (pitch, tag) in self.held.iter().enumerate() {
            let tag = tag.load(Ordering::Relaxed);
            if tag != NO_TAG && self.is_down(u8::try_from(pitch).unwrap_or(MAX_PITCH)) {
                out.push(tag);
            }
        }
    }

    /// ⛔ **How many notes of the song this ring has started, and the last**: the page sees a
    /// note started between two polls by the count moving.
    #[must_use]
    pub fn last_started(&self) -> (u64, u64) {
        (
            self.starts.load(Ordering::Relaxed),
            self.last.load(Ordering::Relaxed),
        )
    }

    /// Writes the owed note-offs into `out`, at subtick 0, as many as fit.
    /// ⚠ What does not fit stays owed for the next drain.
    fn emit_releases(&self, out: &mut [NoteEvent]) -> usize {
        let mut written = 0;
        for (index, owed) in self.releasing.iter().enumerate() {
            let mut bits = owed.load(Ordering::Relaxed);
            while bits != 0 && written < out.len() {
                let bit = bits.trailing_zeros();
                bits &= bits - 1;
                // ⚠ Four words of 32: the pitch is at most 127.
                #[allow(clippy::cast_possible_truncation)]
                let pitch = (index * 32 + bit as usize) as u8;
                out[written] = NoteEvent::off(0, pitch);
                written += 1;
            }
            owed.store(bits, Ordering::Relaxed);
            if written >= out.len() {
                break;
            }
        }
        written
    }

    /// Everything down comes up. ⚠ See [`Message::AllNotesOff`].
    fn silence(&self) {
        for word in &self.down {
            word.store(0, Ordering::Relaxed);
        }
        self.sounding.store(0, Ordering::Relaxed);
        self.let_go();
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

    /// ⛔⛔ **WHAT THE ENGINE IS PLAYING, AS THE PAGE READS IT** — `meter://localhost/notes`
    /// (the meters' door, never `invoke`): little-endian, `u32` rings, `u32` notes playing, then
    /// each ring's `(f64 started, f64 last)` ([`NoteRing::last_started`]), then each note playing's
    /// tag as an `f64` (every tag is under 2^53, so exact). The Sheets reader underlines those and
    /// turns its page on them — the notes played, never a tick (Avid US 7,790,975 B2).
    #[must_use]
    pub fn heard(&self) -> Vec<u8> {
        let mut playing = Vec::new();
        for ring in &*self.rings {
            ring.playing(&mut playing);
        }
        let mut out = Vec::with_capacity(8 + self.rings.len() * 16 + playing.len() * 8);
        out.extend_from_slice(
            &u32::try_from(self.rings.len())
                .unwrap_or(u32::MAX)
                .to_le_bytes(),
        );
        out.extend_from_slice(
            &u32::try_from(playing.len())
                .unwrap_or(u32::MAX)
                .to_le_bytes(),
        );
        #[allow(clippy::cast_precision_loss)]
        for (started, last) in self.rings.iter().map(NoteRing::last_started) {
            out.extend_from_slice(&(started as f64).to_le_bytes());
            out.extend_from_slice(&(last as f64).to_le_bytes());
        }
        #[allow(clippy::cast_precision_loss)]
        for tag in playing {
            out.extend_from_slice(&(tag as f64).to_le_bytes());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ Step 4 (the owner's "Follow the played notes", 2026-12-06): a note of the song is held
    /// by its tag from its on to its off, and the last started stays.
    #[test]
    fn a_note_of_the_song_is_held_by_its_tag_until_its_off() {
        let ring = NoteRing::new();
        ring.push(&[
            NoteEvent::on(0, 60, 100).tagged(7),
            NoteEvent::on(0, 64, 100),
            NoteEvent::off(960, 60).tagged(7),
        ]);
        let mut out = [NoteEvent::off(0, 0); 8];
        ring.drain_until(0, &mut out);
        let mut playing = Vec::new();
        ring.playing(&mut playing);
        assert_eq!(playing, vec![7], "the hand's note is not the song's");
        assert_eq!(ring.last_started(), (1, 7));
        ring.drain_until(960, &mut out);
        playing.clear();
        ring.playing(&mut playing);
        assert!(playing.is_empty());
        assert_eq!(ring.last_started(), (1, 7), "the last started stays");
    }

    #[test]
    fn a_release_or_a_silence_lets_every_tag_go() {
        let ring = NoteRing::new();
        ring.push(&[NoteEvent::on(0, 60, 100).tagged(9)]);
        let mut out = [NoteEvent::off(0, 0); 8];
        ring.drain_until(0, &mut out);
        ring.release();
        let mut playing = Vec::new();
        ring.playing(&mut playing);
        assert!(playing.is_empty());
        ring.push(&[
            NoteEvent::on(10, 62, 100).tagged(11),
            NoteEvent::all_off(20),
        ]);
        ring.drain_until(20, &mut out);
        ring.playing(&mut playing);
        assert!(playing.is_empty());
    }

    #[test]
    fn a_tag_is_one_notes_own_and_never_none() {
        let (clip, a, b) = ([1u8; 16], [2u8; 16], [3u8; 16]);
        assert_eq!(note_tag(&clip, &a), note_tag(&clip, &a));
        assert_ne!(note_tag(&clip, &a), note_tag(&clip, &b));
        assert_ne!(
            note_tag(&a, &clip),
            note_tag(&clip, &a),
            "the clip and the note are not interchangeable"
        );
        for tag in [note_tag(&clip, &a), note_tag(&[], &[])] {
            assert_ne!(tag, NO_TAG);
            assert!(tag < 1 << 53, "the page holds it exactly");
        }
    }

    #[test]
    fn the_bank_says_what_it_plays_as_the_page_reads_it() {
        let bank = NoteBank::new(2);
        bank.ring(1)
            .unwrap()
            .push(&[NoteEvent::on(0, 60, 100).tagged(5)]);
        let mut out = [NoteEvent::off(0, 0); 8];
        bank.ring(1).unwrap().drain_until(0, &mut out);
        let bytes = bank.heard();
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let real = |at: usize| f64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());
        assert_eq!((word(0), word(4)), (2, 1));
        assert_eq!((real(8), real(16)), (0.0, 0.0));
        assert_eq!((real(24), real(32)), (1.0, 5.0));
        assert!((real(40) - 5.0).abs() < f64::EPSILON);
        assert_eq!(bytes.len(), 48);
    }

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
        // ⛔ CRPA4: a release leads, so the INSTRUMENT drops the abandoned
        // voice too — the counters alone did not reach it. ⚠ R1 (review item
        // 8): by PITCH, not an all-off — this assertion expected
        // `AllNotesOff`, which also cut every key held by hand.
        assert_eq!(ring.drain_until(10, &mut out), 2);
        assert_eq!(
            out[0],
            off(0, 60),
            "a seek did not tell the instrument to let go of what it was playing"
        );
        assert_eq!(
            note_of(out[1]),
            Some(72),
            "the abandoned events were played"
        );
        assert_eq!(ring.sounding(), 1, "the old note is still sounding");
        assert!(!ring.is_down(60));
        assert!(ring.is_down(72));
    }

    /// ⛔⛔ **R1 (review item 1) — AN EVENT OF A LATER PASS WAITS FOR ITS PASS,
    /// AND ONE OF A PASS THAT IS OVER IS STEPPED OVER.**
    ///
    /// ▶ The loop start is pushed before the wrap reaches it, behind the end of
    /// the pass still playing — so its subticks are SMALLER than the events in
    /// front of it. By subtick alone the pre-wrap drain would take it early.
    #[test]
    fn an_event_of_a_later_pass_waits_for_its_pass() {
        let ring = NoteRing::new();
        let mut out = [on(0, 0); 8];
        ring.push_lap(&[on(900, 60), off(950, 60)], 4);
        ring.push_lap(&[on(10, 62)], 5);
        // Pass 4, to its end: the loop start's note is ahead of it, not due.
        assert_eq!(ring.drain_lap(999, 4, &mut out), 2);
        assert_eq!(
            ring.drain_lap(999, 4, &mut out),
            0,
            "the next pass played early"
        );
        // Pass 5 begins: its note is due.
        assert_eq!(ring.drain_lap(20, 5, &mut out), 1);
        assert_eq!(out[0], on(10, 62));

        // ⚠ A pass the transport has already left is stepped over, and never
        // struck.
        ring.push_lap(&[on(900, 64)], 5);
        ring.push_lap(&[on(30, 65)], 6);
        assert_eq!(ring.drain_lap(40, 6, &mut out), 1);
        assert_eq!(out[0], on(30, 65));
        assert!(!ring.is_down(64), "a note from a pass that is over sounded");
    }

    /// ⛔⛔ **R1 (review item 8) — A RELEASE LETS GO OF WHAT THE RING HAD DOWN,
    /// BY PITCH, AND OF NOTHING ELSE.**
    #[test]
    fn a_release_lets_go_of_what_the_ring_had_down_by_pitch() {
        let ring = NoteRing::new();
        let mut out = [on(0, 0); 8];
        ring.push(&[on(0, 60), on(0, 64), on(0, 67)]);
        assert_eq!(ring.drain_until(10, &mut out), 3);
        ring.release();
        assert_eq!(ring.sounding(), 0);
        // ⚠ Two at a time: what does not fit is still owed next time.
        let mut two = [on(0, 0); 2];
        assert_eq!(ring.drain_until(20, &mut two), 2);
        assert_eq!(two, [off(0, 60), off(0, 64)]);
        assert_eq!(ring.drain_until(30, &mut two), 1);
        assert_eq!(two[0], off(0, 67));
        assert_eq!(
            ring.drain_until(40, &mut two),
            0,
            "a release was owed twice"
        );
    }

    #[test]
    fn a_ring_with_no_room_still_seeks_without_panicking() {
        // ⚠ The all-off takes the first slot; a caller that handed an empty
        // buffer gets nothing rather than an index past the end.
        let ring = NoteRing::new();
        ring.push(&[on(0, 60)]);
        ring.seek();
        assert_eq!(ring.drain_until(10, &mut []), 0);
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
