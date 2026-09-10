//! # `wavelyne-midiex`
//!
//! Audio → MIDI → role split. The engine behind Stem-to-Generators.
//!
//! ⛔ No model, no inference, no training. This is signal processing — onset
//! detection, pitch tracking and band-limited role assignment — and
//! `scripts/check-denylist.mjs` fails the build if an ML runtime ever appears in
//! the graph beneath it.
//!
//! ⚠ **No longer a stub.** [`onset`] and [`pitch`] are TASK-099A: what a
//! producer gets when they right-click an audio clip and ask for MIDI. ⛔ The
//! *role split* the description names died with the generators (owner,
//! 2026-09-03); what survived is the DSP, pointed at one clip instead of a stem.

/// ⛔ Where a note starts — TASK-099A.
pub mod onset;
/// ⛔ What pitch it is — TASK-099A.
pub mod pitch;
/// ⛔ The two joined into notes — TASK-099A.
pub mod transcribe;

/// The crate name, so a workspace-wide test can prove every member is reachable
/// and not merely listed in `Cargo.toml`.
pub const CRATE_NAME: &str = "wavelyne-midiex";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_reachable() {
        assert_eq!(CRATE_NAME, "wavelyne-midiex");
    }
}
