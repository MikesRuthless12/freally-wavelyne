//! # `ronin-hostproc`
//!
//! The sandbox binary — one process per hosted plugin instance.
//!
//! A plugin that crashes greys out a device with its name and a *Reload* button.
//! It never loses the session and it never stops the transport.
//!
//! ⚠ **Phase 0 stub.** This crate is a member of the workspace from the first
//! commit so the module boundaries are decided rather than discovered. It is
//! filled in at the phase named in `docs/product-roadmap.md`.

/// The crate name, so a workspace-wide test can prove every member is reachable
/// and not merely listed in `Cargo.toml`.
pub const CRATE_NAME: &str = "ronin-hostproc";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_reachable() {
        assert_eq!(CRATE_NAME, "ronin-hostproc");
    }
}
