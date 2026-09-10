//! Recording: arm, punch, and getting samples off the audio thread.
//!
//! ⛔ **The audio thread never touches a file.** Opening, writing, seeking and
//! flushing are all syscalls, and a syscall in the callback is a dropout on the
//! first slow disk. The callback pushes into a [`SampleRing`]; a writer thread
//! drains it and does the I/O.
//!
//! ## The ring is built from atomics, not from `unsafe`
//!
//! ⚠ Every lock-free sample ring in every DAW is a raw buffer with two indices
//! and a `copy_nonoverlapping`. This one is a `Box<[AtomicU32]>` holding `f32`
//! bits, which is entirely safe Rust and costs a relaxed store per sample —
//! a plain `mov` on every architecture Wavelyne targets.
//!
//! ⛔ **That is a deliberate trade and it is worth stating.** At 48 kHz and
//! eight channels it is 384 000 relaxed stores a second, which is nothing
//! against the memory bandwidth a single reverb uses. The workspace allows
//! `unsafe` in exactly two places (see `Cargo.toml`) and this is not one of
//! them, because the safe version is fast enough and a third `unsafe` site is a
//! conversation rather than an edit.
//!
//! ## An overrun is a dropout, and it is counted
//!
//! ⛔ If the writer thread stalls — a disk spinning up, an antivirus scan — the
//! ring fills and the callback has nowhere to put the samples. It **must not**
//! block and it **must not** pretend: it drops them and increments a counter,
//! and the UI says a take has a gap in it. Build Philosophy §5. Silently
//! recording a shorter take is the version of this that gets discovered at the
//! mix.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

use crate::wav::{Take, TakeWriter};

/// The largest ring Wavelyne will allocate, in samples.
///
/// ⛔ **A bound, because the capacity can come from untrusted input** — a
/// buffer size in a settings document or a project file (HANDOFF trap 3). It is
/// not a stylistic ceiling: `next_power_of_two()` **panics in debug and wraps to
/// zero in release** on overflow, and a zero-length ring leaves `mask` at
/// `usize::MAX` over an empty array, so the first `push` indexes out of bounds.
///
/// ⚠ 2²⁴ samples is 32 seconds of eight-channel audio at 48 kHz, or 64 MB.
/// Nothing legitimate asks for more; anything that does is a corrupt number.
pub const MAX_RING_SAMPLES: usize = 1 << 24;

/// A single-producer, single-consumer ring of samples.
///
/// ⛔ **One writer and one reader, and it is not a suggestion.** Two writers
/// would both claim the same slot; the types do not enforce it because the ring
/// is shared by `Arc` and Rust cannot express "only the audio thread may call
/// this", so it is enforced by there being exactly one caller of [`Self::push`]
/// in the crate.
#[derive(Debug)]
pub struct SampleRing {
    /// `f32` bits. ⚠ Not `AtomicU64` pairs: a sample is 32 bits and widening it
    /// would double the memory traffic for nothing.
    slots: Box<[std::sync::atomic::AtomicU32]>,
    /// Capacity − 1. ⚠ Capacity is a power of two so this is a mask rather than
    /// a modulo, which on the audio thread is a division per sample.
    mask: usize,
    /// Monotonic write cursor.
    write: AtomicUsize,
    /// Monotonic read cursor.
    read: AtomicUsize,
    /// ⛔ Samples the callback had nowhere to put. Never smoothed, never reset
    /// except by starting a new take.
    dropped: AtomicU64,
}

