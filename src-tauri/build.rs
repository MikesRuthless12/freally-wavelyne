//! Tauri's build script. It generates the context the runtime reads from
//! `tauri.conf.json`, so a malformed config fails at compile time rather than
//! at launch — including, usefully, an unknown key.
//!
//! ⛔ **`tauri.conf.json` has no `version` key, deliberately.** Tauri falls
//! back to this crate's Cargo version, which inherits the workspace version, so
//! the number on the installer cannot drift from the number in the tag. A
//! bundle carrying the previous version is the classic release bug; not having
//! a second copy of the number beats catching it at step 2 of the release
//! build. `scripts/ci-local.mjs`'s pre-flight fails if the key comes back.
//!
//! ⛔ **`identifier` is `com.freallyproducts.wavelyne`** — owner, 2026-10-02:
//! *"move all of them to com.freallyproducts"* (the company's domain,
//! reversed). It was `com.freally.wavelyne`; `wavelyne_app::identity` moves
//! the per-user folders named after the old one at startup, and pins this
//! value against the config.
//!
//! ⚠ The notes live here rather than in the config because Tauri's schema
//! rejects unknown keys outright — a `$comment` field is a build failure, not a
//! comment.

fn main() {
    tauri_build::build();
    // ⛔ **The report key a release build carries** — `src/report.rs` reads it
    // with `option_env!`, and only `scripts/release-local.mjs` sets it. A build
    // with one and a build without are different builds, so a change to it
    // must rebuild this crate rather than reuse whichever was compiled last.
    println!("cargo:rerun-if-env-changed=FREALLY_REPORT_KEY");
}
