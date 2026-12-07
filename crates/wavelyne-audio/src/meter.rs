//! Metering: what the audio thread measured, read by the UI at frame rate.
//!
//! ⛔ **Never through Tauri IPC.** The roadmap is explicit — *"a meter through a
//! JSON channel is a meter that lies under load"* — and the reason is that IPC
//! is a queue: under load the messages arrive late and in a batch, so the meter
//! draws what the engine was doing a moment ago while claiming to draw now.
//! This is shared memory the UI reads directly.
//!
//! ## ⚠ It is an accumulator, not a ring, and that is a deliberate deviation
//!
//! TASK-031 says *"a lock-free ring"*. A ring is the right shape when the reader
//! needs **every** entry; here it is the wrong one, and it fails at exactly the
//! job a meter has.
//!
//! The audio thread produces a block every ~2.7 ms at 128 frames — about 375 a
//! second. The UI reads at 60 Hz. So **six blocks land between two reads**, and
//! a ring gives the reader two choices, both bad:
//!
//! - Read the newest entry, and miss the peak if it was in one of the other
//!   five. A transient is *precisely* what a producer is watching the meter for,
//!   and it is the one thing this would drop.
//! - Drain all six every frame, which works until a frame is late — and then the
//!   ring overruns and the peak is gone anyway, silently, under load. Which is
//!   the same failure the IPC ban exists to prevent, arriving by another route.
//!
//! An accumulating slot has neither problem: the audio thread folds each block
//! into a running maximum, and the reader takes the maximum **since it last
//! looked** and resets it in the same atomic operation. A peak cannot be lost,
//! there is no capacity to overrun, and a late frame costs resolution rather
//! than truth — the reader gets the loudest thing that happened, which is the
//! number it wanted.
//!
//! ⚠ It also needs no `unsafe`, where a ring of samples would.
//!
//! ## The ballistics are not here
//!
//! ⛔ Attack, decay and peak hold live in `src/components/controls/ballistics.ts`
//! and were written in Phase 1. This module reports **what happened**; that one
//! decides how it is drawn. Build Philosophy §5 — *"never smooth a meter to look
//! nicer"* — is why the two are separate files: the smoothing is a drawing
//! decision applied to an honest number, and mixing them is how a meter starts
//! reporting its own animation.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};

/// How many channels one meter bank can carry.
///
/// ⛔ Fixed at construction, because the audio thread cannot grow it. A session
/// with more channels than this meters the first [`MAX_METER_CHANNELS`] and
/// reports the overflow rather than reallocating — see [`Meters::overflowed`].
pub const MAX_METER_CHANNELS: usize = 1_024;

/// Fixed-point scale for the running sum of squares.
///
/// ⚠ **Fixed point, not `f64` bits.** The audio thread accumulates with
/// `fetch_add`, which is a single atomic read-modify-write; a float sum would
/// need a compare-and-swap loop, and a loop on the audio thread is a loop that
/// can in principle not terminate. 2²⁴ keeps six decimal digits of a squared
/// sample, which is far below the noise floor of any converter.
const SUM_SCALE: f64 = (1_u64 << 24) as f64;

/// What one channel measured since it was last read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    /// The loudest absolute sample, linear.
    pub peak: f32,
    /// Root mean square over the interval, linear.
    pub rms: f32,
    /// ⛔ Latched. Stays true until [`Meters::clear_clip`], which is the point.
    pub clipped: bool,
    /// How many frames the interval covered. ⚠ Zero means nothing was rendered,
    /// which is a real state and is not the same as silence.
    pub frames: u32,
    /// ⛔ **The most the strip's compressor took off since the last read**, in
    /// decibels, zero or more — TASK-423, the strip's gain-reduction light.
    /// Zero for a channel whose compressor is off (and for every other slot).
    pub reduction_db: f32,
}

impl Reading {
    /// Was anything actually measured?
    #[must_use]
    pub fn is_present(&self) -> bool {
        self.frames > 0
    }
}

/// One channel's accumulators.
///
/// ⚠ Not `Clone`: two copies of a meter slot is two different answers to one
/// question, and the whole module exists so that there is exactly one.
#[derive(Debug, Default)]
struct Slot {
    /// The running maximum, as `f32` bits.
    ///
    /// ⛔ **`fetch_max` on the bit pattern is correct here and only here.** A
    /// non-negative IEEE-754 `f32` orders identically to its bits read as a
    /// `u32`, so the integer maximum *is* the float maximum. It would be wrong
    /// for a signed value, which is why this stores `abs()` and nothing else.
    peak_bits: AtomicU32,
    /// Sum of squares, scaled by [`SUM_SCALE`].
    sum_squares: AtomicU64,
    /// Frames folded in since the last read.
    frames: AtomicU32,
    /// Latched clip.
    clipped: AtomicBool,
    /// ⛔ The deepest strip-compressor reduction since the last read, dB as a
    /// non-negative `f32`'s bits — `fetch_max`, for the reason `peak_bits` gives.
    reduction_bits: AtomicU32,
}

/// Root mean square from a fixed-point sum of squares.
///
/// ⚠ One function, because `drain` and `peek` differ only in whether they reset
/// — and two copies of this arithmetic is two places for the scale factor to be
/// applied differently.
fn rms_of(scaled: u64, frames: u32) -> f32 {
    if frames == 0 {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let value = ((scaled as f64 / SUM_SCALE) / f64::from(frames)).sqrt() as f32;
    value
}

/// ⛔ **WHAT EVERY WINDOW HAS TO KNOW, ON A CHANNEL EVERY WINDOW ALREADY READS.**
///
/// ⛔ **Because a Tauri EVENT would need a capability grant, and this product
/// grants none.** `main.rs`'s own header says why the window controls are
/// wrapped as commands: *"a wrapper here needs none, because a command this
/// crate registers is always callable. That keeps the permission surface at
/// nothing."* The core event API is not a command this crate registers — it is
/// `core:event:allow-listen`, which would be the product's first capability, and
/// that is an owner's decision rather than one to take quietly.
///
/// ⛔ **So the signals ride the meter snapshot.** It is a custom URI scheme, it
/// needs no permission, and every window is already reading it sixty times a
/// second. ⚠ What crosses is three COUNTERS, not the data: a window that sees
/// one move asks the seam for the detail, so this stays four bytes each however
/// large the thing that changed is.
///
/// ⚠ **Found by driving the shipped binary at Phase Gate 5.** The events were
/// written, wired, unit-tested and green, and silently did nothing at all in the
/// built application — the same shape as the drag-and-drop trap.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Signals {
    /// ⛔ Bumped by every answer the seam builds. ⚠ A window whose copy differs
    /// re-reads the project; see `SeamState::serial`.
    pub seam: u32,
    /// ⛔ Bumped when the producer's ATTENTION moves — the selected track, the
    /// open clip. ⚠ Neither belongs in the `.wavelyne`; see `state/across.ts`.
    pub attention: u32,
    /// ⛔ Which regions are out in a window of their own, as a bit per region.
    /// ⚠ The order is `window::DETACHABLE`'s.
    pub panels: u32,
    /// ⛔⛔ **Bumped when a DRAG of files enters, drops or leaves the window** —
    /// TASK-049. ⚠ **Not by movement**: a drag moving over the surface changes
    /// [`Self::drop_x`] and [`Self::drop_y`] sixty times a second and the page
    /// must not ask the seam anything about that. The serial moves only when
    /// *what is being dragged* changes, which is when the page fetches the
    /// candidate list — once per drag rather than once per frame.
    pub drop_serial: u32,
    /// ⛔ What the drag is doing: 0 nothing, 1 over the window, 2 dropped.
    ///
    /// ⚠ **A state and not a boolean**, because *dropped* is an edge the page
    /// has to act on exactly once and *over* is a level it draws every frame.
    pub drop_state: u32,
    /// ⛔ Where the pointer is, in **CSS pixels from the window's top-left**.
    ///
    /// ⛔⛔ **CSS pixels, converted in Rust by the window's scale factor.** The
    /// event carries physical pixels; the page lays out in CSS ones. Sending the
    /// raw number would make every drop land in the wrong place on a scaled
    /// display — which is most of them — and would be right on the machine it
    /// was built on. ⚠ Rounded to whole pixels: this feeds a hit test that then
    /// snaps to the grid, so a fraction of a pixel cannot change the answer and
    /// an integer keeps this struct comparable.
    pub drop_x: i32,
    /// Where the pointer is vertically. See [`Self::drop_x`].
    pub drop_y: i32,
    /// ⛔⛔ **WHICH PART OF A CLIP CONVERSION IS RUNNING** — TASK-099A, as a
    /// [`convert_state`] code, or `NONE` when none is.
    ///
    /// ⚠ **It rides here for the reason the drag courier does.** A Tauri
    /// event would need `core:event:allow-listen`, which this product grants
    /// nothing — see the closing note in `src/lib/backend.ts`, where exactly
    /// that mistake was made once, was unit-tested green, and did nothing at all
    /// in the shipped application.
    pub convert_state: u32,
    /// ⛔ **How far through that part is, in parts per thousand.**
    ///
    /// ⚠ **Permille rather than a float**, because this struct is compared for
    /// equality every frame and a float courier is exactly where that stops
    /// meaning anything. ▶ A thousandth of a bar is finer than a pixel on any
    /// progress bar a person looks at.
    pub convert_permille: u32,
    /// ⛔⛔ **WHICH FILE OF A COMPANION EXPORT IS BEING WRITTEN** — TASK-097A,
    /// **1-based**, or `0` when no export is running.
    ///
    /// ⚠ **One-based, and `0` is the off state rather than "the first file".**
    /// § F-29's export writes a stem per track and a MIDI file per MIDI track;
    /// *"file 7 of 24"* is the number TASK-097A asks for in as many words, and a
    /// zero-based courier would make *"no export"* and *"the first file"*
    /// indistinguishable on the wire.
    ///
    /// ⚠ It rides here for the reason the conversion courier does: a Tauri
    /// event needs `core:event:allow-listen` and this product grants nothing.
    pub export_file: u32,
    /// ⛔ **How many files the whole export will write**, or `0` when none is.
    ///
    /// ⚠ **Known before the first one is written**, because a bar whose
    /// denominator arrives late reads as a job that keeps getting longer.
    pub export_files: u32,
    /// ⛔ **How far through THAT file is**, in parts per thousand.
    ///
    /// ⚠ Per-file **and** overall, which TASK-097A requires as two numbers:
    /// *"a bar at 40 % during a 24-stem bounce is ambiguous between 'most of the
    /// way through this stem' and 'most of the way through the job', and those
    /// are twenty minutes apart."* The overall figure is derived from this and
    /// the two above.
    ///
    /// ⚠ **There are TWO implementations of that derivation, on purpose, and
    /// this comment used to claim there was one.** `Bouncing::overall_fraction`
    /// in Rust and `overallFraction` in `src/state/exporting.ts` — because the
    /// courier carries numbers and the page has to turn them into a bar without
    /// a round trip. ⛔ `the two agree` in `exportsection.test.tsx` drives the
    /// same cases through both so they cannot drift; that test is what makes the
    /// duplication safe, not the claim that it does not exist. ▶ Found by
    /// `/code-review`.
    pub export_permille: u32,
    /// ⛔⛔ **BUMPED WHEN ANY WINDOW WRITES THE PREFERENCES DOCUMENT** — CRS4/CRB3,
    /// RC review of 2026-09-24, layout 8.
    ///
    /// ▶ Every window is its own webview with its own copy of the preferences,
    /// read once at startup — so a theme chosen in the main window never reached
    /// a detached one until it happened to be focused. ⚠ A window whose copy of
    /// this differs re-reads the document, the way the seam counter makes it
    /// re-read the project. It rides here for the reason every other counter
    /// does: a Tauri event needs a capability this product does not grant.
    pub prefs: u32,
    /// ⛔⛔ **WHAT A COMPANION EXPORT IS DOING BEFORE ITS FIRST FILE** —
    /// TASK-368B, layout 9, as an [`export_state`] code.
    ///
    /// ▶ An export runs every hosted plugin in a sandbox of its own (TASK-368),
    /// and starting them — a process each, its state handed over, activated
    /// and primed — can take seconds before file 1 begins. The page showed
    /// nothing in them, which reads as an export that never started.
    ///
    /// ⚠ **A code beside the file courier, not a value inside it**: no file is
    /// being written yet, and [`Self::export_file`] at `0` is the off state on
    /// the wire — the distinction that courier is one-based to keep.
    pub export_state: u32,
    /// ⛔⛔ **BUMPED WHENEVER ANY WINDOW THROWS THE PATTERN / SONG SWITCH** —
    /// R5C-2, layout 10 (M3's closeout round five, 2026-10-31).
    ///
    /// ▶ The switch is the session's, held by the app (TASK-387C), and only the
    /// window that threw it heard the answer: a Pattern Rack in a window of its
    /// own drew no playhead and looped nothing new when another pattern was
    /// opened in it. ⚠ A window whose copy of this differs reads the switch
    /// again. It rides here for the reason every other counter does: a Tauri
    /// event needs a capability this product does not grant.
    pub listen: u32,
}