impl SampleRing {
    /// A ring holding at least `capacity` samples, rounded up to a power of two.
    ///
    /// ⚠ **Sized in samples, not in seconds**, because the caller knows the
    /// channel count and this does not. A second of stereo at 48 kHz is 96 000.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        // ⚠ Clamped **before** `next_power_of_two`, not after: rounding up an
        // absurd number is the operation that overflows.
        let capacity = capacity.clamp(2, MAX_RING_SAMPLES).next_power_of_two();
        let mut slots = Vec::with_capacity(capacity);
        slots.resize_with(capacity, std::sync::atomic::AtomicU32::default);
        Self {
            slots: slots.into_boxed_slice(),
            mask: capacity - 1,
            write: AtomicUsize::new(0),
            read: AtomicUsize::new(0),
            dropped: AtomicU64::new(0),
        }
    }

    /// How many samples it can hold.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// How many are waiting to be read.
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

    /// ⛔ How many samples were dropped because the reader fell behind.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// Pushes samples. ⛔ **The audio thread. Allocates nothing, never blocks.**
    ///
    /// Returns how many were taken. Anything that did not fit is counted in
    /// [`Self::dropped`] — ⚠ never blocked on, and never silently forgotten.
    pub fn push(&self, samples: &[f32]) -> usize {
        let write = self.write.load(Ordering::Relaxed);
        let read = self.read.load(Ordering::Acquire);
        let free = self.capacity() - write.wrapping_sub(read);
        let taken = samples.len().min(free);

        for (offset, sample) in samples.iter().take(taken).enumerate() {
            self.slots[write.wrapping_add(offset) & self.mask]
                .store(sample.to_bits(), Ordering::Relaxed);
        }
        // ⛔ `Release` **after** the samples are in, so a reader that sees the
        // new cursor is guaranteed to see the samples behind it. Publishing the
        // cursor first would let the writer thread read slots that have not been
        // written yet — a burst of whatever was there last, in the take.
        self.write
            .store(write.wrapping_add(taken), Ordering::Release);

        if taken < samples.len() {
            self.dropped
                .fetch_add((samples.len() - taken) as u64, Ordering::Relaxed);
        }
        taken
    }

    /// Throws away everything waiting. ⚠ Between takes, never during one.
    ///
    /// ⛔ **A new take must not begin with the previous one's tail.** The ring
    /// is allocated once and lives for the session, so whatever was still in it
    /// when the last take stopped would be the first thing written to the next
    /// file — a fragment of the previous performance at the top of every take.
    pub fn clear(&self) {
        self.read
            .store(self.write.load(Ordering::Acquire), Ordering::Release);
        self.dropped.store(0, Ordering::Relaxed);
    }

    /// Drains into `out`. ⚠ The writer thread, never the audio one.
    ///
    /// Returns how many samples were taken.
    pub fn drain(&self, out: &mut [f32]) -> usize {
        let read = self.read.load(Ordering::Relaxed);
        let write = self.write.load(Ordering::Acquire);
        let available = write.wrapping_sub(read);
        let taken = out.len().min(available);

        for (offset, slot) in out.iter_mut().take(taken).enumerate() {
            *slot = f32::from_bits(
                self.slots[read.wrapping_add(offset) & self.mask].load(Ordering::Relaxed),
            );
        }
        self.read.store(read.wrapping_add(taken), Ordering::Release);
        taken
    }
}

/// Where a punch range starts and ends, in subticks.
///
/// ⛔ **Subticks, like everything else about position.** Storing a punch in
/// seconds would move it every time a tempo point was edited — the exact drift
/// `transport.rs` is arranged to make impossible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Punch {
    /// Where writing begins, inclusive.
    pub start: u64,
    /// Where writing ends, exclusive.
    pub end: u64,
}

/// What the callback needs to know about recording, as atomics.
///
/// ⛔ Atomics rather than a lock, for the same reason `engine::Controls` is —
/// see that module. Nothing here can tear: every field is one machine word.
#[derive(Debug, Default)]
pub struct Arm {
    /// Is this track armed?
    armed: AtomicBool,
    /// Which device input channel it captures.
    input: AtomicUsize,
    /// Is a punch range in force?
    punching: AtomicBool,
    /// The range, in subticks.
    punch_start: AtomicU64,
    punch_end: AtomicU64,
}

impl Arm {
    /// Arms or disarms.
    pub fn set_armed(&self, armed: bool) {
        self.armed.store(armed, Ordering::Release);
    }

    /// Is it armed?
    #[must_use]
    pub fn armed(&self) -> bool {
        self.armed.load(Ordering::Acquire)
    }

