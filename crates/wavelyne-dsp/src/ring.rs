//! ⛔ **The handoff from the audio thread to the worker**, and the only one.
//!
//! ▶ **Every analyser, every gain-reduction trace and every waveform in all 75
//! panels is fed from one of these.** § 3.5: *"the audio thread computes nothing
//! for the display and allocates nothing for it. The worker does the FFT; the UI
//! draws at its own rate."* This is what makes that true.
//!
//! ## ⛔ Lock-free WITHOUT `unsafe`, and that is not a compromise
//!
//! The workspace manifest says a third `unsafe` site is a conversation rather
//! than an edit, and this did not need to be one. The slots are `AtomicU32`
//! holding `f32::to_bits`, so a store is a plain aligned 32-bit write on every
//! architecture Wavelyne targets and `Atomic*::is_lock_free` is true for all of
//! them. The ordering does the rest: the producer publishes its cursor with
//! `Release` after writing the slots, the consumer reads it with `Acquire`
//! before reading them, and the happens-before edge is what makes the data
//! visible.
//!
//! ## ⚠ It is a *display* ring, and it is allowed to lose data
//!
//! A consumer that falls behind sees the newest window and a report that it
//! missed some. That is right for a spectrum: drawing a stale frame is worse
//! than skipping one, and blocking the audio thread to avoid either is not on
//! the table. ⛔ **Nothing that must not be lost goes through here** — notes,
//! operations and automation have their own paths.

use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// ⛔ **A single-producer, single-consumer ring of `f32`.**
///
/// The capacity is rounded up to a power of two so the index wrap is a mask.
#[derive(Debug)]
pub struct SampleRing {
    /// The slots.
    slots: Vec<AtomicU32>,
    /// How many samples the producer has ever written.
    ///
    /// ⚠ **A monotonic count, not an index.** It is what lets the consumer
    /// discover it was lapped: if the write cursor advanced by more than the
    /// capacity since the last read, samples were passed over, and the consumer
    /// is told rather than handed a window stitched from two different moments.
    written: AtomicU64,
    /// `capacity − 1`.
    mask: usize,
}

