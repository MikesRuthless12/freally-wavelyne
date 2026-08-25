//! # `ronin-explorer`
//!
//! The File Explorer index, the waveform peak cache and the preview player.
//!
//! ⚠ Two bugs Freally MIDI Master shipped here must not be reproduced: a `.mid`
//! sounding the *previously selected* `.wav`, and every `.wav` playing twice per
//! arrow press. The preview playhead sits over what is actually being heard, all
//! the way to the end — that one was got wrong twice.
//!
//! ⚠ **Phase 0 stub.** This crate is a member of the workspace from the first
//! commit so the module boundaries are decided rather than discovered. It is
//! filled in at the phase named in `docs/product-roadmap.md`.

/// The crate name, so a workspace-wide test can prove every member is reachable
/// and not merely listed in `Cargo.toml`.
pub const CRATE_NAME: &str = "ronin-explorer";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_reachable() {
        assert_eq!(CRATE_NAME, "ronin-explorer");
    }
}