    /// Chooses the device input channel.
    pub fn set_input(&self, channel: usize) {
        self.input.store(channel, Ordering::Release);
    }

    /// Which device input channel it captures.
    #[must_use]
    pub fn input(&self) -> usize {
        self.input.load(Ordering::Acquire)
    }

    /// Sets or clears the punch range.
    ///
    /// ⚠ A range whose end is at or before its start is **refused**, not
    /// normalised — the same rule the loop brace follows. Swapping the handles
    /// silently is how a user who dragged the wrong one gets a punch they did
    /// not ask for and cannot see is backwards.
    pub fn set_punch(&self, punch: Option<Punch>) -> bool {
        match punch {
            Some(range) if range.end <= range.start => false,
            Some(range) => {
                self.punch_start.store(range.start, Ordering::Release);
                self.punch_end.store(range.end, Ordering::Release);
                self.punching.store(true, Ordering::Release);
                true
            }
            None => {
                self.punching.store(false, Ordering::Release);
                true
            }
        }
    }

    /// The punch range, if one is in force.
    #[must_use]
    pub fn punch(&self) -> Option<Punch> {
        if !self.punching.load(Ordering::Acquire) {
            return None;
        }
        Some(Punch {
            start: self.punch_start.load(Ordering::Acquire),
            end: self.punch_end.load(Ordering::Acquire),
        })
    }
}

