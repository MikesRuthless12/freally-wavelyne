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

/// ⛔ **The slack a settled input keeps for a late callback**, in frames — R1
/// (review item 12). ⚠ 5.3 ms at 48 kHz: a thread woken that late is a slow
/// machine, not a broken one, and it must not put a gap in a take.
pub const JITTER_FRAMES: usize = 256;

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
    /// The largest recent push — for the input ring, the input callback's
    /// period. ⚠ Written only by the one writer, and it decays: see
    /// `note_burst`.
    burst: AtomicUsize,
    /// ⛔ **Whether a settling drain is building the ring back up to its
    /// level** — F1, final review of 2026-09-25 (item 3). ⚠ The one READER's:
    /// set when the ring falls below its jitter slack (and for a fresh ring),
    /// cleared when it reaches the level. See [`Self::drain_live`].
    filling: AtomicBool,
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
            burst: AtomicUsize::new(0),
            // ⚠ A fresh ring has nothing in it: it builds up to its level.
            filling: AtomicBool::new(true),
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
        self.push_with(samples.len(), |offset| samples[offset])
    }

    /// ⛔⛔ **Pushes WHOLE FRAMES of `channels` interleaved lanes** — R1 (review
    /// item 16). The input callback's call.
    ///
    /// ▶ [`Self::push`] takes whatever fits, sample by sample. The capacity is
    /// a power of two, so for a 3-, 6-, 10- or 18-channel interface the room
    /// left at an overflow is rarely a whole frame: the stray samples went in,
    /// the next callback's frames began mid-frame, and from then on every lane
    /// read its neighbour's input — for the rest of the session. ⚠ A frame that
    /// does not fit whole is dropped whole, and counted.
    pub fn push_frames(&self, samples: &[f32], channels: usize) -> usize {
        let lanes = channels.max(1);
        let whole = samples.len() / lanes * lanes;
        self.note_burst(whole);
        let write = self.write.load(Ordering::Relaxed);
        let read = self.read.load(Ordering::Acquire);
        let free = (self.capacity() - write.wrapping_sub(read)) / lanes * lanes;
        let taken = whole.min(free);
        for (offset, sample) in samples.iter().take(taken).enumerate() {
            self.slots[write.wrapping_add(offset) & self.mask]
                .store(sample.to_bits(), Ordering::Relaxed);
        }
        // ⛔ Published after the samples, exactly as `push` does.
        self.write
            .store(write.wrapping_add(taken), Ordering::Release);
        if taken < samples.len() {
            self.dropped
                .fetch_add((samples.len() - taken) as u64, Ordering::Relaxed);
        }
        taken
    }

    /// ⛔ **Counts samples a take lost somewhere else** — R1 (review item 12).
    ///
    /// ⚠ For the output callback: an input that under-ran while the transport
    /// was writing put zeros in the take, and they belong in this take's
    /// [`Self::dropped`], which is what its report shows.
    pub fn note_lost(&self, samples: usize) {
        if samples > 0 {
            self.dropped.fetch_add(samples as u64, Ordering::Relaxed);
        }
    }

    /// ⛔ **Pushes `count` samples, each made by `sample` from its index** — the
    /// listening tap's call (TASK-405), which mixes a stereo pair to one lane as
    /// it goes rather than through a temporary the audio thread would have to
    /// allocate. ⛔ **The audio thread. Allocates nothing, never blocks.**
    ///
    /// Returns how many were taken; anything that did not fit is counted in
    /// [`Self::dropped`], exactly as [`Self::push`] counts it — which is this,
    /// over a slice.
    pub fn push_with(&self, count: usize, mut sample: impl FnMut(usize) -> f32) -> usize {
        self.note_burst(count);
        let write = self.write.load(Ordering::Relaxed);
        let read = self.read.load(Ordering::Acquire);
        let free = self.capacity() - write.wrapping_sub(read);
        let taken = count.min(free);
        for offset in 0..taken {
            self.slots[write.wrapping_add(offset) & self.mask]
                .store(sample(offset).to_bits(), Ordering::Relaxed);
        }
        // ⛔ `Release` **after** the samples are in, so a reader that sees the
        // new cursor is guaranteed to see the samples behind it. Publishing the
        // cursor first would let the writer thread read slots that have not been
        // written yet — a burst of whatever was there last, in the take.
        self.write
            .store(write.wrapping_add(taken), Ordering::Release);
        if taken < count {
            self.dropped
                .fetch_add((count - taken) as u64, Ordering::Relaxed);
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

    /// ⛔⛔ **PUSH ONE LANE OF AN INTERLEAVED BLOCK** — the record tap's call.
    ///
    /// ▶ SPA23: the tap pushed a take one sample at a time, a load, a store and
    /// a release per sample. This is one claim and one publish per span.
    ///
    /// Takes `input[frame * channels + lane]` for every frame in `frames`, in
    /// order. A frame the input does not reach is skipped — `NodeKind::Capture`
    /// makes the same decision about a short input. Returns how many were
    /// taken; anything that did not fit is counted in [`Self::dropped`].
    pub fn push_lane(
        &self,
        input: &[f32],
        channels: usize,
        lane: usize,
        frames: std::ops::Range<usize>,
    ) -> usize {
        if channels == 0 || lane >= channels || input.len() <= lane {
            return 0;
        }
        // ⚠ The frames the input actually reaches: `f · channels + lane` must
        // be inside it.
        let reachable = (input.len() - lane).div_ceil(channels);
        let end = frames.end.min(reachable);
        let start = frames.start.min(end);
        let wanted = end - start;
        self.note_burst(wanted);

        let write = self.write.load(Ordering::Relaxed);
        let read = self.read.load(Ordering::Acquire);
        let free = self.capacity() - write.wrapping_sub(read);
        let taken = wanted.min(free);
        for offset in 0..taken {
            let sample = input[(start + offset) * channels + lane];
            self.slots[write.wrapping_add(offset) & self.mask]
                .store(sample.to_bits(), Ordering::Relaxed);
        }
        // ⛔ Published after the samples, exactly as `push` does.
        self.write
            .store(write.wrapping_add(taken), Ordering::Release);
        if taken < wanted {
            self.dropped
                .fetch_add((wanted - taken) as u64, Ordering::Relaxed);
        }
        taken
    }

    /// ⛔⛔ **DRAIN THE LIVE INPUT, SETTLING ITS BACKLOG FIRST** — CRPA9.
    ///
    /// The output callback's call for the input ring. With `settle` false this
    /// is exactly [`Self::drain`].
    ///
    /// ▶ **The input stream opens BEFORE the output**, and whatever it captured
    /// in between sat at the front of this ring for the rest of the session: a
    /// FIFO delay nobody chose, different on every launch, on every device
    /// reopen, and growing wherever the input's clock ran faster than the
    /// output's. Every take was placed by it.
    ///
    /// ⛔ **Settling holds the ring at one level whatever the launch did**, so
    /// every take opens at the same latency. The engine settles on every block
    /// the transport is not writing, so a take always opens from a settled
    /// ring; ⚠ it never settles WHILE writing, because inside a take a skip is
    /// a click.
    ///
    /// ⛔⛔ **THE LEVEL HAS SLACK FOR A LATE CALLBACK** — R1 (review item 12).
    /// ▶ It kept exactly this block plus one input period, so the ring sat at
    /// the bottom of its swing and reached zero right on time: a 480-frame input
    /// under a 128-frame output under-ran whenever an input callback was a
    /// millisecond late, and the gap went into the take as zeros. The level is
    /// now this block, one period and [`JITTER_FRAMES`]:
    /// - above it by more than a period and a block, the oldest samples go —
    ///   the hysteresis, so the ordinary swing of two unsynchronised callbacks
    ///   is never trimmed (each trim is a skip in what is being monitored);
    /// - below it — for a fresh ring, or one that fell below its slack — this
    ///   drain holds back what it is short, so a ring that started nearly empty
    ///   builds the same slack as one that started full — and the latency is
    ///   the same either way, which is what CRPA9 is for.
    ///
    /// ⚠ `channels` keeps every skip and hold on a frame boundary: the ring is
    /// interleaved, and moving by a sample that is not a whole frame would swap
    /// left and right for the rest of the session.
    ///
    /// ⛔⛔ **AND IT HOLDS BACK ONLY ON A TRUE SHORTFALL** — F1, final review of
    /// 2026-09-25 (item 3). ▶ It held back whenever the ring was below the
    /// level, and a trim leaves the ring AT the level: a 480-frame input under
    /// 128-frame blocks then drained 128 and handed the next three blocks
    /// NOTHING, because each of them fell below the level before the next input
    /// period arrived — three blocks of silence in what the producer was
    /// monitoring, after every trim. ⚠ Trimming to the middle of the band was
    /// the other cure, and it breaks CRPA9: a ring trimmed from above would
    /// settle half a band higher than one built up from below, so a take's
    /// latency would depend on how long the input ran first again. ✅ So the
    /// trim still goes to the level, and the hold-back LATCHES: it engages when
    /// the ring has fallen below its jitter slack (the ordinary swing after a
    /// trim never does), or for a fresh ring, and then builds it back up to the
    /// level, where it lets go. ⚠ The cost: a ring that drifts down (an input
    /// clock slower than the output's) now wanders as low as the slack before
    /// it is rebuilt, rather than being clipped back at every block — one gap
    /// when it is rebuilt instead of many clicks, and only while not writing.
    pub fn drain_live(&self, out: &mut [f32], channels: usize, settle: bool) -> usize {
        if !settle {
            return self.drain(out);
        }
        let lanes = channels.max(1);
        let read = self.read.load(Ordering::Relaxed);
        let write = self.write.load(Ordering::Acquire);
        let available = write.wrapping_sub(read);
        let burst = self.burst();
        let slack = JITTER_FRAMES * lanes;
        let level = out.len().saturating_add(burst).saturating_add(slack);
        let ceiling = level.saturating_add(burst).saturating_add(out.len());
        if available > ceiling {
            let skip = (available - level) / lanes * lanes;
            // ⛔ The reader's own cursor, moved by the one reader — the
            // single-consumer rule is kept, not bent.
            self.read.store(read.wrapping_add(skip), Ordering::Release);
            self.filling.store(false, Ordering::Relaxed);
            return self.drain(out);
        }
        // ⚠ The latch — see above. Read and written by the one reader only.
        let filling = if available < slack {
            true
        } else {
            self.filling.load(Ordering::Relaxed) && available < level
        };
        self.filling.store(filling, Ordering::Relaxed);
        if filling {
            // ⚠ Hold back: leave `level − out` behind after this drain.
            let give = available.saturating_sub(level - out.len()) / lanes * lanes;
            let give = give.min(out.len());
            return self.drain(&mut out[..give]);
        }
        self.drain(out)
    }

    /// The largest recent push this ring has taken — the input callback's
    /// period, for the input ring.
    #[must_use]
    pub fn burst(&self) -> usize {
        self.burst.load(Ordering::Relaxed)
    }

    /// ⚠ The writer's own record of its largest recent push. One writer, so a
    /// load and a store rather than a read-modify-write on the audio thread.
    ///
    /// ⛔ **It decays** — R1 (review item 16). ▶ It was the largest push EVER,
    /// so one oversized callback — a driver catching up after a stall — set the
    /// settling margin for the rest of the session. ⚠ It falls by a
    /// sixty-fourth a push and never below the push in hand, so a steady period
    /// holds it exactly and a one-off is forgotten in about 140 pushes.
    fn note_burst(&self, samples: usize) {
        let held = self.burst.load(Ordering::Relaxed);
        self.burst
            .store(samples.max(held - held / 64), Ordering::Relaxed);
    }

    /// Drains into `out`. ⚠ The one reader's call: the writer thread for a
    /// take's ring — and the OUTPUT callback for the input ring, which is where
    /// `engine` pulls each block's captured frames. Allocation- and lock-free
    /// either way.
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

/// ⛔⛔ **WHICH FRAMES OF ONE SPAN THE TAKE GETS** — CRPA10.
///
/// The span starts at `start_subtick` and moves `subticks_per_frame` a frame.
/// `not_before` is where writing begins inside this span — the record point on
/// the block where a count-in hands over, and `0` on every other block.
///
/// ▶ **The tap used to ask [`should_write`] once per BLOCK, at the position the
/// block ENDED on.** So a punch-in block went into the take whole — frames
/// before the punch included — the punch-out block was dropped whole — frames
/// before the punch-out included — and a count-in's handover block went in
/// whole, count-in and all. The take was then placed at the punch or record
/// point, so the performance sat up to a block late against the grid, and
/// against the MIDI take recorded beside it, whose notes carry their own
/// positions.
///
/// ⛔ **This is `should_write` at every frame's own position**, answered as the
/// one range those frames make — `the_span_rule_is_the_frame_rule_at_a_fractional_rate`
/// holds the two against each other.
#[must_use]
pub fn writable(
    arm: &Arm,
    start_subtick: u64,
    subticks_per_frame: f64,
    frames: usize,
    not_before: u64,
) -> std::ops::Range<usize> {
    if frames == 0 || !arm.armed() {
        return 0..0;
    }
    let punch = arm.punch();
    let from = punch.map_or(not_before, |range| range.start.max(not_before));
    let first = first_frame_at(start_subtick, subticks_per_frame, frames, from);
    let end = punch.map_or(frames, |range| {
        first_frame_at(start_subtick, subticks_per_frame, frames, range.end)
    });
    first..end.max(first)
}

/// Where frame `frame` of a span sits. ⚠ The truncating product the transport
/// itself moves by, so a boundary here is a boundary there.
fn position_of(start: u64, rate: f64, frame: usize) -> u64 {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let moved = (frame as f64 * rate) as u64;
    start.saturating_add(moved)
}

/// The first frame of the span at or past `target`, or `frames` for none.
fn first_frame_at(start: u64, rate: f64, frames: usize, target: u64) -> usize {
    if target <= start {
        return 0;
    }
    // ⚠ A span that does not move never gets there — the count-in's parked
    // pre-roll, or a tempo map that answered nonsense.
    if rate.is_nan() || rate <= 0.0 {
        return frames;
    }
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let mut frame = (((target - start) as f64 / rate).ceil() as usize).min(frames);
    // ⚠ Division then truncation can land a frame either side of the product
    // above; settle on the frame the product itself names. One step at most.
    while frame > 0 && position_of(start, rate, frame - 1) >= target {
        frame -= 1;
    }
    while frame < frames && position_of(start, rate, frame) < target {
        frame += 1;
    }
    frame
}

/// Taps in the input rate converter's filter, per unit of decimation.
///
/// ⚠ 32, the same trade `wavelyne_explorer::resample` makes for a file in a
/// session at another rate: a narrow enough transition that its guard band is
/// inaudible, for 32 multiply-accumulates per sample per channel — on the input
/// callback's thread, which does nothing else.
///
/// ⛔ **Per unit of the ratio when converting DOWN** — R1 (review item 16).
/// ▶ The cutoff falls with the ratio and a fixed-length window's transition
/// band does not, so at 192 kHz into 48 kHz 32 taps let a 30 kHz component
/// through at −22 dB — folded to 18 kHz in the take — and drooped the top of
/// the audible band by 4 dB. See [`InputFeed::new`].
const FEED_TAPS: usize = 32;

/// Sub-sample positions the kernel table holds; positions between two are
/// interpolated linearly.
const FEED_PHASES: usize = 128;

/// ⛔ How far the cutoff sits below the lower Nyquist — a brick wall needs an
/// infinite filter, and backing off is what gives 32 taps a real stopband.
const FEED_GUARD: f64 = 0.92;

/// Input frames converted per pass, so the scratch is sized once.
///
/// ⚠ Larger than any input period a driver hands over in practice, so one
/// callback is one push — which is what `SampleRing::burst` measures, and what
/// settling keeps room for.
const FEED_CHUNK: usize = 4_096;

/// ⛔ **The largest rate change converted.** Past it the feed passes samples
/// through unchanged — see [`InputFeed::new`] — because a ratio that large is
/// a device reporting nonsense rather than a microphone.
const FEED_MAX_RATIO: f64 = 8.0;

/// ⛔⛔ **THE INPUT CALLBACK'S BODY, AT THE OUTPUT'S RATE** — CRPA9.
///
/// ▶ **The input device opened at its own default rate and nothing checked it
/// against the output's.** The output callback drains one input frame per
/// output frame, so a 44.1 kHz microphone under a 48 kHz output under-ran every
/// block — about 8 % of every take was the zeros a short read is filled with,
/// and what remained played 8.8 % fast. The other way round, the ring filled
/// until it overflowed.
///
/// ⛔ **Converted rather than refused, and the reason is WASAPI shared mode.**
/// A shared-mode endpoint runs at the rate its mix format says and nothing
/// else — `cpal` offers no other rate for it — and a USB microphone at 44.1 kHz
/// beside an interface at 48 kHz is the most ordinary setup there is. Refusing
/// would take recording away from exactly that producer with a message they
/// can only act on in the Windows control panel. So [`pick_input_config`]
/// opens the input at the output's rate whenever the device offers it (no
/// conversion at all), and this converts when it does not.
///
/// ⚠ **A windowed-sinc converter**, polyphase and streaming: Blackman-windowed,
/// cut off below the lower of the two Nyquists so a faster input is filtered
/// before it is decimated. ⛔ **Allocation-free per call** — every buffer is
/// sized in [`Self::new`], off the audio thread.
///
/// ⚠ **Two devices on two clocks still drift** — nominally 48 kHz is 48 000 ±
/// a few parts per million. That is not corrected here;
/// [`SampleRing::drain_live`] settles whatever it accumulates between takes.
#[derive(Debug)]
pub struct InputFeed {
    /// Interleaved lanes.
    channels: usize,
    /// ⛔ Taps in the filter — [`FEED_TAPS`] times the decimation ratio,
    /// rounded up. R1 (review item 16).
    taps: usize,
    /// Half of `taps`: how many input frames the filter reads either side.
    half: usize,
    /// Input frames per output frame.
    step: f64,
    /// ⚠ `false` for equal rates, where a push is a plain copy.
    converting: bool,
    /// `(FEED_PHASES + 1) × taps`, phase-major — one extra row so the
    /// interpolation at a fraction just under 1 has a neighbour.
    kernel: Box<[f32]>,
    /// Input frames not yet fully consumed, interleaved.
    history: Box<[f32]>,
    /// How many frames of `history` are filled.
    held: usize,
    /// Where the next output frame falls, in `history` frames.
    at: f64,
    /// Converted frames, interleaved, waiting to be pushed.
    out: Box<[f32]>,
}

impl InputFeed {
    /// A feed from a device at `input_rate` into a ring the output callback
    /// drains at `output_rate`. ⛔ **Off the audio thread** — this allocates.
    ///
    /// ⚠ A rate of zero, or a ratio past eight, is a device reporting nonsense:
    /// the feed then passes samples through unchanged, which is what happened
    /// before any of this existed, rather than guess.
    #[must_use]
    pub fn new(input_rate: u32, output_rate: u32, channels: u16) -> Self {
        let channels = usize::from(channels.max(1));
        let step = if input_rate == 0 || output_rate == 0 {
            1.0
        } else {
            f64::from(input_rate) / f64::from(output_rate)
        };
        let converting = input_rate != output_rate
            && input_rate > 0
            && output_rate > 0
            && (1.0 / FEED_MAX_RATIO..=FEED_MAX_RATIO).contains(&step);
        if !converting {
            return Self {
                channels,
                taps: FEED_TAPS,
                half: FEED_TAPS / 2,
                step: 1.0,
                converting: false,
                kernel: Box::new([]),
                history: Box::new([]),
                held: 0,
                at: 0.0,
                out: Box::new([]),
            };
        }

        // ⛔ **Below the LOWER Nyquist.** Converting down, everything above the
        // output's Nyquist must go before it is decimated or it folds back as
        // inharmonic tones; converting up, the input's own band is the limit.
        let cutoff = FEED_GUARD * (1.0 / step).min(1.0);
        // ⛔ R1: and the window long enough for that cutoff — the taps scale
        // with the decimation, so the transition band is the same width at the
        // output whatever the input's rate. At most eight times, by the ratio's
        // own bound.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let taps_wide = FEED_TAPS * (step.ceil() as usize).max(1);
        let half = taps_wide / 2;
        let mut kernel = vec![0.0_f32; (FEED_PHASES + 1) * taps_wide];
        let mut taps = vec![0.0_f64; taps_wide];
        for (phase, row) in kernel.chunks_mut(taps_wide).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let fraction = phase as f64 / FEED_PHASES as f64;
            for (tap, value) in taps.iter_mut().enumerate() {
                // ⚠ The tap's distance from the output position, in input
                // frames: tap 0 reads the frame `half - 1` before it.
                #[allow(clippy::cast_precision_loss)]
                let distance = tap as f64 - (half as f64 - 1.0) - fraction;
                *value = cutoff * sinc(cutoff * distance) * blackman(distance, half);
            }
            // ⛔ **Each phase sums to exactly one**, so a constant — DC, or a
            // held note's offset — comes through at its own level at every
            // fraction rather than rippling with the phase.
            let sum: f64 = taps.iter().sum();
            for (slot, value) in row.iter_mut().zip(taps.iter().copied()) {
                #[allow(clippy::cast_possible_truncation)]
                {
                    *slot = if sum.abs() > f64::EPSILON {
                        (value / sum) as f32
                    } else {
                        0.0
                    };
                }
            }
        }

        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let most_out = ((taps_wide + FEED_CHUNK) as f64 / step).ceil() as usize + 2;
        Self {
            channels,
            taps: taps_wide,
            half,
            step,
            converting: true,
            kernel: kernel.into_boxed_slice(),
            // ⚠ Primed with `half - 1` frames of silence, so the first output
            // frame is the first input frame, with the left half of its filter
            // reading the silence before the device started.
            history: vec![0.0; (taps_wide + FEED_CHUNK) * channels].into_boxed_slice(),
            held: half - 1,
            #[allow(clippy::cast_precision_loss)]
            at: (half - 1) as f64,
            out: vec![0.0; most_out * channels].into_boxed_slice(),
        }
    }

    /// Input frames per output frame. ⚠ `1.0` when nothing is converted.
    #[must_use]
    pub fn ratio(&self) -> f64 {
        self.step
    }

    /// Whether the two rates differ and this is converting.
    #[must_use]
    pub fn converting(&self) -> bool {
        self.converting
    }

    /// ⛔ **One input callback's samples, into the ring, at the output's rate.**
    /// ⛔ The input callback's thread: allocates nothing, never blocks.
    pub fn push(&mut self, input: &[f32], ring: &SampleRing) {
        if !self.converting {
            // ⛔ R1: whole frames — see `SampleRing::push_frames`.
            ring.push_frames(input, self.channels);
            return;
        }
        let lanes = self.channels;
        let (taps, half) = (self.taps, self.half);
        for chunk in input.chunks(FEED_CHUNK * lanes) {
            // ⚠ Whole frames only. A callback that ended mid-frame is a driver
            // defect; the stray samples are dropped rather than rotating every
            // lane after them.
            let frames = chunk.len() / lanes;
            let start = self.held * lanes;
            self.history[start..start + frames * lanes].copy_from_slice(&chunk[..frames * lanes]);
            self.held += frames;

            let capacity = self.out.len() / lanes;
            let mut produced = 0;
            loop {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let base = self.at as usize;
                if base + half >= self.held || produced >= capacity {
                    break;
                }
                #[allow(clippy::cast_precision_loss)]
                let phase = (self.at - base as f64) * FEED_PHASES as f64;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let row = (phase as usize).min(FEED_PHASES - 1);
                #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
                let blend = (phase - row as f64) as f32;
                let near = &self.kernel[row * taps..(row + 1) * taps];
                let far = &self.kernel[(row + 1) * taps..(row + 2) * taps];
                let first = base + 1 - half;
                let window = &self.history[first * lanes..(first + taps) * lanes];
                for lane in 0..lanes {
                    let sum: f32 = near
                        .iter()
                        .zip(far)
                        .zip(window.iter().skip(lane).step_by(lanes))
                        .map(|((near, far), sample)| sample * (near + blend * (far - near)))
                        .sum();
                    self.out[produced * lanes + lane] = sum;
                }
                produced += 1;
                self.at += self.step;
            }
            ring.push_frames(&self.out[..produced * lanes], lanes);

            // ⚠ Keep only what the next output frame's filter still reads.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let keep_from = (self.at as usize).saturating_sub(half - 1).min(self.held);
            self.history
                .copy_within(keep_from * lanes..self.held * lanes, 0);
            self.held -= keep_from;
            #[allow(clippy::cast_precision_loss)]
            {
                self.at -= keep_from as f64;
            }
        }
    }
}

/// The normalised sinc, `sin(πx)/(πx)`.
fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        return 1.0;
    }
    let angle = std::f64::consts::PI * x;
    angle.sin() / angle
}

