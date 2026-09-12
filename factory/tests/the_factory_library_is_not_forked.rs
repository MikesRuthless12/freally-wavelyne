//! ⛔⛔ **THIS CRATE IS IMPORTED, AND A FORK OF IT IS THE EXPENSIVE MISTAKE.**
//!
//! `docs/product-roadmap.md` TASK-195: the 248 instruments and the 410,688
//! presets are *"a pure function of `PresetId`"*, and the whole point of
//! importing rather than re-deriving them is that **the same `PresetId` renders
//! the same audio in both products**. A fork breaks that silently.
//!
//! ▶ **A fork would not fail anything.** It compiles, its own tests pass, and
//! the only symptom is that a sound saved in `Freally MIDI Master` opens on a
//! different patch in Wavelyne — which nobody notices until somebody compares, and
//! by then the two copies have diverged in a dozen places. So the gate is here,
//! beside the code, rather than in somebody's memory.
//!
//! ⚠ **This is `synth/tests/the_synth_is_not_forked.rs`, pointed at the second
//! import.** Deliberately the same shape: one gate that a reader who has seen
//! the other one already understands, rather than a second opinion about how
//! import-drift should be caught.
//!
//! ## ⚠ What this can and cannot check
//!
//! The upstream lives in a **sibling repository**, present on the machine this
//! was imported on and absent on a CI runner. So:
//!
//! - When the sibling **is** there, every imported file is compared byte for
//!   byte and a difference is a failure that names the file.
//! - When it is **not**, the comparison says so **loudly** rather than passing
//!   quietly — `HANDOFF.md` trap 15: *"a gate that selects nothing must never
//!   look like a pass."* What is still checked is the shape of the import: the
//!   module list and the scoped `#![allow]` block, both of which a local edit
//!   would disturb.

use std::fs;
use std::path::{Path, PathBuf};

// ⚠ An integration test binary links the whole crate's dependency list. This
// one drives the *files* rather than the API, so every one of them is a `_`.
use wavelyne_factory as _;
use serde as _;
use synth as _;

/// ⛔ **The twelve that crossed.** `style_sound`, `palette` and `user` stayed in
/// the plugin — they read a style model or the plugin's own paths, which is the
/// artists/producers half the owner excluded.
///
/// ⚠ **Five of these arrived on 2026-09-05, with the Factory Expansions.** They
/// are listed here rather than globbed for the reason the first seven were: a
/// file that appears upstream and is *not* imported has to be a decision
/// somebody makes in this list, not a silent gap the comparison never looks at.
const IMPORTED: &[&str] = &[
    "articulation.rs",
    "engine_map.rs",
    "expansion.rs",
    "expansion_1_analog.rs",
    "expansion_2_fm.rs",
    "expansion_3_texture.rs",
    "expansion_4_voice.rs",
    "generator.rs",
    "genre_profile.rs",
    "taxonomy.rs",
    "timbre.rs",
    "tone.rs",
];

/// ⛔ **The three that did not**, named so that a later import of one of them is
/// a decision somebody makes here rather than a file that quietly appears.
const LEFT_BEHIND: &[&str] = &["palette.rs", "style_sound.rs", "user.rs"];

/// This crate's own `src`.
fn ours() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

/// The sibling checkout's root, if `Freally MIDI Master` is on this machine.
///
/// ⚠ Two directories up from this crate is the folder that holds both products.
fn sibling() -> Option<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()?
        .parent()?
        .join("Freally MIDI Master");
    root.is_dir().then_some(root)
}

/// ⛔⛔ **IS THE UPSTREAM MID-EDIT? — added 2026-09-11.**
///
/// ▶ **This gate compares against a live working tree, not a release.** The
/// sibling checkout is a working copy somebody else may be typing into right
/// now, so the comparison's answer is not a property of *this* repository alone
/// — and when it fails it accuses this crate of being forked, which names the
/// wrong side.
///
/// ⚠ **That happened, and it is why this exists.** On 2026-09-11 the factory
/// gate passed at 22:00 and failed at 22:20 with nothing in this repository
/// touched: the other product's session had edited
/// `library/src/presets/mod.rs` at 22:09, adding a parameter. The honest
/// reading of that red is *"the upstream moved under you, mid-edit"*, and the
/// honest response is to wait for them to commit — **not** to import a
/// half-finished signature into this product.
///
/// ⛔ **It never skips and never softens the failure.** The comparison still
/// runs and still fails; this only tells the reader which side moved.
fn upstream_is_mid_edit(root: &Path, paths: &[&str]) -> bool {
    let mut command = std::process::Command::new("git");
    command
        .arg("-C")
        .arg(root)
        .arg("status")
        .arg("--porcelain")
        .arg("--");
    for path in paths {
        command.arg(path);
    }
    // ⚠ No git, or not a checkout: answer "no" and let the comparison speak for
    // itself. A missing tool must never become a reason to pass.
    command
        .output()
        .ok()
        .is_some_and(|out| !out.stdout.is_empty())
}

