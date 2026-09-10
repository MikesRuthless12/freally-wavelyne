//! ⛔ **The application binary cannot open somebody else's shared library.**
//!
//! # Why this is a gate rather than a sentence in a README
//!
//! `SECURITY.md`, `README.md`, `prd.md` § 2.6 and `wavelyne-host`'s own manifest
//! all make this claim, and it is the strongest security claim Phase 6 makes:
//! **the process a producer runs does not link a plugin loader.** A plugin can
//! only be opened by `wavelyne-hostproc`, so a malicious or merely broken `.vst3`
//! gets a process of its own and nothing else.
//!
//! ⛔ **The claim rests on a Cargo feature, and features unify.** `clack-host`
//! and `vst3` sit behind `wavelyne-host`'s `hosting`, which only `wavelyne-hostproc`
//! turns on — but Cargo unifies features across the members of one build, so
//! *"does the shipped binary link the loader"* is a question about the whole
//! workspace's resolution rather than about one manifest. ⚠ It holds under
//! resolver 2, which `Cargo.toml` sets and which this asserts rather than
//! assumes: one line moved to resolver 1, or one `features = ["hosting"]` added
//! to `src-tauri` or `wavelyne-app` for convenience, and the claim quietly becomes
//! false while every test stays green.
//!
//! # What is checked
//!
//! 1. ⛔ **No crate that the application links may turn `hosting` on.**
//! 2. ⛔ **The workspace pins resolver 2**, which is what keeps a feature
//!    enabled by one member off another.
//! 3. ⛔ **`wavelyne-host` gates the loaders behind the feature at all** — a
//!    `pub mod clap;` without its `#[cfg]` would put them in every dependant.

use std::fs;

// ⚠ An integration test binary links the whole crate's dependency list — see
// the note in `wavelyne-audio`'s `audio_thread.rs`.
use wavelyne_app as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_ledger as _;
// ⚠ TASK-109A named these in `src-tauri/Cargo.toml`; an integration test is its
// own crate and inherits the list, so each has to be acknowledged here.
use wavelyne_project as _;
use serde as _;
use serde_json as _;
use tauri as _;
use tauri_plugin_dialog as _;
use tauri_plugin_single_instance as _;
use ts_rs as _;
#[cfg(windows)]
use webview2_com as _;
#[cfg(windows)]
use windows_core as _;

/// A file from the repository root, relative to this crate.
fn read(relative: &str) -> String {
    let path = format!("../{relative}");
    match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!("{path} is in the repository: {error}"),
    }
}

#[test]
fn nothing_the_application_links_turns_hosting_on() {
    // ⛔ Every crate in the application's own dependency chain. `wavelyne-hostproc`
    // is deliberately absent: it is the one that may.
    const LINKED_BY_THE_APP: &[&str] = &[
        "src-tauri/Cargo.toml",
        "crates/wavelyne-app/Cargo.toml",
        "crates/wavelyne-audio/Cargo.toml",
        "crates/wavelyne-project/Cargo.toml",
        "crates/wavelyne-explorer/Cargo.toml",
    ];
    let mut mentioned = 0_usize;
    for manifest in LINKED_BY_THE_APP {
        let text = read(manifest);
        if text.contains("wavelyne-host") {
            mentioned += 1;
        }
        assert!(
            !text.contains("\"hosting\""),
            "⛔ `{manifest}` turns `wavelyne-host`'s `hosting` feature on. Cargo unifies features \
             across a build, so that puts `clack-host` and `vst3` into the binary a producer \
             runs — and the claim that the application cannot open somebody else's shared \
             library becomes false, in `SECURITY.md`, in `README.md` and in `prd.md` § 2.6. \
             ⚠ Only `crates/wavelyne-hostproc/Cargo.toml` may enable it."
        );
    }
    assert!(
        mentioned >= 2,
        "only {mentioned} of the application's manifests mention `wavelyne-host` at all, which \
         means this gate is checking files that no longer describe the dependency chain"
    );
}

#[test]
fn the_sandbox_is_the_one_crate_that_may_host() {
    // ⚠ The other half: a gate that only forbids would pass if nothing enabled
    // the feature anywhere, i.e. if hosting had been deleted.
    let manifest = read("crates/wavelyne-hostproc/Cargo.toml");
    assert!(
        manifest.contains("features = [\"hosting\"]"),
        "⛔ `wavelyne-hostproc` does not enable `hosting`. Either it stopped being the sandbox, or \
         the feature was removed — and if it was removed, the separation this file guards no \
         longer exists to guard."
    );
}

#[test]
fn the_workspace_pins_the_resolver_that_keeps_features_apart() {
    // ⛔ **Resolver 1 unifies features across every member of a build.** Under
    // it, `cargo build --workspace` — which is what CI runs — would enable
    // `hosting` on the `wavelyne-host` that `src-tauri` links, purely because
    // `wavelyne-hostproc` is in the same workspace. The claim would be false and
    // nothing would say so.
    let manifest = read("Cargo.toml");
    assert!(
        manifest.contains("resolver = \"2\""),
        "⛔ the workspace does not pin resolver 2. Feature unification across members is what \
         resolver 2 narrows, and this whole separation depends on it."
    );
}

#[test]
fn the_loaders_are_behind_the_feature_in_the_source_too() {
    // ⚠ A manifest gate is not enough: `pub mod clap;` without its `#[cfg]`
    // compiles the loader into every dependant whatever the feature says.
    let lib = read("crates/wavelyne-host/src/lib.rs");
    for module in ["clap", "vst3"] {
        let declaration = format!("pub mod {module};");
        let at = lib
            .find(&declaration)
            .unwrap_or_else(|| panic!("`{declaration}` is not in wavelyne-host's lib.rs"));
        let before = &lib[..at];
        assert!(
            before.trim_end().ends_with("#[cfg(feature = \"hosting\")]"),
            "⛔ `{module}` is declared without `#[cfg(feature = \"hosting\")]` directly above \
             it, so the loader compiles into every crate that depends on `wavelyne-host` — \
             including the one a producer runs."
        );
    }
}