/// ⛔ **What a companion export is doing before its first file**, as it crosses
/// the meter snapshot — TASK-368B.
///
/// ⚠ The numbers are the wire format — see [`Signals::export_state`] — written
/// down once here and mirrored in `src/lib/meterBridge.ts`.
pub mod export_state {
    /// No export is starting anything: either none is running, or its files
    /// are being written and [`super::Signals::export_file`] says which.
    pub const NONE: u32 = 0;
    /// An export is starting the plugins of its own, before its first file.
    pub const STARTING_PLUGINS: u32 = 1;
}

/// ⛔ **What a drag of files is doing**, as it crosses the meter snapshot.
///
/// ⚠ The numbers are the wire format — see [`Signals::drop_state`] — so they are
/// written down once here rather than spelled in three places.
pub mod drop_state {
    /// No drag is in flight.
    pub const NONE: u32 = 0;
    /// A drag is over the window and has not been released.
    pub const OVER: u32 = 1;
    /// Files were released, and nothing has taken them yet.
    pub const DROPPED: u32 = 2;
}

/// ⛔ **What a clip conversion is doing**, as it crosses the meter snapshot.
///
/// ⚠ The numbers are the wire format — see [`Signals::convert_state`] — so they
/// are written down once here rather than spelled in three places. ▶ They match
/// `wavelyne_app::clipconvert::Step` in order, and
/// `the_conversion_courier_matches_the_step` holds the two together.
pub mod convert_state {
    /// Nothing is converting.
    pub const NONE: u32 = 0;
    /// Reading the clip's samples off the disk.
    pub const READING: u32 = 1;
    /// Finding the notes in them.
    pub const HEARING: u32 = 2;
    /// Playing a pattern through its instrument.
    pub const RENDERING: u32 = 3;
    /// Writing the result where the project can find it.
    pub const WRITING: u32 = 4;
    /// Moving a span of an audio clip's pitch, formants kept (TASK-412).
    pub const SHIFTING: u32 = 5;
    /// Stretching an audio clip without moving its pitch (TASK-413).
    pub const STRETCHING: u32 = 6;
}

/// The meter bank: one slot per channel, shared between the two threads.
#[derive(Debug)]
pub struct Meters {
    slots: Box<[Slot]>,
    overflowed: AtomicBool,
    /// ⛔ The highest channel index ever written, plus one.
    ///
    /// ⛔ **The bank is allocated for the maximum; the SNAPSHOT is not.** The
    /// bank has to be `MAX_METER_CHANNELS` because it cannot be reallocated
    /// while the audio thread reads it — but sending all 1 024 slots sixty
    /// times a second for a session with two strips is 16 KB a frame, a
    /// megabyte a second, and a thousand JavaScript objects per frame built on
    /// the UI thread of a DAW.
    ///
    /// ⚠ It only ever grows. A removed channel leaves its slot in the snapshot
    /// reading silence, which costs 16 bytes and is honest — far better than a
    /// high-water mark that shrinks while the audio thread is writing past it.
    high_water: AtomicUsize,
}

/// ⛔ **The transport, as it rides in the meter snapshot.**
///
/// ⚠ **Copied out of `engine::Controls` by the caller**, not held here. The
/// audio thread publishes the position into exactly one place and this is a
/// courier — a second copy of "where the playhead is" is a second answer that
/// can disagree with the first, and Build Philosophy § 5 is the rule that a
/// readout which can lie will.
//  No `Eq`: `seconds` is an `f64`, and a courier for a float is exactly the
// place not to pretend total equality exists.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Playhead {
    /// Where the playhead actually reached, in subticks.
    pub position: u64,
    /// What the transport is actually doing, as a `transport::State` code.
    pub state: u32,
    /// ⛔ Device gaps. Never smoothed, never reset except by the user.
    pub xruns: u32,
    /// ⛔ **Where the playhead is in SECONDS**, over the project's tempo map.
    ///
    /// ⛔ **Computed here because it cannot be computed on the page.** A tick
    /// is only a time once a tempo map says so, and a second implementation of
    /// that walk in TypeScript is two answers that must agree for ever — the
    /// reason `lib/bars.ts` formats seconds and refuses to derive them. The
    /// owner asked for the readout to say where the playhead actually is
    /// (2026-08-26), and this is the only path that reads the transport sixty
    /// times a second.
    ///
    /// ⚠ `f64`, not `f32`: two hours at tenth-of-a-second resolution is
    /// inside `f32` but not by much, and a readout that jitters in its last
    /// digit looks like the transport is unstable.
    pub seconds: f64,
    /// ⛔ **Seconds left of the count-in**, or zero when there is none.
    ///
    /// Owner's requirement, 2026-08-26: *"it should have the seconds before you
    /// start the vocal somewhere so you know exactly when you have to start
    /// rapping/singing"*. ⚠ It rides here rather than on `audio_status`
    /// because a countdown polled through `invoke` arrives late and in batches —
    /// the same lie the meters take this path to avoid, and the one moment in a
    /// session where being a beat late is the whole problem.
    pub count_in: f64,
}

impl Meters {
    /// A bank with `channels` slots, allocated now.
    ///
    /// ⛔ Off the audio thread — this is the only allocation in the module.
    #[must_use]
    pub fn new(channels: usize) -> Self {
        let channels = channels.min(MAX_METER_CHANNELS);
        let mut slots = Vec::with_capacity(channels);
        slots.resize_with(channels, Slot::default);
        Self {
            slots: slots.into_boxed_slice(),
            overflowed: AtomicBool::new(false),
            high_water: AtomicUsize::new(0),
        }
    }

    /// How many channels this bank meters.
    #[must_use]
    pub fn channels(&self) -> usize {
        self.slots.len()
    }

    /// ⛔ Did the engine try to meter a channel this bank has no slot for?
    ///
    /// Reported rather than silently dropped: a mixer strip with a dead meter
    /// looks like a routing fault, and a producer would go looking in the wrong
    /// place for hours.
    #[must_use]
    pub fn overflowed(&self) -> bool {
        self.overflowed.load(Ordering::Relaxed)
    }

    /// Folds one block of one channel into its slot.
    ///
    /// ⛔ **The audio thread. Allocates nothing, locks nothing, never blocks.**
    /// Three atomic read-modify-writes and a loop over the samples.
    pub fn write(&self, channel: usize, samples: &[f32]) {
        self.write_strided(channel, samples, 1, 0);
    }

    /// ⛔⛔ **Folds one STEREO strip into its slot** — IPA3. The audio thread;
    /// allocates nothing.
    ///
    /// ▶ The graph used to meter lane 0 alone, so a track panned hard right
    /// read −∞ and the master meter was a left-channel meter.
    ///
    /// ⚠ **One reading per strip, because the wire has one** (16 bytes a slot,
    /// mirrored in `meterBridge.ts`). How the two lanes become it:
    /// - **peak is the louder lane's** — a clip on either side is a clip, and
    ///   the latch must see it;
    /// - **RMS is the POWER AVERAGE of the two lanes**: `(ΣL² + ΣR²) / 2N`. A
    ///   centred source reads exactly what the single-lane meter read, and
    ///   under the constant-power pan law a source reads the SAME wherever it
    ///   is panned — which is the law's whole promise. ⚠ Not the sum (a centred
    ///   track would jump +3 dB) and not the louder lane (panning hard would
    ///   raise the meter 3 dB while the loudness had not moved).
    pub fn write_stereo(&self, channel: usize, left: &[f32], right: &[f32]) {
        let Some(slot) = self.slots.get(channel) else {
            self.overflowed.store(true, Ordering::Relaxed);
            return;
        };
        self.high_water.fetch_max(channel + 1, Ordering::Relaxed);
        let frames = left.len().max(right.len());
        if frames == 0 {
            return;
        }
        let mut peak = 0.0_f32;
        let mut sum = 0.0_f64;
        for &sample in left.iter().chain(right) {
            // ⚠ The same NaN rule as `write_strided`: skipped, never folded.
            if sample.is_nan() {
                continue;
            }
            let magnitude = sample.abs();
            if magnitude > peak {
                peak = magnitude;
            }
            sum += f64::from(magnitude) * f64::from(magnitude);
        }
        slot.peak_bits.fetch_max(peak.to_bits(), Ordering::Relaxed);
        // ⚠ Halved: the mean over two lanes, so `rms_of`'s divide by FRAMES
        // gives the per-lane power average. See the note on `write_strided`
        // for why this sum may wrap and why that bound is fine.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let scaled = (sum * 0.5 * SUM_SCALE) as u64;
        slot.sum_squares.fetch_add(scaled, Ordering::Relaxed);
        slot.frames
            .fetch_add(u32::try_from(frames).unwrap_or(u32::MAX), Ordering::Relaxed);
        if peak >= 1.0 {
            slot.clipped.store(true, Ordering::Relaxed);
        }
    }

