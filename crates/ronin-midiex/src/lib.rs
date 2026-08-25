//! # `ronin-midiex`
//!
//! Audio → MIDI → role split. The engine behind Stem-to-Generators.
//!
//! ⛔ No model, no inference, no training. This is signal processing — onset
//! detection, pitch tracking and band-limited role assignment — and
//! `scripts/check-denylist.mjs` fails the build if an ML runtime ever appears in
//! the graph beneath it.
//!
//! ⚠ **Phase 0 stub.** This crate is a member of the workspace from the first
//! commit so the module boundaries are decided rather than discovered. It is
//! filled in at the phase named in `docs/product-roadmap.md`.

/// The crate name, so a workspace-wide test can prove every member is reachable
/// and not merely listed in `Cargo.toml`.
pub const CRATE_NAME: &str = "ronin-midiex";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_reachable() {
        assert_eq!(CRATE_NAME, "ronin-midiex");
    }
}
