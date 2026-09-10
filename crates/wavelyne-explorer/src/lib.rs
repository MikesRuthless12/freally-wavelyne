//! # `wavelyne-explorer`
//!
//! The File Explorer index, the waveform peak cache and the preview player.
//!
//! ⚠ Two bugs Freally MIDI Master shipped here must not be reproduced: a `.mid`
//! sounding the *previously selected* `.wav`, and every `.wav` playing twice per
//! arrow press. The preview playhead sits over what is actually being heard, all
//! the way to the end — that one was got wrong twice.
//!
//! ⚠ **The index and the preview player are still stubs.** [`peaks`] is the
//! first module with something in it — TASK-047, *clips drawn from their own
//! content* — and it is here rather than in `wavelyne-audio` because it is a
//! **file** concern: it reads somebody else's `.wav` off a disk, which is the
//! one thing the audio thread may never do.

pub mod index;
pub mod midi_preview;
pub mod onsets;
pub mod pack;
pub mod peaks;
pub mod resample;
pub mod smf;
pub mod stream;

/// The crate name, so a workspace-wide test can prove every member is reachable
/// and not merely listed in `Cargo.toml`.
pub const CRATE_NAME: &str = "wavelyne-explorer";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_reachable() {
        assert_eq!(CRATE_NAME, "wavelyne-explorer");
    }
}