    /// Folds one channel out of an **interleaved** block.
    ///
    /// ⛔ **This is what the engine calls, and the alternative is an
    /// allocation.** A device buffer is interleaved `LRLRLR…`; metering channel
    /// 1 of it with [`Meters::write`] would mean first copying every other
    /// sample into a temporary — on the audio thread, once per channel, per
    /// block. Walking the stride in place costs nothing and allocates nothing.
    ///
    /// `stride` is how many samples one frame occupies and `offset` is which of
    /// them this channel is.
    pub fn write_strided(&self, channel: usize, samples: &[f32], stride: usize, offset: usize) {
        let Some(slot) = self.slots.get(channel) else {
            self.overflowed.store(true, Ordering::Relaxed);
            return;
        };
        // ⚠ One relaxed `fetch_max` per block per channel. It is what keeps the
        // snapshot proportional to the session rather than to the bank.
        self.high_water.fetch_max(channel + 1, Ordering::Relaxed);
        if samples.is_empty() || stride == 0 || offset >= stride {
            return;
        }

        let mut peak = 0.0_f32;
        let mut sum = 0.0_f64;
        let mut counted = 0_usize;
        for &sample in samples.iter().skip(offset).step_by(stride) {
            counted += 1;
            // ⚠ A NaN from a misbehaving plugin must not poison the meter.
            // `abs()` of a NaN is a NaN and every comparison with it is false,
            // so it would leave `peak` alone here — but it would make `sum` a
            // NaN for ever, and the RMS with it. Skipping it is the only
            // treatment that keeps the rest of the block honest.
            if sample.is_nan() {
                continue;
            }
            let magnitude = sample.abs();
            if magnitude > peak {
                peak = magnitude;
            }
            sum += f64::from(magnitude) * f64::from(magnitude);
        }

        slot.peak_bits.fetch_max(peak.to_bits(), Ordering::Relaxed);
        // ⚠ **This wraps, and the bound is worth stating rather than claiming a
        // saturation it does not have.** `AtomicU64` has no saturating add, and
        // the alternative is a compare-and-swap loop — which is the one thing
        // this module refuses to put on the audio thread. To overflow `u64` at
        // this scale the sum of squares must pass 1.1e12, which is **six hours
        // of full-scale audio with no reader at all**. The UI drains at 60 Hz
        // and even a wholly stalled interface is restarted long before that.
        // ⛔ If a future caller ever reads this bank on demand rather than every
        // frame, this is the assumption that breaks.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let scaled = (sum * SUM_SCALE) as u64;
        slot.sum_squares.fetch_add(scaled, Ordering::Relaxed);
        // ⚠ `frames` is the tighter bound of the two: `u32` runs out after
        // 24 hours at 48 kHz without a read. Same reasoning, same assumption.
        // ⚠ `counted`, not `samples.len()`. With a stride the block holds
        // `len / stride` frames of *this* channel, and using the buffer length
        // would divide the sum of squares by the wrong number — an RMS reading
        // 3 dB low on every stereo device, which looks like a quiet mix rather
        // than like a bug.
        slot.frames.fetch_add(
            u32::try_from(counted).unwrap_or(u32::MAX),
            Ordering::Relaxed,
        );

        // ⛔ Full scale is 1.0. Anything at or above it has clipped, and the
        // latch is set here rather than derived by the reader from `peak` —
        // because the reader resets `peak` every frame and would forget.
        if peak >= 1.0 {
            slot.clipped.store(true, Ordering::Relaxed);
        }
    }

    /// Takes everything measured since the last call, and resets.
    ///
    /// ⛔ **`swap`, not `load` then `store`.** A load-then-store loses any block
    /// the audio thread folds in between the two — which at 375 blocks a second
    /// against a 60 Hz reader is one frame in six, intermittently, and only
    /// under load. `swap` is a single atomic operation, so a concurrent
    /// `fetch_max` either lands before it and is included, or after it and is
    /// counted in the next interval. Nothing falls between.
    #[must_use]
    pub fn drain(&self, channel: usize) -> Reading {
        let Some(slot) = self.slots.get(channel) else {
            return Reading::default();
        };

        // ⚠ **`frames` is taken BEFORE `sum_squares`**, the reverse of the order
        // `write_strided` adds them in. Each swap is atomic on its own, but the
        // three together are not: a block that landed between them could have
        // its energy counted in one interval and its frame count in the next,
        // and if it was the only block in that interval `frames == 0` threw the
        // sum away — an RMS bar dropping to nothing for a frame while the peak
        // read full scale. Draining in the opposite order to the write makes
        // the split conservative instead: the frames arrive early and the
        // energy follows, so the worst case reads slightly low rather than zero.
        let peak = f32::from_bits(slot.peak_bits.swap(0, Ordering::Relaxed));
        let frames = slot.frames.swap(0, Ordering::Relaxed);
        let scaled = slot.sum_squares.swap(0, Ordering::Relaxed);
        // ⚠ Read, never reset. The latch is the user's to clear.
        let clipped = slot.clipped.load(Ordering::Relaxed);
        let reduction_db = f32::from_bits(slot.reduction_bits.swap(0, Ordering::Relaxed));

        Reading {
            rms: rms_of(scaled, frames),
            peak,
            clipped,
            frames,
            reduction_db,
        }
    }

    /// Reads without resetting. ⚠ For tests and for a second observer; the UI
    /// uses [`Meters::drain`], because two readers that both reset would each
    /// see half the peaks.
    #[must_use]
    pub fn peek(&self, channel: usize) -> Reading {
        let Some(slot) = self.slots.get(channel) else {
            return Reading::default();
        };
        let frames = slot.frames.load(Ordering::Relaxed);
        let scaled = slot.sum_squares.load(Ordering::Relaxed);
        Reading {
            peak: f32::from_bits(slot.peak_bits.load(Ordering::Relaxed)),
            rms: rms_of(scaled, frames),
            clipped: slot.clipped.load(Ordering::Relaxed),
            frames,
            reduction_db: f32::from_bits(slot.reduction_bits.load(Ordering::Relaxed)),
        }
    }

    /// ⛔⛔ **Folds a strip compressor's gain reduction into its channel's slot**
    /// — TASK-423, the strip's light. `reduction_db` is how much it took off,
    /// zero or more. The audio thread: one relaxed `fetch_max`, nothing else.
    ///
    /// ⚠ **The strip's own slot, because the light is a meter**: it rides the
    /// snapshot the strip's level already rides, at the same frame rate, so the
    /// light and the level can never be a frame apart — and a channel past the
    /// bank has no light, as it has no meter.
    pub fn reduce(&self, channel: usize, reduction_db: f32) {
        if let Some(slot) = self.slots.get(channel) {
            // ⚠ `> 0.0` is false for a NaN, which never reaches the bits.
            if reduction_db > 0.0 {
                slot.reduction_bits
                    .fetch_max(reduction_db.to_bits(), Ordering::Relaxed);
            }
        }
    }

    /// Bytes in the snapshot header.
    ///
    /// ⚠ Version 2 added the transport, which is the eight bytes at 16, the
    /// state at 24 and the xrun count at 28.
    ///
    /// ⛔ **This layout is mirrored by hand in `src/lib/meterBridge.ts`.**
    /// There is no code generator for it — `ts-rs` describes JSON shapes, and
    /// the whole point of this path is that it is not JSON. The two copies are
    /// held together by `snapshot_layout_is_exactly_this`, below, and by a
    /// matching decode test on the TypeScript side that reads the same bytes.
    /// ⚠ 48 since layout 3, which added the playhead's seconds and the
    /// count-in's; 60 since layout 4's three cross-window counters; 76 since
    /// layout 5, which added the drag-and-drop courier — TASK-049; 84 since
    /// layout 6's conversion progress — TASK-099A; 96 since layout 7's export
    /// courier — TASK-097A; 100 since layout 8's preferences counter — CRS4;
    /// 104 since layout 9's export state — TASK-368B; 108 since layout 10's
    /// Pattern / Song counter — R5C-2. ⚠ Layout 11 (TASK-423) kept every
    /// offset and gave each channel's flags word the strip compressor's
    /// reduction, in hundredths of a decibel, in its bits 8 to 23.
    /// ⚠ Every header field before it kept its offset; only the channels moved.
    pub const HEADER_BYTES: usize = 108;

    /// Bytes per channel in the snapshot.
    pub const CHANNEL_BYTES: usize = 16;

    /// `RMET`, so a truncated or wrong-endian read is caught rather than decoded.
    pub const MAGIC: u32 = 0x524d_4554;

    /// The layout version. ⚠ Bumped whenever a field moves, and the reader
    /// refuses a version it does not know rather than misreading it.
    pub const LAYOUT_VERSION: u32 = 11;

    /// How many bytes a snapshot of this bank needs.
    #[must_use]
    pub fn snapshot_len(&self) -> usize {
        Self::HEADER_BYTES + self.live() * Self::CHANNEL_BYTES
    }

    /// How many channels have ever carried a sample. ⚠ See `high_water`.
    ///
    /// ⚠ Public because [`Fanout`] sizes its own accumulators by it. It must be
    /// read ONCE per snapshot by whoever is writing one — see `snapshot_into`.
    #[must_use]
    pub fn live(&self) -> usize {
        self.high_water
            .load(Ordering::Relaxed)
            .min(self.slots.len())
    }

