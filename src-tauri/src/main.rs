//! # Freally Ronin
//!
//! The application binary, and the Tauri seam itself: the `#[tauri::command]`
//! wrappers and the window. What the commands *answer* lives in `ronin-app`,
//! which has no `tauri` dependency and can be tested without a window.
//!
//! ⚠ **The commands are private on purpose.** `#[tauri::command]` generates a
//! macro carrying the function's name and re-exports it; a `pub fn` in a
//! library crate makes that name be defined twice in the macro namespace —
//! `error[E0255]`, with a message about "reimported here" that names the
//! function and explains nothing. Private commands in the crate that also calls
//! `generate_handler!` is the shape that works.

// ⛔ Windows: without this, a release build opens a console window behind the
// app. `debug_assertions` keeps the console in dev builds, where `println!` from
// a Tauri command is how you find out what the front end asked for.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use ronin_app::BuildInfo;

/// Returns what build the front end is running inside.
#[tauri::command]
fn build_info() -> BuildInfo {
    BuildInfo::current()
}

fn main() {
    // ⚠ `expect` rather than a graceful path: if the webview cannot be created
    // there is no window to show an error in, and a process with no UI and no
    // exit is worse than a crash somebody can report.
    #[allow(clippy::expect_used)]
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![build_info])
        .run(tauri::generate_context!())
        .expect("Freally Ronin could not start its window");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_returns_this_build() {
        // The wrapper is a wrapper. If it ever starts computing something, this
        // is where that should become visible.
        assert_eq!(build_info(), BuildInfo::current());
    }
}
