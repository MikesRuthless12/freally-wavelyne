//! Clip playback: the ring a worker fills and the audio thread drains.
//!
//! ⛔ **A clip's samples come off a disk, and the audio thread may not touch
//! one.** Opening a file, seeking in it and waiting on it are all three of the
//! things Build Philosophy § 3 forbids in the callback — so the callback does
//! none of them. A worker thread reads ahead through
//! [`wavelyne_explorer::stream::Source`] and pushes into one of these rings; the
//! callback pops what it needs and, if the ring has run dry, renders silence and
//! says so. **A file read in the callback is the single worst thing that could
//! be added to this codebase.**
//!
//! ⛔ **The worker also does the mixing-down, the clip gain and the fades.** Not
//! for tidiness: every one of those is a multiply the callback would otherwise
//! do per sample, and all three are known off-thread. What crosses is finished
//! audio, so the callback's whole job is a copy.
//!
//! ⛔ **INTERLEAVED STEREO per ring, since the graph grew a second lane.**
//!
//! ▶ This module said "mono per ring, because the graph is mono per node" from
//! Phase 4 until Phase 7, and the consequence was not a limitation in a comment:
//! **every stereo audio file in Wavelyne played in mono**, averaged to one channel
//! by the worker before it ever reached the graph. A producer could import a
//! stereo bounce, hear it, look at a stereo waveform, and be listening to a
//! centre sum. Nothing failed and nothing said so.
//!
//! ⚠ **Interleaved here, planar in the graph**, and the difference is on
//! purpose. A ring is a *stream* and a stream has one cursor; two planar halves
//! in one ring would be two regions that can disagree about how much is
//! buffered, and a seek would have to abandon both in step. A frame's pair
//! travelling together cannot come apart. A block is not a stream, so
//! [`crate::graph`] keeps its lanes separate, where every per-channel loop in it
//! and in `wavelyne_dsp` wants them; [`crate::graph::NodeKind::Player`] is the one
//! place that de-interleaves.
//!
//! ⛔ **Every count in this module is SAMPLES, never frames.** [`PlayRing::push`]
//! and [`PlayRing::pop`] count slots, and a slot is one channel of one frame.
//! A caller that means frames multiplies by [`CHANNELS`] — see the worker in
//! `wavelyne_app::playback`, where forgetting it advances the read-ahead cursor at
//! twice the speed of the audio.
//!
//! # Seeking, which is the part that is easy to get wrong
//!
//! A ring is a stream, and a playhead is not: a producer drags it and the
//! samples already buffered are suddenly for the wrong bar. Clearing the ring
//! from the worker would race the callback reading it.
//!
//! ⛔ So nothing is ever cleared. The worker **abandons** what it wrote:
//!
//! ```text
//!   worker                                   audio thread
//!   ──────                                   ────────────
//!   seek_at.store(write)                     generation != seen?
//!   generation += 1        ────────────▶       read = seek_at
//!   push(new audio)                            seen = generation
//! ```
//!
//! Only the worker writes `write`, `seek_at` and `generation`; only the callback
//! writes `read` and `seen`. Neither ever touches the other's cursor, so there
//! is no race to lose — and the callback's recovery is one store, which is what
//! it must be.
//!
//! ⛔⛔ **A seek is also STAMPED — CRPA11.** The callback keeps a clock (every
//! sample it has asked for) and the worker stamps each generation with the clock
//! value its first sample belongs at. Whatever the callback asks for between the
//! stamp and the audio arriving — the worker's lock, its disk, a dropout — is
//! dropped from the front of the new audio rather than played late. ⚠ Without
//! it every seek left the stream behind the notes by however long the worker
//! took, and a loop that re-seeked on every wrap was 10–40 ms late on every
//! repeat.

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

/// ⛔ **How many channels one ring carries, interleaved.**
///
/// ⚠ **The graph's number, not a second opinion.** A ring that carried a
/// different count than the node draining it would put one frame's right
/// channel into the next frame's left, which is not a bug that sounds like a
/// bug — it sounds like a slightly odd stereo image.
pub const CHANNELS: usize = crate::graph::CHANNELS;

