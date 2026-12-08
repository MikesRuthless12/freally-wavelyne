//! ⛔⛔ **A worker thread asks macOS not to stretch its timers** (the owner, 2026-12-07).
//!
//! ▶ GitHub's macOS runner, run 47930528378: the playback worker's 10 ms tick ran about every
//! 50 ms, its idle sleep let settle passes spill past their window, and Retro Record's worker
//! took over 50 ms to wake on a pedal, while all three held on his PC, on Linux and on Windows.
//! macOS lets a thread's timers fire late, to save power, by as much as the thread's *quality of
//! service* allows, and a thread starts at the default class. Asked whether these clocks should
//! only report on GitHub's Mac, the owner chose *"the real fix and for it to work like it should
//! the first time"* (memory: `macos-clock-tests-real-fix`), and approved this file as a new
//! `unsafe` site the same evening (*"Approve it"*).
//!
//! So each worker that paces the app (the playback worker, the panels' analysis threads, Retro
//! Record's worker) asks, as it adopts its [`crate::pacing::Waker`], for **user-interactive**
//! quality of service: the class macOS gives the work a person is waiting on, whose timers it
//! keeps close to on time. These workers park whenever nothing needs them (*nothing moves while
//! idle*), so the class costs no power while they sleep.
//!
//! ⚠ **Why `unsafe`, and why here.** `pthread_set_qos_class_self_np` is a C function in
//! macOS's `libpthread` (`<pthread/qos.h>`); Rust cannot see across the C ABI, so the call is
//! `unsafe`. It takes two plain values, touches only the calling thread, and returns an error
//! number. ⚠ No safe route: `NSThread`'s `qualityOfService` is read-only once a thread has
//! started (`<Foundation/NSThread.h>`), and a worker sets it from inside itself.
//! Registered in the workspace `Cargo.toml`'s `unsafe_code` list, which
//! `the_unsafe_registry_is_complete` holds to the tree.
//!
//! Windows and Linux: nothing is called; their schedulers already met every clock test.
//!
//! ⚠ The two calls are declared here rather than taken from the `libc` crate: as a direct
//! dependency on macOS it was an unused crate in every one of this crate's test binaries
//! (`unused_crate_dependencies`, GitHub's macOS clippy, 2026-12-07). Both live in
//! `libSystem`, which every macOS program links.
#![allow(unsafe_code)]

/// `<pthread/qos.h>`, as macOS declares it: `qos_class_t` is an `unsigned int`, and a thread is
/// an opaque pointer.
#[cfg(target_os = "macos")]
mod ffi {
    /// `QOS_CLASS_USER_INTERACTIVE` (`<sys/qos.h>`).
    pub const QOS_CLASS_USER_INTERACTIVE: u32 = 0x21;

    extern "C" {
        pub fn pthread_set_qos_class_self_np(qos_class: u32, relative_priority: i32) -> i32;
        pub fn pthread_get_qos_class_np(
            thread: *mut std::ffi::c_void,
            qos_class: *mut u32,
            relative_priority: *mut i32,
        ) -> i32;
        pub fn pthread_self() -> *mut std::ffi::c_void;
    }
}

/// ⛔ **Asks for prompt timers on the calling thread**: macOS's user-interactive quality of
/// service; nothing elsewhere. Answers whether macOS took it (always `true` off macOS).
pub fn ask_for_prompt_timers() -> bool {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: `pthread_set_qos_class_self_np` reads two integers and changes only the
        // calling thread's scheduling class; it dereferences nothing of ours and returns 0 on
        // success or an error number, which is answered.
        let refused =
            unsafe { ffi::pthread_set_qos_class_self_np(ffi::QOS_CLASS_USER_INTERACTIVE, 0) };
        refused == 0
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

/// ⛔ Whether the calling thread runs at macOS's user-interactive quality of service, as macOS
/// reports it (a test reads this to prove a worker asked). `None` off macOS.
#[must_use]
pub fn is_user_interactive() -> Option<bool> {
    #[cfg(target_os = "macos")]
    {
        let mut class = 0_u32;
        let mut relative = 0_i32;
        // SAFETY: `pthread_get_qos_class_np` writes one `qos_class_t` (an `unsigned int`) and
        // one `int` through the two pointers, both to locals that live across the call;
        // `pthread_self()` is the calling thread, alive for the whole call.
        let failed = unsafe {
            ffi::pthread_get_qos_class_np(ffi::pthread_self(), &mut class, &mut relative)
        };
        Some(failed == 0 && class == ffi::QOS_CLASS_USER_INTERACTIVE)
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ A worker that adopts its waker runs at user-interactive quality of service on macOS,
    /// and a thread that has not stays at the default class (so the check reads something).
    #[test]
    fn a_worker_that_adopts_its_waker_asks_for_prompt_timers() {
        let unasked = std::thread::spawn(is_user_interactive)
            .join()
            .expect("the thread");
        let asked = std::thread::spawn(|| {
            let waker = crate::pacing::Waker::new();
            assert!(waker.adopt(), "the first adopter is this thread");
            is_user_interactive()
        })
        .join()
        .expect("the thread");
        if cfg!(target_os = "macos") {
            assert_eq!(
                unasked,
                Some(false),
                "a new thread starts at the default class"
            );
            assert_eq!(asked, Some(true), "⛔ the worker did not get prompt timers");
        } else {
            assert_eq!((unasked, asked), (None, None));
        }
    }
}
