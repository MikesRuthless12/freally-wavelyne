//! ⛔⛔ **SAMPLES OFF THE AUDIO THREAD, FOR THE RADAR.**
//!
//! ▶ **Why this exists at all.** The meters already cross the audio-thread
//! boundary, but a meter carries a *scalar* — a peak and an RMS per slot. § F-16's
//! masking radar needs a **band-energy FFT**, and an FFT needs SAMPLES. There was
//! no path for a block of audio to leave the callback, so this is it.
//!
//! # ⛔ What the audio thread is allowed to do here
//!
//! Exactly one thing: [`Taps::push`], which is a bounds check, an atomic load and
//! a run of relaxed stores into a preallocated ring. ⛔ **No allocation, no lock,
//! no syscall, no `Vec` growth, no branch that can block.** This project has
//! panicked its own audio callback by allocating in it, and
//! `crates/wavelyne-audio/tests/audio_thread.rs` installs a counting allocator that
//! fails the build if this file ever grows one.
//!
//! # ⛔ Why the bank is small
//!
//! [`crate::meter::MAX_METER_CHANNELS`] is 1,024, and a ring per slot at
//! [`RING_SLOTS`] samples would be **a quarter of a gigabyte**, mid and side,
//! allocated eagerly for a session with four tracks in it. ⚠ The meter bank can afford that because a
//! slot is two floats; a tap slot is four thousand. So the tap bank stops at
//! [`MAX_RADAR_CHANNELS`] and a slot past the end is **dropped, and reported as
//! dropped** — never silently ignored, because a track the radar cannot see must
//! read as *unknown* rather than as *clean*.
//!
//! # ⛔ It is off unless somebody is looking
//!
//! § F-16: off by default, because it costs CPU. [`Taps::set_enabled`] is the
//! switch, checked first in `push`, so the cost on the audio thread with the
//! radar closed is one relaxed atomic load per rendered step.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use wavelyne_dsp::ring::SampleRing;

/// ⛔ **How many tracks the radar can watch at once.**
///
/// ⚠ **Thirty-two, and the number is a memory decision rather than a musical
/// one.** [`RING_SLOTS`] × 4 bytes × 32 rings, mid and side, is **8 MiB** for
/// the whole bank since review item 14 sized the ring for 192 kHz. The
/// alternative — one ring per meter slot — is 2,048 rings, or **256 MiB**, on
/// a machine this project has already recorded as too small for two builds at
/// once.
///
/// ⚠ **Both figures were stated at half their real value until `/simplify`
/// measured them.** [[lesson-declared-number-is-not-a-measurement]] applies to a
/// doc comment exactly as it applies to a gate.
///
/// ⚠ A session with more tracks than this still meters and still renders
/// everything; the radar simply does not watch past the thirty-second, and
/// [`Taps::dropped`] says so out loud.
pub const MAX_RADAR_CHANNELS: usize = 32;

/// ⛔ **How many samples each tap keeps.**
///
/// ⚠ **At least twice the analysis window**, so a reader that arrives
/// mid-block still finds a whole window behind it. It bounds how slowly the
/// worker may tick before it starts losing audio: `SampleRing` reports that as
/// `skipped`, and the worker is expected to run far inside it.
///
/// ⛔⛔ **SIZED FOR THE FASTEST RATE THE PRODUCT OPENS, NOT FOR 48 kHz** —
/// review item 14, 2026-09-25. ▶ It was 8 192: ~171 ms at 48 kHz, and the
/// loudness worker drains every 100 ms — so at 88.2 kHz a single tick (8 820
/// samples) was more than the ring held, every drain found audio already
/// overwritten, and the Loudness panel called every figure *incomplete* for the
/// whole session at 88.2, 96, 176.4 and 192 kHz. ⚠ 32 768 is ~171 ms at
/// 192 kHz — the head-room 48 kHz had — and ~680 ms at 48.
///
/// ⚠ **The cost, measured rather than declared**: 32 768 × 4 bytes is 128 KiB a
/// ring, and the bank is [`MAX_RADAR_CHANNELS`] mids plus as many sides — 64
/// rings, **8 MiB**, allocated once at setup in [`Taps::new`] and never on the
/// audio thread (which only stores into it).
pub const RING_SLOTS: usize = 32_768;

