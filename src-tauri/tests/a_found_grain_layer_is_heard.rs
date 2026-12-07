//! ⛔ **A GRAIN LAYER FOUND AGAIN IS HEARD AT ONCE** — Gemini's review (2026-12-01), B-16.
//!
//! ▶ `grain_layers_find` relinked a layer's file (`apply_relink`) and told the page it was found,
//! but never made the engine say what the project now says: the layer stayed silent until some
//! other edit rebuilt the plan. Every other grain-layer command that changes the session ends in
//! `seam_state` or goes through `commit_planned`, which does it.
//!
//! ⚠ Read from the source, as `every_web_view_is_quiet` reads it: a command needs the whole
//! application to run.

// ⛔ `webkit2gtk` is a dependency of this crate on Linux only, and
// `unused_crate_dependencies` is `-D warnings` — so EVERY test binary must
// name it or the Linux build fails. ⚠ The cfg must match the one in
// `Cargo.toml`, or this line will not resolve on Windows or macOS.
#[cfg(all(unix, not(target_os = "macos")))]
use webkit2gtk as _;

// ⚠ Linked on every platform (TASK-367).
use freally_drag as _;
use freally_window_picture as _;

use std::path::Path;

// ⛔ Every dependency this test crate links, acknowledged in one place — see
// `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

/// The body of `name` in `source`: from its `fn` to the closing brace at the start of a line.
fn body<'a>(source: &'a str, name: &str) -> &'a str {
    let start = source
        .find(&format!("fn {name}("))
        .unwrap_or_else(|| panic!("grain_layers.rs has no fn {name}"));
    let end = source[start..]
        .find("\n}\n")
        .map_or(source.len(), |at| start + at);
    &source[start..end]
}

#[test]
fn every_grain_layer_command_that_changes_the_session_refreshes_the_engine() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/grain_layers.rs");
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("grain_layers.rs could not be read: {error}"));
    let find = body(&source, "grain_layers_find");
    assert!(
        find.contains("apply_relink"),
        "the canary: grain_layers_find no longer relinks, so this test reads nothing"
    );
    assert!(
        find.contains("seam_state("),
        "⛔ grain_layers_find relinks the layer and never refreshes the engine: it stays silent"
    );
}
