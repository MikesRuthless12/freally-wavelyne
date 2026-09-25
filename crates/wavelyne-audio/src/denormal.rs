//! ⛔⛔ **FLUSH-TO-ZERO AND DENORMALS-ARE-ZERO** — CRD20, on the threads that
//! render audio.
//!
//! ▶ **Nothing set either, so a filter that went quiet went SLOW.** A feedback
//! path decaying towards silence passes through the subnormal floats —
//! numbers below `f32::MIN_POSITIVE` that the hardware handles in microcode at
//! up to a hundred times the cost of an ordinary multiply. A track that stops,
//! a reverb tail that dies, a filter left running on silence: each can spend
//! seconds in that range, and on the audio thread that is a dropout that only
//! happens *after* the music stops, which nobody thinks to look for. ⚠ Some
//! recursions never leave it at all: `y = 0.9 · y` on the smallest subnormal
//! rounds back to the same subnormal for ever.
//!
//! ⚠ `wavelyne_dsp::filter::flush_denormal` flushes by hand where the stock
//! filters feed back, and that stays — it is what keeps a render identical on a
//! thread nobody guarded. This is the floor under everything else: every graph
//! node, every gain ramp, every device that does its own arithmetic.
//!
//! # ⛔ Why this file holds `unsafe`, and exactly what it is
//!
//! **Two register accesses and nothing else.** The mode lives in a CPU control
//! register — MXCSR on x86/x86_64 (bit 15 flush-to-zero, bit 6
//! denormals-are-zero), FPCR on aarch64 (bit 24, `FZ`, which flushes both
//! inputs and results). Rust exposes no safe way to read or write either:
//! `_mm_getcsr`/`_mm_setcsr` are `unsafe` and deprecated in favour of inline
//! assembly, and `asm!` is `unsafe` by definition. Each block below is one
//! instruction that reads or writes that one register and touches no memory
//! but a local `u32`/`u64`. Approved as a new site of the workspace `unsafe`
//! registry by the owner, 2026-09-24.
//!
//! ⚠ **The mode is per THREAD** — each core's register belongs to whatever
//! thread is scheduled on it, saved and restored by the operating system. So
//! [`Guard`] is set on the thread that renders and is `!Send`: it cannot be
//! handed to another thread whose register it did not change.
//!
//! ⚠ **Restored on drop, not left behind.** The callback runs on a thread the
//! audio API owns and the offline renderers run on the caller's; changing either
//! for good would change the arithmetic of whatever runs there next.

#![allow(unsafe_code)]

use std::marker::PhantomData;

/// ⛔ **Whether this build can set the mode at all.** `false` on an
/// architecture with no register here; [`Guard`] is then a harmless no-op.
pub const SUPPORTED: bool = cfg!(any(
    target_arch = "x86",
    target_arch = "x86_64",
    target_arch = "aarch64"
));

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
mod register {
    /// MXCSR bit 15 (flush-to-zero) and bit 6 (denormals-are-zero).
    pub const FLUSH: u64 = (1 << 15) | (1 << 6);

    pub fn read() -> u64 {
        let mut csr: u32 = 0;
        // SAFETY: `stmxcsr` stores the 32-bit MXCSR into the local `csr`, the
        // only memory it touches. SSE is part of every x86_64 target and of
        // every x86 target Wavelyne builds for.
        unsafe {
            core::arch::asm!(
                "stmxcsr [{}]",
                in(reg) &mut csr,
                options(nostack, preserves_flags)
            );
        }
        u64::from(csr)
    }

    pub fn write(value: u64) {
        // ⚠ MXCSR is 32 bits wide; the high half of `value` is always zero
        // because it only ever comes from `read` with bits 15 and 6 added.
        #[allow(clippy::cast_possible_truncation)]
        let csr = value as u32;
        // SAFETY: `ldmxcsr` loads the 32-bit MXCSR from the local `csr`, the
        // only memory it reads. Every value written is one `read` returned
        // with only the FTZ and DAZ bits set — no reserved bit is ever set,
        // which is the one way `ldmxcsr` can fault.
        unsafe {
            core::arch::asm!(
                "ldmxcsr [{}]",
                in(reg) &csr,
                options(nostack, readonly, preserves_flags)
            );
        }
    }
}

#[cfg(target_arch = "aarch64")]
mod register {
    /// FPCR bit 24, `FZ`: flush subnormal inputs and results to zero.
    pub const FLUSH: u64 = 1 << 24;

    pub fn read() -> u64 {
        let value: u64;
        // SAFETY: `mrs` copies FPCR into a general register. No memory is
        // touched.
        unsafe {
            core::arch::asm!(
                "mrs {}, fpcr",
                out(reg) value,
                options(nomem, nostack, preserves_flags)
            );
        }
        value
    }

    pub fn write(value: u64) {
        // SAFETY: `msr` copies a general register into FPCR. Every value
        // written is one `read` returned with only `FZ` added. No memory is
        // touched.
        unsafe {
            core::arch::asm!(
                "msr fpcr, {}",
                in(reg) value,
                options(nomem, nostack, preserves_flags)
            );
        }
    }
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64", target_arch = "aarch64")))]
mod register {
    /// ⚠ No register on this architecture: nothing is set and nothing reads as
    /// set.
    pub const FLUSH: u64 = 0;

