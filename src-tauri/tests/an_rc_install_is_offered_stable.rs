//! ⛔⛔ **AN INSTALLED RELEASE CANDIDATE IS OFFERED `1.0.0` — TASK-155.**
//!
//! ▶ The roadmap: *"`v1.0.0RC` → `v1.0.0` is the one upgrade path that has never
//! been exercised."* Every tester who installed the RC is carried onto the
//! stable line by exactly one comparison, and it is not ours: with no
//! `version_comparator` set (`main.rs` builds the default `updater()`),
//! `tauri-plugin-updater` offers a release when **the manifest's version is
//! greater than the running build's**, both parsed by the `semver` crate. So
//! this asks that crate — the plugin's own comparator — rather than restating
//! the rule.
//!
//! ⚠ What the manifest carries is the workspace version (`latest.json`'s
//! `version`, written by `scripts/build-updater-manifest.mjs` from
//! `Cargo.toml`), and what the RC is running is `1.0.0-rc` — the owner's tag
//! `v1.0.0RC` spelled as semver (`scripts/lib/version.mjs`).

#[cfg(all(unix, not(target_os = "macos")))]
use webkit2gtk as _;

#[allow(unused_imports, dead_code)]
mod common;

use semver::Version;

/// What every RC install in the world is running: the tag `v1.0.0RC`.
const THE_RC: &str = "1.0.0-rc";

/// The version this build will publish in `latest.json`.
const THIS_BUILD: &str = env!("CARGO_PKG_VERSION");

fn parsed(version: &str) -> Version {
    Version::parse(version).unwrap_or_else(|e| panic!("`{version}` is not semver: {e}"))
}

#[test]
fn this_build_is_newer_than_the_rc_so_the_rc_is_offered_it() {
    // ⛔ Red while the workspace still said `1.0.0-rc`: an equal version is
    // not an update, and the RC would have been told it was up to date.
    assert!(
        parsed(THIS_BUILD) > parsed(THE_RC),
        "an installed {THE_RC} would NOT be offered {THIS_BUILD} — the updater only offers a \
         greater version"
    );
}

#[test]
fn semver_puts_every_pre_release_before_its_release() {
    // ⚠ The property the tag scheme was chosen for (`version.mjs`, checked
    // 2026-09-16), held here against the comparator itself.
    let ladder = [
        "1.0.0-b",
        "1.0.0-b.2",
        "1.0.0-rc",
        "1.0.0-rc.2",
        "1.0.0",
        "1.0.1",
        "1.1.0",
    ];
    for pair in ladder.windows(2) {
        assert!(
            parsed(pair[0]) < parsed(pair[1]),
            "{} should sort before {}",
            pair[0],
            pair[1]
        );
    }
}

#[test]
fn a_stable_install_is_never_offered_a_release_candidate() {
    // ⛔ The other direction: once on `1.0.0`, an RC of the same number is
    // older, so a stable user is never moved back onto a candidate.
    assert!(parsed("1.0.0-rc.2") < parsed("1.0.0"));
    assert!(parsed(THE_RC) < parsed("1.0.0"));
}
