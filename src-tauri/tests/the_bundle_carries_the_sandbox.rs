//! ⛔⛔ **THE INSTALLER HAS TO CONTAIN THE PLUGIN HOST.**
//!
//! ▶ **Phase 6 shipped a plugin host that no bundle contained.** Every VST 3
//! and every CLAP on the owner's machine — the whole Soundlab suite, `Freally
//! MIDI Master`, `Freally Secretarium` — failed in the *release* application
//! with
//!
//! ```text
//! …/wavelyne-hostproc.exe: The system cannot find the file specified. (os error 2)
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

// ⛔ `webkit2gtk` is a dependency of this crate on Linux only, and
// `unused_crate_dependencies` is `-D warnings` — so EVERY test binary must
// name it or the Linux build fails. ⚠ The cfg must match the one in
// `Cargo.toml`, or this line will not resolve on Windows or macOS.
#[cfg(all(unix, not(target_os = "macos")))]
use webkit2gtk as _;

// ⚠ Linked on every platform (TASK-367).
use freally_drag as _;
use freally_window_picture as _;

// ⛔ Every dependency this test crate links, acknowledged in one place — see
// `tests/common/mod.rs`. ⚠ `unused_crate_dependencies` is a per-crate lint, so a
// `use` inside this module satisfies it for the whole binary.
#[allow(unused_imports, dead_code)]
mod common;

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

/// ⛔⛔ **EVERY SIDECAR THE BUNDLE HAS TO CARRY**, without an extension — which
/// is how a Tauri sidecar is named — and what is broken when one is missing.
///
/// ⚠ **A list, because there are two of them now.** `wavelyne-room` arrived with
/// TASK-099, and a gate that checked only the first would have let the second
/// ship the way the first did: declared nowhere, copied by nothing, and failing
/// with `os error 2` in the release build alone.
const SIDECARS: [(&str, &str); 3] = [
    (
        "wavelyne-hostproc",
        "every VST 3 and CLAP fails in the shipped application with `os error 2`",
    ),
    (
        "wavelyne-room",
        "no room code can be made or read in the shipped application",
    ),
    // ⛔ TASK-437: MixSir's server — the third, and the one PR #16's lesson
    // was written for in advance.
    (
        "wavelyne-mixsir",
        "Send to my phone refuses in the shipped application: no phone can be paired",
    ),
];

#[test]
fn the_bundle_declares_every_sidecar() {
    let config = config();
    let declared = config
        .get("bundle")
        .and_then(|bundle| bundle.get("externalBin"))
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();

    for (sidecar, breaks) in SIDECARS {
        assert!(
            declared
                .iter()
                .filter_map(serde_json::Value::as_str)
                .any(|entry| entry.ends_with(sidecar)),
            "⛔ `bundle.externalBin` does not carry `{sidecar}`, so no installer \
             contains it and {breaks}. Declared: {declared:?}"
        );
    }
}

/// ⛔⛔ **AND THE SCRIPT THAT STAGES THEM KNOWS ABOUT ALL OF THEM.**
///
/// ⚠ A declaration Tauri enforces plus a script that produces one of the two is
/// a build that fails on every machine except one with a leftover file — which
/// is exactly how PR #16 went red on macOS and Linux while `ci:local` was green
/// on the machine that wrote it.
#[test]
fn the_staging_script_builds_every_sidecar_the_bundle_declares() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|root| root.join("scripts/build-hostproc.mjs"))
        .unwrap_or_else(|| PathBuf::from("scripts/build-hostproc.mjs"));
    let script = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!("cannot read {}: {error}", path.display()),
    };
    for (sidecar, breaks) in SIDECARS {
        assert!(
            script.contains(sidecar),
            "⛔ `build-hostproc.mjs` never builds `{sidecar}`, so {breaks}"
        );
    }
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

