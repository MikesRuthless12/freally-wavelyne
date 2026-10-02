//! ⛔⛔ **"REPORT THIS" — OFFERED, SIGNED, NEVER SENT** (owner, 2026-10-01).
//!
//! `src/report.rs` decides when Wavelyne offers a signed bug report, and its
//! unit tests hold the ledger. What they cannot hold is the **wiring** — the
//! order of two panic hooks in `main`, a gate at the top of four commands, the
//! key read at compile time and nowhere else — because none of it is a type.
//! So it is read off the source, comments stripped, the way the other gates
//! beside this file read `main.rs`.
//!
//! ⚠ Each assertion here was watched red by breaking the line it names.

// ⛔ `webkit2gtk` is a dependency of this crate on Linux only, and
// `unused_crate_dependencies` is `-D warnings` — so EVERY test binary must
// name it or the Linux build fails. ⚠ The cfg must match the one in
// `Cargo.toml`, or this line will not resolve on Windows or macOS.
#[cfg(all(unix, not(target_os = "macos")))]
use webkit2gtk as _;

use std::path::Path;

// ⛔ Every dependency this test crate links, acknowledged in one place — see
// `tests/common/mod.rs`. ⚠ `unused_crate_dependencies` is a per-crate lint, so a
// `use` inside this module satisfies it for the whole binary.
#[allow(unused_imports, dead_code)]
mod common;

/// A file of this crate, as text.
fn read(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!("{relative} could not be read: {error}"),
    }
}

/// The four commands the page reaches "Report this" through.
const REPORT_COMMANDS: [&str; 4] = [
    "report_find",
    "report_open",
    "report_pending",
    "report_kept_crash",
];

/// ⛔ **The crash hook chains Wavelyne's own, so it is installed after it.**
/// The other order would leave § F-28's report written by a hook nothing
/// calls — `crash::install` chains whatever is set when it runs.
#[test]
fn the_crash_is_kept_after_oscillates_own_hook_is_installed() {
    let main = common::body(&read("src/main.rs"), "main");
    let own = main
        .find("install_panic_hook();")
        .unwrap_or_else(|| panic!("main no longer installs Wavelyne's panic hook"));
    let kept = main
        .find("report::keep_crashes();")
        .unwrap_or_else(|| panic!("main no longer keeps a crash for the next launch"));
    assert!(
        own < kept,
        "⛔ the report's hook is installed before Wavelyne's — the crash report would be lost"
    );
}

/// ⛔ **Nothing before the agreement.** Every door the page has into a report
/// asks first; a page that skipped its own check still gets nothing.
#[test]
fn every_report_command_asks_for_the_agreement_first() {
    let source = read("src/main.rs");
    for command in REPORT_COMMANDS {
        let body = common::body(&source, command);
        let gate = body
            .find("report::agreed()")
            .unwrap_or_else(|| panic!("⛔ {command} answers before the agreement is accepted"));
        let ledger = body
            .find("report::global()")
            .unwrap_or_else(|| panic!("{command} no longer reaches the ledger"));
        assert!(gate < ledger, "⛔ {command} reaches the ledger before it asks");
    }
    // ⛔ and the page's own throw is kept as a fault only after it, too
    let page = common::body(&source, "crash_write_page");
    let gate = page.find("report::agreed()");
    let kept = page.find("report::page_crash(");
    assert!(
        gate.is_some() && kept.is_some() && gate < kept,
        "⛔ crash_write_page keeps a fault without asking for the agreement"
    );
}

/// ⛔ **Every report command is registered** — a command missing from
/// `generate_handler!` is invisible to the page with no error anywhere.
#[test]
fn every_report_command_is_registered() {
    let source = common::production_half(&read("src/main.rs")).to_owned();
    let roster = source
        .split("generate_handler![")
        .nth(1)
        .unwrap_or_else(|| panic!("generate_handler! is gone"));
    for command in REPORT_COMMANDS {
        assert!(
            roster.contains(&format!("{command},")),
            "{command} is not registered"
        );
    }
}

/// ⛔⛔ **THE GITHUB DOOR IS GONE.** `open_external` handed any `https:`
/// address the page chose to the platform opener; its one caller was the
/// pre-filled issue. A report opens only the page `freally_report` signs.
#[test]
fn no_command_opens_an_address_the_page_chose() {
    let source = common::without_comments(common::production_half(&read("src/main.rs")));
    assert!(
        !source.contains("fn open_external("),
        "⛔ open_external is back — a door that opens whatever the page passes"
    );
    assert!(
        !source.contains("github.com/FreallyProducts/freally-wavelyne/issues"),
        "⛔ the pre-filled GitHub issue is back"
    );
}

/// ⛔ **The key is the build's, read at compile time and nowhere else** — a key
/// read from the environment at run time would let anybody's shell decide what
/// this build signs — and the build script reruns when it changes.
#[test]
fn the_report_key_is_read_at_compile_time_only() {
    let report = common::without_comments(&read("src/report.rs"));
    assert!(
        report.contains("option_env!(\"FREALLY_REPORT_KEY\")"),
        "report.rs no longer reads the build's key"
    );
    for file in ["src/main.rs", "src/report.rs", "src/room.rs", "src/hosting.rs"] {
        let text = common::without_comments(&read(file));
        assert!(
            !text.contains("env::var(\"FREALLY_REPORT_KEY\")")
                && !text.contains("env::var_os(\"FREALLY_REPORT_KEY\")"),
            "⛔ {file} reads the report key at run time"
        );
    }
    assert!(
        read("build.rs").contains("cargo:rerun-if-env-changed=FREALLY_REPORT_KEY"),
        "⛔ build.rs no longer reruns when the report key changes"
    );
}

/// ⛔ **A panic in the two long renders is caught, and offered** — where
/// Wavelyne goes on, a panic is a fault, not a crash kept for a launch that
/// is not coming.
#[test]
fn the_long_renders_catch_their_panics() {
    let source = read("src/main.rs");
    for command in ["export_companion", "timelapse_export"] {
        assert!(
            common::body(&source, command).contains("report::catching("),
            "⛔ {command} no longer catches a panic in its render"
        );
    }
}
