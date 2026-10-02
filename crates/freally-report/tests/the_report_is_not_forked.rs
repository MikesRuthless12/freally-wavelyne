//! ⛔⛔ **THIS CRATE IS IMPORTED, AND A FORK OF IT IS A REPORT THE BACKEND
//! REFUSES.**
//!
//! `freally-report` is Freally MIDI Master's `report/` at the tag `shared-v7`,
//! copied here **byte for byte** (owner, 2026-10-01: every Freally app signs the
//! same facts, the same way, for the same backend). This repository takes no git
//! dependencies, so it imports shared code the way `synth/` was imported, and
//! holds it the way `synth/tests/the_synth_is_not_forked.rs` holds that.
//!
//! ▶ **A fork would not fail anything here.** It compiles, its own tests pass,
//! and the only symptom is on the far side of the browser: a payload the backend
//! no longer recognises, or a signature over different characters, refused for
//! every report this build ever makes. A fix goes upstream, into MIDI Master's
//! `report/`, under a new tag — and is imported again, with these pins moved.
//!
//! ## ⚠ What this can and cannot check
//!
//! - **Everywhere:** every imported file's SHA-256 against the pin below, taken
//!   from the tag itself, and the file list — so a local edit, or a file added
//!   beside the import, fails on a machine with no sibling checkout too.
//! - **Where `Freally MIDI Master` is checked out beside this repository:** the
//!   pins against the tag's own files, read with `git show` — **the tag, not the
//!   working tree**, so somebody typing in the sibling right now cannot turn this
//!   red (the synth gate's 2026-09-11 lesson). When the sibling or git is not
//!   there, it says so **loudly** rather than passing quietly — a gate that
//!   selects nothing must never look like a pass.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

// ⚠ An integration test binary links the whole crate's dependency list.
use freally_report as _;
use serde as _;
use serde_json as _;

/// The tag the import was taken from.
const TAG: &str = "shared-v7";

/// Every imported file, and the SHA-256 of its text (carriage returns removed)
/// at [`TAG`] — `git show shared-v7:report/<file> | tr -d '\r' | sha256sum`.
const IMPORTED: [(&str, &str); 4] = [
    (
        "Cargo.toml",
        "0b60215b44ad8d67c6c051e35c68a889d4c2c75117dc9260bc24f612ad4ff503",
    ),
    (
        "examples/url.rs",
        "41babe37c9085f6ca4aa6492790dabaab4c707483435e041642af872a47efcf7",
    ),
    (
        "src/crash.rs",
        "77df5972f1c9686d2e39dd4733cbc1800f1ad8681571368bc3f796c7800f5854",
    ),
    (
        "src/lib.rs",
        "c53a08f20081f3a1a4913ad5c4d4a20d4f2733bf3d4f31310541ba5e5e4b60d1",
    ),
];

/// This crate's own directory.
fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// ⛔ **Compared without carriage returns, and that is not a loophole** — the
/// synth gate's reason, exactly: a working tree's line endings are a fact about
/// the checkout, not about the source. Both repositories set
/// `* text=auto eol=lf`; a copied file can still arrive CRLF, and no compiler
/// and no signature can tell the difference.
fn normalised(bytes: &[u8]) -> Vec<u8> {
    bytes.iter().copied().filter(|b| *b != b'\r').collect()
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Every file directly in `dir`, by name.
fn names_in(dir: &Path) -> Vec<String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => panic!("cannot list {}: {error}", dir.display()),
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.path().is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn every_imported_file_is_the_tags_byte_for_byte() {
    let mut forked = Vec::new();
    for (file, pinned) in IMPORTED {
        let bytes = match fs::read(here().join(file)) {
            Ok(bytes) => bytes,
            Err(error) => panic!("the imported {file} is missing: {error}"),
        };
        if sha256(&normalised(&bytes)) != pinned {
            forked.push(file);
        }
    }
    assert!(
        forked.is_empty(),
        "⛔ THIS CRATE HAS BEEN FORKED: {forked:?} differ from `{TAG}`. A fix belongs in \
         Freally MIDI Master's `report/`, under a new tag, imported here whole — a local edit \
         signs something the backend does not recognise."
    );
}

#[test]
fn nothing_was_added_beside_the_import() {
    // ⚠ The pins cover the files that are there; this covers a module or an
    // example added next to them, which the pins would never see.
    assert_eq!(
        names_in(&here().join("src")),
        ["crash.rs", "lib.rs"],
        "the source list has diverged from `{TAG}`"
    );
    assert_eq!(
        names_in(&here().join("examples")),
        ["url.rs"],
        "the examples have diverged from `{TAG}`"
    );
    // ⚠ The one thing here that is not the import is this gate.
    assert_eq!(
        names_in(&here().join("tests")),
        ["the_report_is_not_forked.rs"],
        "a test was added inside the imported crate — it belongs upstream"
    );
}

/// The sibling checkout, if it is on this machine.
///
/// ⚠ Three directories up from this crate (`crates/freally-report`) is the
/// folder that holds both products.
fn sibling() -> Option<PathBuf> {
    let root = here()
        .parent()?
        .parent()?
        .parent()?
        .join("Freally MIDI Master");
    root.join("report").is_dir().then_some(root)
}

/// `file` as the tag holds it, or `None` when git cannot answer.
fn at_tag(root: &Path, file: &str) -> Option<Vec<u8>> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .arg("show")
        .arg(format!("{TAG}:report/{file}"))
        .output()
        .ok()?;
    out.status.success().then_some(out.stdout)
}

#[test]
fn the_pins_are_the_tags_own_files() {
    let Some(root) = sibling() else {
        // ⛔ Loud, not quiet: see the module header.
        println!(
            "⚠ THE UPSTREAM IS NOT BESIDE THIS REPOSITORY (Freally MIDI Master), so the pins \
             were not checked against `{TAG}` itself. They are still enforced by \
             `every_imported_file_is_the_tags_byte_for_byte`."
        );
        return;
    };
    let mut answered = 0;
    for (file, pinned) in IMPORTED {
        let Some(tagged) = at_tag(&root, file) else {
            println!(
                "⚠ git could not show `{TAG}:report/{file}` in {} — not checked against the tag.",
                root.display()
            );
            continue;
        };
        answered += 1;
        assert_eq!(
            sha256(&normalised(&tagged)),
            pinned,
            "the pin for {file} is not `{TAG}`'s: a pin moved without a re-import, or the tag did"
        );
    }
    if answered == 0 {
        println!("⚠ the tag answered for no file at all, so nothing was compared with it.");
    }
}
