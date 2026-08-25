//! # `ronin-ledger`
//!
//! The authorship ledger and the Split Sheet export.
//!
//! A third reading of `ronin-project`'s operation log. It derives who wrote what;
//! it never keeps a second record that could disagree with the first.
//!
//! ⚠ **Phase 0 stub.** This crate is a member of the workspace from the first
//! commit so the module boundaries are decided rather than discovered. It is
//! filled in at the phase named in `docs/product-roadmap.md`.

/// The crate name, so a workspace-wide test can prove every member is reachable
/// and not merely listed in `Cargo.toml`.
pub const CRATE_NAME: &str = "ronin-ledger";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_reachable() {
        assert_eq!(CRATE_NAME, "ronin-ledger");
    }
}
