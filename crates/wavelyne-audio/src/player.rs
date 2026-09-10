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
    pub fn seek(&self) {
        self.seek_at
            .store(self.write.load(Ordering::Relaxed), Ordering::Release);
        self.generation.fetch_add(1, Ordering::Release);
    }

    /// Which generation the worker is filling.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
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
        // ⛔ **The seek is honoured first.** Everything before this point in the
        // ring was written for a position the producer has left.
        let generation = self.generation.load(Ordering::Acquire);
        if generation != self.seen.load(Ordering::Relaxed) {
            self.seen.store(generation, Ordering::Relaxed);
            self.read
                .store(self.seek_at.load(Ordering::Acquire), Ordering::Release);
        }

        let read = self.read.load(Ordering::Relaxed);
        let available = self.len();
        let taken = out.len().min(available);
        for (offset, slot) in out.iter_mut().take(taken).enumerate() {
            *slot = f32::from_bits(
                self.slots[(read.wrapping_add(offset)) & self.mask].load(Ordering::Relaxed),
            );
        }
        self.read.store(read.wrapping_add(taken), Ordering::Release);
        if taken < out.len() {
            // ⚠ Counted, not smoothed. A worker that cannot keep up is a real
            // dropout and the number is how anybody finds out.
            self.starved
                .fetch_add((out.len() - taken) as u64, Ordering::Relaxed);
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

    /// ⛔ Every underrun since the bank was made, across every track.
    #[must_use]
    pub fn starved(&self) -> u64 {
        self.rings.iter().map(PlayRing::starved).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_bank_answers_for_a_slot_it_does_not_have() {
        // ⚠ A plan built against a larger project must render silence rather
        // than panic — a project can shrink between a publish and a block.
        let bank = PlayerBank::new(2);
        assert!(bank.ring(0).is_some());
        assert!(bank.ring(9).is_none());
    }
}
