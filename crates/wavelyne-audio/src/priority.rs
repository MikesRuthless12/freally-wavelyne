//! ⛔⛔ **THE RENDER THREADS' SCHEDULING CLASS** — TASK-679D (the owner,
//! 2026-11-16, asked with the release build's first baseline in hand: *"Yes,
//! Pro Audio class"*).
//!
//! ▶ **A thread that renders audio and is scheduled like a text editor is
//! late.** The stream's own render thread has been in Windows' *Pro Audio*
//! class since the low-latency backend (`crate::wasapi`); the pool's workers
//! (`crate::pool`) were not, and paid for it twice: a woken worker waited its
//! turn behind whatever held a core (740 to 1,500 µs, measured 2026-10-31), so
//! each one spun for the next block instead of sleeping — which the baseline of
//! 2026-11-16 measured at 246 % of a core with the transport stopped. The spin
//! is gone where it cannot reach (`pool.rs`); this is the other half: a worker
//! in the class is woken on time.
//!
//! # ⛔ Why this file holds `unsafe`, and exactly what it is
//!
//! **Two calls into the operating system and nothing else**, both from
//! `avrt.dll` through the `windows` crate:
//!
//! - `AvSetMmThreadCharacteristicsW("Pro Audio", &mut task)` puts the CALLING
//!   thread in the Multimedia Class Scheduler Service's *Pro Audio* task and
//!   answers a handle;
//! - `AvRevertMmThreadCharacteristics(handle)` takes it out again.
//!
//! Neither touches memory this crate owns beyond one local `u32` the first
//! writes its task index to. Rust's standard library has no way to change a
//! thread's scheduling class, so every way there is crosses this C ABI.
//! Approved as a new site of the workspace `unsafe` registry by the owner,
//! 2026-11-16. ⚠ `wasapi.rs` made the same two calls inline; it holds this
//! guard now, so there is one copy.
//!
//! ⚠ **Per thread, and handed back.** The registration belongs to the thread
//! that made it, so [`ProAudio`] is `!Send` and reverts when it is dropped —
//! the documented order, though the system reclaims it at thread exit anyway.
//!
//! ⚠ **Failure is survivable and never fatal.** With the service unavailable
//! the thread runs at its normal priority: late under load rather than silent,
//! exactly as before. [`ProAudio::joined`] says which, for a gate.
//!
//! ⚠ **Windows only, for now.** macOS (a time-constraint policy) and Linux
//! (rtkit) have their own doors; each is its own site and waits for that
//! platform's build to be tested. There this is a no-op that says so.

#![allow(unsafe_code)]

use std::marker::PhantomData;

/// ⛔ **This thread, in the *Pro Audio* class for as long as this lives.**
///
/// ⚠ `!Send`: the class belongs to the thread that joined it.
#[derive(Debug)]
pub struct ProAudio {
    #[cfg(windows)]
    task: Option<windows::Win32::Foundation::HANDLE>,
    /// ⚠ A raw pointer is neither `Send` nor `Sync`.
    stays: PhantomData<*const ()>,
}

impl ProAudio {
    /// ⛔ Puts the calling thread in the class. Never fails: a system that
    /// refuses leaves the thread as it was, and [`Self::joined`] says so.
    #[must_use]
    pub fn join() -> Self {
        #[cfg(windows)]
        {
            use windows::core::w;
            use windows::Win32::System::Threading::AvSetMmThreadCharacteristicsW;

            let mut index = 0_u32;
            // SAFETY: a literal, NUL-terminated wide string and a local `u32`
            // the call writes its task index to; it changes the calling
            // thread's scheduling class and touches nothing else.
            let task = unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut index) }.ok();
            Self {
                task,
                stays: PhantomData,
            }
        }
        #[cfg(not(windows))]
        {
            Self { stays: PhantomData }
        }
    }

    /// ⚠ Whether the system took the thread into the class.
    #[must_use]
    pub const fn joined(&self) -> bool {
        #[cfg(windows)]
        {
            self.task.is_some()
        }
        #[cfg(not(windows))]
        {
            false
        }
    }
}

impl Drop for ProAudio {
    fn drop(&mut self) {
        #[cfg(windows)]
        if let Some(task) = self.task.take() {
            // SAFETY: the handle `AvSetMmThreadCharacteristicsW` answered on
            // this same thread (`!Send`), reverted once.
            let _ =
                unsafe { windows::Win32::System::Threading::AvRevertMmThreadCharacteristics(task) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ **A thread joins the class and leaves it**, and a thread beside it is
    /// its own. ⚠ On Windows the system must take it: a guard that only ever
    /// answered "not joined" would pass every other test green.
    #[test]
    fn a_thread_joins_the_class_and_leaves_it() {
        let joined = std::thread::spawn(|| {
            let class = ProAudio::join();
            let first = class.joined();
            drop(class);
            // ⚠ Left, it can be joined again.
            (first, ProAudio::join().joined())
        })
        .join()
        .expect("the thread ended cleanly");
        if cfg!(windows) {
            assert_eq!(
                joined,
                (true, true),
                "Windows did not take the thread into Pro Audio"
            );
        } else {
            assert_eq!(joined, (false, false), "no door on this platform yet");
        }
    }
}
