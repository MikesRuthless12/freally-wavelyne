//! ⛔⛔ **EVERY WEB VIEW WAVELYNE BUILDS IS BUILT QUIET** — TASK-679A, charter
//! rule 3, *"Nothing phones home"*.
//!
//! # What went wrong
//!
//! ▶ Found 2026-11-14 by Freally MIDI Master's app leg: WebView2, left to
//! itself, holds HTTPS connections to Microsoft and HTTP to CDNs while the page
//! asks for nothing. Wavelyne passed no browser arguments to any window, so
//! every window — the main one, the splash, each detached panel — let the
//! browser process phone home.
//!
//! # The rule, stated so a machine can check it
//!
//! 1. ⛔ **One builder.** `src/quiet_window.rs`' `builder` is the only place a
//!    web view is built, and it gives the arguments the moment the builder
//!    exists. No other file under `src/` may name a web-view builder
//!    (`WebviewWindowBuilder`, `WebviewBuilder`, `WebviewWindow::builder`,
//!    `Webview::builder`, `add_child`) or pass browser arguments of its own.
//!    ⚠ A second builder is a window that phones home, or — with arguments of
//!    its own — one WebView2 refuses to open beside the others, because they
//!    share one environment.
//! 2. ⛔ **The windows are built through it.** `main.rs` calls
//!    `quiet_window::builder`, so this gate is reading the code that makes the
//!    windows and not an empty tree (HANDOFF trap 15).
//!
//! ⚠ What the string holds, and that `tauri.conf.json`'s main window carries
//! the same one, are `quiet_window`'s own unit tests: they read the constant
//! itself, which a test crate cannot.

// ⛔ `webkit2gtk` is a dependency of this crate on Linux only, and
// `unused_crate_dependencies` is `-D warnings` — so EVERY test binary must
// name it or the Linux build fails. ⚠ The cfg must match the one in
// `Cargo.toml`, or this line will not resolve on Windows or macOS.
#[cfg(all(unix, not(target_os = "macos")))]
use webkit2gtk as _;

// ⚠ Linked on every platform (TASK-367).
use freally_drag as _;
use freally_window_picture as _;

use std::path::Path;

// ⛔ Every dependency this test crate links, acknowledged in one place — see
// `tests/common/mod.rs`.
#[allow(unused_imports, dead_code)]
mod common;

/// The one file allowed to build a web view.
const THE_BUILDER: &str = "quiet_window.rs";

/// ⛔ **Every way Tauri 2 builds a web view, or gives one its arguments.**
/// ⚠ `WebviewWindow::builder` and `Webview::builder` return the builders under
/// other names; `add_child` puts a web view into a bare window.
const BUILDS_A_WEB_VIEW: [&str; 6] = [
    "WebviewWindowBuilder",
    "WebviewBuilder",
    "WebviewWindow::builder(",
    "Webview::builder(",
    ".add_child(",
    "additional_browser_args(",
];

/// Every `.rs` under `src/`, by its path from there, each its production half
/// without comments.
fn scanned() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut read = Vec::new();
    let mut folders = vec![root.clone()];
    while let Some(folder) = folders.pop() {
        let entries = std::fs::read_dir(&folder)
            .unwrap_or_else(|error| panic!("{} could not be listed: {error}", folder.display()));
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let name = path
                    .strip_prefix(&root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                let text = std::fs::read_to_string(&path)
                    .unwrap_or_else(|error| panic!("{name} could not be read: {error}"));
                read.push((
                    name,
                    common::without_comments(common::production_half(&text)),
                ));
            }
        }
    }
    read.sort();
    for needed in ["main.rs", THE_BUILDER] {
        assert!(
            read.iter().any(|(name, _)| name == needed),
            "⚠ src/{needed} was not found — this gate is reading nothing"
        );
    }
    read
}

/// `text` with every whitespace character removed, so rustfmt's line breaks
/// cannot decide a gate.
fn squeezed(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

#[test]
fn no_file_but_the_builder_builds_a_web_view() {
    let mut bypasses = Vec::new();
    for (name, source) in scanned() {
        if name == THE_BUILDER {
            continue;
        }
        for needle in BUILDS_A_WEB_VIEW {
            let count = source.matches(needle).count();
            if count > 0 {
                bypasses.push(format!("src/{name}: `{needle}` ×{count}"));
            }
        }
    }
    assert!(
        bypasses.is_empty(),
        "⛔⛔ a web view built, or given browser arguments, outside `quiet_window::builder` — it \
         phones home, or it fails to open beside the others (TASK-679A). Build it with \
         `quiet_window::builder(..)`:\n  {}",
        bypasses.join("\n  ")
    );
}

#[test]
fn the_builder_gives_the_arguments_the_moment_it_exists() {
    let read = scanned();
    let Some((_, source)) = read.iter().find(|(name, _)| name == THE_BUILDER) else {
        panic!("src/{THE_BUILDER} was not read");
    };
    let made = source.matches("WebviewWindowBuilder::new(").count();
    assert_eq!(
        made, 1,
        "⛔ src/{THE_BUILDER} builds a web view {made} times — once, in `builder`, is the rule"
    );
    assert!(
        squeezed(source).contains(
            "tauri::WebviewWindowBuilder::new(manager,label,url).additional_browser_args(BROWSER_ARGS)"
        ),
        "⛔⛔ `quiet_window::builder` does not give `BROWSER_ARGS` to the builder it makes — \
         every window it builds phones home (TASK-679A)"
    );
}

#[test]
fn the_windows_are_built_through_it() {
    let read = scanned();
    let calls: usize = read
        .iter()
        .map(|(_, source)| source.matches("quiet_window::builder(").count())
        .sum();
    // ⚠ The splash and the detached panels, today. A gate that finds no caller
    // is reading something other than the code that opens the windows.
    assert!(
        calls >= 2,
        "⛔ `quiet_window::builder(` is called {calls} times under src/ — the splash and the \
         detached panels are built through it"
    );
}
