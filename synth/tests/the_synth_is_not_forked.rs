//! ⛔⛔ **THIS CRATE IS IMPORTED, AND A FORK OF IT IS THE EXPENSIVE MISTAKE.**
//!
//! `docs/product-roadmap.md` TASK-077: *"Freally Secretarium stays the upstream
//! for changes. A DSP fix goes to `havoc_dsp` and flows to all three products.
//! ⛔ Never patch a copy — every one of Freally MIDI Master's factory sounds is
//! a pure function of this code, and a 'harmless' edit in one copy is a
//! silently different instrument in another."*
//!
//! ▶ **A fork would not fail anything.** It compiles, its own tests pass, and
//! the only symptom is that a preset made in one product sounds different in
//! another — which nobody notices until somebody compares, and by then the two
//! copies have diverged in a dozen places. So the gate is here, beside the
//! code, rather than in somebody's memory.
//!
//! ## ⚠ What this can and cannot check
//!
//! The upstream lives in a **sibling repository**, which is present on the
//! machine this was imported on and absent on a CI runner. So:
//!
//! - When the sibling **is** there, every file is compared byte for byte and a
//!   difference is a failure that names the file.
//! - When it is **not**, the comparison says so **loudly** rather than passing
//!   quietly — `HANDOFF.md` trap 15: *"a gate that selects nothing must never
//!   look like a pass."* What is still checked in that case is the shape of the
//!   import: the module list, and the scoped `#![allow]` block, both of which a
//!   local edit would disturb.

use std::fs;
use std::path::{Path, PathBuf};

// ⚠ An integration test binary links the whole crate's dependency list.
use serde as _;
use serde_json as _;

/// This crate's own `src`.
fn ours() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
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

/// The upstream's `src`, if the sibling repository is on this machine.
///
/// ⚠ Two directories up from this crate is the folder that holds both products.
fn upstream() -> Option<PathBuf> {
    let sibling = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()?
        .parent()?
        .join("Freally MIDI Master")
        .join("synth")
        .join("src");
    sibling.is_dir().then_some(sibling)
}

/// Every `.rs` file directly in a directory, by name.
fn sources(root: &Path) -> Vec<String> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) => panic!("cannot list {}: {error}", root.display()),
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|kind| kind == "rs"))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn this_crate_is_the_upstream_byte_for_byte() {
    let ours = ours();
    let Some(upstream) = upstream() else {
        // ⛔ Loud, not quiet. A CI runner has no sibling checkout, and a gate
        // that reported nothing there would be a gate nobody could tell had
        // stopped working.
        println!(
            "⚠ THE UPSTREAM IS NOT ON THIS MACHINE, so the byte comparison did \
             not run. It runs wherever `Freally MIDI Master` is checked out \
             beside this repository — which is where an edit to this crate \
             would be made."
        );
        return;
    };

    let mine = sources(&ours);
    let theirs = sources(&upstream);
    assert!(!mine.is_empty(), "the gate found no source at all");
    assert_eq!(
        mine, theirs,
        "the module list has diverged from the upstream"
    );

    // ⛔⛔ **COMPARED WITHOUT CARRIAGE RETURNS, AND THAT IS NOT A LOOPHOLE.**
    //
    // ▶ This gate reads **raw bytes out of two working trees**, and a working
    // tree's line endings are not a fact about the source — they are a fact
    // about how that particular checkout happened. Both repositories set
    // `* text=auto eol=lf`, so a fresh checkout of either is LF; but a file that
    // was *copied* into place rather than checked out keeps whatever the copy
    // had, and stays that way until something touches it.
    //
    // ⚠ **It cost a whole red `ci:local` to find that out.** The gate reported
    // `drummachine.rs`, `modal.rs` and `wind.rs` as FORKED; all three were
    // byte-identical after normalisation, `git diff` was empty, and `git add`
    // staged nothing. The "fork" was three files that had been CRLF in this
    // working tree since they were imported. ⛔ Worse than the wasted time: the
    // gate would have **passed on a CI runner**, where both trees are fresh
    // checkouts — so it failed only on the one machine that could act on it,
    // which is the wrong way round for a gate to be wrong.
    //
    // ⚠ **What this still catches is everything it was written for**: a
    // changed constant, an added branch, a deleted function. What it no longer
    // reports is a difference no compiler and no listener could ever hear.
    fn normalised(path: &Path) -> Vec<u8> {
        fs::read(path)
            .unwrap_or_default()
            .into_iter()
            .filter(|b| *b != b'\r')
            .collect()
    }

    let mut differing = Vec::new();
    for name in &mine {
        if normalised(&ours.join(name)) != normalised(&upstream.join(name)) {
            differing.push(name.clone());
        }
    }
    // ⚠ Two directories up from `<sibling>/synth/src` is the sibling checkout.
    let moved = upstream
        .parent()
        .and_then(Path::parent)
        .is_some_and(|root| upstream_is_mid_edit(root, &["synth/src"]));
    assert!(
        differing.is_empty(),
        "{}{} file(s) differ from the upstream: {differing:?}. A fix belongs in \
         `Freally Secretarium`'s `havoc_dsp` and flows to all three products; patching a copy \
         makes one product's instruments silently different from another's.",
        if moved {
            "⛔⛔ THE UPSTREAM IS MID-EDIT — `Freally MIDI Master`'s `synth/src` has UNCOMMITTED \
             changes, so this compared against files somebody is typing into. Wait for them to \
             commit before concluding anything. "
        } else {
            "⛔ THIS CRATE HAS BEEN FORKED. "
        },
        differing.len()
    );
}

