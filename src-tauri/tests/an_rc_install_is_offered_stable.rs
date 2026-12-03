//! ⛔⛔ **THE UPDATER CLIMBS THE MERGED LADDER IN ORDER — TASK-155, re-aimed by TASK-311.**
//!
//! ▶ Every tester is carried from rung to rung by exactly one comparison, and it
//! is not ours: with no `version_comparator` set (`main.rs` builds the default
//! `updater()`), `tauri-plugin-updater` offers a release when **the manifest's
//! version is greater than the running build's**, both parsed by the `semver`
//! crate. So this asks that crate — the plugin's own comparator — rather than
//! restating the rule.
//!
//! ⚠ What the manifest carries is the workspace version (`latest.json`'s
//! `version`, written by `scripts/build-updater-manifest.mjs` from
//! `Cargo.toml`). Since the merge (owner, 2026-10-27) the tag is that version
//! with a `v` in front: `v0.7.0` … `v0.16.0`, `v1.0.0-beta.N`, `v1.0.0-rc.N`,
//! `v1.0.0` (`scripts/lib/version.mjs`).
//!
//! ⛔ **The shelved `1.0.0` is above every merged rung before stable.** The
//! owner's own install (the only one: the RC was never published) is never
//! offered `0.7.0` … `0.16.0`, which is why the closeout's install step removes
//! it first rather than updating over it (TASK-311). From the merged
//! `1.0.0-beta` on, a shelved `1.0.0-rc` would be offered the next rung again.

#[cfg(all(unix, not(target_os = "macos")))]
use webkit2gtk as _;

// ⚠ Linked on every platform (TASK-367).
use freally_drag as _;
use freally_window_picture as _;

#[allow(unused_imports, dead_code)]
mod common;

use semver::Version;

/// What the shelved RC was running: the tag `v1.0.0RC`, spelled as semver.
const THE_SHELVED_RC: &str = "1.0.0-rc";

/// The version this build will publish in `latest.json`.
const THIS_BUILD: &str = env!("CARGO_PKG_VERSION");

/// ⛔ The merged ladder (PART M), its betas and RCs repeated, then the builds
/// after it, oldest first.
const THE_LADDER: [&str; 22] = [
    "0.7.0",
    "0.8.0",
    "0.9.0",
    "0.10.0",
    "0.11.0",
    "0.12.0",
    "0.13.0",
    "0.14.0",
    "0.15.0",
    "0.16.0",
    "1.0.0-beta",
    "1.0.0-beta.1",
    "1.0.0-beta.2",
    "1.0.0-beta.10",
    "1.0.0-rc",
    "1.0.0-rc.1",
    "1.0.0-rc.2",
    "1.0.0-rc.10",
    "1.0.0",
    "1.0.1",
    "1.1.0",
    "2.0.0-beta.1",
];

fn parsed(version: &str) -> Version {
    Version::parse(version).unwrap_or_else(|e| panic!("`{version}` is not semver: {e}"))
}

#[test]
fn the_merged_ladder_climbs_in_semvers_order() {
    // ⚠ `0.10.0` after `0.9.0` (numbers, not text), every beta before every RC
    // (text, `beta` < `rc`), `rc.10` after `rc.2` (its own numeric field), and
    // every pre-release before its own release.
    for pair in THE_LADDER.windows(2) {
        assert!(
            parsed(pair[0]) < parsed(pair[1]),
            "{} should sort before {}, or a tester on it is never offered the next rung",
            pair[0],
            pair[1]
        );
    }
}

#[test]
fn this_build_is_a_rung_of_the_ladder() {
    // ⛔ A build whose version the ladder does not carry is one the updater
    // compares against nothing the owner meant: its pre-release, if any, is a
    // beta or an RC (`version.mjs` refuses anything else at the tag).
    let this = parsed(THIS_BUILD);
    let pre = this.pre.as_str();
    assert!(
        pre.is_empty()
            || pre == "beta"
            || pre == "rc"
            || pre.starts_with("beta.")
            || pre.starts_with("rc."),
        "{THIS_BUILD} carries a pre-release the ladder has no rung for"
    );
}

#[test]
fn the_shelved_install_is_offered_nothing_before_the_merged_beta() {
    // ⛔ The reason the install step removes the shelved `1.0.0` first: no
    // merged rung below the beta is newer than it, or than its RC.
    for rung in THE_LADDER.iter().take_while(|v| !v.starts_with("1.")) {
        assert!(parsed(rung) < parsed("1.0.0"));
        assert!(parsed(rung) < parsed(THE_SHELVED_RC));
    }
}

#[test]
fn a_shelved_rc_is_offered_the_merged_rcs_and_stable() {
    // ▶ From the merged RC on, the shelved RC is carried forward again.
    assert!(parsed(THE_SHELVED_RC) < parsed("1.0.0-rc.1"));
    assert!(parsed(THE_SHELVED_RC) < parsed("1.0.0"));
}

#[test]
fn a_stable_install_is_never_offered_a_release_candidate() {
    // ⛔ The other direction: once on `1.0.0`, an RC or a beta of the same
    // number is older, so a stable user is never moved back onto a candidate.
    assert!(parsed("1.0.0-rc.2") < parsed("1.0.0"));
    assert!(parsed("1.0.0-beta.10") < parsed("1.0.0"));
}