    /// Writes every channel into `out`, draining as it goes.
    ///
    /// Returns the number of bytes written, or `None` if `out` is too small.
    ///
    /// ⛔ **Little-endian, explicitly.** Every platform Wavelyne targets is
    /// little-endian, so `to_le_bytes` is a no-op today — which is exactly why
    /// it has to be written down. A native-endian encode would work on all three
    /// and break silently on the first big-endian port, and the failure would be
    /// meters reading nonsense rather than anything that looks like an endian
    /// bug.
    ///
    /// ⚠ **It drains.** The caller is the UI’s frame tick and there is
    /// exactly one of it; a second reader would take half the peaks each.
    ///
    /// ⛔ **`transport` rides along, and that is what makes a 60 fps playhead
    /// possible without predicting one.** TASK-045A: the playhead is drawn from
    /// the position the audio thread actually reached, **never interpolated
    /// ahead of it** — a playhead that predicts is wrong every time a buffer is
    /// late, and it looks like the audio is stuttering when it is not. The only
    /// other way to read the position sixty times a second is `invoke`, which
    /// is a queue: under load the replies arrive late and in a batch, which is
    /// the same lie the meters take this path to avoid.
    pub fn snapshot_into(
        &self,
        out: &mut [u8],
        transport: Playhead,
        signals: Signals,
    ) -> Option<usize> {
        // ⛔ **Read ONCE, and everything below sized from that one read.**
        // `high_water` is bumped by the audio thread, so calling `live()` for the
        // length and again for the loop is two different numbers whenever a
        // channel starts carrying a sample between them — and the second is the
        // larger one. The loop would then write past the length the caller's
        // buffer was checked against: a panic on the meter thread, and the
        // producer's meters stop for the rest of the session.
        let live = self.live();
        let needed = self.write_header(out, live, transport, signals)?;
        for index in 0..live {
            Self::write_channel(out, index, self.drain(index));
        }
        Some(needed)
    }

    /// ⛔ **The header, in ONE place**, and the size check with it.
    ///
    /// ⛔ Build Philosophy §5: there must be exactly one function answering a
    /// question two callers ask. Both callers here — [`Meters::snapshot_into`],
    /// which drains, and [`Fanout::snapshot_into`], which serves one window's
    /// share of a drain — write the same bytes, and a layout change that reached
    /// only one of them would give two windows two different meters.
    ///
    /// ⚠ `live` is passed in rather than read again: `high_water` is bumped by
    /// the audio thread, so a second read can be larger than the one the caller
    /// sized its buffer against — a write past the checked length, a panic on
    /// the meter thread, and a producer's meters stopped for the rest of the
    /// session.
    ///
    /// Returns how many bytes the whole snapshot needs, or `None` if `out` is
    /// too small for it.
    fn write_header(
        &self,
        out: &mut [u8],
        live: usize,
        transport: Playhead,
        signals: Signals,
    ) -> Option<usize> {
        let needed = Self::HEADER_BYTES + live * Self::CHANNEL_BYTES;
        if out.len() < needed {
            return None;
        }

        out[0..4].copy_from_slice(&Self::MAGIC.to_le_bytes());
        out[4..8].copy_from_slice(&Self::LAYOUT_VERSION.to_le_bytes());
        // ⚠ The count the reader trusts is what was actually written, not the
        // size of the bank. `decodeSnapshot` checks the byte length against this
        // number exactly, so the two must agree or every frame is rejected.
        out[8..12].copy_from_slice(&(live as u32).to_le_bytes());
        let flags = u32::from(self.overflowed());
        out[12..16].copy_from_slice(&flags.to_le_bytes());
        out[16..24].copy_from_slice(&transport.position.to_le_bytes());
        out[24..28].copy_from_slice(&transport.state.to_le_bytes());
        out[28..32].copy_from_slice(&transport.xruns.to_le_bytes());
        out[32..40].copy_from_slice(&transport.seconds.to_le_bytes());
        out[40..48].copy_from_slice(&transport.count_in.to_le_bytes());
        // ⛔ **The cross-window counters** — see [`Signals`].
        out[48..52].copy_from_slice(&signals.seam.to_le_bytes());
        out[52..56].copy_from_slice(&signals.attention.to_le_bytes());
        out[56..60].copy_from_slice(&signals.panels.to_le_bytes());
        // ⛔ **The drag courier** — TASK-049. It rides here for the reason the
        // counters do: a Tauri event would need `core:event:allow-listen`, and
        // the position has to arrive at frame rate or the drop target lags the
        // cursor. See [`Signals::drop_x`].
        out[60..64].copy_from_slice(&signals.drop_serial.to_le_bytes());
        out[64..68].copy_from_slice(&signals.drop_state.to_le_bytes());
        out[68..72].copy_from_slice(&signals.drop_x.to_le_bytes());
        out[72..76].copy_from_slice(&signals.drop_y.to_le_bytes());
        // ⛔ **The conversion courier** — TASK-099A, here for the same reason.
        out[76..80].copy_from_slice(&signals.convert_state.to_le_bytes());
        out[80..84].copy_from_slice(&signals.convert_permille.to_le_bytes());
        // ⛔ **The export courier** — TASK-097A, here for the same reason again.
        out[84..88].copy_from_slice(&signals.export_file.to_le_bytes());
        out[88..92].copy_from_slice(&signals.export_files.to_le_bytes());
        out[92..96].copy_from_slice(&signals.export_permille.to_le_bytes());
        // ⛔ **The preferences counter** — CRS4, layout 8. See `Signals::prefs`.
        out[96..100].copy_from_slice(&signals.prefs.to_le_bytes());
        // ⛔ **What an export is doing before its first file** — TASK-368B,
        // layout 9. See `Signals::export_state`.
        out[100..104].copy_from_slice(&signals.export_state.to_le_bytes());
        // ⛔ **The Pattern / Song counter** — R5C-2, layout 10. See
        // `Signals::listen`.
        out[104..108].copy_from_slice(&signals.listen.to_le_bytes());
        Some(needed)
    }

    /// ⛔ **One channel's sixteen bytes, in ONE place.** See `write_header`.
    ///
    /// ⚠ The caller has already been told by `write_header` that `out` is long
    /// enough for every channel it is going to write.
    fn write_channel(out: &mut [u8], index: usize, reading: Reading) {
        let at = Self::HEADER_BYTES + index * Self::CHANNEL_BYTES;
        out[at..at + 4].copy_from_slice(&reading.peak.to_le_bytes());
        out[at + 4..at + 8].copy_from_slice(&reading.rms.to_le_bytes());
        out[at + 8..at + 12].copy_from_slice(&reading.frames.to_le_bytes());
        // ⛔ Bit 0 the clip latch; bits 8–23 the strip compressor's reduction
        // in hundredths of a decibel (TASK-423), held to what 16 bits carry.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reduction = (f64::from(reading.reduction_db.max(0.0)) * 100.0)
            .round()
            .min(f64::from(u16::MAX)) as u32;
        let flags = u32::from(reading.clipped) | (reduction << 8);
        out[at + 12..at + 16].copy_from_slice(&flags.to_le_bytes());
    }

    /// Clears a latched clip indicator.
    ///
    /// ⛔ The only thing that does. FR-034 says the indicator latches, and a
    /// latch that expires on its own is a warning a producer can miss by looking
    /// away — which defeats the entire point of having one.
    pub fn clear_clip(&self, channel: usize) {
        if let Some(slot) = self.slots.get(channel) {
            slot.clipped.store(false, Ordering::Relaxed);
        }
    }
}

/// ⛔ **How many windows may read the meters at once.**
///
/// ⚠ One main window and the five detachable regions, plus slack. A bound
/// because the key is a window label and the accumulator behind it is real
/// memory; without one, a label typo would grow a list for ever.
pub const MAX_METER_READERS: usize = 8;

/// ⛔ **How many drains a window may miss before it is forgotten.**
///
/// ⚠ Four seconds at 60 Hz. A window that stopped asking is hidden or gone,
/// and holding its peaks is not merely wasteful — it is WRONG: showing it again
/// would flash the loudest thing that happened while it was not being looked at,
/// which is a meter reporting a moment that is over.
pub const READER_PATIENCE: u32 = 240;

/// One window's share of the drain, waiting to be collected.
#[derive(Debug)]
struct Reader {
    /// Which webview. ⚠ The label, because that is what the URI scheme knows.
    label: String,
    /// What has been merged in since this window last read.
    held: Vec<Reading>,
    /// How many drains have happened since it last read. ⚠ See [`READER_PATIENCE`].
    idle: u32,
}

/// ⛔ **One drain, N windows** — TASK-063A, FR-008.
///
/// ⛔ **THE METER BANK IS DRAINED BY READING IT**, and `Meters::drain` says what
/// that costs: *"two readers that both reset would each see half the peaks."*
/// For four phases that was a rule with nothing to break it, because there was
/// exactly one window. FR-008 detaches the mixer into a second one — and a
/// detached mixer polling `meter://` beside the main window's playhead would
/// halve every meter in BOTH windows, intermittently, with nothing on screen to
/// say so.
///
/// ⛔ **So the bank is drained ONCE per request and fanned out.** Every window
/// registered here is credited with every frame the engine rendered, and each
/// collects its own accumulation when it asks. Nobody sees half.
///
/// ⚠ **Not a time-based cache.** Serving the same bytes to whoever asks within
/// N milliseconds would make the meters depend on how the two windows' frame
/// clocks happen to interleave — which is exactly the class of "works on my
/// machine, wrong under load" that this whole binary-snapshot path exists to
/// avoid. Accumulating per reader has no timing in it at all.
///
/// ⚠ **A `Mutex`, and the audio thread never touches it.** Build Philosophy
/// §3: the audio thread allocates nothing, locks nothing, blocks nothing. This
/// lives beside the protocol handler rather than inside [`Meters`] precisely so
/// that the bank the audio thread writes stays lock-free by construction.
#[derive(Debug, Default)]
pub struct Fanout {
    inside: std::sync::Mutex<Inside>,
}

/// Everything the fanout keeps, behind its one lock.
#[derive(Debug, Default)]
struct Inside {
    /// One per window that is asking.
    readers: Vec<Reader>,
    /// ⛔ **The drain, reused frame after frame.**
    ///
    /// ⛔ **Not a fresh `Vec` per snapshot.** This runs sixty times a second per
    /// window for the life of the session, and `audio_thread.rs` holds the whole
    /// meter path to Build Philosophy §3's *"allocates nothing"* — a snapshot
    /// that allocated would be a heap allocation between the producer and their
    /// meters, on every frame, for ever.
    drained: Vec<Reading>,
    /// ⛔ **The share being handed out**, swapped with the reader's own so the
    /// two buffers are traded rather than allocated. See `snapshot_into`.
    mine: Vec<Reading>,
}