impl SampleRing {
    /// A ring holding at least `capacity` samples.
    ///
    /// ⚠ Rounded up to a power of two, minimum 16.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(16).next_power_of_two();
        Self {
            slots: (0..capacity).map(|_| AtomicU32::new(0)).collect(),
            written: AtomicU64::new(0),
            mask: capacity - 1,
        }
    }

    /// How many samples it holds.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// How many have ever been written.
    #[must_use]
    pub fn written(&self) -> u64 {
        self.written.load(Ordering::Acquire)
    }

    /// ⛔ **The producer's call. Audio thread. No allocation, no lock, no
    /// branch that can block.**
    pub fn push(&self, block: &[f32]) {
        self.push_iter(block.iter().copied());
    }

    /// ⛔ **The producer's call, for samples that are not one `f32` slice** —
    /// TASK-414: a device face takes the mid of two `f64` lanes. Audio thread;
    /// no allocation (the iterator is the caller's, over its own block), and
    /// the cursor is published ONCE, after the last slot — never a `Release`
    /// per sample. ⚠ [`Self::push`] and [`Self::push_one`] are this (425.1).
    pub fn push_iter<I: IntoIterator<Item = f32>>(&self, samples: I) {
        let start = self.written.load(Ordering::Relaxed);
        let mut count = 0_u64;
        for sample in samples {
            #[allow(clippy::cast_possible_truncation)]
            let index = (start.wrapping_add(count) as usize) & self.mask;
            self.slots[index].store(sample.to_bits(), Ordering::Relaxed);
            count += 1;
        }
        // ⛔ Release: every slot store above is visible to whoever reads this.
        self.written.store(start + count, Ordering::Release);
    }

    /// One sample. ⚠ For a device that produces one value per block, like a
    /// gain-reduction trace.
    pub fn push_one(&self, sample: f32) {
        self.push_iter(core::iter::once(sample));
    }

    /// ⛔⛔ **THE LOSSLESS READ — for a consumer that must see every sample.**
    ///
    /// ▶ **Why this exists.** [`Self::read_latest`] hands back the newest
    /// `out.len()` samples *whatever* `since` was, which is right for a spectrum
    /// and **wrong for a measurement**. The loudness meter read a 4,096-sample
    /// window ten times a second against a stream arriving at 4,800 — so about
    /// 15% of the master never reached it and the K-weighting filter took a
    /// splice discontinuity on every tick. ⛔ The integrated LUFS it printed was
    /// not a BS.1770 measurement of the programme, and nothing said so.
    ///
    /// This fills `out` **forward from `since`** instead: oldest first,
    /// contiguous, no gap. Call it in a loop until `filled` is zero to drain the
    /// backlog. `skipped` is the samples that were overwritten before the
    /// consumer got to them — genuine loss, and the caller is expected to say so
    /// out loud rather than average over the hole.
    ///
    /// ⚠ **The returned `cursor` is how far YOU have consumed**, not where the
    /// producer is — which is the difference that makes the loop terminate and
    /// makes a partial take safe. It is still the value to pass back as `since`.
    ///
    /// ⛔ **Revalidated after the copy.** The producer can overwrite a slot
    /// while this is reading it. The window is re-checked against the write
    /// cursor afterwards and a read the producer lapped is **discarded and
    /// counted** rather than returned as audio stitched from two moments. At the
    /// rates this runs at it never fires; a measurement that silently averaged
    /// torn samples would be exactly the kind of quiet wrong number this whole
    /// feature exists to replace.
    pub fn read_since(&self, out: &mut [f32], since: u64) -> ReadResult {
        // ⛔ Acquire: pairs with the Release in `push`.
        let cursor = self.written.load(Ordering::Acquire);
        let capacity = self.capacity() as u64;
        // Anything older than this has been written over already.
        let oldest = cursor.saturating_sub(capacity);
        let from = since.max(oldest);
        let skipped = from.saturating_sub(since);
        #[allow(clippy::cast_possible_truncation)]
        let available = cursor.saturating_sub(from) as usize;
        let wanted = out.len().min(available);
        #[allow(clippy::cast_possible_truncation)]
        let start = from as usize;
        for (offset, slot) in out.iter_mut().take(wanted).enumerate() {
            let index = start.wrapping_add(offset) & self.mask;
            *slot = f32::from_bits(self.slots[index].load(Ordering::Relaxed));
        }
        for slot in out.iter_mut().skip(wanted) {
            *slot = 0.0;
        }
        // ⛔ Did the producer lap us mid-copy? See the doc comment.
        let after = self.written.load(Ordering::Acquire);
        let lapped = after.saturating_sub(from).saturating_sub(capacity);
        if lapped > 0 {
            for slot in out.iter_mut() {
                *slot = 0.0;
            }
            return ReadResult {
                // Resync to the oldest sample still standing.
                cursor: after.saturating_sub(capacity),
                filled: 0,
                skipped: skipped + lapped,
            };
        }
        ReadResult {
            cursor: from + wanted as u64,
            filled: wanted,
            skipped,
        }
    }

    /// ⛔ **The consumer's call.** Fills `out` with the newest samples and says
    /// how many were passed over since `since`.
    ///
    /// `since` is a previous [`Self::written`]; pass `0` on the first read.
    /// The returned cursor is what to pass next time.
    pub fn read_latest(&self, out: &mut [f32], since: u64) -> ReadResult {
        // ⛔ Acquire: pairs with the Release in `push`.
        let cursor = self.written.load(Ordering::Acquire);
        let wanted = out.len().min(self.capacity());
        let available = cursor.saturating_sub(since);
        #[allow(clippy::cast_possible_truncation)]
        let start = cursor.saturating_sub(wanted as u64) as usize;
        for (offset, slot) in out.iter_mut().take(wanted).enumerate() {
            let index = start.wrapping_add(offset) & self.mask;
            *slot = f32::from_bits(self.slots[index].load(Ordering::Relaxed));
        }
        for slot in out.iter_mut().skip(wanted) {
            *slot = 0.0;
        }
        ReadResult {
            cursor,
            filled: wanted,
            skipped: available.saturating_sub(wanted as u64),
        }
    }
}

