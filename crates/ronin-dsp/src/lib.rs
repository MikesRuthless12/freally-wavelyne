//! # `ronin-dsp`
//!
//! Ronin's own instruments and effects — the stock device rack.
//!
//! Written against the same device interface hosted plugins use, which is why
//! Phase 6 (plugin hosting) comes before Phase 7: the interface has to be
//! proven against somebody else's code before ours is written to it.
//!
//! ⚠ **Phase 0 stub.** This crate is a member of the workspace from the first
//! commit so the module boundaries are decided rather than discovered. It is
//! filled in at the phase named in `docs/product-roadmap.md`.

/// The crate name, so a workspace-wide test can prove every member is reachable
/// and not merely listed in `Cargo.toml`.
pub const CRATE_NAME: &str = "ronin-dsp";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_reachable() {
        assert_eq!(CRATE_NAME, "ronin-dsp");
    }
}