/// A Blackman window over `±half` input frames.
fn blackman(distance: f64, half: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let half = half as f64;
    if distance.abs() >= half {
        return 0.0;
    }
    let angle = std::f64::consts::PI * distance / half;
    0.42 + 0.5 * angle.cos() + 0.08 * (2.0 * angle).cos()
}

/// ⛔⛔ **WHICH INPUT CONFIGURATION TO OPEN** — CRPA9.
///
/// ⛔ **The output's rate, in float, whenever the device offers it** — no
/// conversion is better than a good one. The same channel count as the
/// device's default is preferred, then any. ⚠ Otherwise the default, and
/// [`InputFeed`] converts — which on WASAPI shared mode is always, because a
/// shared endpoint offers only its mix format's rate.
#[must_use]
pub fn pick_input_config(
    default: cpal::SupportedStreamConfig,
    supported: &[cpal::SupportedStreamConfigRange],
    output_rate: u32,
) -> cpal::SupportedStreamConfig {
    let wanted = cpal::SampleRate(output_rate);
    if output_rate == 0 || default.sample_rate() == wanted {
        return default;
    }
    let fits = |range: &&cpal::SupportedStreamConfigRange| {
        range.sample_format() == cpal::SampleFormat::F32
            && (range.min_sample_rate()..=range.max_sample_rate()).contains(&wanted)
    };
    supported
        .iter()
        .filter(fits)
        .find(|range| range.channels() == default.channels())
        .or_else(|| supported.iter().find(fits))
        .and_then(|range| (*range).try_with_sample_rate(wanted))
        .unwrap_or(default)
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

    /// ⛔⛔ TASK-900: **what is written is heard while the take is still open** — every
    /// sample, in order, and the tail that Stop drains too.
    #[test]
    fn what_is_written_is_heard_while_the_take_is_still_open() {
        let path = scratch("heard");
        let ring = Arc::new(SampleRing::new(1 << 14));
        let heard = Arc::new(std::sync::Mutex::new(Vec::<f32>::new()));
        let sink = Arc::clone(&heard);
        let session =
            TakeSession::start_heard(&path, 1, 48_000, Arc::clone(&ring), move |samples| {
                if let Ok(mut all) = sink.lock() {
                    all.extend_from_slice(samples);
                }
            })
            .expect("opens the take");
        let so_far = || heard.lock().map(|all| all.len()).unwrap_or(0);

        assert_eq!(session.ring().push(&[0.5_f32; 1_024]), 1_024);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while so_far() < 1_024 && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(
            so_far(),
            1_024,
            "⛔ the take is still open and nothing of it was handed on"
        );

        session.ring().push(&[0.25_f32; 512]);
        let take = session.finish().expect("finishes");
        assert_eq!(take.frames, 1_536);
        let all = heard.lock().expect("the sink");
        assert_eq!(
            all.len(),
            1_536,
            "⛔ the tail Stop drained was not handed on"
        );
        assert!(all[..1_024]
            .iter()
            .all(|sample| (*sample - 0.5).abs() < f32::EPSILON));
        assert!(all[1_024..]
            .iter()
            .all(|sample| (*sample - 0.25).abs() < f32::EPSILON));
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

    // ── CRPA10: the decision is per FRAME, not per block ──────────────────

    fn armed_with(punch: Option<Punch>) -> Arm {
        let arm = Arm::default();
        arm.set_armed(true);
        assert!(arm.set_punch(punch));
        arm
    }

    /// ⛔⛔ **A PUNCH-IN INSIDE A BLOCK STARTS ON ITS OWN FRAME.** The block
    /// rule asked `should_write` once, at the block's END — so the whole block
    /// went in, including the frames before the punch, and the take began up to
    /// a block early against the clip placed at the punch.
    #[test]
    fn a_punch_in_inside_a_span_starts_on_the_punch_frame() {
        let arm = armed_with(Some(Punch {
            start: 305,
            end: 1_000_000,
        }));
        // 10 subticks a frame: frame 31 is the first at or past 305.
        assert_eq!(writable(&arm, 0, 10.0, 100, 0), 31..100);
    }

    /// ⛔⛔ **THE PUNCH-OUT BLOCK KEEPS WHAT CAME BEFORE THE PUNCH-OUT.** The
    /// block rule saw the block's end past the punch and dropped all of it.
    #[test]
    fn the_punch_out_span_keeps_the_frames_before_the_punch_out() {
        let arm = armed_with(Some(Punch { start: 0, end: 505 }));
        assert_eq!(writable(&arm, 0, 10.0, 100, 0), 0..51);
    }

    /// ⛔⛔ **A COUNT-IN HANDS OVER ON ITS OWN FRAME.** The handover was a
    /// decision made after the block, and the whole block went into the take —
    /// count-in and all.
    #[test]
    fn a_count_in_hands_over_on_the_frame_that_reaches_the_record_point() {
        let arm = armed_with(None);
        assert_eq!(writable(&arm, 0, 10.0, 100, 425), 43..100);
        // ⚠ And a later punch-in still wins over an earlier record point.
        let arm = armed_with(Some(Punch {
            start: 600,
            end: 1_000_000,
        }));
        assert_eq!(writable(&arm, 0, 10.0, 100, 425), 60..100);
    }

    /// ⚠ The span rule is the frame rule: every frame it keeps is one
    /// `should_write` keeps at that frame's own position, at a rate that is
    /// not a whole number of subticks — 120 BPM at 48 kHz.
    #[test]
    fn the_span_rule_is_the_frame_rule_at_a_fractional_rate() {
        let rate = 2_621.44;
        for (start, punch) in [
            (
                0_u64,
                Punch {
                    start: 1_000_003,
                    end: 1_900_000,
                },
            ),
            (
                999_000,
                Punch {
                    start: 1_000_003,
                    end: 2_000_000,
                },
            ),
            (
                1_500_000,
                Punch {
                    start: 0,
                    end: 1_600_001,
                },
            ),
        ] {
            let arm = armed_with(Some(punch));
            let span = writable(&arm, start, rate, 512, 0);
            for frame in 0..512 {
                #[allow(
                    clippy::cast_precision_loss,
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss
                )]
                let position = start + (frame as f64 * rate) as u64;
                assert_eq!(
                    span.contains(&frame),
                    should_write(&arm, true, position),
                    "frame {frame} at {position} against {punch:?}"
                );
            }
        }
    }

    #[test]
    fn nothing_is_writable_when_disarmed() {
        let arm = Arm::default();
        assert!(writable(&arm, 0, 10.0, 100, 0).is_empty());
    }

    #[test]
    fn one_lane_of_an_interleaved_block_is_pushed_in_order() {
        let ring = SampleRing::new(16);
        let input = [0.0, 10.0, 1.0, 11.0, 2.0, 12.0, 3.0, 13.0];
        assert_eq!(ring.push_lane(&input, 2, 1, 1..3), 2);
        let mut out = [0.0_f32; 2];
        assert_eq!(ring.drain(&mut out), 2);
        assert_eq!(out, [11.0, 12.0]);
        // ⚠ A lane the device does not have is nothing, not a panic.
        assert_eq!(ring.push_lane(&input, 2, 2, 0..4), 0);
    }

    // ── CRPA9: the input backlog ──────────────────────────────────────────

    /// One simulated launch: the input callback runs `head_start` periods
    /// before the output callback's first block, then the two alternate. The
    /// answer is how many input samples old the newest drained sample is at
    /// record time — the take's latency.
    fn latency_after(head_start: usize) -> usize {
        const PERIOD: usize = 480;
        let ring = SampleRing::new(1 << 18);
        let mut clock = 0_usize;
        let mut push = |ring: &SampleRing| {
            #[allow(clippy::cast_precision_loss)]
            let block: Vec<f32> = (clock..clock + PERIOD).map(|n| n as f32).collect();
            ring.push(&block);
            clock += PERIOD;
        };
        for _ in 0..head_start {
            push(&ring);
        }
        let mut out = [0.0_f32; PERIOD];
        // Stopped, then playing: the transport is not writing, so it settles.
        for _ in 0..20 {
            push(&ring);
            let _ = ring.drain_live(&mut out, 1, true);
        }
        // Record: from here on nothing is thrown away.
        push(&ring);
        let taken = ring.drain_live(&mut out, 1, false);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let newest = out[taken - 1] as usize;
        clock - 1 - newest
    }

    /// ⛔⛔ **CRPA9: THE SAME LATENCY WHATEVER THE LAUNCH DID.**
    ///
    /// ▶ The input stream opens before the output and the ring was never
    /// trimmed, so whatever piled up in between was a FIFO delay for the rest
    /// of the session — a different one every launch, and every take placed by
    /// it.
    #[test]
    fn a_take_has_the_same_latency_however_long_the_input_ran_first() {
        let quick = latency_after(1);
        let slow = latency_after(60);
        assert_eq!(
            quick, slow,
            "⛔ a launch whose input ran 60 periods early records {slow} samples late, \
             one that ran 1 early records {quick}"
        );
        // ⚠ R1 (review item 12): the settled level is a block, a period and
        // the jitter slack — `2 * 480` was the old, slack-free level, which
        // under-ran whenever a callback was late.
        // ⛔ F1, final review of 2026-09-25: EXACTLY that, not at most. This
        // was `slow <= 480 + JITTER_FRAMES`, an upper bound that removing the
        // slack altogether still passed. The newest sample drained at record
        // time is one period plus the slack old.
        assert_eq!(
            slow,
            480 + JITTER_FRAMES,
            "⛔ the settled latency is {slow} samples, not a period plus the jitter slack"
        );
    }

    /// ⛔⛔ **F1, final review of 2026-09-25 (item 3) — A TRIM WHILE MONITORING
    /// LEAVES NO BLOCK OF SILENCE.**
    ///
    /// ▶ A settling drain trimmed the backlog to exactly its level and held
    /// back whenever the ring was below that level. So with a 480-frame input
    /// under 128-frame blocks — WASAPI shared mode's 10 ms against a small
    /// output buffer — the block after a trim found the ring below the level
    /// before the next input period had arrived and was handed NOTHING: up to
    /// three blocks of zeros in what the producer was monitoring, after every
    /// trim. ⚠ Every phase of the input against the output, and two seconds
    /// after the trim, not just the first blocks.
    #[test]
    fn a_trim_while_monitoring_leaves_no_block_of_silence() {
        const OUT: usize = 128;
        const PERIOD: usize = 480;
        for phase in (0..PERIOD).step_by(40) {
            let ring = SampleRing::new(1 << 16);
            let period = [0.25_f32; PERIOD];
            // A backlog, as an input that opened first leaves one.
            for _ in 0..20 {
                ring.push(&period);
            }
            let mut out = [0.0_f32; OUT];
            let mut pushed = 0;
            let mut given = Vec::new();
            // ⚠ Two seconds at 48 kHz: 750 blocks of 128.
            for block in 0..750 {
                // Every input period whose moment has come, before this block.
                while pushed * PERIOD + phase <= block * OUT {
                    ring.push(&period);
                    pushed += 1;
                }
                given.push(ring.drain_live(&mut out, 1, true));
            }
            assert_eq!(
                given[0], OUT,
                "phase {phase}: the trim's own block was short"
            );
            let short: Vec<(usize, usize)> = given
                .iter()
                .enumerate()
                .filter(|(_, taken)| **taken < OUT)
                .map(|(block, taken)| (block, *taken))
                .collect();
            assert!(
                short.is_empty(),
                "⛔ phase {phase}: monitoring after a trim came up short — (block, samples): \
                 {short:?}"
            );
            // ⚠ And the trim still trimmed: the backlog is gone, not kept.
            assert!(
                ring.len() <= OUT + 2 * PERIOD + JITTER_FRAMES + OUT,
                "phase {phase}: {} samples still wait after the trim",
                ring.len()
            );
        }
    }

    /// ⛔ **A take in progress is never trimmed** — settling is a discontinuity,
    /// and inside a performance it would be a click in the take.
    #[test]
    fn a_drain_that_does_not_settle_keeps_every_sample() {
        let ring = SampleRing::new(1 << 16);
        #[allow(clippy::cast_precision_loss)]
        let ramp: Vec<f32> = (0..20_000).map(|n| n as f32).collect();
        ring.push(&ramp);
        let mut out = [0.0_f32; 512];
        let mut next = 0.0_f32;
        while ring.drain_live(&mut out, 1, false) == 512 {
            for sample in out {
                assert!(
                    (sample - next).abs() < f32::EPSILON,
                    "{sample} after {next}"
                );
                next += 1.0;
            }
        }
    }

    #[test]
    fn the_largest_push_is_remembered() {
        let ring = SampleRing::new(1 << 12);
        ring.push(&[0.0; 3]);
        ring.push(&[0.0; 480]);
        ring.push(&[0.0; 5]);
        // ⚠ R1 (review item 16): the largest RECENT push. One smaller push
        // after it takes a sixty-fourth off — this asserted exactly 480, the
        // never-decaying maximum that one oversized callback held for ever.
        assert_eq!(ring.burst(), 480 - 480 / 64);
    }

    // ── CRPA9: an input at another rate ───────────────────────────────────

    /// A sine at `hz`, sampled at `rate`, `frames` long, from frame `from`.
    fn sine(hz: f64, rate: f64, from: usize, frames: usize) -> Vec<f32> {
        (from..from + frames)
            .map(|n| {
                #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
                {
                    (0.5 * (std::f64::consts::TAU * hz * n as f64 / rate).sin()) as f32
                }
            })
            .collect()
    }

    /// Runs one second of the two callbacks against each other and answers
    /// `(samples the output asked for and did not get, what it did get)`.
    fn one_second(input_rate: usize, output_rate: usize) -> (usize, Vec<f32>) {
        let input_period = input_rate / 100;
        let output_period = output_rate / 100;
        #[allow(clippy::cast_possible_truncation)]
        let mut feed = InputFeed::new(input_rate as u32, output_rate as u32, 1);
        let ring = SampleRing::new(1 << 16);
        #[allow(clippy::cast_precision_loss)]
        let rate = input_rate as f64;
        // Two periods of head start, as a real input stream gets.
        feed.push(&sine(1_000.0, rate, 0, input_period), &ring);
        feed.push(&sine(1_000.0, rate, input_period, input_period), &ring);
        let mut heard = Vec::new();
        let mut short = 0;
        let mut out = vec![0.0_f32; output_period];
        for block in 2..102 {
            feed.push(
                &sine(1_000.0, rate, block * input_period, input_period),
                &ring,
            );
            let taken = ring.drain_live(&mut out, 1, false);
            // ⚠ Warm-up excluded: the filter's own half-length of history.
            if block > 4 {
                short += output_period - taken;
            }
            heard.extend_from_slice(&out[..taken]);
        }
        (short, heard)
    }

    /// ⛔⛔ **R1: NOT ONE FRAME LOST, NOT ONE REPEATED.**
    ///
    /// ▶ The conversion tests asked for a pitch within ±10 Hz and no
    /// under-run in a second — and the two periods of head start are a
    /// 960-frame cushion, so a converter that dropped a frame per callback
    /// passed both (a hundred frames short, 0.2 % sharp). ⚠ A pure sine obeys
    /// `x[n+1] + x[n−1] = 2·cos(ω)·x[n]` exactly; a frame dropped or repeated
    /// anywhere breaks it by about the amplitude times `ω` — 0.06 here — where
    /// the filter's own error is a thousandth of that.
    fn unbroken(heard: &[f32], hz: f64, rate: f64, what: &str) {
        let twice_cos = 2.0 * (std::f64::consts::TAU * hz / rate).cos();
        // ⚠ Past the filter's own start-up.
        for at in 200..heard.len().saturating_sub(1) {
            let residual = f64::from(heard[at + 1]) + f64::from(heard[at - 1])
                - twice_cos * f64::from(heard[at]);
            assert!(
                residual.abs() < 0.005,
                "⛔ {what}: output sample {at} breaks the sine by {residual} — a frame lost or \
                 repeated at a seam"
            );
        }
    }

    fn rising_crossings(samples: &[f32]) -> usize {
        samples
            .windows(2)
            .filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0)
            .count()
    }

    /// ⛔⛔ **CRPA9: A 44.1 kHz INPUT AGAINST A 48 kHz OUTPUT LEAVES NO GAPS.**
    ///
    /// ▶ The input ring is drained one input frame per OUTPUT frame, so an
    /// input running at 44.1 kHz under a 48 kHz output under-ran every block:
    /// about 8 % of every take was the zeros a short read is filled with, and
    /// what was left played 8.8 % fast.
    #[test]
    fn a_44k1_input_under_a_48k_output_leaves_no_gaps_and_keeps_its_pitch() {
        let (short, heard) = one_second(44_100, 48_000);
        assert_eq!(
            short, 0,
            "⛔ the output under-ran by {short} samples in a second"
        );
        // 1 kHz, heard at the OUTPUT's rate: about 1 000 rising crossings in a
        // second's worth of 48 kHz samples.
        #[allow(clippy::cast_precision_loss)]
        let seconds = heard.len() as f64 / 48_000.0;
        #[allow(clippy::cast_precision_loss)]
        let hz = rising_crossings(&heard) as f64 / seconds;
        assert!(
            (hz - 1_000.0).abs() < 10.0,
            "a 1 kHz input came out at {hz} Hz"
        );
        // ⛔ R1: and not one frame lost or repeated anywhere — see `unbroken`.
        unbroken(&heard, 1_000.0, 48_000.0, "44.1 k under 48 k");
    }

    /// ⚠ The other direction: a faster input must not pile up behind a slower
    /// output — which is the backlog growing for ever, then overflowing.
    #[test]
    fn a_48k_input_over_a_44k1_output_does_not_pile_up() {
        let (short, heard) = one_second(48_000, 44_100);
        assert_eq!(short, 0, "the output under-ran by {short}");
        #[allow(clippy::cast_precision_loss)]
        let seconds = heard.len() as f64 / 44_100.0;
        #[allow(clippy::cast_precision_loss)]
        let hz = rising_crossings(&heard) as f64 / seconds;
        assert!(
            (hz - 1_000.0).abs() < 10.0,
            "a 1 kHz input came out at {hz} Hz"
        );
        // ⛔ R1: and not one frame lost or repeated anywhere — see `unbroken`.
        unbroken(&heard, 1_000.0, 44_100.0, "48 k over 44.1 k");
    }

    /// ⛔ **The same rate is a copy, bit for bit** — the common case costs
    /// nothing and changes nothing.
    #[test]
    fn an_input_at_the_output_rate_is_passed_through_untouched() {
        let mut feed = InputFeed::new(48_000, 48_000, 2);
        let ring = SampleRing::new(1 << 12);
        let block = sine(440.0, 48_000.0, 0, 512);
        feed.push(&block, &ring);
        let mut out = vec![0.0_f32; 512];
        assert_eq!(ring.drain(&mut out), 512);
        assert_eq!(out, block);
    }

    /// ⛔ **The stereo lanes stay apart through the conversion.**
    ///
    /// ⚠ R1: two SINES, not two constants. A constant is the same on every
    /// frame, so a frame lost, repeated or shifted at a callback seam left it
    /// untouched and the test passed any seam bug there is. Two different
    /// pitches, continuous across the callbacks, fail on any of them — and on
    /// the lanes trading places.
    #[test]
    fn a_converted_input_keeps_its_channels_apart() {
        let mut feed = InputFeed::new(44_100, 48_000, 2);
        let ring = SampleRing::new(1 << 16);
        let left = sine(1_000.0, 44_100.0, 0, 441 * 20);
        let right = sine(3_000.0, 44_100.0, 0, 441 * 20);
        for block in 0..20 {
            let block: Vec<f32> = (block * 441..(block + 1) * 441)
                .flat_map(|at| [left[at], right[at]])
                .collect();
            feed.push(&block, &ring);
        }
        let mut out = vec![0.0_f32; ring.len()];
        let taken = ring.drain(&mut out);
        assert!(taken > 2 * 8_000, "only {taken} samples came out");
        let lane = |which: usize| -> Vec<f32> {
            out[..taken]
                .iter()
                .skip(which)
                .step_by(2)
                .copied()
                .collect()
        };
        unbroken(&lane(0), 1_000.0, 48_000.0, "the left lane");
        unbroken(&lane(1), 3_000.0, 48_000.0, "the right lane");
    }

    /// Output 128-frame blocks against a 480-frame input period — WASAPI
    /// shared mode's 10 ms against a small output buffer — with the input
    /// starting twenty periods early. It settles for a second (the transport
    /// not writing), then writes for two, with every seventh input callback
    /// `late_us` late. Answers `(samples the writing drains came up short, the
    /// most samples waiting at any writing drain)`.
    fn writing_after_settling(phase_us: f64, late_us: f64) -> (usize, usize) {
        const OUT: usize = 128;
        const PERIOD: usize = 480;
        const RATE: f64 = 48_000.0;
        let settle_end = 1.0e6;
        let end = 3.0e6;
        #[allow(clippy::cast_precision_loss)]
        let (period_us, out_us) = (PERIOD as f64 / RATE * 1e6, OUT as f64 / RATE * 1e6);
        // (time in µs, is it the input callback)
        let mut events: Vec<(f64, bool)> = Vec::new();
        for k in 0_u32.. {
            let base = f64::from(k) * period_us + phase_us;
            let late = if base > settle_end && k % 7 == 0 {
                late_us
            } else {
                0.0
            };
            if base + late > end {
                break;
            }
            events.push((base + late, true));
        }
        for m in 0_u32.. {
            let at = f64::from(m) * out_us;
            if at > end {
                break;
            }
            events.push((at, false));
        }
        events.sort_by(|a, b| a.0.total_cmp(&b.0));

        let ring = SampleRing::new(1 << 16);
        let period = [0.25_f32; PERIOD];
        for _ in 0..20 {
            ring.push(&period);
        }
        let mut out = [0.0_f32; OUT];
        let (mut short, mut most) = (0, 0);
        for (at, input) in events {
            if input {
                ring.push(&period);
                continue;
            }
            let writing = at >= settle_end;
            let taken = ring.drain_live(&mut out, 1, !writing);
            if writing {
                short += OUT - taken;
                most = most.max(ring.len());
            }
        }
        (short, most)
    }

    /// ⛔⛔ **R1 (review item 12) — SETTLING LEAVES ROOM FOR A LATE INPUT
    /// CALLBACK.**
    ///
    /// ▶ Settling kept exactly one output block plus one input period, so the
    /// ring sat at the bottom of its swing and reached zero on time with no
    /// slack at all: an input callback 1.5 ms late under-ran a writing drain,
    /// and the gap went into the take as zeros, counted nowhere.
    #[test]
    fn settling_leaves_room_for_an_input_callback_that_is_late() {
        for phase in 0..16 {
            let (short, most) = writing_after_settling(f64::from(phase) * 625.0, 1_500.0);
            assert_eq!(
                short, 0,
                "⛔ phase {phase}: a take under-ran by {short} samples when one input callback in \
                 seven arrived 1.5 ms late"
            );
            // ⚠ And the room is a margin, not a backlog: a block, a period
            // twice over and the jitter allowance, never more.
            assert!(
                most <= 128 + 3 * 480 + 256,
                "phase {phase}: the settled input holds {most} samples"
            );
        }
    }

    /// ⛔ **R1 (review item 12) — A GAP THE INPUT LEFT IN A TAKE IS IN THE
    /// TAKE'S COUNT.** The output callback's short read while writing was
    /// zero-filled and counted nowhere; it now lands in the take ring's
    /// `dropped`, which is what the take's report shows.
    #[test]
    fn a_gap_the_input_left_is_counted_in_the_take() {
        let take = SampleRing::new(1 << 12);
        take.note_lost(0);
        assert_eq!(take.dropped(), 0);
        take.note_lost(32);
        take.note_lost(8);
        assert_eq!(take.dropped(), 40);
        // ⚠ And a new take starts from none, as a ring overflow does.
        take.clear();
        assert_eq!(take.dropped(), 0);
    }

    /// ⛔ **R1 (review item 16) — ONE LONG CALLBACK DOES NOT HOLD THE MARGIN
    /// OPEN FOR EVER.**
    ///
    /// ▶ `burst` was the largest push the ring had ever taken. One oversized
    /// callback — a driver catching up after a stall, a feed chunk — set it
    /// for the life of the session, and settling kept that much latency in
    /// every take after it.
    #[test]
    fn one_long_callback_does_not_hold_the_margin_open_for_ever() {
        let ring = SampleRing::new(1 << 16);
        let mut out = vec![0.0_f32; 1 << 13];
        ring.push(&[0.0; 4_096]);
        assert_eq!(ring.burst(), 4_096);
        for _ in 0..400 {
            ring.push(&[0.0; 480]);
            let _ = ring.drain(&mut out[..480]);
        }
        assert_eq!(
            ring.burst(),
            480,
            "⛔ one 4 096-sample callback still sets the margin 400 callbacks later"
        );
    }

    /// ⛔⛔ **R1 (review item 16) — A FULL RING TAKES WHOLE FRAMES, SO THE
    /// LANES NEVER ROTATE.**
    ///
    /// ▶ `push` took whatever fitted, sample by sample. A ring's capacity is a
    /// power of two, so for a 3-, 6-, 10- or 18-channel interface the room
    /// left at an overflow is rarely a whole frame: the stray samples were
    /// taken, the next callback's frames began mid-frame, and every lane read
    /// its neighbour's input for the rest of the session.
    #[test]
    fn a_full_ring_takes_whole_frames_so_the_lanes_never_rotate() {
        const LANES: usize = 6;
        // Frame `f`, lane `l` carries `f·10 + l`.
        #[allow(clippy::cast_precision_loss)]
        let frames = |from: usize, to: usize| -> Vec<f32> {
            (from..to)
                .flat_map(|frame| (0..LANES).map(move |lane| (frame * 10 + lane) as f32))
                .collect()
        };
        let mut feed = InputFeed::new(48_000, 48_000, 6);
        let ring = SampleRing::new(1_024);
        feed.push(&frames(0, 100), &ring);
        // ⚠ 424 samples of room: seventy frames and four stray samples.
        feed.push(&frames(100, 200), &ring);
        let mut out = vec![0.0_f32; 600];
        assert_eq!(ring.drain(&mut out), 600);
        feed.push(&frames(200, 300), &ring);
        let taken = ring.drain(&mut out);
        for (index, frame) in out[..taken].chunks(LANES).enumerate() {
            for (lane, sample) in frame.iter().enumerate() {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let got = *sample as usize % 10;
                assert_eq!(
                    got, lane,
                    "⛔ frame {index} of the drain has lane {lane} reading lane {got}'s input: {frame:?}"
                );
            }
        }
    }

    /// The RMS of what a `from`-rate input carrying one sine at `hz` comes out
    /// as, at 48 kHz, past the filter's start-up.
    fn converted_rms(from: u32, hz: f64) -> f64 {
        let mut feed = InputFeed::new(from, 48_000, 1);
        let ring = SampleRing::new(1 << 16);
        let period = from as usize / 100;
        let mut heard = Vec::new();
        let mut out = vec![0.0_f32; 1 << 13];
        for block in 0..30 {
            feed.push(&sine(hz, f64::from(from), block * period, period), &ring);
            let taken = ring.drain(&mut out);
            heard.extend_from_slice(&out[..taken]);
        }
        let steady = &heard[1_000..];
        #[allow(clippy::cast_precision_loss)]
        let mean = steady.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / steady.len() as f64;
        mean.sqrt()
    }

    /// ⛔⛔ **R1 (review item 16) — A HIGH-RATE INPUT IS FILTERED BEFORE IT IS
    /// DECIMATED.**
    ///
    /// ▶ The filter was 32 taps whatever the ratio. Its cutoff falls with the
    /// ratio and its transition band does not, so at 192 kHz into 48 kHz a
    /// 30 kHz component — above the output's Nyquist — came through at only
    /// −22 dB and folded down to 18 kHz, and the top of the audible band
    /// drooped 4 dB. ⚠ The taps now scale with the ratio.
    #[test]
    fn a_high_rate_input_is_filtered_before_it_is_decimated() {
        // A 0.5 sine has an RMS of 0.354; −60 dB of that is 0.000 354.
        for (from, above) in [(192_000_u32, 30_000.0), (96_000, 26_000.0)] {
            let folded = converted_rms(from, above);
            assert!(
                folded < 0.000_354,
                "⛔ {above} Hz in a {from} Hz input folded into the take at RMS {folded} — the \
                 filter is too short for the ratio"
            );
            let kept = converted_rms(from, 10_000.0);
            assert!(
                (kept / 0.353_553 - 1.0).abs() < 0.03,
                "a 10 kHz tone in a {from} Hz input came out at RMS {kept}"
            );
        }
    }

    fn range(rate: u32, format: cpal::SampleFormat) -> cpal::SupportedStreamConfigRange {
        cpal::SupportedStreamConfigRange::new(
            2,
            cpal::SampleRate(rate),
            cpal::SampleRate(rate),
            cpal::SupportedBufferSize::Unknown,
            format,
        )
    }

    /// ⛔ **The output's rate, when the input can run at it** — no conversion
    /// at all is better than a good one.
    #[test]
    fn the_input_opens_at_the_output_rate_when_it_can() {
        let default = cpal::SupportedStreamConfig::new(
            2,
            cpal::SampleRate(44_100),
            cpal::SupportedBufferSize::Unknown,
            cpal::SampleFormat::F32,
        );
        let offered = [
            range(44_100, cpal::SampleFormat::F32),
            range(48_000, cpal::SampleFormat::I16),
            range(48_000, cpal::SampleFormat::F32),
        ];
        let chosen = pick_input_config(default.clone(), &offered, 48_000);
        assert_eq!(chosen.sample_rate().0, 48_000);
        assert_eq!(chosen.sample_format(), cpal::SampleFormat::F32);

        // ⚠ And the device's own default when it cannot — WASAPI shared mode
        // offers only the mix format's rate, which is what `InputFeed` is for.
        let only = [range(44_100, cpal::SampleFormat::F32)];
        assert_eq!(
            pick_input_config(default, &only, 48_000).sample_rate().0,
            44_100
        );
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
        Self::start_heard(path, channels, sample_rate, ring, |_| {})
    }

    /// ⛔⛔ **[`Self::start`], AND EVERY SAMPLE HANDED TO `heard` AS IT IS
    /// WRITTEN** — TASK-900 (the owner, 2026-11-16: *"ensure that when you
    /// record a vocal take, that it shows the waveform as it is recording
    /// it"*).
    ///
    /// ▶ The take's own samples were seen by nothing but the file until Stop:
    /// what the arrangement drew meanwhile was the track's meter, silent unless
    /// the track monitors its input. `heard` is called on the writer's thread —
    /// never the audio thread — with each run of interleaved samples it has
    /// just drained, in order, the take's tail included; the app folds them
    /// into the shape it draws.
    ///
    /// ⚠ It must be quick and must not panic: it runs between two drains of
    /// the ring the audio thread is filling.
    ///
    /// # Errors
    /// As [`Self::start`].
    pub fn start_heard(
        path: impl AsRef<Path>,
        channels: u16,
        sample_rate: u32,
        ring: Arc<SampleRing>,
        mut heard: impl FnMut(&[f32]) + Send + 'static,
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
                    if taken > 0 {
                        // ⛔ A failed write does not end the loop. `TakeWriter`
                        // remembers the failure and keeps refusing; the loop
                        // keeps draining so the audio thread is never blocked by
                        // a full ring it cannot empty. The take is finished with
                        // whatever fitted — the roadmap's disk-full rule.
                        let _ = writer.write(&scratch[..taken]);
                        // ⛔ TASK-900: and handed on, the tail Stop drains too.
                        heard(&scratch[..taken]);
                    }
                    if stopping {
                        tail = tail.saturating_sub(1);
                        if taken == 0 || tail == 0 {
                            break;
                        }
                        continue;
                    }
                    if taken == 0 {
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