impl Fanout {
    /// A fanout with no readers yet. ⚠ They register by asking.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// ⛔ **One window's snapshot: drain once, credit everybody, serve `label`.**
    ///
    /// Returns the number of bytes written, or `None` if `out` is too small.
    ///
    /// ⚠ A window that has never asked before is registered on its first
    /// request and is served that request's drain — which is right: it wants
    /// what is happening now, not a history it was not there for.
    pub fn snapshot_into(
        &self,
        meters: &Meters,
        label: &str,
        out: &mut [u8],
        transport: Playhead,
        signals: Signals,
    ) -> Option<usize> {
        // ⚠ **Read ONCE.** See `Meters::write_into` for why a second read of
        // the high-water mark is a write past a checked length.
        let live = meters.live();

        let needed = meters.write_header(out, live, transport, signals)?;

        let mut inside = match self.inside.lock() {
            Ok(inside) => inside,
            // ⚠ **A poisoned lock is not a reason to stop metering.** A panic
            // in another reader must not take the producer's meters with it;
            // the accumulation is recoverable state, not an invariant.
            Err(poisoned) => poisoned.into_inner(),
        };
        let Inside {
            readers,
            drained,
            mine,
        } = &mut *inside;

        // ⛔ **The one drain.** Everything below moves these numbers around; the
        // bank is not touched again.
        drained.clear();
        drained.extend((0..live).map(|index| meters.drain(index)));

        // ⚠ Credit every registered window, including the one asking. A window
        // that has gone quiet for too long is forgotten instead — see
        // [`READER_PATIENCE`].
        for reader in readers.iter_mut() {
            reader.idle = reader.idle.saturating_add(1);
            if reader.held.len() < live {
                reader.held.resize(live, Reading::default());
            }
            for (held, fresh) in reader.held.iter_mut().zip(drained.iter()) {
                *held = merge(*held, *fresh);
            }
        }
        readers.retain(|reader| reader.idle <= READER_PATIENCE || reader.label == label);

        mine.clear();
        match readers.iter().position(|reader| reader.label == label) {
            Some(at) => {
                readers[at].idle = 0;
                // ⚠ **Swapped, not copied.** The reader's accumulation becomes
                // the answer and the emptied buffer goes back to it, so neither
                // side allocates on any frame after the first.
                std::mem::swap(mine, &mut readers[at].held);
            }
            None => {
                // ⚠ **The bound is a refusal to grow, never a refusal to
                // meter.** Over the ceiling the window is served this drain and
                // not registered: its meters are live, they are simply not
                // accumulated between its own frames.
                if readers.len() < MAX_METER_READERS {
                    readers.push(Reader {
                        label: label.to_owned(),
                        held: Vec::new(),
                        idle: 0,
                    });
                }
                mine.extend_from_slice(drained);
            }
        }

        for (index, reading) in mine.iter().take(live).enumerate() {
            Meters::write_channel(out, index, *reading);
        }
        // ⚠ A reader registered when the bank was narrower holds fewer
        // channels than are live now; the rest are silence rather than stale
        // bytes from whatever the caller's buffer used to contain.
        for index in mine.len()..live {
            Meters::write_channel(out, index, Reading::default());
        }
        Some(needed)
    }

    /// How many windows are registered. ⚠ Tests, and the reader bound.
    #[must_use]
    pub fn readers(&self) -> usize {
        match self.inside.lock() {
            Ok(inside) => inside.readers.len(),
            Err(poisoned) => poisoned.into_inner().readers.len(),
        }
    }
}