/// How many samples one track's ring holds.
///
/// ⚠ 65 536 samples is 32 768 **frames**, about 680 ms at 48 kHz — long enough
/// that a worker descheduled for a moment does not drop out, short enough that a
/// seek is heard promptly and that two hundred tracks is 52 MB rather than 520.
/// ▶ It doubled when the ring went stereo, precisely so that the read-ahead in
/// *time* did not halve: a producer must not start dropping out because their
/// files gained a channel.
/// ⛔ A power of two, so the wrap is a mask rather than a modulo: a division per
/// sample on the audio thread is not free.
pub const RING_SAMPLES: usize = 1 << 16;

/// One track's playback stream.
///
/// ⛔ **Single producer, single consumer, and it is not a suggestion.** The
/// worker is the only caller of [`PlayRing::push`] and [`PlayRing::seek`]; the
/// callback is the only caller of [`PlayRing::pop`]. Two of either would both
/// claim the same slot. The types cannot express it — the ring is shared by
/// `Arc` — so it is enforced by there being exactly one caller of each.
#[derive(Debug)]
pub struct PlayRing {
    /// `f32` bits. ⚠ Not a wider slot: a sample is 32 bits and widening it
    /// doubles the memory traffic for nothing.
    slots: Box<[AtomicU32]>,
    /// Capacity − 1, used as a mask. See [`RING_SAMPLES`].
    mask: usize,
    /// Monotonic write cursor. ⚠ The worker's, and nothing else writes it.
    write: AtomicUsize,
    /// Monotonic read cursor. ⚠ The callback's, and nothing else writes it.
    read: AtomicUsize,
    /// Bumped when the worker abandons what it has written. See the module note.
    /// ⚠ A sequence lock since B-3: twice a seek, odd while one is being written
    /// ([`Self::seek_from`]); [`Self::generation`] halves it.
    generation: AtomicU64,
    /// The write cursor the current generation begins at.
    seek_at: AtomicUsize,
    /// The generation the callback has caught up to. ⚠ The callback's.
    seen: AtomicU64,
    /// ⛔ How many samples the callback wanted and the ring did not have.
    ///
    /// Never smoothed and never hidden: an underrun is a dropout a producer
    /// heard, and a number that only appears when it is bad is one nobody
    /// trusts when it is zero.
    starved: AtomicU64,
    /// ⛔ **Every sample the callback has asked for, ever.** ⚠ The callback's.
    /// See [`PlayRing::clock`].
    clock: AtomicU64,
    /// ⛔ **The callback clock the current generation's first sample belongs
    /// at.** ⚠ The worker's, written before the generation it describes.
    origin: AtomicU64,
    /// ⛔ **Samples of this generation the timeline has already passed**, still
    /// to be dropped. ⚠ The callback's.
    behind: AtomicU64,
}

impl PlayRing {
    /// A ring holding [`RING_SAMPLES`] samples.
    ///
    /// ⛔ Off the audio thread. This is the only allocation in the module.
    #[must_use]
    pub fn new() -> Self {
        let mut slots = Vec::with_capacity(RING_SAMPLES);
        slots.resize_with(RING_SAMPLES, AtomicU32::default);
        Self {
            slots: slots.into_boxed_slice(),
            mask: RING_SAMPLES - 1,
            write: AtomicUsize::new(0),
            read: AtomicUsize::new(0),
            generation: AtomicU64::new(0),
            seek_at: AtomicUsize::new(0),
            seen: AtomicU64::new(0),
            starved: AtomicU64::new(0),
            clock: AtomicU64::new(0),
            origin: AtomicU64::new(0),
            behind: AtomicU64::new(0),
        }
    }

    /// How many samples are waiting to be played.
    #[must_use]
    pub fn len(&self) -> usize {
        self.write
            .load(Ordering::Acquire)
            .wrapping_sub(self.read.load(Ordering::Acquire))
            .min(self.slots.len())
    }

    /// Is there nothing to play?
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// How much room there is for read-ahead.
    #[must_use]
    pub fn room(&self) -> usize {
        self.slots.len() - self.len()
    }