/// ⛔ **The tap bank — one ring per watched track.**
///
/// ⛔⛔ **MID AND SIDE, since IPA3.** ▶ The graph tapped lane 0 alone, so the
/// radar never heard the right side of anything and the loudness meter fed the
/// LEFT channel into both of BS.1770's. Now `rings` carries the MID,
/// `(L + R) / 2` — what [`Self::read`], [`Self::read_since`] and
/// [`Self::written`] have always answered, "the track, as one signal", so the
/// radar reads both sides with no change of its own — and `sides` carries
/// `(L − R) / 2`, from which a stereo reader rebuilds `L = M + S` and
/// `R = M − S` exactly. See [`Self::read_side_since`].
///
/// ⚠ The side bank is written BEFORE the mid for every block, so a reader that
/// can see a mid sample can always see the side sample that goes with it.
pub struct Taps {
    rings: Vec<SampleRing>,
    /// ⛔ `(L − R) / 2`, slot for slot with `rings`. See the type's note.
    sides: Vec<SampleRing>,
    on: AtomicBool,
    /// ⛔ How many pushes were refused because their slot was past the bank.
    dropped: AtomicUsize,
    /// ⛔⛔ **The live device faces' bank** — TASK-414, [`crate::faces`].
    /// Carried here because the live stream's taps are the one thing every
    /// render path already has to name: the live stream builds its taps
    /// [`Self::with_faces`]; every bounce, freeze, export and test passes
    /// [`Self::none`] (or a bank of its own), so no render but the one a
    /// producer hears can draw into a card on screen.
    faces: Option<&'static crate::faces::FaceBank>,
}

impl Default for Taps {
    fn default() -> Self {
        Self::new()
    }
}

impl Taps {
    /// Builds the bank. ⛔ **Allocates — call once, from the setup path, never
    /// from the audio thread.**
    #[must_use]
    pub fn new() -> Self {
        let mut rings = Vec::with_capacity(MAX_RADAR_CHANNELS);
        let mut sides = Vec::with_capacity(MAX_RADAR_CHANNELS);
        for _ in 0..MAX_RADAR_CHANNELS {
            rings.push(SampleRing::new(RING_SLOTS));
            // ⚠ The other half of the bank: the price of a loudness meter that measures
            // both channels. Still one per watched track, never per meter slot.
            sides.push(SampleRing::new(RING_SLOTS));
        }
        Self {
            rings,
            sides,
            on: AtomicBool::new(false),
            dropped: AtomicUsize::new(0),
            faces: None,
        }
    }

    /// ⛔⛔ **These taps also copy every SHOWN device face** — TASK-414. For
    /// the live stream alone; see the field's note.
    #[must_use]
    pub fn with_faces(mut self, bank: &'static crate::faces::FaceBank) -> Self {
        self.faces = Some(bank);
        self
    }

