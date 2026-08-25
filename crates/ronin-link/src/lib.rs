//! # `ronin-link`
//!
//! The collaboration sidecar: rooms, signalling, capture and media encode.
//!
//! ⛔ **The only crate in the workspace permitted to link an HTTP client.**
//! `scripts/check-denylist.mjs` fails the build if one appears anywhere else,
//! because "nothing phones home" has to be a property of the dependency graph
//! rather than a promise in a README.
//!
//! ⛔ Every message from a peer is untrusted input: length-prefixed, and
//! bounds-checked **before** the length reaches an allocator.
//!
//! ⚠ **Phase 0 stub.** This crate is a member of the workspace from the first
//! commit so the module boundaries are decided rather than discovered. It is
//! filled in at the phase named in `docs/product-roadmap.md`.

/// The crate name, so a workspace-wide test can prove every member is reachable
/// and not merely listed in `Cargo.toml`.
pub const CRATE_NAME: &str = "ronin-link";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_reachable() {
        assert_eq!(CRATE_NAME, "ronin-link");
    }
}