    /// ⛔ How many samples the callback wanted and did not get.
    #[must_use]
    pub fn starved(&self) -> u64 {
        self.starved.load(Ordering::Relaxed)
    }

    /// How much room there is for read-ahead, in **frames**.
    ///
    /// ⚠ Beside [`Self::room`] rather than instead of it, because the worker
    /// thinks in frames and the ring thinks in samples, and the place that
    /// conversion goes wrong is a caller doing it by hand.
    #[must_use]
    pub fn room_frames(&self) -> usize {
        self.room() / CHANNELS
    }

    /// ⛔ **Abandons everything written so far.** The worker's half of a seek.
    ///
    /// ⚠ **Nothing is cleared and no cursor of the callback's is touched.** The
    /// new generation tells the callback where the fresh audio starts, and the
    /// callback moves its own read cursor there. See the module note.
    ///
    /// ⚠ Stamped with the callback's clock NOW — the fresh audio belongs at the
    /// moment of the seek. A worker that read the playhead earlier says so with
    /// [`Self::seek_from`].
    pub fn seek(&self) {
        self.seek_from(self.clock());
    }

    /// ⛔ **The callback's clock: every sample it has ever ASKED this ring for**,
    /// delivered or not — CRPA11.
    ///
    /// ⚠ It advances exactly as the playhead does while the transport rolls,
    /// because the callback asks for one block of every stream it plays per
    /// block of the timeline. That is what makes it the ring's own measure of
    /// *when*: the worker reads it beside the playhead, and a seek stamped with
    /// it says which moment the fresh audio's first sample belongs to.
    #[must_use]
    pub fn clock(&self) -> u64 {
        self.clock.load(Ordering::Acquire)
    }

    /// ⛔⛔ **A SEEK STAMPED WITH THE MOMENT IT WAS TRUE** — CRPA11, CRAPP8.
    ///
    /// `origin` is [`Self::clock`] as it stood when the worker read the
    /// playhead this seek is going to. ▶ Between that read and the audio
    /// landing the worker takes the project's lock, plans and decodes, and the
    /// callback plays on the whole time — stale audio first, then silence. ⛔
    /// Played from its first sample, the fresh audio was late by all of that,
    /// for as long as nothing seeked again: 10–40 ms against the notes, every
    /// locate, every loop change.
    ///
    /// ⚠ **The callback makes up the difference itself**, in `pop`: whatever
    /// it has asked for since `origin` is dropped from the front of the new
    /// audio. Nothing here touches the callback's cursors — see the module note.
    pub fn seek_from(&self, origin: u64) {
        // ⛔⛔ **A SEQUENCE LOCK** (Gemini's review, B-3): odd while the stamp and the
        // cursor are written, so a callback reading between them knows it caught half
        // a seek and takes the whole one at its next block. The fence keeps the odd
        // mark ahead of the two stores.
        self.generation.fetch_add(1, Ordering::Relaxed);
        std::sync::atomic::fence(Ordering::Release);
        self.origin.store(origin, Ordering::Relaxed);
        self.seek_at
            .store(self.write.load(Ordering::Relaxed), Ordering::Relaxed);
        // ⚠ `Release` LAST, and even again: a callback that sees it sees the cursor
        // and the stamp that belong to it.
        self.generation.fetch_add(1, Ordering::Release);
    }

