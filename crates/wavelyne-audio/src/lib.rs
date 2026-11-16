//! # `wavelyne-audio`
//!
//! The audio graph, the transport, the mixer, recording and comping.
//!
//! ⛔ Build Philosophy §3: the audio thread allocates nothing, locks nothing and
//! blocks nothing. No `Vec::push`, no `Box`, no `Mutex`, no channel that can
//! block, no `println!`, no file I/O, no `String`. The gate is
//! `tests/audio_thread.rs` — a counting global allocator armed only while
//! `process` runs — and it is written in Phase 2, before the graph gets
//! complicated enough to make retrofitting it an audit of twelve phases.
//!
//! ⚠ **Phase 2 is filling this in**, module by module, in roadmap order.

pub mod arrangement;
pub mod automation;
/// ⛔ The Audio ↔ MIDI balance, heard live and never exported — TASK-393B.
pub mod balance;
pub mod capture;
pub mod click;
pub mod correction;
/// ⛔ Flush-to-zero on the threads that render — CRD20.
pub mod denormal;
pub mod device;
pub mod engine;
pub mod engineperiod;
pub mod export;
/// ⛔ A shown device face's sound, copied off the audio thread — TASK-414.
pub mod faces;
/// ⛔ What a window draws its live faces from — TASK-414.
pub mod faceview;
pub mod freeze;
pub mod graph;
pub mod latency;
/// ⛔ The input live listening hears, tapped on the audio thread — TASK-405.
pub mod listentap;
pub mod live;
pub mod meter;
pub mod midi;
pub mod mixer;
pub mod notes;
pub mod pdc;
pub mod player;
/// ⛔ The threads a block's lanes render on — TASK-384A.
pub mod pool;
pub mod preview;
/// ⛔ TASK-679D: the render threads' scheduling class — Windows' *Pro Audio*.
pub mod priority;
/// ⛔ Where the audio thread's time goes, track by track, while the detail is
/// open — TASK-638.
pub mod profile;
pub mod rack;
pub mod record;
/// ⛔ Wavelyne Retro Record: the last minutes of the input, kept in memory —
/// TASK-481.
pub mod retro;
pub mod schedule;
/// ⛔ Samples off the audio thread, for the masking radar — TASK-123.
pub mod taps;
pub mod transport;
/// ⛔ The interface sounds — a dialog, a panel, a pop-out — mixed into the live
/// output only, never a render or a take.
pub mod uisfx;
pub mod wasapi;
pub mod wav;

/// The crate name, so a workspace-wide test can prove every member is reachable
/// and not merely listed in `Cargo.toml`.
pub const CRATE_NAME: &str = "wavelyne-audio";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_reachable() {
        assert_eq!(CRATE_NAME, "wavelyne-audio");
    }
}
