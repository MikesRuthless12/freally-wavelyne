//! Timed where a DAW runs the audio thread — what the CPU benches share
//! (`benches/tune.rs`, and the cards' tap in Takelight's own chain, not brought across,
//! which includes this file): a host's audio thread runs at the system's
//! highest quality of service, which keeps it on a hybrid CPU's performance
//! cores, while a bench started from a background shell is throttled onto its
//! efficiency cores (Windows 11's EcoQoS) and reads about twice as slow.

/// Ask not to be throttled, as a host's audio thread is not: Windows' power
/// throttling (EcoQoS) off for this process, so the scheduler keeps it on a
/// performance core. Elsewhere, nothing to ask.
#[cfg(windows)]
#[allow(unsafe_code)] // One kernel32 call; see the SAFETY note below.
pub fn as_the_audio_thread_runs() {
    use std::ffi::c_void;

    #[repr(C)]
    struct PowerThrottlingState {
        version: u32,
        control_mask: u32,
        state_mask: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn SetProcessInformation(
            process: *mut c_void,
            class: i32,
            information: *const c_void,
            size: u32,
        ) -> i32;
    }
    /// `PROCESS_INFORMATION_CLASS::ProcessPowerThrottling`.
    const PROCESS_POWER_THROTTLING: i32 = 4;
    /// `PROCESS_POWER_THROTTLING_EXECUTION_SPEED`: controlled here, and off.
    const EXECUTION_SPEED: u32 = 0x1;

    let state = PowerThrottlingState {
        version: 1,
        control_mask: EXECUTION_SPEED,
        state_mask: 0,
    };
    // SAFETY: `GetCurrentProcess` returns a pseudo-handle that needs no
    // closing; `state` is a `PROCESS_POWER_THROTTLING_STATE` laid out as C
    // lays it out, alive across the call, which only reads its `size` bytes.
    // A refusal (an older Windows) leaves the process as it was.
    let _ = unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            PROCESS_POWER_THROTTLING,
            std::ptr::from_ref(&state).cast(),
            std::mem::size_of::<PowerThrottlingState>() as u32,
        )
    };
}

#[cfg(not(windows))]
pub fn as_the_audio_thread_runs() {}