/// Should this frame be written to the take?
///
/// ⛔ **Pure, and separate from the ring, so the punch rule can be tested
/// without a device, a file or a thread.** It is three conditions and every one
/// of them has been a bug in some DAW: recording while not armed, recording
/// before the punch, and recording one frame past the punch out.
#[must_use]
pub fn should_write(arm: &Arm, recording: bool, position: u64) -> bool {
    if !recording || !arm.armed() {
        return false;
    }
    match arm.punch() {
        // ⚠ `start` inclusive, `end` **exclusive**. A punch out that included
        // its own end frame would overwrite one frame of what came after it,
        // which is inaudible on its own and accumulates over a comping session.
        Some(range) => position >= range.start && position < range.end,
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_rounds_its_capacity_up_to_a_power_of_two() {
        // ⚠ So the wrap is a mask rather than a modulo — a division per sample
        // on the audio thread.
        assert_eq!(SampleRing::new(1_000).capacity(), 1_024);
        assert_eq!(SampleRing::new(1_024).capacity(), 1_024);
    }

    #[test]
    fn an_absurd_capacity_is_bounded_rather_than_overflowing() {
        // ⛔ **HANDOFF trap 3: an untrusted length reaching an allocator.**
        // `next_power_of_two()` panics in debug on overflow and wraps to **zero**
        // in release — which makes `mask` `usize::MAX` over an empty slot array,
        // so the first `push` indexes out of bounds. A buffer size read from a
        // project file or a settings document is exactly how a number like this
        // arrives.
        let ring = SampleRing::new(usize::MAX);
        assert!(ring.capacity() >= 2);
        assert!(ring.capacity() <= MAX_RING_SAMPLES);
        // And it works, rather than merely not panicking on construction.
        assert_eq!(ring.push(&[0.5; 4]), 4);
        let mut out = [0.0_f32; 4];
        assert_eq!(ring.drain(&mut out), 4);
    }

    #[test]
    fn samples_come_out_in_the_order_they_went_in() {
        let ring = SampleRing::new(16);
        assert_eq!(ring.push(&[0.1, 0.2, 0.3]), 3);
        let mut out = [0.0_f32; 3];
        assert_eq!(ring.drain(&mut out), 3);
        assert!((out[0] - 0.1).abs() < 1e-6);
        assert!((out[1] - 0.2).abs() < 1e-6);
        assert!((out[2] - 0.3).abs() < 1e-6);
    }

    #[test]
    fn it_wraps_without_losing_anything() {
        // ⛔ The cursors are monotonic and masked, so the wrap is invisible.
        // A ring that reset its indices at capacity would lose a block every
        // time round — a click every 341 ms at 16 384 samples and 48 kHz.
        let ring = SampleRing::new(8);
        let mut out = [0.0_f32; 4];
        for round in 0..10 {
            #[allow(clippy::cast_precision_loss)]
            let value = round as f32;
            assert_eq!(ring.push(&[value; 4]), 4);
            assert_eq!(ring.drain(&mut out), 4);
            for sample in out {
                assert!((sample - value).abs() < 1e-6, "round {round}: {sample}");
            }
        }
        assert_eq!(ring.dropped(), 0);
    }

    #[test]
    fn a_full_ring_drops_and_counts_rather_than_blocking() {
        // ⛔ **A dropout in the take, said out loud.** The audio thread cannot
        // block on a stalled disk, so the only honest options are to drop and
        // report or to drop and lie. Build Philosophy §5.
        let ring = SampleRing::new(4);
        assert_eq!(ring.push(&[0.1; 4]), 4);
        assert_eq!(ring.push(&[0.2; 4]), 0, "it wrote past the end");
        assert_eq!(ring.dropped(), 4);
    }

    #[test]
    fn a_partial_push_takes_what_fits_and_counts_the_rest() {
        let ring = SampleRing::new(4);
        assert_eq!(ring.push(&[0.1; 3]), 3);
        assert_eq!(ring.push(&[0.2; 3]), 1);
        assert_eq!(ring.dropped(), 2);
    }

    #[test]
    fn draining_more_than_is_there_takes_what_there_is() {
        let ring = SampleRing::new(16);
        ring.push(&[0.5; 3]);
        let mut out = [0.0_f32; 10];
        assert_eq!(ring.drain(&mut out), 3);
        assert_eq!(ring.drain(&mut out), 0);
    }

    #[test]
    fn length_and_emptiness_track_the_cursors() {
        let ring = SampleRing::new(16);
        assert!(ring.is_empty());
        ring.push(&[0.1; 5]);
        assert_eq!(ring.len(), 5);
        let mut out = [0.0_f32; 2];
        ring.drain(&mut out);
        assert_eq!(ring.len(), 3);
    }

    #[test]
    fn nothing_is_written_when_the_track_is_not_armed() {
        let arm = Arm::default();
        assert!(!should_write(&arm, true, 0), "an unarmed track recorded");
        arm.set_armed(true);
        assert!(should_write(&arm, true, 0));
    }

    #[test]
    fn nothing_is_written_when_the_transport_is_not_recording() {
        // ⚠ Armed but only playing. A track that recorded while playing back
        // would overwrite the take a producer was listening to.
        let arm = Arm::default();
        arm.set_armed(true);
        assert!(!should_write(&arm, false, 0));
    }

    #[test]
    fn a_punch_writes_only_inside_its_range() {
        let arm = Arm::default();
        arm.set_armed(true);
        assert!(arm.set_punch(Some(Punch {
            start: 100,
            end: 200,
        })));

        assert!(!should_write(&arm, true, 99), "it punched in early");
        assert!(should_write(&arm, true, 100), "it missed the punch in");
        assert!(should_write(&arm, true, 199));
        // ⛔ Exclusive. Including the end frame overwrites one frame of what
        // follows — inaudible alone, and it accumulates over a comping session.
        assert!(
            !should_write(&arm, true, 200),
            "it punched out one frame late"
        );
    }

    #[test]
    fn a_backwards_punch_is_refused_rather_than_silently_swapped() {
        let arm = Arm::default();
        assert!(!arm.set_punch(Some(Punch {
            start: 200,
            end: 100
        })));
        assert!(arm.punch().is_none());
    }

    #[test]
    fn clearing_the_punch_records_everything_again() {
        let arm = Arm::default();
        arm.set_armed(true);
        arm.set_punch(Some(Punch {
            start: 100,
            end: 200,
        }));
        assert!(!should_write(&arm, true, 50));
        assert!(arm.set_punch(None));
        assert!(should_write(&arm, true, 50));
    }

    /// A scratch path named after the test, so a failure leaves something to
    /// go and look at.
    fn scratch(name: &str) -> std::path::PathBuf {
        let mut path = std::env::temp_dir();
        path.push(format!("wavelyne-session-{name}.wav"));
        let _ = std::fs::remove_file(&path);
        path
    }

    #[test]
    fn a_take_reaches_the_disk_through_the_ring_and_the_thread() {
        // ⛔ The whole path, end to end: the audio thread pushes, a separate
        // thread drains and writes, and the file is playable afterwards.
        let path = scratch("roundtrip");
        let ring = Arc::new(SampleRing::new(1 << 14));
        let session =
            TakeSession::start(&path, 1, 48_000, Arc::clone(&ring)).expect("opens the take");

        for _ in 0..40 {
            // 40 pushes of 256 samples: more than one drain chunk, so the
            // thread genuinely loops.
            assert_eq!(session.ring().push(&[0.5_f32; 256]), 256);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }

        let take = session.finish().expect("finishes");
        assert_eq!(take.frames, 40 * 256, "samples were lost on the way");
        assert!(take.truncated_by.is_none());
        assert_eq!(crate::wav::repair(&path), Ok(40 * 256));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn finishing_drains_what_is_still_in_the_ring() {
        // ⛔ **Stopped AND drained, in that order.** Checking the stop flag
        // before the ring would discard whatever was still in it — the last few
        // hundred milliseconds of the take, which is usually the end of a phrase.
        let path = scratch("drain-on-stop");
        let ring = Arc::new(SampleRing::new(1 << 14));
        let session =
            TakeSession::start(&path, 1, 48_000, Arc::clone(&ring)).expect("opens the take");

        // Push and stop immediately, with no chance for the thread to have run.
        session.ring().push(&[0.25_f32; 4_096]);
        let take = session.finish().expect("finishes");

        assert_eq!(take.frames, 4_096, "the tail of the take was dropped");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_take_that_records_nothing_is_still_a_valid_file() {
        // ⚠ Arming and stopping without playing. It must open, not be a stub
        // somebody has to delete by hand.
        let path = scratch("silent");
        let ring = Arc::new(SampleRing::new(1 << 10));
        let session = TakeSession::start(&path, 2, 48_000, ring).expect("opens");
        let take = session.finish().expect("finishes");
        assert_eq!(take.frames, 0);
        assert_eq!(crate::wav::repair(&path), Ok(0));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn opening_a_take_somewhere_unwritable_fails_before_anything_is_recorded() {
        // ⛔ It fails **here**, not after the performance. That is the
        // difference between "choose another folder" and "that take is gone".
        let ring = Arc::new(SampleRing::new(1 << 10));
        let bad = std::path::Path::new("")
            .join("no-such-directory-wavelyne")
            .join("take.wav");
        assert!(TakeSession::start(bad, 1, 48_000, ring).is_err());
    }

    #[test]
    fn the_input_channel_is_remembered() {
        let arm = Arm::default();
        assert_eq!(arm.input(), 0);
        arm.set_input(3);
        assert_eq!(arm.input(), 3);
    }
}

/// How long the writer thread sleeps when the ring is empty.
///
/// ⚠ **Long enough not to spin, short enough not to be the reason the ring
/// overruns.** A ring of 65 536 samples at 48 kHz stereo holds 680 ms; waking
/// every 10 ms means the writer has to fall sixty-eight wake-ups behind before
/// anything is lost, which only a genuinely stalled disk does.
const IDLE_SLEEP: std::time::Duration = std::time::Duration::from_millis(10);

/// How many samples the writer moves per pass.
///
/// ⚠ Allocated once, on the writer thread, and reused. This thread is allowed
/// to allocate — it is not the audio thread — but doing it per pass would be a
/// megabyte of churn a second for no reason.
const DRAIN_CHUNK: usize = 8_192;

/// A recording in progress: the ring, and the thread draining it to disk.
///
/// ⛔ **The thread is the whole point.** Every file operation — `create`,
/// `write`, `seek`, `flush` — is a syscall, and the audio callback cannot make
/// one. The callback pushes; this drains.
#[derive(Debug)]
pub struct TakeSession {
    ring: Arc<SampleRing>,
    stop: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<std::io::Result<Take>>>,
}

impl TakeSession {
    /// Opens the take and starts draining into it.
    ///
    /// # Errors
    /// Anything the filesystem raises while creating the file. ⚠ It fails
    /// **here**, before a single sample is recorded, rather than after the
    /// performance — which is the difference between "choose another folder"
    /// and "that take is gone".
    pub fn start(
        path: impl AsRef<Path>,
        channels: u16,
        sample_rate: u32,
        ring: Arc<SampleRing>,
    ) -> std::io::Result<Self> {
        let mut writer = TakeWriter::create(path, channels, sample_rate)?;
        let stop = Arc::new(AtomicBool::new(false));
        let for_thread = Arc::clone(&stop);
        let ring_for_thread = Arc::clone(&ring);

        let worker = std::thread::Builder::new()
            .name("wavelyne-take-writer".to_owned())
            .spawn(move || {
                let mut scratch = vec![0.0_f32; DRAIN_CHUNK];
                // ⛔ **A bounded tail, so `finish` always returns.** The old loop
                // read the stop flag only on an EMPTY drain — so with the
                // transport still rolling and still armed, the audio thread kept
                // refilling the ring, `taken` was never zero, and the flag was
                // never reached. `finish()` then joined a thread that could not
                // finish. Before the seam moved that join off the UI thread it
                // hung the window; after, it leaks the thread and latches
                // `finishing` for the rest of the session.
                //
                // ⚠ The budget is what the ring can already hold, plus a margin.
                // That captures the tail of the performance — the whole reason
                // the flag is checked after draining rather than before — without
                // promising to outrun a producer that never stops.
                let mut tail = ring_for_thread.capacity() / DRAIN_CHUNK + 2;
                loop {
                    let stopping = for_thread.load(Ordering::Acquire);
                    let taken = ring_for_thread.drain(&mut scratch);
                    if stopping {
                        if taken > 0 {
                            let _ = writer.write(&scratch[..taken]);
                        }
                        tail = tail.saturating_sub(1);
                        if taken == 0 || tail == 0 {
                            break;
                        }
                        continue;
                    }
                    if taken > 0 {
                        // ⛔ A failed write does not end the loop. `TakeWriter`
                        // remembers the failure and keeps refusing; the loop
                        // keeps draining so the audio thread is never blocked by
                        // a full ring it cannot empty. The take is finished with
                        // whatever fitted — the roadmap's disk-full rule.
                        let _ = writer.write(&scratch[..taken]);
                    } else {
                        std::thread::sleep(IDLE_SLEEP);
                    }
                }
                writer.finish()
            })?;

        Ok(Self {
            ring,
            stop,
            worker: Some(worker),
        })
    }

    /// The ring the audio thread pushes into.
    #[must_use]
    pub fn ring(&self) -> &Arc<SampleRing> {
        &self.ring
    }

    /// ⛔ Samples the audio thread had nowhere to put — a gap in the take.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.ring.dropped()
    }

    /// Stops, drains what is left, and closes the file.
    ///
    /// # Errors
    /// A failure while patching the header. ⚠ Even then the samples are on disk
    /// and `wav::repair` recovers them.
    pub fn finish(mut self) -> std::io::Result<Take> {
        self.stop.store(true, Ordering::Release);
        match self.worker.take() {
            Some(handle) => handle
                .join()
                .unwrap_or_else(|_| Err(std::io::Error::other("the take writer panicked"))),
            None => Err(std::io::Error::other("the take was already finished")),
        }
    }
}

impl Drop for TakeSession {
    /// ⚠ Stops the thread if `finish` was never called.
    ///
    /// ⛔ It does **not** join, and does not try to return the take: a `Drop`
    /// that blocked could hang the UI thread on a stalled disk. The header is
    /// left unpatched and `wav::repair` is what recovers it — which is the same
    /// path a hard kill takes, so it is a path that gets exercised.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}