#[test]
fn the_import_still_looks_like_an_import() {
    // ⚠ What can be checked with no sibling present: the shape a local edit
    // would disturb first.
    let lib = match fs::read_to_string(ours().join("lib.rs")) {
        Ok(text) => text,
        Err(error) => panic!("cannot read lib.rs: {error}"),
    };

    // ⛔ The scoped allow block is what lets 32k lines of imported DSP pass
    // `clippy -D warnings` without our own code getting any slack. Losing it
    // would mean somebody had started editing the DSP to satisfy a style rule —
    // thousands of opportunities to change a sound by accident.
    assert!(
        lib.contains("STYLE LINTS ARE OFF FOR THIS CRATE"),
        "the imported crate's scoped allow block is gone"
    );
    // ⛔⛔ **THE SENTENCE THIS ANCHORED TO WAS RETIRED BECAUSE IT WAS FALSE.**
    //
    // ▶ Until 2026-09-17 this asserted the header's claim that the crate was
    // *"kept identical apart from rustfmt line-wrapping"*. The upstream deleted
    // that sentence in `0e36a6ab` — because it had stopped being true four
    // commits earlier and the file went on saying it anyway.
    //
    // ⚠ **Re-pointed, not relaxed.** What this test is for is unchanged: a
    // reader of *this* tree must be able to tell that the crate is imported
    // rather than written here, because that is what makes "send the fix
    // upstream" the obvious move instead of a rule somebody has to remember. The
    // new header says it more precisely than the old one did, naming the four
    // commits that moved and which directory is now the upstream.
    //
    // ⛔ **A header that no longer says it is an import is still a failure**,
    // and that is the case this catches on a machine with no sibling checkout —
    // where the byte comparison above cannot run at all.
    assert!(
        lib.contains("the bulk of it is still that import byte for byte"),
        "the note saying this crate is imported rather than written is gone"
    );

    // ⚠ The engines are what `Crucible` will bind its panel to, and the count
    // is a claim this product makes in public.
    let modules = lib.matches("pub mod ").count();
    assert!(
        modules >= 25,
        "only {modules} modules — this looks like a partial import"
    );
}

/// ⛔ **How many engines the crate that was imported actually has.**
///
/// ⚠ **THIRTEEN, NOT THIRTY-SEVEN, AND THAT IS THE HONEST STATE.**
/// `docs/build-stock-plugins-prompts.md` describes `Crucible` as "the front
/// panel for the 37 modelled synthesis engines" over 975 instruments — and that
/// is `Freally MIDI Master`'s **Phase 4.8**, which has not landed. TASK-077
/// anticipated exactly this: *"If Phase 7 arrives before that phase has landed,
/// import what exists and do not wait. The crate is the same crate at 225
/// instruments or at 975 and the count is not a Wavelyne dependency. What must
/// never happen is Wavelyne authoring the missing ones itself to get ahead."*
///
/// ⛔ So the number is pinned here rather than asserted at 37: this is what is
/// on the machine, the import is honest about it, and re-importing after 4.8
/// lands will move it — which this test will then say out loud.
const ENGINES_IMPORTED: usize = 13;

#[test]
fn every_engine_the_crate_declares_is_reachable() {
    // ⛔ **`Crucible` is the front panel for these**, and TASK-192 warns it is
    // the device most likely to be under-built: *"a panel that only exposes
    // what a wavetable needs makes the other 36 unreachable."* So the count is
    // pinned here, where it is a property of the import rather than of a panel
    // that has not been written yet.
    let kinds = wavelyne_synth::engine_kind::EngineKind::ALL;
    assert_eq!(
        kinds.len(),
        ENGINES_IMPORTED,
        "the engine count moved. If the upstream grew, re-import and move this          number; if it shrank, something was deleted from a crate nobody here          may edit."
    );
    // ⚠ Every one answers a name and a description, which is the minimum a
    // browser needs and the cheapest possible check that none of them is a hole
    // in the enum.
    for kind in kinds {
        assert!(!kind.name().is_empty(), "{kind:?} has no name");
        assert!(
            !kind.description().is_empty(),
            "{kind:?} has no description"
        );
    }
}

#[test]
fn the_crate_makes_a_sound() {
    // ⛔ **"What calls this?"** Thirty-two thousand lines that compile and are
    // never asked for a sample would be the mechanism-with-no-caller defect at
    // its largest. This is the smallest possible proof that the import works:
    // a note in, audio out.
    use wavelyne_synth::engine::SynthEngine;

    let mut engine = SynthEngine::new(48_000.0);
    engine.note_on(60, 1.0);
    let mut left = vec![0.0_f32; 4_096];
    let mut right = vec![0.0_f32; 4_096];
    engine.process(&mut left, &mut right);

    let peak = left
        .iter()
        .chain(right.iter())
        .fold(0.0_f32, |acc, sample| acc.max(sample.abs()));
    assert!(peak > 0.001, "the imported synth rendered silence: {peak}");
    assert!(
        left.iter().chain(right.iter()).all(|s| s.is_finite()),
        "the imported synth rendered a NaN"
    );
}