    /// The face bank these taps carry, if any. ⚠ Read once a block by the
    /// render plan, and copied (a reference) to every lane.
    #[must_use]
    pub fn faces(&self) -> Option<&'static crate::faces::FaceBank> {
        self.faces
    }

    /// ⛔ **A bank that captures nothing, and allocates nothing to do it.**
    ///
    /// ▶ For the render paths where there is genuinely no radar to feed — an
    /// offline freeze, a bounce, a test. ⚠ `Vec::new()` does not touch the heap,
    /// and [`Self::push`] returns on the disabled check before it ever looks at
    /// the rings, so this costs exactly one relaxed atomic load per block and
    /// **cannot** inflate [`Self::dropped`].
    ///
    /// ⛔ It exists so that `process` can take `taps` as a REQUIRED parameter.
    /// An `Option<&Taps>` would have made forgetting the tap free, and a render
    /// path that silently stopped feeding the radar is exactly the defect the
    /// required parameter is there to prevent.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            rings: Vec::new(),
            sides: Vec::new(),
            on: AtomicBool::new(false),
            dropped: AtomicUsize::new(0),
            faces: None,
        }
    }

    /// ⛔ **The switch.** § F-16 says off by default because it costs CPU.
    pub fn set_enabled(&self, on: bool) {
        self.on.store(on, Ordering::Release);
    }

    /// Whether anything is being captured.
    #[must_use]
    pub fn enabled(&self) -> bool {
        self.on.load(Ordering::Acquire)
    }

    /// ⛔ **How many blocks were refused for want of a slot.** Non-zero means the
    /// session has more tracks than [`MAX_RADAR_CHANNELS`], and the panel is
    /// entitled to say so rather than draw those tracks as clean.
    #[must_use]
    pub fn dropped(&self) -> usize {
        self.dropped.load(Ordering::Relaxed)
    }

    /// How many slots the bank holds.
    #[must_use]
    pub fn slots(&self) -> usize {
        self.rings.len()
    }

    /// ⛔⛔ **CALLED ON THE AUDIO THREAD. Allocates nothing, locks nothing.**
    ///
    /// ⚠ Returns without touching the ring when the radar is off, which is the
    /// common case and must stay the cheap one.
    ///
    /// ⚠ A MONO block: it is the mid, and the side is silence — a centred
    /// signal, `L = R`. The graph calls [`Self::push_stereo`].
    pub fn push(&self, slot: usize, block: &[f32]) {
        if !self.on.load(Ordering::Acquire) {
            return;
        }
        match (self.rings.get(slot), self.sides.get(slot)) {
            (Some(ring), Some(side)) => {
                // ⚠ Side first — see the type's note.
                for _ in 0..block.len() {
                    side.push_one(0.0);
                }
                ring.push(block);
            }
            // ⛔ Counted, not ignored. See the module header.
            _ => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// ⛔⛔ **CALLED ON THE AUDIO THREAD with a strip's two lanes** — IPA3.
    /// Allocates nothing, locks nothing: one relaxed load while the radar is
    /// off, and a store per sample into a preallocated ring while it is on.
    ///
    /// ⚠ The two lanes become mid and side — see the type's note — sample by
    /// sample into the rings themselves, so no temporary block is needed.
    pub fn push_stereo(&self, slot: usize, left: &[f32], right: &[f32]) {
        if !self.on.load(Ordering::Acquire) {
            return;
        }
        match (self.rings.get(slot), self.sides.get(slot)) {
            (Some(ring), Some(side)) => {
                let frames = left.len().min(right.len());
                // ⚠ Side first — see the type's note.
                for (l, r) in left[..frames].iter().zip(&right[..frames]) {
                    side.push_one((l - r) * 0.5);
                }
                for (l, r) in left[..frames].iter().zip(&right[..frames]) {
                    ring.push_one((l + r) * 0.5);
                }
            }
            // ⛔ Counted, not ignored. See the module header.
            _ => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// ⛔ **The SIDE of one slot, drained losslessly** — the stereo half of
    /// [`Self::read_since`], for the loudness meter. `L = mid + side`,
    /// `R = mid − side`, sample for sample at the same cursor.
    ///
    /// Returns `None` for a slot past the end of the bank.
    pub fn read_side_since(
        &self,
        slot: usize,
        out: &mut [f32],
        since: u64,
    ) -> Option<wavelyne_dsp::ring::ReadResult> {
        self.sides.get(slot).map(|ring| ring.read_since(out, since))
    }

    /// ⛔⛔ **Drains one slot losslessly** — the loudness meter's door.
    ///
    /// ▶ [`Self::read`] hands back the newest window whatever `since` was, which
    /// is right for a spectrum and **wrong for a measurement**. Call this in a
    /// loop until `filled` is zero to consume everything the audio thread wrote,
    /// in order, once each. See [`wavelyne_dsp::ring::SampleRing::read_since`] for
    /// what the shipped meter lost without it.
    ///
    /// Returns `None` for a slot past the end of the bank.
    pub fn read_since(
        &self,
        slot: usize,
        out: &mut [f32],
        since: u64,
    ) -> Option<wavelyne_dsp::ring::ReadResult> {
        self.rings.get(slot).map(|ring| ring.read_since(out, since))
    }

    /// ⛔ **How many samples a slot has ever taken** — one atomic load, no copy.
    ///
    /// ⚠ For the reader that wants to know whether there is anything new
    /// *before* paying for a window. The masking worker copied 4,096 samples per
    /// slot per tick and then discarded them when the cursor had not moved,
    /// which at thirty-two slots and ten ticks a second is megabytes a second
    /// memcpy'd to answer a question one `u64` answers.
    ///
    /// Returns `None` for a slot past the end of the bank.
    #[must_use]
    pub fn written(&self, slot: usize) -> Option<u64> {
        self.rings
            .get(slot)
            .map(wavelyne_dsp::ring::SampleRing::written)
    }

    /// ⛔ **Reads the most recent window for one slot** — the worker's door.
    ///
    /// Returns `None` for a slot past the end of the bank. The
    /// [`wavelyne_dsp::ring::ReadResult`] carries the cursor to pass back next time
    /// and the count of samples that were never seen.
    pub fn read(
        &self,
        slot: usize,
        out: &mut [f32],
        since: u64,
    ) -> Option<wavelyne_dsp::ring::ReadResult> {
        self.rings
            .get(slot)
            .map(|ring| ring.read_latest(out, since))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_captured_while_it_is_off() {
        // ⛔ The default state, and the one that must cost nothing.
        let taps = Taps::new();
        assert!(!taps.enabled());
        taps.push(0, &[0.5; 128]);
        let mut out = [0.0_f32; 128];
        let read = taps.read(0, &mut out, 0).expect("slot 0 is in the bank");
        assert_eq!(read.cursor, 0, "a push while off reached the ring");
    }

    #[test]
    fn a_block_crosses_once_it_is_on() {
        let taps = Taps::new();
        taps.set_enabled(true);
        taps.push(0, &[0.25; 128]);
        let mut out = [0.0_f32; 128];
        let read = taps.read(0, &mut out, 0).expect("slot 0 is in the bank");
        assert_eq!(read.cursor, 128);
        assert!(
            out.iter().all(|&s| (s - 0.25).abs() < 1e-6),
            "the samples did not arrive"
        );
    }

    #[test]
    fn a_slot_past_the_bank_is_counted_rather_than_ignored() {
        // ⛔⛔ A track the radar cannot see must be reported, not drawn as clean.
        let taps = Taps::new();
        taps.set_enabled(true);
        assert_eq!(taps.dropped(), 0);
        taps.push(MAX_RADAR_CHANNELS, &[0.5; 128]);
        taps.push(MAX_RADAR_CHANNELS + 7, &[0.5; 128]);
        assert_eq!(taps.dropped(), 2);
        assert!(taps.read(MAX_RADAR_CHANNELS, &mut [0.0; 8], 0).is_none());
    }

    #[test]
    fn a_ring_that_was_never_written_reports_a_zero_cursor() {
        // ⛔⛔ THE HONEST-SIGNAL GATE. `ReadResult::filled` is always `wanted`,
        // zeros included, so it CANNOT tell a fresh ring from a written one — a
        // reader that trusted it would treat silence-by-default as heard audio
        // and the matrix would call an unheard track clean. `cursor == 0` is the
        // signal, and this pins it.
        let taps = Taps::new();
        taps.set_enabled(true);
        let mut out = [0.0_f32; 64];
        let read = taps.read(3, &mut out, 0).expect("slot 3 is in the bank");
        assert_eq!(read.cursor, 0);
        assert_eq!(
            read.filled, 64,
            "filled is the buffer length, not the data length"
        );
    }
}
