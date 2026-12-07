//! ⛔⛔ **A WINDOW COMES BACK THE SIZE IT WAS LEFT** — the closeout's
//! release-window probe (425.5b, TASK-408A's `@layout.windows-reopen`),
//! 2026-11-04.
//!
//! # The bug this exists to prevent, which was real
//!
//! ▶ Reopened at launch, the Mixer's window came back exactly where it was left
//! and **bigger every time**: 1100×521, then 1115×529, then 1130×538 over two
//! relaunches; the Room's the same. ⛔ The place was saved with the window's
//! `outer_size()` — the frame Windows keeps around even a borderless window, its
//! resize border — and restored with `set_size`, which sets the INNER size, so
//! each launch added the frame once more. The main window saved and restored
//! through the same two functions, so it grew the same way.
//!
//! # Why this is a source-level gate
//!
//! ⚠ Nothing below the seam can see it: `wavelyne_app::window` stores and
//! checks a `WindowGeometry` of whatever measure it is handed, and is right
//! either way. The bug is only ever the PAIR — which of the window's two sizes
//! the seam measures, against which one Tauri's setter sets. ⛔ So this holds the
//! pair: `set_size` sets the inner size (Tauri 2, `Window::set_size`), and the
//! one function that measures a window to store it (`current_geometry`) measures
//! the inner size; nothing in `main.rs` measures a window with its frame.
//!
//! ⚠ **A gate that selects nothing must never look like a pass** (HANDOFF trap
//! 15): each function read is found first (`common::body` panics on a rename).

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

/// `main.rs`'s production half, its comments stripped — a comment must never
/// be able to answer a gate (`common::without_comments`).
fn production() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("main.rs");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("src/main.rs could not be read: {error}"));
    common::without_comments(common::production_half(&text))
}

/// The functions that put a stored place back on a window: the main window's
/// (`restore_geometry`) and a panel's (`place_panel_window`).
const RESTORERS: [&str; 2] = ["restore_geometry", "place_panel_window"];

#[test]
fn the_size_a_window_is_saved_at_is_the_size_it_is_restored_to() {
    let source = production();

    // ⛔ The restorers set the INNER size: `set_size` is the only size setter
    // Tauri 2 has, and it sets the inner size.
    for restorer in RESTORERS {
        let restoring = common::body(&source, restorer);
        assert!(
            restoring.contains("set_size(PhysicalSize::new("),
            "⛔ `{restorer}` no longer puts the stored size back with `set_size` — whatever sets \
             it now, the measure `current_geometry` stores must be the one it sets"
        );
    }

    // ⛔ …so the one door that measures a window to store it reads the inner
    // size too, and never the outer.
    let measuring = common::body(&source, "current_geometry");
    assert!(
        measuring.contains(".inner_size()"),
        "⛔ `current_geometry` does not measure the window's inner size — the size \
         `set_size` puts back. A window saved at one measure and restored at the other \
         changes size on every launch (1100×521 → 1115×529 → 1130×538, 425.5b)"
    );
    assert!(
        !measuring.contains(".outer_size()"),
        "⛔ `current_geometry` stores the window's OUTER size — its frame included — and \
         `set_size` restores it as the INNER size: the frame is added once more every launch"
    );

    // ⛔ Every place stored goes through that door: the main window's and each
    // panel's (`save_geometry_with`), and the main window's rectangle a panel
    // first opens beside (`place_panel_window`).
    assert!(
        common::body(&source, "save_geometry_with").contains("current_geometry(window)"),
        "⛔ `save_geometry_with` measures the window some other way than `current_geometry`"
    );

    // ⛔ And nothing in the seam measures a window with its frame: a second door
    // that did would be the same bug with a different name.
    assert!(
        !source.contains(".outer_size()"),
        "⛔ `main.rs` measures a window's OUTER size somewhere. Tauri restores sizes as the \
         inner size, so an outer size stored anywhere grows the window on every launch"
    );
}
