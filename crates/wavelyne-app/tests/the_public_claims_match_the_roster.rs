//! ⛔⛔ **WHAT THE README SAYS AND WHAT THE BUILD CONTAINS.**
//!
//! ▶ **A number in a document is a claim, and a claim nothing checks drifts.**
//! `README.md` and `CHANGELOG.md` both name how many of Wavelyne's own devices are
//! built. That number has moved five times in one phase — 54, 63, 66, 67, 69 —
//! and each time somebody had to remember two files. ⛔ This is that memory,
//! made structural: the documents are read, the roster is counted, and a
//! mismatch is a failing test rather than a sentence a reader finds untrue.
//!
//! ⚠ **Spelled out, because that is how the documents read.** "Sixty-nine of a
//! roster of seventy-five" is what a person writes; `69/75` is what a
//! spreadsheet writes. The table below is the only place the two meet.
//!
//! ## ⚠ What this can and cannot check
//!
//! It checks the counts. It cannot check that a sentence describing a device is
//! true of the device — that is what the device's own gates are for, and what
//! `docs/` § 4 calls re-checking a public claim.

use std::fs;
use std::path::{Path, PathBuf};

// ⚠ An integration test binary links the whole crate's dependency list.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_app as _;
use wavelyne_audio as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_project as _;
use wavelyne_score as _;
use wavelyne_studio as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

/// The repository root, from this crate's manifest.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Read one of the documents at the root.
fn document(name: &str) -> String {
    let path = root().join(name);
    match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!("cannot read {}: {error}", path.display()),
    }
}

/// ⛔ **`n` as a document writes it.**
///
/// ⚠ Only the range the roster can actually be in. A number outside it is a
/// panic rather than a fallback, because a fallback would let the gate pass
/// while saying nothing.
fn spelled(n: usize) -> String {
    const ONES: [&str; 10] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    ];
    const TENS: [&str; 10] = [
        "", "ten", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    const TEENS: [&str; 10] = [
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    assert!(n < 100, "{n} is outside the range this table covers");
    if n < 10 {
        return ONES[n].to_owned();
    }
    if n < 20 {
        return TEENS[n - 10].to_owned();
    }
    let ten = TENS[n / 10];
    if n.is_multiple_of(10) {
        ten.to_owned()
    } else {
        format!("{ten}-{}", ONES[n % 10])
    }
}

#[test]
fn the_readme_names_the_number_of_devices_that_are_actually_built() {
    // ⛔⛔ **THE CLAIM A READER MEETS FIRST.** The README's "Done — its own
    // devices" paragraph is the sentence somebody decides from.
    let built = wavelyne_dsp::registry::implemented_count();
    let roster = wavelyne_dsp::registry::ALL.len();
    let readme = document("README.md");

    let claim = format!(
        "**{} of a roster of {}**",
        capitalised(&spelled(built)),
        spelled(roster)
    );
    assert!(
        readme.contains(&claim),
        "⛔ the README does not say {claim:?}. {built} of {roster} are built — \
         find the sentence and move it, rather than moving this test."
    );

    // ⚠ And the feature list, which names the same number a second time.
    let listed = format!(
        "**{} of its own instruments and effects**",
        capitalised(&spelled(built))
    );
    assert!(
        readme.contains(&listed),
        "⛔ the README's feature list does not say {listed:?}"
    );
}

#[test]
fn the_changelog_names_the_number_of_devices_that_are_actually_built() {
    let built = wavelyne_dsp::registry::implemented_count();
    let roster = wavelyne_dsp::registry::ALL.len();
    let changelog = document("CHANGELOG.md");
    let claim = format!(
        "{} OF THE {} ARE BUILT",
        spelled(built).to_uppercase(),
        spelled(roster).to_uppercase()
    );
    assert!(
        changelog.contains(&claim),
        "⛔ the changelog does not say {claim:?}"
    );
}

#[test]
fn the_documents_agree_about_how_many_are_left() {
    // ⛔ **The other half of the same claim.** A document that said sixty-nine
    // were built and twenty-one were missing would be internally wrong, and
    // the count above cannot see it.
    let built = wavelyne_dsp::registry::implemented_count();
    let roster = wavelyne_dsp::registry::ALL.len();
    let left = roster - built;
    let readme = document("README.md");
    let claim = format!(
        "**{} devices are named and greyed",
        capitalised(&spelled(left))
    );
    assert!(
        readme.contains(&claim),
        "⛔ {left} devices are still declared and the README does not say {claim:?}"
    );
}

#[test]
fn every_declared_device_is_named_in_the_changelog() {
    // ⛔⛔ **"EVERY ONE HAS A WRITTEN REASON RATHER THAN A SHRUG."** That is a
    // promise the README makes about the changelog, and it is checkable: a
    // device that is `Declared` and is not named in `CHANGELOG.md` has no
    // reason written anywhere.
    let changelog = document("CHANGELOG.md");
    let mut missing: Vec<&str> = Vec::new();
    for spec in wavelyne_dsp::registry::ALL {
        if spec.status != wavelyne_dsp::device::Status::Declared {
            continue;
        }
        if !changelog.contains(&format!("`{}`", spec.name)) {
            missing.push(spec.name);
        }
    }
    assert!(
        missing.is_empty(),
        "⛔ these devices are declared and the changelog does not say why: {missing:?}"
    );

    // ⛔ **The presence half.** A changelog that mentioned nothing would pass
    // an empty loop, and so would a roster with nothing left in it.
    let declared = wavelyne_dsp::registry::ALL
        .iter()
        .filter(|spec| spec.status == wavelyne_dsp::device::Status::Declared)
        .count();
    assert!(
        declared > 0,
        "nothing is declared any more — delete this gate and the sentence it guards"
    );
}

/// `text` with its first character in upper case.
fn capitalised(text: &str) -> String {
    let mut characters = text.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().collect::<String>() + characters.as_str(),
        None => String::new(),
    }
}
