//! # `wavelyne-link`
//!
//! The collaboration sidecar: rooms, signalling, capture and media encode.
//!
//! ⛔ **The only crate in the workspace permitted to link an HTTP client
//! freely.** `scripts/check-denylist.mjs` fails the build if one appears
//! anywhere else, because "nothing phones home" has to be a property of the
//! dependency graph rather than a promise in a README. ⚠ The two written
//! exceptions are each one named edge in that gate, with what bounds it: the
//! updater, and `wavelyne-fetch` (a file the producer asked for, TASK-868).
//!
//! ⛔ Every message from a peer is untrusted input: length-prefixed, and
//! bounds-checked **before** the length reaches an allocator.
//!
//! ⚠ **No longer a stub.** [`encode`] is MixSir prompt 3 — the MP3 and WAV
//! encoders, here rather than in the application for the reason this crate's own
//! description gives: it is the *media encode* sidecar, and the spec's § 3.1 is
//! emphatic that the encoder does not go in the process that loads somebody
//! else's plugins.

pub mod assets;
pub mod assign;
pub mod code;
pub mod diagnose;
pub mod encode;
pub mod ipc;
pub mod mixsir;
pub mod page;
pub mod pair;
pub mod relay;
pub mod serve;
pub mod stream;

/// The crate name, so a workspace-wide test can prove every member is reachable
/// and not merely listed in `Cargo.toml`.
pub const CRATE_NAME: &str = "wavelyne-link";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_reachable() {
        assert_eq!(CRATE_NAME, "wavelyne-link");
    }
}
