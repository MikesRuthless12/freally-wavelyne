//! # `ronin-host`
//!
//! Plugin scanning, sandbox supervision and the parameter model.
//!
//! ⛔ `vst3-sys` is GPLv3 and is forbidden — it would poison an All-Rights-
//! Reserved product. VST3 goes through a thin C++ bridge to the official
//! Steinberg SDK (`cxx`); CLAP goes through `clack`, which is MIT. `cargo deny`
//! is what actually stops the mistake, not this comment.
//!
//! ⚠ **Phase 0 stub.** This crate is a member of the workspace from the first
//! commit so the module boundaries are decided rather than discovered. It is
//! filled in at the phase named in `docs/product-roadmap.md`.

/// The crate name, so a workspace-wide test can prove every member is reachable
/// and not merely listed in `Cargo.toml`.
pub const CRATE_NAME: &str = "ronin-host";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_reachable() {
        assert_eq!(CRATE_NAME, "ronin-host");
    }
}
