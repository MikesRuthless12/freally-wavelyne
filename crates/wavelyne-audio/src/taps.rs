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
//! [`RING_SLOTS`] samples would be **sixteen megabytes** allocated eagerly for a
//! session with four tracks in it. ⚠ The meter bank can afford that because a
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
/// one.** 8,192 slots × 4 bytes × 32 rings is **1 MiB** for the whole bank. The
/// alternative — one ring per meter slot — is 1,024 rings, or **32 MiB**, on a
/// machine this project has already recorded as too small for two builds at once.
///
/// ⚠ **Both figures were stated at half their real value until `/simplify`
/// measured them.** [[ronin-declared-number-is-not-a-measurement]] applies to a
/// doc comment exactly as it applies to a gate.
///
/// ⚠ A session with more tracks than this still meters and still renders
/// everything; the radar simply does not watch past the thirty-second, and
/// [`Taps::dropped`] says so out loud.
pub const MAX_RADAR_CHANNELS: usize = 32;

/// ⛔ **How many samples each tap keeps.**
///
/// ⚠ **Twice the analysis window**, so a reader that arrives mid-block still
/// finds a whole window behind it. At 48 kHz this is ~171 ms of history, which
/// bounds how slowly the worker may tick before it starts losing audio:
/// `SampleRing` reports that as `skipped`, and the worker is expected to run far
/// inside it.
pub const RING_SLOTS: usize = 8_192;

/// ⛔ **The tap bank — one ring per watched track.**
pub struct Taps {
    rings: Vec<SampleRing>,
    on: AtomicBool,
    /// ⛔ How many pushes were refused because their slot was past the bank.
    dropped: AtomicUsize,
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
        for _ in 0..MAX_RADAR_CHANNELS {
            rings.push(SampleRing::new(RING_SLOTS));
        }
        Self {
            rings,
            on: AtomicBool::new(false),
            dropped: AtomicUsize::new(0),
        }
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
            on: AtomicBool::new(false),
            dropped: AtomicUsize::new(0),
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
    pub fn push(&self, slot: usize, block: &[f32]) {
        if !self.on.load(Ordering::Acquire) {
            return;
        }
        match self.rings.get(slot) {
            Some(ring) => ring.push(block),
            // ⛔ Counted, not ignored. See the module header.
            None => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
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