    /// Which generation the worker is filling: how many seeks it has made.
    ///
    /// ⚠ The sequence underneath moves twice a seek (`seek_from`), so this halves it.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire) / 2
    }

    /// Writes read-ahead. ⛔ The worker only. Returns how many were taken.
    ///
    /// ⚠ A full ring takes what fits and reports it, rather than blocking or
    /// dropping silently — the worker's next pass writes the rest.
    pub fn push(&self, samples: &[f32]) -> usize {
        let write = self.write.load(Ordering::Relaxed);
        let taken = samples.len().min(self.room());
        for (offset, sample) in samples.iter().take(taken).enumerate() {
            self.slots[(write.wrapping_add(offset)) & self.mask]
                .store(sample.to_bits(), Ordering::Relaxed);
        }
        // ⚠ `Release` after the samples, so a callback that acquires this cursor
        // sees every sample behind it.
        self.write
            .store(write.wrapping_add(taken), Ordering::Release);
        taken
    }

    /// Reads what should play now. ⛔ **The audio thread. Allocates nothing.**
    ///
    /// Returns how many samples were filled; the rest of `out` is left alone, so
    /// a caller that zeroed it first renders silence for an underrun rather than
    /// the previous block again.
    pub fn pop(&self, out: &mut [f32]) -> usize {
        let clock = self.clock.load(Ordering::Relaxed);
        // ⛔ **The seek is honoured first.** Everything before this point in the
        // ring was written for a position the producer has left.
        //
        // ⛔⛔ **AND ONLY A WHOLE ONE** (Gemini's review, B-3): the cursor and the stamp
        // are read between two reads of the sequence, and taken only if it was even and
        // did not move. Otherwise the worker is mid-seek; this block plays on and the
        // next takes it.
        let sequence = self.generation.load(Ordering::Acquire);
        if sequence.is_multiple_of(2) && sequence != self.seen.load(Ordering::Relaxed) {
            let seek_at = self.seek_at.load(Ordering::Relaxed);
            let origin = self.origin.load(Ordering::Relaxed);
            std::sync::atomic::fence(Ordering::Acquire);
            if self.generation.load(Ordering::Relaxed) == sequence {
                self.seen.store(sequence, Ordering::Relaxed);
                self.read.store(seek_at, Ordering::Release);
                // ⛔⛔ **AND THE TIME SINCE THE STAMP IS OWED** — CRPA11. Everything
                // this callback has asked for since the worker read the playhead
                // belongs to the timeline, not to the new audio's opening.
                self.behind
                    .store(clock.saturating_sub(origin), Ordering::Relaxed);
            }
        }
        // ⚠ The clock moves by what was ASKED for, underrun or not: the
        // timeline did not wait for the worker.
        self.clock
            .store(clock.wrapping_add(out.len() as u64), Ordering::Release);

        let mut read = self.read.load(Ordering::Relaxed);
        // ⛔ **A read cursor past the write cursor plays nothing** (B-3): it wrapped to the
        // whole ring and played 65,536 samples of stale audio. Only a torn read can make it.
        let ahead = self.write.load(Ordering::Acquire).wrapping_sub(read);
        let mut available = if ahead > self.slots.len() { 0 } else { ahead };

        // ⛔⛔ **WHAT THE TIMELINE HAS ALREADY PASSED IS DROPPED, NOT PLAYED
        // LATE.** After a seek it is the time the worker spent getting here;
        // after an underrun it is the dropout. Either way playing it now would
        // put this stream behind the notes and every other track for as long as
        // nothing seeked — a gap is a dropout, a delay is a mix out of time.
        // ⚠ Samples, and whole frames because every caller asks in frames.
        let behind = self.behind.load(Ordering::Relaxed);
        if behind > 0 {
            let skip = usize::try_from(behind).unwrap_or(usize::MAX).min(available);
            read = read.wrapping_add(skip);
            available -= skip;
            self.behind.store(behind - skip as u64, Ordering::Relaxed);
        }

        let taken = out.len().min(available);
        for (offset, slot) in out.iter_mut().take(taken).enumerate() {
            *slot = f32::from_bits(
                self.slots[(read.wrapping_add(offset)) & self.mask].load(Ordering::Relaxed),
            );
        }
        self.read.store(read.wrapping_add(taken), Ordering::Release);
        if taken < out.len() {
            let short = (out.len() - taken) as u64;
            // ⚠ Counted, not smoothed. A worker that cannot keep up is a real
            // dropout and the number is how anybody finds out.
            self.starved.fetch_add(short, Ordering::Relaxed);
            // ⛔ And owed: when the audio for those samples arrives, the
            // timeline has already gone past it.
            self.behind.store(
                self.behind.load(Ordering::Relaxed).saturating_add(short),
                Ordering::Relaxed,
            );
        }
        taken
    }
}

impl Default for PlayRing {
    fn default() -> Self {
        Self::new()
    }
}