/// What one read of a [`SampleRing`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadResult {
    /// Pass this back as `since` on the next read.
    pub cursor: u64,
    /// How many slots of `out` were filled.
    pub filled: usize,
    /// ⛔ **How many samples were never seen.** Non-zero means the consumer
    /// fell behind; the panel is entitled to know, and gate 10 uses it to prove
    /// a hidden analyser stopped rather than merely fell behind.
    pub skipped: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn capacity_rounds_up_to_a_power_of_two() {
        assert_eq!(SampleRing::new(100).capacity(), 128);
        assert_eq!(SampleRing::new(1).capacity(), 16);
        assert_eq!(SampleRing::new(1_024).capacity(), 1_024);
    }

    #[test]
    fn a_read_sees_the_newest_samples() {
        let ring = SampleRing::new(64);
        let block: Vec<f32> = (0..100).map(|n| n as f32).collect();
        ring.push(&block);
        let mut out = [0.0_f32; 8];
        let result = ring.read_latest(&mut out, 0);
        assert_eq!(result.filled, 8);
        assert_eq!(out, [92.0, 93.0, 94.0, 95.0, 96.0, 97.0, 98.0, 99.0]);
        assert_eq!(result.cursor, 100);
    }

    #[test]
    fn a_consumer_that_falls_behind_is_told_rather_than_lied_to() {
        // ⛔ The property that makes a lost frame honest instead of a stitched
        // window from two different moments.
        let ring = SampleRing::new(64);
        ring.push(&vec![1.0; 200]);
        let mut out = [0.0_f32; 16];
        let result = ring.read_latest(&mut out, 0);
        assert_eq!(result.filled, 16);
        assert_eq!(result.skipped, 184);
    }

    #[test]
    fn a_caught_up_consumer_skips_nothing() {
        let ring = SampleRing::new(64);
        let mut out = [0.0_f32; 8];
        ring.push(&[1.0; 8]);
        let first = ring.read_latest(&mut out, 0);
        assert_eq!(first.skipped, 0);
        ring.push(&[2.0; 8]);
        let second = ring.read_latest(&mut out, first.cursor);
        assert_eq!(second.skipped, 0);
        assert!(out
            .iter()
            .all(|sample| (*sample - 2.0).abs() < f32::EPSILON));
    }

    #[test]
    fn asking_for_more_than_the_ring_holds_zero_fills_the_rest() {
        let ring = SampleRing::new(16);
        ring.push(&[3.0; 16]);
        let mut out = [9.0_f32; 32];
        let result = ring.read_latest(&mut out, 0);
        assert_eq!(result.filled, 16);
        assert!(out[16..].iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn push_iter_is_push_by_another_door() {
        // ⛔ TASK-414: the same samples by `push_iter` and by `push` read back
        // the same, cursor and all — including across the wrap.
        let by_slice = SampleRing::new(16);
        let by_iter = SampleRing::new(16);
        for round in 0..3_u16 {
            let block: Vec<f32> = (0..11_u16).map(|n| f32::from(round * 11 + n)).collect();
            by_slice.push(&block);
            by_iter.push_iter(block.iter().copied());
        }
        assert_eq!(by_iter.written(), by_slice.written());
        let (mut a, mut b) = ([0.0_f32; 16], [0.0_f32; 16]);
        assert_eq!(
            by_slice.read_latest(&mut a, 0),
            by_iter.read_latest(&mut b, 0)
        );
        assert_eq!(a, b);
        // ⚠ Nothing pushed is nothing published.
        by_iter.push_iter(std::iter::empty());
        assert_eq!(by_iter.written(), 33);
    }

    #[test]
    fn push_one_advances_by_one() {
        let ring = SampleRing::new(16);
        for n in 0..5 {
            ring.push_one(n as f32);
        }
        assert_eq!(ring.written(), 5);
        let mut out = [0.0_f32; 3];
        ring.read_latest(&mut out, 0);
        assert_eq!(out, [2.0, 3.0, 4.0]);
    }

    #[test]
    fn a_lossless_read_loses_nothing() {
        // ⛔⛔ **THE PROPERTY THE LOUDNESS METER NEEDS AND `read_latest` DOES NOT
        // HAVE.** A consumer draining in a loop must see every sample the
        // producer wrote, once each, in order. This drives a stream four times
        // the size of the reader's buffer through, which is exactly the shape
        // that lost 15% of the master before.
        let ring = SampleRing::new(1_024);
        let mut seen: Vec<f32> = Vec::new();
        let mut cursor = 0;
        let mut out = [0.0_f32; 256];
        for round in 0..8_u32 {
            let block: Vec<f32> = (0..100).map(|n| (round * 100 + n) as f32).collect();
            ring.push(&block);
            loop {
                let result = ring.read_since(&mut out, cursor);
                assert_eq!(result.skipped, 0, "a caught-up reader lost samples");
                cursor = result.cursor;
                if result.filled == 0 {
                    break;
                }
                seen.extend_from_slice(&out[..result.filled]);
            }
        }
        let expected: Vec<f32> = (0..800).map(|n| n as f32).collect();
        assert_eq!(seen.len(), 800, "the drain did not see every sample");
        assert_eq!(
            seen, expected,
            "the samples arrived out of order or duplicated"
        );
    }

    #[test]
    fn the_same_stream_through_read_latest_loses_most_of_it() {
        // ⛔⛔ **THE CONTROL.** This is not a test of `read_latest` — it is proof
        // that the bug was real and that `read_since` is not a rename.
        //
        // ⚠ **The ratio is the shipped one.** The loudness meter read a
        // 4,096-sample window against 4,800 samples arriving per tick, so the
        // reader's buffer was SMALLER than one tick's audio. That is reproduced
        // here as 256 against 400: whatever `since` says, `read_latest` returns
        // the newest 256, and the 144 in between are never seen by anybody.
        //
        // ⚠ Every sample is a distinct value and they go into a set, so a
        // duplicate cannot be mistaken for coverage — an earlier version of this
        // test counted repeats and passed while measuring nothing.
        let ring = SampleRing::new(1_024);
        let mut seen = std::collections::BTreeSet::new();
        let mut cursor = 0;
        let mut out = [0.0_f32; 256];
        for round in 0..8_u32 {
            let block: Vec<f32> = (0..400).map(|n| (round * 400 + n + 1) as f32).collect();
            ring.push(&block);
            let result = ring.read_latest(&mut out, cursor);
            cursor = result.cursor;
            for sample in &out[..result.filled] {
                seen.insert(sample.to_bits());
            }
        }
        assert!(
            seen.len() < 3_200,
            "read_latest saw all 3,200 samples — it is no longer the lossy one"
        );
        // ⚠ And the same stream, drained losslessly, sees every one of them.
        let ring = SampleRing::new(1_024);
        let mut lossless = std::collections::BTreeSet::new();
        let mut cursor = 0;
        for round in 0..8_u32 {
            let block: Vec<f32> = (0..400).map(|n| (round * 400 + n + 1) as f32).collect();
            ring.push(&block);
            loop {
                let result = ring.read_since(&mut out, cursor);
                cursor = result.cursor;
                if result.filled == 0 {
                    break;
                }
                for sample in &out[..result.filled] {
                    lossless.insert(sample.to_bits());
                }
            }
        }
        assert_eq!(
            lossless.len(),
            3_200,
            "the lossless drain missed {} samples the producer wrote",
            3_200 - lossless.len()
        );
    }

    #[test]
    fn a_reader_that_falls_behind_is_told_exactly_how_much_it_lost() {
        // ⛔ The honest half. A ring of 1,024 handed 3,000 samples has dropped
        // the first 1,976 on the floor, and the reader must be told that rather
        // than handed the tail as if it were the whole thing.
        let ring = SampleRing::new(1_024);
        ring.push(&vec![1.0; 3_000]);
        let mut out = [0.0_f32; 256];
        let result = ring.read_since(&mut out, 0);
        assert_eq!(result.skipped, 3_000 - 1_024);
        assert_eq!(result.filled, 256);
        assert_eq!(result.cursor, (3_000 - 1_024) + 256);
    }

    #[test]
    fn a_lossless_read_of_an_untouched_ring_reports_nothing_rather_than_zeros() {
        // ⛔ `filled == 0`, so the caller feeds nothing to its meter. A reader
        // that trusted a zero-filled buffer would measure silence that was never
        // played — the same defect as the radar calling an unheard track clean.
        let ring = SampleRing::new(64);
        let mut out = [9.0_f32; 16];
        let result = ring.read_since(&mut out, 0);
        assert_eq!(result.filled, 0);
        assert_eq!(result.cursor, 0);
        assert_eq!(result.skipped, 0);
        assert!(out.iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn a_producer_and_a_consumer_on_two_threads_never_see_a_torn_value() {
        // ⚠ Not a proof of the memory model — nothing in a test is — but it
        // does catch a slot type that is not actually atomic, and it runs the
        // Release/Acquire pair against a real second thread.
        let ring = Arc::new(SampleRing::new(1_024));
        let producer = {
            let ring = Arc::clone(&ring);
            thread::spawn(move || {
                for round in 0..2_000_u32 {
                    let value = round as f32;
                    ring.push(&[value; 64]);
                }
            })
        };
        let consumer = {
            let ring = Arc::clone(&ring);
            thread::spawn(move || {
                let mut out = [0.0_f32; 64];
                let mut cursor = 0;
                for _ in 0..5_000 {
                    let result = ring.read_latest(&mut out, cursor);
                    cursor = result.cursor;
                    // Every value the producer writes is a whole number it
                    // wrote 64 of; a torn read would give something else.
                    for sample in out {
                        assert!((sample.fract()).abs() < f32::EPSILON, "torn value {sample}");
                    }
                }
            })
        };
        producer.join().expect("the producer finished");
        consumer.join().expect("the consumer finished");
    }
}