/// ⛔⛔ **WHERE THE UPSTREAM'S PRESET MODULE LIVES — AND IT HAS MOVED ONCE.**
///
/// ⛔ **This gate was skipping, quietly, and had been for days.** It pointed at
/// `plugin/src/synth/presets/`, which is where the module lived when the import
/// was made; upstream then moved it into its own crate at
/// `library/src/presets/`. The old path stopped being a directory, `is_dir()`
/// answered `false`, and the byte-for-byte comparison took the *"no sibling on
/// this machine"* arm — on the one machine that has the sibling. So the Factory
/// Expansions were authored upstream, `taxonomy.rs` and `generator.rs` diverged
/// by 4,765 lines, and nothing went red.
///
/// ⚠ **So a MOVED upstream is now a FAILURE and only an ABSENT one is a skip.**
/// [`sibling`] answers the question this function used to conflate with it: the
/// checkout being here and the module being where we look for it are two facts,
/// and only the first of them is a property of the machine.
fn upstream() -> Option<PathBuf> {
    let presets = sibling()?.join("library").join("src").join("presets");
    assert!(
        presets.is_dir(),
        "⛔ `Freally MIDI Master` is checked out beside this repository but its \
         preset module is not at `library/src/presets/`. The upstream has MOVED \
         — find where it went and change `upstream()` here. ⚠ Do not let this \
         return `None`: that is the skip arm, it is meant for a CI runner with \
         no sibling at all, and it is exactly how this gate spent days green \
         over a 4,765-line divergence."
    );
    Some(presets)
}

/// ⚠ **Read with line endings normalised.** Git is configured to check these
/// files out with the platform's endings (`.gitattributes`), so a CRLF working
/// copy beside an LF one is a checkout detail and not a fork. Everything else
/// is compared exactly.
fn text(path: &Path) -> String {
    match fs::read_to_string(path) {
        Ok(body) => body.replace("\r\n", "\n"),
        Err(error) => panic!("cannot read {}: {error}", path.display()),
    }
}

#[test]
fn every_imported_file_is_the_upstream_byte_for_byte() {
    let Some(upstream) = upstream() else {
        // ⛔ Not a silent pass. The shape checks below still run and this says
        // why the strong one did not.
        eprintln!(
            "⚠ the sibling `Freally MIDI Master` checkout is not on this machine, \
             so the byte-for-byte comparison did not run. The import-shape \
             checks in this file did."
        );
        return;
    };

    let mut differ = Vec::new();
    for name in IMPORTED {
        let ours = text(&ours().join(name));
        let theirs = text(&upstream.join(name));
        if ours != theirs {
            let line = ours
                .lines()
                .zip(theirs.lines())
                .position(|(a, b)| a != b)
                .map_or_else(
                    || format!("{name}: the files are different lengths"),
                    |index| format!("{name}: first difference at line {}", index + 1),
                );
            differ.push(line);
        }
    }

    assert!(
        differ.is_empty(),
        "⛔ the factory library has been forked from its upstream:\n  {}\n\n\
         A fix goes to `Freally MIDI Master/library/src/presets/` and is \
         copied here — never the other way round, and never only here. Every \
         one of the 410,688 sounds is a pure function of these files.",
        differ.join("\n  ")
    );
}