/// Every track's playback stream, indexed by the slot its graph node names.
///
/// ⛔ **It outlives the render plan.** A fader move rebuilds the plan; the
/// buffered audio must not be thrown away with it, or every gesture in the mixer
/// would be a dropout. So the bank is shared and the plan holds a handle.
#[derive(Debug)]
pub struct PlayerBank {
    rings: Box<[PlayRing]>,
}

impl PlayerBank {
    /// A bank with `slots` streams. ⛔ Off the audio thread.
    #[must_use]
    pub fn new(slots: usize) -> Self {
        let mut rings = Vec::with_capacity(slots);
        rings.resize_with(slots, PlayRing::new);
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

    /// One stream. ⚠ `None` for a slot this bank does not have — a plan built
    /// against a larger project renders silence rather than panicking.
    #[must_use]
    pub fn ring(&self, slot: usize) -> Option<&PlayRing> {
        self.rings.get(slot)
    }

    /// Abandons every stream. ⚠ The worker's half of a seek, across all tracks.
    pub fn seek_all(&self) {
        for ring in &self.rings {
            ring.seek();
        }
    }

    /// ⛔ **Every stream's callback clock, by slot** — read beside the playhead
    /// so a later seek can say which moment its audio belongs to. See
    /// [`PlayRing::seek_from`]. ⚠ The worker's; it allocates.
    #[must_use]
    pub fn clocks(&self) -> Vec<u64> {
        self.rings.iter().map(PlayRing::clock).collect()
    }

    /// ⛔ Every underrun since the bank was made, across every track.
    #[must_use]
    pub fn starved(&self) -> u64 {
        self.rings.iter().map(PlayRing::starved).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔⛔ Gemini's review (2026-12-01), B-3: `pop` read a seek's cursor and stamp with no
    /// proof they belonged to the generation it had just seen, so a seek being written
    /// while it read could pair one seek's cursor with another's (and on a weakly ordered
    /// CPU, with an older write cursor). Half a seek is not taken: the next block takes the
    /// whole one.
    #[test]
    fn a_seek_still_being_written_is_not_taken_half() {
        let ring = PlayRing::new();
        ring.push(&[0.25_f32; 256]);
        let mut out = [0.0_f32; 64];
        assert_eq!(ring.pop(&mut out), 64);

        // The worker is half way through a seek: the sequence is odd and the cursor moved.
        let settled = ring.generation.load(Ordering::Relaxed);
        ring.generation.store(settled + 1, Ordering::Relaxed);
        ring.seek_at.store(256, Ordering::Relaxed);
        let mut out = [0.0_f32; 64];
        assert_eq!(ring.pop(&mut out), 64, "⛔ half a seek was taken");
        assert!(out.iter().all(|&sample| sample == 0.25));

        // Written whole: taken at the next block.
        ring.generation.store(settled + 2, Ordering::Release);
        ring.push(&[0.5_f32; 64]);
        let mut out = [0.0_f32; 64];
        ring.pop(&mut out);
        assert_eq!(
            ring.read.load(Ordering::Relaxed),
            256 + 64,
            "the whole seek was not taken"
        );
    }

    /// ⛔ B-3: a read cursor ahead of the write cursor (a torn read on a weakly ordered CPU)
    /// wrapped to the whole ring and played 65,536 samples of stale audio. Nothing is played.
    #[test]
    fn a_read_cursor_past_the_write_cursor_plays_nothing() {
        let ring = PlayRing::new();
        ring.push(&[0.75_f32; 128]);
        ring.read.store(4_096, Ordering::Relaxed);
        let mut out = [0.0_f32; 64];
        assert_eq!(ring.pop(&mut out), 0, "⛔ stale audio was played");
        assert!(out.iter().all(|&sample| sample == 0.0));
    }

    /// The public generation still counts seeks, one each.
    #[test]
    fn a_generation_is_one_seek() {
        let ring = PlayRing::new();
        let before = ring.generation();
        ring.seek();
        assert_eq!(ring.generation(), before + 1);
    }

    #[test]
    fn what_goes_in_comes_out_in_order() {
        let ring = PlayRing::new();
        assert_eq!(ring.push(&[1.0, 2.0, 3.0]), 3);
        let mut out = [0.0_f32; 3];
        assert_eq!(ring.pop(&mut out), 3);
        assert_eq!(out, [1.0, 2.0, 3.0]);
        assert!(ring.is_empty());
    }

    #[test]
    fn an_underrun_fills_what_it_can_and_is_counted() {
        // ⛔ Never smoothed. A worker that cannot keep up is a dropout a
        // producer heard, and this number is how anybody finds out.
        let ring = PlayRing::new();
        ring.push(&[0.5, 0.5]);
        let mut out = [9.0_f32; 8];
        assert_eq!(ring.pop(&mut out), 2);
        assert_eq!(ring.starved(), 6);
        // ⚠ The tail is left alone, so a caller that zeroed it renders silence
        // rather than the previous block again.
        assert_eq!(out[2], 9.0);
    }

    #[test]
    fn a_frame_is_a_pair_and_the_two_stay_together() {
        // ⛔ The reason the ring is interleaved rather than two planar halves:
        // one cursor, so a frame's two channels cannot come apart — not across
        // a wrap, and not across a seek.
        let ring = PlayRing::new();
        // Six samples: three frames of (left, right).
        assert_eq!(ring.push(&[-1.0, 1.0, -2.0, 2.0, -3.0, 3.0]), 6);
        let mut out = [0.0_f32; 4];
        assert_eq!(ring.pop(&mut out), 4);
        assert_eq!(out, [-1.0, 1.0, -2.0, 2.0]);
        // ⚠ The third frame is still whole behind them.
        let mut rest = [0.0_f32; 2];
        assert_eq!(ring.pop(&mut rest), 2);
        assert_eq!(rest, [-3.0, 3.0]);
    }

    #[test]
    fn the_ring_holds_the_same_read_ahead_in_time_as_it_did_in_mono() {
        // ⛔ **The reason `RING_SAMPLES` doubled.** Going stereo without this
        // would have halved every track's read-ahead — a producer would have
        // started hearing dropouts because their files gained a channel, and
        // nothing would have said why.
        assert_eq!(
            RING_SAMPLES / CHANNELS,
            1 << 15,
            "the read-ahead in frames moved"
        );
        assert_eq!(PlayRing::new().room_frames(), 1 << 15);
    }

    #[test]
    fn a_full_ring_takes_what_fits_and_says_so() {
        let ring = PlayRing::new();
        let full = vec![0.25_f32; RING_SAMPLES + 100];
        assert_eq!(ring.push(&full), RING_SAMPLES);
        assert_eq!(ring.room(), 0);
    }

    #[test]
    fn a_seek_abandons_what_was_buffered_for_the_old_position() {
        // ⛔ The whole reason the generation exists. A producer drags the
        // playhead and everything already read ahead is for the wrong bar —
        // playing it would be the old audio at the new position, which is the
        // "it plays something else" bug.
        let ring = PlayRing::new();
        ring.push(&[1.0, 1.0, 1.0, 1.0]);

        ring.seek();
        ring.push(&[7.0, 7.0]);

        let mut out = [0.0_f32; 4];
        let read = ring.pop(&mut out);
        assert_eq!(read, 2, "it played audio from before the seek");
        assert_eq!(&out[..2], &[7.0, 7.0]);
    }

    #[test]
    fn a_seek_with_nothing_buffered_is_harmless() {
        let ring = PlayRing::new();
        ring.seek();
        ring.push(&[3.0]);
        let mut out = [0.0_f32; 1];
        assert_eq!(ring.pop(&mut out), 1);
        assert_eq!(out[0], 3.0);
    }

    #[test]
    fn two_seeks_before_a_read_leave_only_the_newest_audio() {
        // ⚠ A producer scrubbing makes several seeks between two blocks. Only
        // the last one is where they actually are.
        let ring = PlayRing::new();
        ring.push(&[1.0, 1.0]);
        ring.seek();
        ring.push(&[2.0, 2.0]);
        ring.seek();
        ring.push(&[3.0]);

        let mut out = [0.0_f32; 4];
        assert_eq!(ring.pop(&mut out), 1);
        assert_eq!(out[0], 3.0);
    }

    #[test]
    fn it_wraps_without_losing_a_sample() {
        // ⚠ The cursors are monotonic and masked, so the wrap is arithmetic
        // rather than a special case — this proves the arithmetic.
        let ring = PlayRing::new();
        let mut expected = 0.0_f32;
        let mut got = 0.0_f32;
        let mut out = [0.0_f32; 512];
        for _ in 0..40 {
            let block: Vec<f32> = (0..1_000)
                .map(|_| {
                    expected += 1.0;
                    expected
                })
                .collect();
            let pushed = ring.push(&block);
            assert_eq!(pushed, 1_000, "the ring should have had room");
            let popped = ring.pop(&mut out);
            for sample in &out[..popped] {
                got += 1.0;
                assert!((sample - got).abs() < 1e-6, "out of order at {got}");
            }
        }
    }

    /// ⛔⛔ **CRPA11 / CRAPP8 — A SEEK IS STAMPED WITH WHEN IT WAS TRUE.**
    ///
    /// ▶ The worker reads the playhead, takes the project's lock, plans, and
    /// only then abandons the ring and reads the file. Everything the callback
    /// plays in between is time the timeline has moved on, and before the
    /// stamp the fresh audio was then played from its first sample — late by
    /// however long the lock and the disk took, for the rest of the pass.
    #[test]
    fn audio_that_arrives_after_a_seek_starts_where_the_playhead_now_is() {
        let ring = PlayRing::new();
        // ⚠ The worker reads the playhead: the consumer's clock is here.
        let stamp = ring.clock();
        ring.seek_from(stamp);
        // The callback runs before the file has been read: two frames starve.
        let mut early = [0.0_f32; 4];
        assert_eq!(ring.pop(&mut early), 0);
        // Now the fresh audio lands, starting at the stamped moment.
        ring.push(&[1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0]);
        let mut out = [0.0_f32; 4];
        assert_eq!(ring.pop(&mut out), 4);
        assert_eq!(
            out,
            [3.0, 3.0, 4.0, 4.0],
            "the fresh audio played from its first frame, two frames late"
        );
    }

    /// ⛔ **And stale audio the callback played after the stamp is made up for
    /// too** — the lock the worker waited on is the same lateness as the disk.
    #[test]
    fn stale_audio_played_after_the_stamp_is_made_up_for() {
        let ring = PlayRing::new();
        ring.push(&[9.0; 8]);
        // ⚠ The playhead is read here...
        let stamp = ring.clock();
        // ...the callback plays one stale frame while the worker plans...
        let mut stale = [0.0_f32; 2];
        assert_eq!(ring.pop(&mut stale), 2);
        // ...and then the worker abandons it and pushes the new bar.
        ring.seek_from(stamp);
        ring.push(&[1.0, 1.0, 2.0, 2.0, 3.0, 3.0]);
        let mut out = [0.0_f32; 2];
        assert_eq!(ring.pop(&mut out), 2);
        assert_eq!(out, [2.0, 2.0], "the new bar started one frame late");
    }

    /// ⛔ **A dropout is a gap, not a delay.** A stream locked to the timeline
    /// that underran and then played on from where it stopped would be late by
    /// the length of the dropout for as long as nothing seeked.
    #[test]
    fn an_underrun_is_skipped_rather_than_played_late() {
        let ring = PlayRing::new();
        ring.push(&[1.0, 1.0]);
        let mut first = [0.0_f32; 4];
        assert_eq!(ring.pop(&mut first), 2);
        ring.push(&[2.0, 2.0, 3.0, 3.0]);
        let mut next = [0.0_f32; 2];
        assert_eq!(ring.pop(&mut next), 2);
        assert_eq!(next, [3.0, 3.0], "everything after the dropout is late");
    }

    #[test]
    fn a_bank_answers_for_a_slot_it_does_not_have() {
        // ⚠ A plan built against a larger project must render silence rather
        // than panic — a project can shrink between a publish and a block.
        let bank = PlayerBank::new(2);
        assert!(bank.ring(0).is_some());
        assert!(bank.ring(9).is_none());
    }
}