#[test]
fn ci_stages_the_sandbox_before_anything_that_builds_this_crate() {
    // ⛔⛔ **THE DECLARATION IS A BUILD INPUT, NOT ONLY A BUNDLE INPUT.**
    //
    // ▶ `externalBin` makes Tauri's build script refuse to build `src-tauri`
    // unless the sidecar exists for the host triple. That is true of a plain
    // `cargo clippy` and `cargo test`, not only of `tauri build` — and it is
    // how PR #16 failed **all three** `quality` jobs at once with
    //
    //     resource path `binaries/wavelyne-hostproc-<triple>` doesn't exist
    //
    // ⛔ **while `ci:local` was green**, because the machine that added the
    // declaration had a sidecar left staged by an earlier manual run.
    //
    // ⚠ This asserts the ordering rather than the presence of a step: a
    // staging step that ran *after* the gates is exactly what was already
    // there, and it is what failed.
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|root| root.join(".github").join("workflows").join("ci.yml"))
        .unwrap_or_else(|| PathBuf::from("ci.yml"));
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!("cannot read {}: {error}", path.display()),
    };

    let staged = text
        .find("scripts/build-hostproc.mjs")
        .unwrap_or_else(|| panic!("no workflow step stages the sidecar at all"));
    let gates = text
        .find("--only=fmt,")
        .unwrap_or_else(|| panic!("the quality gates step is not where this test expects it"));
    assert!(
        staged < gates,
        "the workflow stages the sidecar at byte {staged}, which is AFTER the          Rust gates at {gates} — `src-tauri` will not compile in that job"
    );

    // ⚠ And the local runner has to do the same thing, or step 7 of the
    // Definition of Done goes green over a tree CI cannot build.
    let runner = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|root| root.join("scripts").join("ci-local.mjs"))
        .unwrap_or_else(|| PathBuf::from("ci-local.mjs"));
    let local = match fs::read_to_string(&runner) {
        Ok(text) => text,
        Err(error) => panic!("cannot read {}: {error}", runner.display()),
    };
    assert!(
        local.contains("scripts/build-hostproc.mjs"),
        "`ci:local` does not stage the sidecar, so it can pass on a file some          earlier command happened to leave behind"
    );
}

#[test]
fn the_bundle_declares_the_instrument_one_shots_and_ci_bakes_them_first() {
    // ⛔⛔ **THE SAME SHAPE, ONE FEATURE LATER.**
    //
    // ▶ `assets/oneshots/` holds 197 baked instrument clips and is **gitignored**
    // — 22 MB that `bake-oneshots` reproduces exactly from Secretarium's
    // engines. ⚠ So a fresh clone has none of them, and three things break at
    // once: `tauri.conf.json` declares them under `bundle.resources`, two gates
    // in `wavelyne-dsp` read them, and the browser's ▶ plays silence without them.
    //
    // ⛔ **This is the `externalBin` lesson repeated deliberately.** That one
    // cost three red `quality` jobs while `ci:local` was green on a leftover
    // file. A build input that a *previous run* happened to leave behind is not
    // a build input this run has.
    let conf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json");
    let text = match fs::read_to_string(&conf) {
        Ok(text) => text,
        Err(error) => panic!("cannot read {}: {error}", conf.display()),
    };
    assert!(
        text.contains("assets/oneshots"),
        "⛔ `tauri.conf.json` does not declare the one-shots under \
         `bundle.resources`, so the installer carries no instrument sound and \
         every ▶ in the shipped browser is silent"
    );

    let workflow = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|root| root.join(".github").join("workflows").join("ci.yml"))
        .unwrap_or_else(|| PathBuf::from("ci.yml"));
    let ci = match fs::read_to_string(&workflow) {
        Ok(text) => text,
        Err(error) => panic!("cannot read {}: {error}", workflow.display()),
    };
    // ⚠ **Twice**: once before the quality gates, which run the tests that read
    // the clips, and once before the release job builds the installers.
    assert!(
        ci.matches("bake-oneshots").count() >= 2,
        "⛔ the workflow bakes the one-shots {} time(s). It needs one before the \
         quality gates (whose `cargo-test` reads them) and one before the \
         release job (whose bundle carries them).",
        ci.matches("bake-oneshots").count()
    );
    let baked = ci
        .find("bake-oneshots")
        .unwrap_or_else(|| panic!("no workflow step bakes the one-shots"));
    let gates = ci
        .find("--only=fmt,")
        .unwrap_or_else(|| panic!("the quality gates step is not where this test expects it"));
    assert!(
        baked < gates,
        "the workflow bakes at byte {baked}, which is AFTER the quality gates at \
         {gates} — the one-shot tests will fail on a fresh checkout"
    );

    let runner = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|root| root.join("scripts").join("ci-local.mjs"))
        .unwrap_or_else(|| PathBuf::from("ci-local.mjs"));
    let local = match fs::read_to_string(&runner) {
        Ok(text) => text,
        Err(error) => panic!("cannot read {}: {error}", runner.display()),
    };
    assert!(
        local.contains("bake-oneshots"),
        "`ci:local` does not bake the one-shots, so it can pass on clips an \
         earlier run happened to leave behind"
    );
}