#[test]
fn preset_is_the_upstream_slice_of_its_mod_rs() {
    // ⛔⛔ **`preset.rs` is DERIVED, and this is the derivation.**
    //
    // The upstream keeps `PresetId` in the module's own `mod.rs`, which also
    // declares the three modules that stayed behind. So `preset.rs` cannot be a
    // plain copy — it is the slice of that file from `VARIATIONS_PER_COMBO` to
    // just before its `#[cfg(test)]` block, which is exactly the part that has
    // no module declarations in it.
    //
    // ⚠ **Re-derived here rather than trusted.** `PresetId::seed` and
    // `PresetId::build` decide what every address in the library resolves to;
    // if the upstream changes one and this file does not follow, the two
    // products disagree about 410,688 sounds at once.
    let Some(upstream) = upstream() else {
        eprintln!("⚠ no sibling checkout — the `preset.rs` derivation was not checked.");
        return;
    };

    let theirs = text(&upstream.join("mod.rs"));
    let from = theirs
        .find("/// Distinct variations generated per")
        .expect("the upstream `mod.rs` no longer declares VARIATIONS_PER_COMBO");
    let to = theirs
        .find("\n#[cfg(test)]")
        .expect("the upstream `mod.rs` no longer has a test module");
    let slice = theirs[from..to].trim_end();

    let ours = text(&ours().join("preset.rs"));
    let body = ours
        .find("/// Distinct variations generated per")
        .map(|at| ours[at..].trim_end().to_owned())
        .expect("our `preset.rs` no longer starts its body at VARIATIONS_PER_COMBO");

    let moved =
        sibling().is_some_and(|root| upstream_is_mid_edit(&root, &["library/src/presets/mod.rs"]));
    assert_eq!(
        body,
        slice,
        "{}",
        if moved {
            "⛔⛔ THE UPSTREAM IS MID-EDIT. `Freally MIDI Master`'s \
             `library/src/presets/mod.rs` has UNCOMMITTED changes, so this compared against a \
             file somebody is typing into. ⚠ Do NOT import it — a half-finished signature copied \
             into this product is exactly what this gate exists to prevent. Wait for them to \
             commit, then re-derive."
        } else {
            "⛔ `preset.rs` no longer matches the upstream's `mod.rs`. Re-derive it: everything \
             from `/// Distinct variations generated per` up to `#[cfg(test)]`, under this \
             crate's own header and `use` block."
        }
    );
}

#[test]
fn the_three_that_stayed_behind_did_not_follow() {
    // ⛔ Owner, 2026-09-01: *"i don't want the artists/producer's stuff, i just
    // want the instruments."* Two of these read a style model and one reads the
    // plugin's own filesystem helpers. ⚠ A later import of one is a decision,
    // and this makes it one — the file appearing is a failure that says so.
    for name in LEFT_BEHIND {
        let path = ours().join(name);
        assert!(
            !path.exists(),
            "⛔ `{name}` was imported. It reads a style model or the plugin's own \
             paths — the artists/producers half TASK-195 excluded. If it is \
             genuinely wanted, the roadmap entry is what changes first."
        );
    }
}

#[test]
fn the_import_is_the_shape_it_was_imported_as() {
    // ⚠ **The check that still runs with no sibling on the machine.** A local
    // edit that added a module, dropped one, or quietly widened the scoped
    // `#![allow]` block would move one of these.
    let lib = text(&ours().join("lib.rs"));

    for name in IMPORTED {
        let module = name.trim_end_matches(".rs");
        assert!(
            lib.contains(&format!("pub mod {module};")),
            "`{module}` is no longer declared in lib.rs"
        );
        assert!(
            ours().join(name).is_file(),
            "`{name}` is declared but not present"
        );
    }
    assert!(
        lib.contains("pub mod preset;"),
        "the derived `preset` module is no longer declared"
    );

    // ⛔ **Listed, not blanket-allowed.** The whole reason the allow block is
    // enumerated is that a *new* kind of warning in imported DSP still fails the
    // build and gets a decision. A `#![allow(clippy::all)]` here would end that.
    assert!(
        !lib.contains("allow(clippy::all)") && !lib.contains("allow(warnings)"),
        "⛔ the scoped allow block was widened to a blanket allow. Each lint is \
         listed so a new kind of warning still fails the build."
    );

    let allows = lib.matches("#![allow(clippy::").count();
    assert_eq!(
        allows, 7,
        "the scoped clippy allow block changed size — if the import genuinely \
         needs another lint off, say which and why beside it"
    );

    // ⚠ **Nothing under `src/` beyond the import, the derivation and the two
    // files this crate authors.** A new module here is a catalogue being
    // written in Wavelyne, which is the fork this crate exists to prevent.
    let mut present: Vec<String> = fs::read_dir(ours())
        .expect("cannot list src")
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|kind| kind == "rs"))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    present.sort();

    let mut expected: Vec<String> = IMPORTED.iter().map(|name| (*name).to_owned()).collect();
    expected.push("lib.rs".to_owned());
    expected.push("preset.rs".to_owned());
    expected.sort();

    assert_eq!(
        present, expected,
        "⛔ `factory/src` has a file that is neither imported nor derived. \
         Authoring a catalogue here is 'writing a violin twice'."
    );
}
