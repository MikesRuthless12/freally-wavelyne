//! # `ronin-synth`
//!
//! The Freally Secretarium DSP core.
//!
//! Shared with the standalone Freally Secretarium plugin. Kept as its own crate
//! so the synth can be built and tested without a DAW around it.
//!
//! ⚠ **Phase 0 stub.** This crate is a member of the workspace from the first
//! commit so the module boundaries are decided rather than discovered. It is
//! filled in at the phase named in `docs/product-roadmap.md`.

/// The crate name, so a workspace-wide test can prove every member is reachable
/// and not merely listed in `Cargo.toml`.
pub const CRATE_NAME: &str = "ronin-synth";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_reachable() {
        assert_eq!(CRATE_NAME, "ronin-synth");
    }
}