/// ⛔ **Two intervals of one channel, as one interval.**
///
/// ⚠ **Peak is the larger, energy ADDS, and the clip latch is either.** RMS is
/// re-derived from the energy rather than averaged: a mean of two RMS values is
/// not the RMS of the two intervals unless they are the same length, and the
/// whole reason this exists is that they are not.
fn merge(held: Reading, fresh: Reading) -> Reading {
    let frames = held.frames.saturating_add(fresh.frames);
    if frames == 0 {
        // ⚠ Nothing rendered in either — which is a real state, and is not
        // silence. Keep the latch.
        return Reading {
            peak: held.peak.max(fresh.peak),
            rms: 0.0,
            clipped: held.clipped || fresh.clipped,
            frames: 0,
            reduction_db: held.reduction_db.max(fresh.reduction_db),
        };
    }
    let energy = f64::from(held.rms).powi(2) * f64::from(held.frames)
        + f64::from(fresh.rms).powi(2) * f64::from(fresh.frames);
    #[allow(clippy::cast_possible_truncation)]
    let rms = (energy / f64::from(frames)).sqrt() as f32;
    Reading {
        peak: held.peak.max(fresh.peak),
        rms,
        clipped: held.clipped || fresh.clipped,
        frames,
        reduction_db: held.reduction_db.max(fresh.reduction_db),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ TASK-423: **the strip compressor's reduction rides its channel's
    /// flags word** — the deepest since the last read, in hundredths of a
    /// decibel in bits 8–23, beside the clip latch; drained with the reading.
    #[test]
    fn a_strip_reduction_rides_the_flags_word_and_is_drained() {
        let meters = Meters::new(2);
        meters.write(0, &[0.25, -0.5]);
        meters.reduce(0, 3.0);
        meters.reduce(0, 6.25);
        meters.reduce(0, f32::NAN);
        meters.reduce(0, -2.0);
        assert!((meters.peek(0).reduction_db - 6.25).abs() < 1e-6);
        let mut buffer = vec![0_u8; Meters::HEADER_BYTES + 2 * Meters::CHANNEL_BYTES];
        let _ = meters
            .snapshot_into(&mut buffer, Playhead::default(), Signals::default())
            .expect("fits");
        let at = Meters::HEADER_BYTES + 12;
        let flags =
            u32::from_le_bytes([buffer[at], buffer[at + 1], buffer[at + 2], buffer[at + 3]]);
        assert_eq!(flags >> 8, 625, "the reduction, in hundredths of a decibel");
        assert_eq!(flags & 1, 0, "and no clip");
        assert!(
            meters.peek(0).reduction_db.abs() < f32::EPSILON,
            "drained with the reading"
        );
    }

    #[test]
    fn a_stereo_strip_reports_the_louder_lanes_peak() {
        // ⛔ IPA3: all of it on the right, none on the left — a lane-0 meter
        // read nothing.
        let meters = Meters::new(2);
        meters.write_stereo(0, &[0.0, 0.0, 0.0], &[0.1, -0.7, 0.3]);
        let reading = meters.drain(0);
        assert!((reading.peak - 0.7).abs() < 1e-6, "{}", reading.peak);
        assert_eq!(reading.frames, 3, "frames are frames, not samples");
    }

    #[test]
    fn a_stereo_strips_rms_is_the_power_average_of_its_lanes() {
        // ⚠ `(ΣL² + ΣR²) / 2N`: a centred source (equal lanes) reads exactly
        // what one lane reads, and moving all of its power to one side reads the
        // same — the constant-power pan law's promise.
        let meters = Meters::new(2);
        meters.write_stereo(0, &[0.5; 64], &[0.5; 64]);
        let centred = meters.drain(0).rms;
        let hard = std::f32::consts::SQRT_2 * 0.5;
        meters.write_stereo(0, &[0.0; 64], &[hard; 64]);
        let panned = meters.drain(0).rms;
        assert!((centred - 0.5).abs() < 1e-4, "centred read {centred}");
        assert!(
            (panned - centred).abs() < 1e-4,
            "panned {panned}, centred {centred}"
        );
    }

    #[test]
    fn a_clip_on_the_right_lane_latches() {
        let meters = Meters::new(2);
        meters.write_stereo(0, &[0.2; 8], &[1.2; 8]);
        assert!(
            meters.drain(0).clipped,
            "a right-channel overload never latched"
        );
    }

    #[test]
    fn a_block_reports_its_peak() {
        let meters = Meters::new(2);
        meters.write(0, &[0.1, -0.7, 0.3]);
        let reading = meters.drain(0);
        assert!((reading.peak - 0.7).abs() < 1e-6, "{}", reading.peak);
    }

    #[test]
    fn the_peak_is_absolute_so_a_negative_trough_counts() {
        // ⚠ A signal that only ever goes negative is not silence, and a meter
        // that took the raw maximum would show nothing at all for it.
        let meters = Meters::new(1);
        meters.write(0, &[-0.9, -0.5, -0.2]);
        assert!((meters.drain(0).peak - 0.9).abs() < 1e-6);
    }

    #[test]
    fn a_peak_between_two_reads_is_not_lost() {
        // ⛔ **THE test this module's design exists for.** Six blocks land
        // between two UI frames. A ring that hands back its newest entry, or a
        // slot that simply holds the last block's value, reports 0.1 here and
        // the transient the producer was watching for is gone.
        let meters = Meters::new(1);
        meters.write(0, &[0.1; 128]);
        meters.write(0, &[0.95; 128]); // the transient
        meters.write(0, &[0.1; 128]);
        meters.write(0, &[0.1; 128]);
        meters.write(0, &[0.1; 128]);
        meters.write(0, &[0.1; 128]);

        let reading = meters.drain(0);
        assert!(
            (reading.peak - 0.95).abs() < 1e-6,
            "the transient was lost: {}",
            reading.peak
        );
    }

    #[test]
    fn draining_resets_so_the_next_interval_is_its_own() {
        // ⚠ The other half. A meter that never reset would be a peak-hold for
        // the whole session and would never come down.
        let meters = Meters::new(1);
        meters.write(0, &[0.9; 64]);
        assert!(meters.drain(0).peak > 0.8);

        meters.write(0, &[0.1; 64]);
        let quiet = meters.drain(0);
        assert!(quiet.peak < 0.2, "the reset did not happen: {}", quiet.peak);
    }

    #[test]
    fn draining_an_interval_with_nothing_in_it_says_so() {
        // ⚠ `frames == 0` is "nothing was rendered", which is not the same as
        // silence — a stopped transport and a muted track look identical
        // otherwise, and only one of them is worth a banner.
        let meters = Meters::new(1);
        let reading = meters.drain(0);
        assert!(!reading.is_present());
        assert_eq!(reading.rms, 0.0);
        assert_eq!(reading.peak, 0.0);
    }

    #[test]
    fn the_rms_of_a_constant_is_that_constant() {
        let meters = Meters::new(1);
        meters.write(0, &[0.5; 1024]);
        let reading = meters.drain(0);
        assert!((reading.rms - 0.5).abs() < 1e-3, "{}", reading.rms);
    }

    #[test]
    fn the_rms_of_a_sine_is_its_peak_over_root_two() {
        // ⛔ The textbook value, and the one that catches a sum-of-magnitudes
        // implementation pretending to be a sum of squares — that would report
        // 0.637, which is close enough to look right and is 1 dB out.
        let meters = Meters::new(1);
        let samples: Vec<f32> = (0..4_800)
            .map(|index| {
                #[allow(clippy::cast_precision_loss)]
                let phase = index as f32 / 4_800.0 * std::f32::consts::TAU * 10.0;
                phase.sin()
            })
            .collect();
        meters.write(0, &samples);
        let reading = meters.drain(0);
        let expected = 1.0 / std::f32::consts::SQRT_2;
        assert!(
            (reading.rms - expected).abs() < 1e-3,
            "rms {}, expected {expected}",
            reading.rms
        );
    }

    #[test]
    fn the_rms_spans_every_block_in_the_interval_not_just_the_last() {
        let meters = Meters::new(1);
        meters.write(0, &[1.0; 100]);
        meters.write(0, &[0.0; 100]);
        let reading = meters.drain(0);
        // Mean square is 0.5, so RMS is 1/√2.
        assert!(
            (reading.rms - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3,
            "{}",
            reading.rms
        );
        assert_eq!(reading.frames, 200);
    }

    #[test]
    fn clipping_latches_and_survives_a_drain() {
        // ⛔ FR-034: the indicator latches. A producer who looks away for two
        // seconds must still find out that something clipped.
        let meters = Meters::new(1);
        meters.write(0, &[1.2, 0.1]);
        assert!(meters.drain(0).clipped);
        meters.write(0, &[0.01; 64]);
        assert!(
            meters.drain(0).clipped,
            "the latch cleared itself on the next quiet block"
        );
    }

    #[test]
    fn exactly_full_scale_counts_as_clipped() {
        // ⚠ `>= 1.0`, not `> 1.0`. A sample at exactly full scale is the top of
        // the range and the next one up would wrap; a converter treats it as
        // clipped and so does every other meter.
        let meters = Meters::new(1);
        meters.write(0, &[1.0]);
        assert!(meters.drain(0).clipped);
    }

    #[test]
    fn only_an_explicit_clear_resets_the_latch() {
        let meters = Meters::new(1);
        meters.write(0, &[1.5]);
        assert!(meters.peek(0).clipped);
        meters.clear_clip(0);
        assert!(!meters.peek(0).clipped);
    }

    #[test]
    fn clearing_one_channel_does_not_clear_another() {
        let meters = Meters::new(2);
        meters.write(0, &[1.5]);
        meters.write(1, &[1.5]);
        meters.clear_clip(0);
        assert!(!meters.peek(0).clipped);
        assert!(meters.peek(1).clipped, "the wrong channel was cleared");
    }

    #[test]
    fn a_nan_does_not_poison_the_meter() {
        // ⛔ One NaN from a misbehaving plugin would otherwise make the RMS a
        // NaN for the rest of the session — and `NaN` compared against anything
        // is false, so the meter would sit at silence and never recover.
        let meters = Meters::new(1);
        meters.write(0, &[0.5, f32::NAN, 0.5, 0.5]);
        let reading = meters.drain(0);
        assert!(reading.rms.is_finite(), "rms was {}", reading.rms);
        assert!(reading.peak.is_finite());
        assert!((reading.peak - 0.5).abs() < 1e-6);
    }

    #[test]
    fn metering_a_channel_that_does_not_exist_is_reported_not_ignored() {
        // ⚠ A dead meter on a strip looks like a routing fault, and a producer
        // would go looking in entirely the wrong place.
        let meters = Meters::new(2);
        assert!(!meters.overflowed());
        meters.write(7, &[0.5; 16]);
        assert!(meters.overflowed());
        // ...and it did not panic, which matters more: this is the audio thread.
        assert_eq!(meters.drain(7), Reading::default());
    }

    #[test]
    fn the_bank_is_bounded_rather_than_allocating_whatever_it_is_asked_for() {
        // ⛔ The channel count comes from a project file (HANDOFF trap 3).
        let meters = Meters::new(usize::MAX);
        assert_eq!(meters.channels(), MAX_METER_CHANNELS);
    }

    #[test]
    fn channels_are_independent() {
        let meters = Meters::new(4);
        meters.write(0, &[0.9; 32]);
        meters.write(3, &[0.2; 32]);
        assert!((meters.drain(0).peak - 0.9).abs() < 1e-6);
        assert!((meters.drain(3).peak - 0.2).abs() < 1e-6);
        assert!(!meters.drain(1).is_present());
    }

    #[test]
    fn peeking_does_not_reset_and_draining_does() {
        let meters = Meters::new(1);
        meters.write(0, &[0.8; 16]);
        assert!((meters.peek(0).peak - 0.8).abs() < 1e-6);
        assert!((meters.peek(0).peak - 0.8).abs() < 1e-6, "peek reset it");
        assert!((meters.drain(0).peak - 0.8).abs() < 1e-6);
        assert!(!meters.peek(0).is_present(), "drain did not reset it");
    }

    #[test]
    fn a_strided_read_takes_only_its_own_channel() {
        // Interleaved stereo: channel 0 loud, channel 1 quiet.
        let block: Vec<f32> = (0..64).flat_map(|_| [0.8_f32, 0.2_f32]).collect();
        let meters = Meters::new(2);
        meters.write_strided(0, &block, 2, 0);
        meters.write_strided(1, &block, 2, 1);
        assert!((meters.drain(0).peak - 0.8).abs() < 1e-6);
        assert!((meters.drain(1).peak - 0.2).abs() < 1e-6);
    }

    #[test]
    fn a_strided_read_counts_frames_not_samples() {
        // ⛔ Dividing the sum of squares by the buffer length instead of by the
        // frames of *this* channel reads 3 dB low on every stereo device — which
        // looks like a quiet mix rather than like a bug, so nobody investigates.
        let block: Vec<f32> = (0..100).flat_map(|_| [1.0_f32, 1.0_f32]).collect();
        let meters = Meters::new(2);
        meters.write_strided(0, &block, 2, 0);
        let reading = meters.drain(0);
        assert_eq!(reading.frames, 100, "counted samples instead of frames");
        assert!((reading.rms - 1.0).abs() < 1e-3, "rms {}", reading.rms);
    }

    #[test]
    fn an_offset_outside_the_stride_is_ignored_rather_than_reading_past_the_end() {
        let meters = Meters::new(2);
        meters.write_strided(0, &[0.5; 8], 2, 5);
        assert!(!meters.drain(0).is_present());
    }

    #[test]
    fn snapshot_layout_is_exactly_this() {
        // ⛔ **The cross-language gate.** `src/lib/meterBridge.ts` decodes
        // these bytes by hand, and there is no generator holding the two
        // together — `ts-rs` describes JSON and this path exists precisely
        // because it is not JSON. `meterBridge.test.ts` decodes the **same
        // literal buffer** this test builds, so moving a field breaks one side
        // or the other loudly instead of producing meters full of nonsense.
        let meters = Meters::new(1);
        meters.write(0, &[0.5; 4]);

        let mut buffer = vec![0_u8; meters.snapshot_len()];
        let written = meters
            .snapshot_into(
                &mut buffer,
                Playhead {
                    position: 0x0102_0304,
                    state: 2,
                    xruns: 7,
                    seconds: 12.5,
                    count_in: 2.0,
                },
                Signals {
                    seam: 9,
                    attention: 5,
                    panels: 0b0000_0110,
                    // ⛔ Layout 5, TASK-049. ⚠ A NEGATIVE `drop_x`, on purpose:
                    // a drag entering from the left edge reports a position
                    // outside the window, and a reader that decoded these as
                    // unsigned would put the drop target four billion pixels
                    // away rather than off-screen where it belongs.
                    drop_serial: 3,
                    drop_state: drop_state::OVER,
                    drop_x: -2,
                    drop_y: 240,
                    // ⛔ Layout 6, TASK-099A. ⚠ A step that is RUNNING and a
                    // figure that is not round, so a reader that dropped either
                    // field is caught rather than reading a plausible zero.
                    convert_state: convert_state::HEARING,
                    convert_permille: 617,
                    // ⛔ Layout 7, TASK-097A. ⚠ The SEVENTH file of twenty-four,
                    // a third of the way through it — three numbers none of
                    // which is a plausible zero, so a reader that dropped any
                    // one of them is caught.
                    export_file: 7,
                    export_files: 24,
                    export_permille: 333,
                    // ⛔ Layout 8, CRS4. ⚠ Not a plausible zero.
                    prefs: 41,
                    // ⛔ Layout 9, TASK-368B. ⚠ Not the off state, so a reader
                    // that dropped it is caught rather than reading a zero.
                    export_state: export_state::STARTING_PLUGINS,
                    // ⛔ Layout 10, R5C-2. ⚠ Not a plausible zero.
                    listen: 13,
                },
            )
            .expect("fits");
        assert_eq!(
            written, 124,
            "one channel is a 108-byte header plus 16 bytes"
        );

        // Header.
        assert_eq!(&buffer[0..4], &Meters::MAGIC.to_le_bytes(), "magic");
        assert_eq!(&buffer[4..8], &11_u32.to_le_bytes(), "version");
        assert_eq!(&buffer[8..12], &1_u32.to_le_bytes(), "channel count");
        assert_eq!(&buffer[12..16], &0_u32.to_le_bytes(), "flags");
        // ⛔ The transport, which is what makes a 60 fps playhead possible
        // without one being predicted. See `snapshot_into`.
        assert_eq!(&buffer[16..24], &0x0102_0304_u64.to_le_bytes(), "position");
        assert_eq!(&buffer[24..28], &2_u32.to_le_bytes(), "transport state");
        assert_eq!(&buffer[28..32], &7_u32.to_le_bytes(), "xruns");
        // ⛔ Layout 3: where the playhead is in SECONDS, over the project's
        // tempo map. The arrangement's readout says where the playhead actually
        // is, and a tick is only a time once a tempo map says so.
        assert_eq!(&buffer[32..40], &12.5_f64.to_le_bytes(), "seconds");
        assert_eq!(&buffer[40..48], &2.0_f64.to_le_bytes(), "count-in seconds");
        // ⛔ Layout 4: the three cross-window counters. A window whose copy of
        // one differs re-reads the thing it names — see `Signals`.
        assert_eq!(&buffer[48..52], &9_u32.to_le_bytes(), "seam serial");
        assert_eq!(&buffer[52..56], &5_u32.to_le_bytes(), "attention serial");
        assert_eq!(&buffer[56..60], &6_u32.to_le_bytes(), "panels mask");
        // ⛔ Layout 5: the drag courier — TASK-049. The position is at frame
        // rate and the serial is not; see `Signals::drop_serial`.
        assert_eq!(&buffer[60..64], &3_u32.to_le_bytes(), "drop serial");
        assert_eq!(&buffer[64..68], &1_u32.to_le_bytes(), "drop state");
        assert_eq!(&buffer[68..72], &(-2_i32).to_le_bytes(), "drop x");
        assert_eq!(&buffer[72..76], &240_i32.to_le_bytes(), "drop y");
        // ⛔ Layout 6: the conversion courier — TASK-099A. A Tauri event cannot
        // reach this webview; see `Signals::convert_state`.
        assert_eq!(&buffer[76..80], &2_u32.to_le_bytes(), "convert state");
        assert_eq!(&buffer[80..84], &617_u32.to_le_bytes(), "convert permille");
        // ⛔ Layout 7: the export courier — TASK-097A. Two numbers, because
        // "most of the way through this stem" and "most of the way through the
        // job" are twenty minutes apart.
        assert_eq!(&buffer[84..88], &7_u32.to_le_bytes(), "export file");
        assert_eq!(&buffer[88..92], &24_u32.to_le_bytes(), "export files");
        assert_eq!(&buffer[92..96], &333_u32.to_le_bytes(), "export permille");
        // ⛔ Layout 8: the preferences counter — CRS4. A window whose copy
        // differs re-reads the preferences another window wrote.
        assert_eq!(
            &buffer[96..100],
            &41_u32.to_le_bytes(),
            "preferences serial"
        );
        // ⛔ Layout 9: what an export is doing before its first file —
        // TASK-368B. Starting the plugins of its own can take seconds.
        assert_eq!(&buffer[100..104], &1_u32.to_le_bytes(), "export state");
        // ⛔ Layout 10: the Pattern / Song counter — R5C-2. A window whose
        // copy differs reads the switch another window threw.
        assert_eq!(&buffer[104..108], &13_u32.to_le_bytes(), "listen serial");

        // Channel 0: peak 0.5, rms 0.5, 4 frames, not clipped.
        assert_eq!(&buffer[108..112], &0.5_f32.to_le_bytes(), "peak");
        assert_eq!(&buffer[112..116], &0.5_f32.to_le_bytes(), "rms");
        assert_eq!(&buffer[116..120], &4_u32.to_le_bytes(), "frames");
        assert_eq!(&buffer[120..124], &0_u32.to_le_bytes(), "clip flag");

        // ⚠ The exact bytes, so the TypeScript test can hold a copy of them.
        assert_eq!(
            buffer,
            vec![
                0x54, 0x45, 0x4d, 0x52, // magic, little-endian
                0x0b, 0x00, 0x00, 0x00, // version (11: TASK-423's reduction)
                0x01, 0x00, 0x00, 0x00, // channels
                0x00, 0x00, 0x00, 0x00, // flags
                0x04, 0x03, 0x02, 0x01, 0x00, 0x00, 0x00, 0x00, // position
                0x02, 0x00, 0x00, 0x00, // transport state
                0x07, 0x00, 0x00, 0x00, // xruns
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x29, 0x40, // seconds 12.5
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x40, // count-in 2.0
                0x09, 0x00, 0x00, 0x00, // seam serial
                0x05, 0x00, 0x00, 0x00, // attention serial
                0x06, 0x00, 0x00, 0x00, // panels mask
                0x03, 0x00, 0x00, 0x00, // drop serial
                0x01, 0x00, 0x00, 0x00, // drop state — over
                0xfe, 0xff, 0xff, 0xff, // drop x — -2, two's complement
                0xf0, 0x00, 0x00, 0x00, // drop y — 240
                0x02, 0x00, 0x00, 0x00, // convert state — hearing
                0x69, 0x02, 0x00, 0x00, // convert permille — 617
                0x07, 0x00, 0x00, 0x00, // export file — 7
                0x18, 0x00, 0x00, 0x00, // export files — 24
                0x4d, 0x01, 0x00, 0x00, // export permille — 333
                0x29, 0x00, 0x00, 0x00, // preferences serial — 41 (layout 8)
                0x01, 0x00, 0x00, 0x00, // export state — starting plugins (layout 9)
                0x0d, 0x00, 0x00, 0x00, // Pattern / Song serial — 13 (layout 10)
                0x00, 0x00, 0x00, 0x3f, // peak 0.5
                0x00, 0x00, 0x00, 0x3f, // rms 0.5
                0x04, 0x00, 0x00, 0x00, // frames
                0x00, 0x00, 0x00, 0x00, // clipped
            ]
        );
    }

    #[test]
    fn a_snapshot_into_a_buffer_that_is_too_small_refuses_rather_than_truncating() {
        // ⚠ A short write would leave the reader decoding whatever was in the
        // rest of the buffer as meter values.
        let meters = Meters::new(4);
        let mut buffer = [0_u8; 8];
        assert_eq!(
            meters.snapshot_into(&mut buffer, Playhead::default(), Signals::default()),
            None
        );
    }

    #[test]
    fn a_snapshot_carries_the_clip_latch_and_the_overflow_flag() {
        let meters = Meters::new(2);
        meters.write(0, &[1.4; 8]);
        // ⚠ Written so the channel is LIVE. The snapshot carries the channels
        // that have carried a sample, not the size of the bank — so a channel
        // that has never been touched is not in it to be asserted about.
        meters.write(1, &[0.1; 8]);
        meters.write(9, &[0.1; 8]); // no such channel

        let mut buffer = vec![0_u8; meters.snapshot_len()];
        meters
            .snapshot_into(&mut buffer, Playhead::default(), Signals::default())
            .expect("fits");

        assert_eq!(&buffer[8..12], &2_u32.to_le_bytes(), "two live channels");
        assert_eq!(&buffer[12..16], &1_u32.to_le_bytes(), "overflow flag");
        // ⚠ Offsets read from the constants rather than typed out, so the next
        // header change moves them with it rather than leaving a test asserting
        // about the wrong four bytes.
        let clip_of = |channel: usize| Meters::HEADER_BYTES + channel * Meters::CHANNEL_BYTES + 12;
        assert_eq!(
            &buffer[clip_of(0)..clip_of(0) + 4],
            &1_u32.to_le_bytes(),
            "channel 0 clipped"
        );
        assert_eq!(
            &buffer[clip_of(1)..clip_of(1) + 4],
            &0_u32.to_le_bytes(),
            "channel 1 clean"
        );
    }

    #[test]
    fn taking_a_snapshot_drains() {
        // ⚠ One reader, and it is the frame tick. Two would each see half the
        // peaks, which is the failure mode that looks like a flickering meter.
        let meters = Meters::new(1);
        meters.write(0, &[0.9; 16]);
        let mut buffer = vec![0_u8; meters.snapshot_len()];
        meters
            .snapshot_into(&mut buffer, Playhead::default(), Signals::default())
            .expect("fits");
        assert!(!meters.peek(0).is_present(), "the snapshot did not drain");
    }

    #[test]
    fn a_long_interval_without_a_read_does_not_wrap_into_near_silence() {
        // ⚠ A stalled UI thread. The sum must saturate rather than wrap, or a
        // loud passage would come back reading almost nothing.
        let meters = Meters::new(1);
        for _ in 0..2_000 {
            meters.write(0, &[1.0; 8_192]);
        }
        let reading = meters.drain(0);
        assert!(
            reading.rms > 0.5,
            "the accumulator wrapped: rms {}",
            reading.rms
        );
    }

    #[test]
    fn the_snapshot_is_the_size_of_the_session_not_the_size_of_the_bank() {
        // ⛔ The bank is allocated for `MAX_METER_CHANNELS` because it cannot be
        // reallocated while the audio thread reads it. Sending all of it sixty
        // times a second for a session with two strips was 16 KB a frame, a
        // megabyte a second, and a thousand JavaScript objects per frame built
        // on the UI thread of a DAW.
        let meters = Meters::new(MAX_METER_CHANNELS);
        assert_eq!(
            meters.snapshot_len(),
            Meters::HEADER_BYTES,
            "an untouched bank should send a header and nothing else"
        );

        meters.write(0, &[0.5; 8]);
        meters.write(1, &[0.5; 8]);
        assert_eq!(
            meters.snapshot_len(),
            Meters::HEADER_BYTES + 2 * Meters::CHANNEL_BYTES,
            "two live channels, not a thousand"
        );

        // ⚠ And it grows to meet the session rather than being fixed at two —
        // which was the original bug, in the other direction.
        meters.write(64, &[0.5; 8]);
        assert_eq!(
            meters.snapshot_len(),
            Meters::HEADER_BYTES + 65 * Meters::CHANNEL_BYTES
        );
    }

    #[test]
    fn a_live_channel_is_always_inside_the_snapshot() {
        // ⛔ The failure this guards against is the dead meter returning by the
        // back door: a strip handed slot `n` whose snapshot stops before `n`
        // renders −∞ for ever. Every channel the plan writes must be in range.
        let meters = Meters::new(MAX_METER_CHANNELS);
        for channel in [0_usize, 1, 7, 63] {
            meters.write(channel, &[0.5; 8]);
        }
        let mut buffer = vec![0_u8; meters.snapshot_len()];
        let written = meters
            .snapshot_into(&mut buffer, Playhead::default(), Signals::default())
            .expect("fits");

        let count = u32::from_le_bytes([buffer[8], buffer[9], buffer[10], buffer[11]]) as usize;
        assert_eq!(count, 64, "the highest live channel is 63, so 64 slots");
        assert_eq!(
            written,
            Meters::HEADER_BYTES + count * Meters::CHANNEL_BYTES,
            "the byte count and the header must agree, or every frame is rejected"
        );
    }

    // ── ⛔ The fanout: one drain, N windows — TASK-063A, FR-008 ───────────────

    /// Room for the largest snapshot these tests can produce.
    ///
    /// ⚠ **Not `snapshot_len()`.** That is sized by the high-water mark,
    /// which is zero until something has been written — and half of these tests
    /// register a window BEFORE anything is, which is exactly the order a real
    /// session opens in.
    const ROOM: usize = Meters::HEADER_BYTES + 64 * Meters::CHANNEL_BYTES;

    /// One window's peak out of a snapshot the fanout wrote.
    fn peak_for(fanout: &Fanout, meters: &Meters, label: &str) -> f32 {
        let mut buffer = vec![0_u8; ROOM];
        let written = fanout
            .snapshot_into(
                meters,
                label,
                &mut buffer,
                Playhead::default(),
                Signals::default(),
            )
            .expect("the snapshot fits");
        assert!(written >= Meters::HEADER_BYTES);
        let at = Meters::HEADER_BYTES;
        f32::from_le_bytes([buffer[at], buffer[at + 1], buffer[at + 2], buffer[at + 3]])
    }

    #[test]
    fn two_windows_each_see_the_whole_peak() {
        // ⛔ **THE BUG FR-008 WOULD OTHERWISE SHIP.** `drain` resets the bank,
        // and its own doc says two readers that both reset would each see half
        // the peaks. Detaching the mixer makes a second reader — so without the
        // fanout, a transient lands in whichever window asked first and the
        // other draws silence through it.
        let meters = Meters::new(1);
        let fanout = Fanout::new();

        // ⚠ Both windows registered, and the bank emptied by the registering
        // reads, so what follows is measured from nothing.
        let _ = peak_for(&fanout, &meters, "main");
        let _ = peak_for(&fanout, &meters, "panel-mixer");

        meters.write(0, &[0.9; 128]);

        let main = peak_for(&fanout, &meters, "main");
        let panel = peak_for(&fanout, &meters, "panel-mixer");
        assert!(
            (main - 0.9).abs() < 1e-6,
            "the main window lost the transient: {main}"
        );
        assert!(
            (panel - 0.9).abs() < 1e-6,
            "the detached window lost the transient: {panel}"
        );
    }

    #[test]
    fn a_window_that_reads_twice_does_not_see_the_same_peak_twice() {
        // ⚠ The other half, and the one a naive cache would fail: a fanout
        // that simply remembered the last drain would be a peak-hold that never
        // came down.
        let meters = Meters::new(1);
        let fanout = Fanout::new();
        let _ = peak_for(&fanout, &meters, "main");

        meters.write(0, &[0.9; 128]);
        assert!(peak_for(&fanout, &meters, "main") > 0.8);
        assert!(
            peak_for(&fanout, &meters, "main") < 0.01,
            "the accumulation was not collected"
        );
    }

    #[test]
    fn a_window_that_asks_between_two_of_anothers_frames_sees_both() {
        // ⛔ **No timing in it at all.** The two windows' frame clocks
        // interleave however the operating system schedules them, and the
        // answer must not depend on that. Here `main` reads twice for every one
        // of the panel's reads, and the panel still sees the loudest of the
        // frames it slept through.
        let meters = Meters::new(1);
        let fanout = Fanout::new();
        let _ = peak_for(&fanout, &meters, "main");
        let _ = peak_for(&fanout, &meters, "panel-mixer");

        meters.write(0, &[0.3; 64]);
        let _ = peak_for(&fanout, &meters, "main");
        meters.write(0, &[0.85; 64]);
        let _ = peak_for(&fanout, &meters, "main");
        meters.write(0, &[0.2; 64]);

        let panel = peak_for(&fanout, &meters, "panel-mixer");
        assert!(
            (panel - 0.85).abs() < 1e-6,
            "the panel missed the frame it slept through: {panel}"
        );
    }

    #[test]
    fn energy_adds_across_the_frames_a_window_slept_through() {
        // ⛔ **RMS is re-derived from the energy, never averaged.** A mean of
        // two RMS values is not the RMS of two intervals unless they are the
        // same length — and the whole reason this exists is that they are not.
        // Here: 128 frames of 0.5 and 128 of 0.0, so the answer is
        // sqrt(0.25/2) = 0.3536, not the 0.25 an average would give.
        let meters = Meters::new(1);
        let fanout = Fanout::new();
        let _ = peak_for(&fanout, &meters, "main");
        let _ = peak_for(&fanout, &meters, "panel-mixer");

        meters.write(0, &[0.5; 128]);
        let _ = peak_for(&fanout, &meters, "main");
        meters.write(0, &[0.0; 128]);
        let _ = peak_for(&fanout, &meters, "main");

        let mut buffer = vec![0_u8; ROOM];
        let _ = fanout
            .snapshot_into(
                &meters,
                "panel-mixer",
                &mut buffer,
                Playhead::default(),
                Signals::default(),
            )
            .expect("the snapshot fits");
        let at = Meters::HEADER_BYTES + 4;
        let rms = f32::from_le_bytes([buffer[at], buffer[at + 1], buffer[at + 2], buffer[at + 3]]);
        assert!(
            (rms - 0.353_553).abs() < 1e-3,
            "the energy did not add: {rms}"
        );
    }

    #[test]
    fn the_clip_latch_reaches_every_window() {
        // ⛔ FR-034's latch is the one reading a producer must never miss, and
        // a window that was not the one that happened to drain the clipping
        // frame must still show it.
        let meters = Meters::new(1);
        let fanout = Fanout::new();
        let _ = peak_for(&fanout, &meters, "main");
        let _ = peak_for(&fanout, &meters, "panel-mixer");

        meters.write(0, &[1.5; 64]);
        let _ = peak_for(&fanout, &meters, "main");

        let mut buffer = vec![0_u8; ROOM];
        let _ = fanout
            .snapshot_into(
                &meters,
                "panel-mixer",
                &mut buffer,
                Playhead::default(),
                Signals::default(),
            )
            .expect("the snapshot fits");
        let at = Meters::HEADER_BYTES + 12;
        assert_eq!(
            &buffer[at..at + 4],
            &1_u32.to_le_bytes(),
            "the detached window was not told it clipped"
        );
    }

    #[test]
    fn a_window_that_stops_asking_is_forgotten() {
        // ⛔ Holding a hidden window's peaks is not merely wasteful, it is
        // WRONG: showing it again would flash the loudest thing that happened
        // while nobody was looking, which is a meter reporting a moment that is
        // over.
        let meters = Meters::new(1);
        let fanout = Fanout::new();
        let _ = peak_for(&fanout, &meters, "main");
        let _ = peak_for(&fanout, &meters, "panel-mixer");
        assert_eq!(fanout.readers(), 2);

        for _ in 0..=READER_PATIENCE {
            let _ = peak_for(&fanout, &meters, "main");
        }
        assert_eq!(
            fanout.readers(),
            1,
            "the window that went quiet was still being credited"
        );
    }

    #[test]
    fn a_window_that_keeps_asking_is_never_forgotten() {
        // ⛔ The other edge of [`READER_PATIENCE`]: the counter is reset by
        // the window's OWN read, not by anybody's. Without that reset a detached
        // mixer that has been open for four seconds silently stops
        // accumulating — it keeps drawing, so nothing looks wrong, and it goes
        // back to seeing only the frames it happens to land on.
        let meters = Meters::new(1);
        let fanout = Fanout::new();
        for _ in 0..READER_PATIENCE * 2 {
            let _ = peak_for(&fanout, &meters, "main");
            let _ = peak_for(&fanout, &meters, "panel-mixer");
        }
        assert_eq!(fanout.readers(), 2, "a window that kept asking was dropped");

        // ⚠ And it is still being credited: a frame only `main` collected
        // must still reach it.
        meters.write(0, &[0.75; 64]);
        let _ = peak_for(&fanout, &meters, "main");
        let panel = peak_for(&fanout, &meters, "panel-mixer");
        assert!(
            (panel - 0.75).abs() < 1e-6,
            "the window stopped being credited: {panel}"
        );
    }

    #[test]
    fn a_forgotten_window_that_comes_back_is_served_now_not_a_backlog() {
        let meters = Meters::new(1);
        let fanout = Fanout::new();
        let _ = peak_for(&fanout, &meters, "main");
        let _ = peak_for(&fanout, &meters, "panel-mixer");

        meters.write(0, &[0.95; 64]);
        for _ in 0..=READER_PATIENCE {
            let _ = peak_for(&fanout, &meters, "main");
        }
        meters.write(0, &[0.2; 64]);

        let panel = peak_for(&fanout, &meters, "panel-mixer");
        assert!(
            panel < 0.5,
            "a window that came back was shown a moment that was over: {panel}"
        );
    }

    #[test]
    fn the_reader_list_is_bounded_and_over_the_bound_still_meters() {
        // ⚠ **The bound is a refusal to GROW, never a refusal to meter.** A
        // window over the ceiling is served the live drain; it simply is not
        // accumulated between its own frames.
        let meters = Meters::new(1);
        let fanout = Fanout::new();
        for index in 0..MAX_METER_READERS + 4 {
            let _ = peak_for(&fanout, &meters, &format!("window-{index}"));
        }
        assert_eq!(fanout.readers(), MAX_METER_READERS);

        meters.write(0, &[0.7; 64]);
        let over = peak_for(&fanout, &meters, "window-unregistered");
        assert!(
            (over - 0.7).abs() < 1e-6,
            "a window over the bound got no meters at all: {over}"
        );
    }

    #[test]
    fn a_window_that_has_never_asked_is_served_the_drain_it_asked_for() {
        // ⚠ It wants what is happening now, not a history it was not there
        // for — so the first read is the drain, not an empty accumulator.
        let meters = Meters::new(1);
        let fanout = Fanout::new();
        meters.write(0, &[0.6; 64]);
        let first = peak_for(&fanout, &meters, "panel-mixer");
        assert!(
            (first - 0.6).abs() < 1e-6,
            "the first read was empty: {first}"
        );
    }

    #[test]
    fn a_channel_that_appears_later_reaches_a_window_already_registered() {
        // ⚠ The bank grows: a track added mid-session bumps the high-water
        // mark, and a reader registered when there was one channel must widen
        // rather than truncate the snapshot to what it happened to hold.
        let meters = Meters::new(4);
        let fanout = Fanout::new();
        meters.write(0, &[0.5; 64]);
        let _ = peak_for(&fanout, &meters, "panel-mixer");
        let _ = peak_for(&fanout, &meters, "main");

        meters.write(3, &[0.8; 64]);
        let _ = peak_for(&fanout, &meters, "main");

        let mut buffer = vec![0_u8; ROOM];
        let written = fanout
            .snapshot_into(
                &meters,
                "panel-mixer",
                &mut buffer,
                Playhead::default(),
                Signals::default(),
            )
            .expect("the snapshot fits");
        assert_eq!(written, Meters::HEADER_BYTES + 4 * Meters::CHANNEL_BYTES);
        let at = Meters::HEADER_BYTES + 3 * Meters::CHANNEL_BYTES;
        let peak = f32::from_le_bytes([buffer[at], buffer[at + 1], buffer[at + 2], buffer[at + 3]]);
        assert!(
            (peak - 0.8).abs() < 1e-6,
            "the new channel never reached the second window: {peak}"
        );
    }

    #[test]
    fn a_buffer_too_small_is_refused_rather_than_written_past() {
        let meters = Meters::new(2);
        let fanout = Fanout::new();
        meters.write(1, &[0.5; 8]);
        let mut buffer = vec![0_u8; Meters::HEADER_BYTES];
        assert!(fanout
            .snapshot_into(
                &meters,
                "main",
                &mut buffer,
                Playhead::default(),
                Signals::default()
            )
            .is_none());
    }
}