    pub const fn read() -> u64 {
        0
    }

    pub const fn write(_value: u64) {}
}

/// ⛔⛔ **FLUSH-TO-ZERO AND DENORMALS-ARE-ZERO, FOR AS LONG AS THIS LIVES.**
///
/// Made at the top of a render — the audio callback, an offline freeze, a
/// bounce — and dropped at its end, which puts the thread's previous mode back.
///
/// ⚠ **Allocates nothing and cannot fail**: one register read and one write
/// each way. Safe on the audio thread.
#[derive(Debug)]
#[must_use = "the mode is restored when the guard drops — bind it for the whole render"]
pub struct Guard {
    /// What the register held before.
    previous: u64,
    /// ⛔ `!Send` and `!Sync`: the mode belongs to the thread that set it.
    _thread: PhantomData<*const ()>,
}

impl Guard {
    /// Sets both modes on this thread, remembering what was there.
    pub fn new() -> Self {
        let previous = register::read();
        if previous & register::FLUSH != register::FLUSH {
            register::write(previous | register::FLUSH);
        }
        Self {
            previous,
            _thread: PhantomData,
        }
    }
}

impl Default for Guard {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        if register::read() != self.previous {
            register::write(self.previous);
        }
    }
}

/// ⛔ **Whether this thread is flushing right now** — both modes, where the
/// architecture has two.
#[must_use]
pub fn flushing() -> bool {
    SUPPORTED && register::read() & register::FLUSH == register::FLUSH
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hint::black_box;

    /// A one-pole decay with no flush of its own — the shape of any feedback
    /// path in a device that does its own arithmetic — run until it reaches
    /// exactly zero or `limit` samples pass. Answers `(samples to zero, whether
    /// it ever held a subnormal)`.
    fn decay(limit: usize) -> (Option<usize>, bool) {
        let pole = black_box(0.9_f32);
        let mut state = black_box(1.0_f32);
        let mut subnormal = false;
        for n in 0..limit {
            // Silence in, the tail out.
            state = pole * state + (1.0 - pole) * black_box(0.0);
            subnormal |= state.is_subnormal();
            if state == 0.0 {
                return (Some(n), subnormal);
            }
        }
        (None, subnormal)
    }

    /// ⛔⛔ **THE DEFECT: WITHOUT THE MODE, A TAIL NEVER REACHES ZERO.** It
    /// sinks into the subnormals and sticks at the smallest one — `0.9 × 2⁻¹⁴⁹`
    /// rounds back to `2⁻¹⁴⁹` — so the slow path runs for as long as the
    /// filter does.
    #[test]
    fn an_unguarded_tail_sticks_in_the_subnormals() {
        if !SUPPORTED {
            return;
        }
        assert!(!flushing(), "the test thread started out flushing");
        let (zero, subnormal) = decay(10_000);
        assert!(subnormal, "the fixture never reached the subnormals");
        assert_eq!(zero, None, "the fixture reached zero on its own");
    }

    /// ⛔⛔ **CRD20: UNDER THE GUARD THE SAME TAIL IS EXACTLY ZERO, AND NEVER
    /// SUBNORMAL ON THE WAY.**
    #[test]
    fn a_guarded_tail_decays_to_exactly_zero_without_touching_a_subnormal() {
        if !SUPPORTED {
            return;
        }
        let guard = Guard::new();
        assert!(flushing(), "the guard did not set the mode");
        let (zero, subnormal) = decay(10_000);
        drop(guard);
        assert!(!subnormal, "a subnormal was produced under the guard");
        assert!(zero.is_some(), "the tail never reached zero");
    }

    /// ⛔ **A subnormal INPUT is read as zero** — DAZ on x86, `FZ` on aarch64.
    /// Without it `2⁻¹⁴⁹ · 2¹⁰⁰` is an ordinary `2⁻⁴⁹`.
    #[test]
    fn a_subnormal_input_is_read_as_zero() {
        if !SUPPORTED {
            return;
        }
        let tiny = black_box(f32::from_bits(1));
        let big = black_box(2.0_f32.powi(100));
        assert!(tiny * big > 0.0, "the fixture is not a subnormal input");
        let _guard = Guard::new();
        assert_eq!(black_box(tiny) * big, 0.0);
    }

    /// ⛔ **The thread gets its mode back.** The callback runs on the audio
    /// API's thread and the offline renders on the caller's; leaving either
    /// changed would change whatever runs there next.
    #[test]
    fn dropping_the_guard_restores_the_threads_mode() {
        if !SUPPORTED {
            return;
        }
        let before = register::read();
        {
            let _guard = Guard::new();
            assert!(flushing());
            // ⚠ Nested, as an offline render inside a guarded callback would be.
            {
                let _inner = Guard::new();
                assert!(flushing());
            }
            assert!(flushing(), "the inner guard cleared the outer one's mode");
        }
        assert_eq!(register::read(), before, "the mode was left behind");
        assert!(!flushing());
    }
}
