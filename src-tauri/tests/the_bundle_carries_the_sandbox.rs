//! ⛔⛔ **THE INSTALLER HAS TO CONTAIN THE PLUGIN HOST.**
//!
//! ▶ **Phase 6 shipped a plugin host that no bundle contained.** Every VST 3
//! and every CLAP on the owner's machine — the whole Soundlab suite, `Freally
//! MIDI Master`, `Freally Secretarium` — failed in the *release* application
//! with
//!
//! ```text
//! …/ronin-hostproc.exe: The system cannot find the file specified. (os error 2)
//! ```
//!
//! and passed everywhere else, because `cargo test`, `cargo run` and
//! `scripts/host-conformance.mjs` all run out of `target/debug/`, where cargo
//! has already put the binary beside them. `tauri.conf.json` declared no
//! `externalBin` and no `bundle.resources`, so nothing ever copied it.
//!
//! ⚠ **This is the same shape as the other six**: a mechanism that is correct,
//! tested, and has nothing calling it — this time the caller is the bundler.
//! The gate is here rather than in a runbook because a runbook is a thing
//! somebody has to remember.
//!
//! ## ⚠ What this can and cannot check
//!
//! It reads `tauri.conf.json` — the file the bundler reads — and asserts the
//! sidecar is declared. It cannot open an `.msi`; that is
//! `THE END-TO-END RELEASE BUILD`'s job, and its step 4 now has one more thing
//! to look for.

// ⚠ An integration test binary links the whole crate's dependency list; these
// are named rather than the lint weakened.
use ronin_app as _;
use ronin_audio as _;
use ronin_explorer as _;
use ronin_host as _;
use ronin_project as _;
use tauri as _;
use tauri_plugin_dialog as _;
use tauri_plugin_single_instance as _;

use std::fs;
use std::path::{Path, PathBuf};

/// The configuration the bundler is driven by.
fn config() -> serde_json::Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!("cannot read {}: {error}", path.display()),
    };
    match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(error) => panic!("{} is not valid JSON: {error}", path.display()),
    }
}

/// ⛔ The crate whose binary the sandbox runs, without an extension — which is
/// how a Tauri sidecar is named.
const SIDECAR: &str = "ronin-hostproc";

#[test]
fn the_bundle_declares_the_sandbox_binary_as_a_sidecar() {
    let config = config();
    let declared = config
        .get("bundle")
        .and_then(|bundle| bundle.get("externalBin"))
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();

    assert!(
        declared
            .iter()
            .filter_map(serde_json::Value::as_str)
            .any(|entry| entry.ends_with(SIDECAR)),
        "⛔ `bundle.externalBin` does not carry `{SIDECAR}`, so no installer \
         contains it and every VST 3 and CLAP fails in the shipped application \
         with `os error 2`. Declared: {declared:?}"
    );
}

#[test]
fn the_sidecar_path_is_relative_to_this_crate() {
    // ⚠ Tauri resolves `externalBin` against the Tauri crate's directory, not
    // against the workspace root. An entry that started `../` would resolve
    // outside it and be silently skipped on some targets.
    let config = config();
    let declared = config
        .get("bundle")
        .and_then(|bundle| bundle.get("externalBin"))
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    for entry in declared.iter().filter_map(serde_json::Value::as_str) {
        assert!(
            !entry.starts_with("..") && !Path::new(entry).is_absolute(),
            "`{entry}` is not relative to src-tauri/"
        );
    }
}

#[test]
fn the_build_that_produces_the_sidecar_runs_before_the_bundler() {
    // ⛔⛔ **A DECLARATION WITH NOTHING PRODUCING THE FILE IS THE SAME BUG
    // AGAIN.** Tauri fails the build when a declared sidecar is missing, which
    // is better than shipping without it — but only if somebody has run the
    // copy. `npm run tauri:build` has to do it, and this is what says so.
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|root| root.join("package.json"))
        .unwrap_or_else(|| PathBuf::from("package.json"));
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!("cannot read {}: {error}", path.display()),
    };
    let package: serde_json::Value = match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(error) => panic!("package.json is not valid JSON: {error}"),
    };
    let scripts = package.get("scripts").cloned().unwrap_or_default();
    for name in ["tauri:build", "tauri:dev"] {
        let script = scripts
            .get(name)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        assert!(
            script.contains("hostproc"),
            "`npm run {name}` does not build the sidecar first: {script:?}"
        );
    }
}