/// ⛔⛔ **THE macOS PLISTS EXIST, SAY THE RIGHT THING, AND ARE ACTUALLY
/// REFERENCED** — TASK-109A.
///
/// ▶ **Without `NSMicrophoneUsageDescription` and `NSCameraUsageDescription`,
/// macOS does not deny the capture — it KILLS the process.** TCC terminates an
/// application that reaches for a device with no usage description in its
/// bundle, so the symptom is not a refused stream and a message: it is Freally
/// Wavelyne vanishing the instant somebody presses the microphone button.
///
/// ⛔⛔ **AND A PLIST NOTHING REFERENCES IS THE DEFECT THIS FILE IS NAMED FOR.**
/// ⚠ `Info.plist` sitting in `src-tauri/` looks exactly like a configured
/// application whether or not `tauri.conf.json` points at it — the same shape as
/// the plugin host that no bundle contained, in a config file where **no
/// compiler can see it**. ▶ So this asserts the coupling in both directions:
/// the files exist and carry the keys, *and* the config names them.
///
/// ⚠ **This is the strongest check that can run on Windows.** It cannot open a
/// `.app`, cannot verify a signature and cannot prove TCC accepts the strings —
/// only a signed, notarised build on Apple hardware can, which is what
/// REL-0.5.5 says.
#[test]
fn the_bundle_asks_for_a_camera_the_way_macos_requires() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let config = match fs::read_to_string(root.join("tauri.conf.json")) {
        Ok(text) => text,
        Err(error) => panic!("cannot read tauri.conf.json: {error}"),
    };

    // ⛔ Both directions, starting with the one no compiler can check.
    assert!(
        config.contains("\"infoPlist\": \"Info.plist\""),
        "⛔⛔ `bundle.macOS.infoPlist` does not name Info.plist, so the usage \
         strings never reach the bundle and macOS kills the process at capture"
    );
    assert!(
        config.contains("\"entitlements\": \"Entitlements.plist\""),
        "⛔ `bundle.macOS.entitlements` does not name Entitlements.plist, so a \
         signed build is refused the device with no dialog to explain it"
    );

    let info = match fs::read_to_string(root.join("Info.plist")) {
        Ok(text) => text,
        Err(error) => panic!("cannot read src-tauri/Info.plist: {error}"),
    };
    for key in ["NSMicrophoneUsageDescription", "NSCameraUsageDescription"] {
        assert!(
            info.contains(key),
            "⛔⛔ Info.plist has no {key}. macOS TERMINATES the process at \
             capture rather than denying it."
        );
    }
    // ⚠ **The prose, not only the key.** An empty string satisfies the key and
    // shows a producer a blank dialog — and the sentence is the only place Wavelyne
    // can say why it is asking.
    for said in ["hear you talk", "see you"] {
        assert!(
            info.contains(said),
            "⛔ Info.plist's usage strings should say what the device is FOR in \
             words a producer can weigh; {said:?} is missing"
        );
    }

    let entitlements = match fs::read_to_string(root.join("Entitlements.plist")) {
        Ok(text) => text,
        Err(error) => panic!("cannot read src-tauri/Entitlements.plist: {error}"),
    };
    for key in [
        "com.apple.security.device.audio-input",
        "com.apple.security.device.camera",
    ] {
        assert!(
            entitlements.contains(key),
            "⛔ Entitlements.plist does not grant {key}, so the hardened runtime \
             refuses the device in a signed build"
        );
    }
}
