//! # `ronin-project`
//!
//! The `.ronin` project model, the operation log, undo/redo, autosave and Session Rewind.
//!
//! ⛔ Everything downstream — undo, redo, collaboration, Session Rewind and the
//! Split Sheet — is **four readings of one log**. Build Philosophy §4: every
//! mutation is an `Operation`, and `tests/every_mutation_is_an_op.rs` walks the
//! public mutation surface to prove no function bypasses it. That test is
//! written *with* the log, in Phase 3, not after it.
//!
//! ⚠ **Phase 0 stub.** This crate is a member of the workspace from the first
//! commit so the module boundaries are decided rather than discovered. It is
//! filled in at the phase named in `docs/product-roadmap.md`.

/// The crate name, so a workspace-wide test can prove every member is reachable
/// and not merely listed in `Cargo.toml`.
pub const CRATE_NAME: &str = "ronin-project";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_reachable() {
        assert_eq!(CRATE_NAME, "ronin-project");
    }
}
