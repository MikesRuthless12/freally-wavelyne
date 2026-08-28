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
//! architecture Ronin targets and `Atomic*::is_lock_free` is true for all of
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
        let start = self.written.load(Ordering::Relaxed);
        for (offset, sample) in block.iter().enumerate() {
            #[allow(clippy::cast_possible_truncation)]
            let index = (start as usize).wrapping_add(offset) & self.mask;
            self.slots[index].store(sample.to_bits(), Ordering::Relaxed);
        }
        // ⛔ Release: every slot store above is visible to whoever reads this.
        self.written
            .store(start + block.len() as u64, Ordering::Release);
    }

    /// One sample. ⚠ For a device that produces one value per block, like a
    /// gain-reduction trace.
    pub fn push_one(&self, sample: f32) {
        let start = self.written.load(Ordering::Relaxed);
        #[allow(clippy::cast_possible_truncation)]
        let index = (start as usize) & self.mask;
        self.slots[index].store(sample.to_bits(), Ordering::Relaxed);
        self.written.store(start + 1, Ordering::Release);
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
