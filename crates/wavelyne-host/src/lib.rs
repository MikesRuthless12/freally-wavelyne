//! # `wavelyne-host`
//!
//! ⛔ **Plugin hosting — Phase 6.** VST 3 and CLAP, together, out of process.
//!
//! ## The licence, settled before a line of this was written
//!
//! ⛔ **TASK-065 is closed and `docs/legal/vst3-sdk.md` is the record.** The VST
//! 3 SDK is **MIT** from 3.8 (`Copyright (c) 2025, Steinberg Media Technologies
//! GmbH`), read from the `LICENSE.txt` inside the pinned revision rather than
//! from reporting. The trademark is a separate grant and it is **declined**: no
//! VST logo ships and "VST" never appears in a product name.
//!
//! ⛔ **`vst3-sys` is forbidden and `deny.toml` is what stops it.** It is GPLv3
//! because it derives from the *old* SDK — a fact about that crate, not about
//! VST3 and not about Rust. The permissive path is `vst3` (coupler-rs), MIT and
//! Apache-2.0, pinned exactly.
//!
//! ⛔ **There is no C++ in this repository.** `vst3` 0.3.0 ships pre-generated
//! bindings with `build = false`, so the `cxx` bridge the roadmap allowed for is
//! not built, no SDK is vendored, and no C++ toolchain enters the build on any
//! of the three runners.
//!
//! ## The shape
//!
//! | Module | What it owns |
//! |---|---|
//! | [`device`] | ⛔ **The one interface** a stock device and a hosted plugin both implement — TASK-066 |
//! | [`paths`] | Where a scan looks: the standards' own folders, and up to five of the user's — TASK-070A |
//! | [`scan`] | Finding plugins without the UI ever waiting, and quarantining the ones that kill the scanner — TASK-070 |
//! | [`identity`] | Matching a project's saved identity to what is on **this** machine, and the named placeholder when nothing matches — TASK-073 |
//! | [`proto`] | The wire between the application and a sandbox — TASK-067 |
//! | [`sandbox`] | The supervisor: one process per plugin instance, and FR-042's greyed-out card — TASK-067 |
//! | [`clap`] | CLAP hosting over `clack-host` — TASK-068 |
//! | [`vst3`] | VST 3 hosting over the `vst3` bindings — TASK-069 |
//! | [`editor`] | The plugin's own window, parented to a Wavelyne window — TASK-071 |

/// ⛔⛔ **A TRACE OF THE EDITOR HANDSHAKE, WHEN SOMEBODY ASKS FOR ONE.**
///
/// ▶ **Set `WAVELYNE_TRACE_EDITOR=1` and every step of opening a plugin's window
/// says what it did.** Owner, 2026-09-04: *"why don't you put debugging into
/// the app ... so you can see what happens when you go to open the plugin"* —
/// which is the right instinct, and the reason the first diagnosis of this was
/// wrong: a window HANDLE existing was read as a window opening.
///
/// ⚠ **Off unless asked**, and on `stderr`, which the sandbox inherits — so it
/// lands in the supervisor's own output rather than in a file nobody finds.
#[macro_export]
macro_rules! trace_editor {
    ($($arg:tt)*) => {
        if std::env::var_os("WAVELYNE_TRACE_EDITOR").is_some() {
            eprintln!("[editor] {}", format!($($arg)*));
        }
    };
}

/// ⛔ **`CREATE_NO_WINDOW`, from `winbase.h`** — the flag that keeps a console
/// from appearing behind a spawned child.
///
/// ⚠ **One constant, because three child processes need it**: the sandbox that
/// hosts a plugin (once per plugin the producer OPENS), the scanner that
/// describes one (once per plugin they OWN), and — from `src-tauri`, which is
/// why this is `pub` — the room sidecar. Each used to declare it
/// byte-identically, commenting that it matched the others.
///
/// ⚠ Spelled out rather than pulling the `windows` crate in for one integer.
#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(feature = "hosting")]
pub mod clap;
pub mod device;
pub mod editor;
/// ⛔⛔ **The sandbox's own window and its message pump** — TASK-100. Windows
/// only, and only with `hosting`: it exists so a plugin's editor has somewhere
/// to draw that is not the host's window.
#[cfg(all(windows, feature = "hosting"))]
pub mod hostwindow;
pub mod identity;
#[cfg(feature = "hosting")]
mod noteids;
pub mod paths;
pub mod proto;
pub mod sandbox;
pub mod scan;
#[cfg(feature = "hosting")]
pub mod vst3;

/// The crate name, so a workspace-wide test can prove every member is reachable
/// and not merely listed in `Cargo.toml`.
pub const CRATE_NAME: &str = "wavelyne-host";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_reachable() {
        assert_eq!(CRATE_NAME, "wavelyne-host");
    }

    /// ⛔ **NO STRING IN THIS CRATE CARRIES A LOST LINE CONTINUATION.**
    ///
    /// ▶ A `\` at the end of a line inside a string literal eats the newline
    /// AND the next line's indentation. Four strings here had lost theirs, so a
    /// trace line and three assertion messages read *"cannot              find
    /// the file"* — fourteen spaces where a reader expected one.
    ///
    /// ⚠ The rule: inside a line that opens a string literal, a run of six or
    /// more spaces between two non-space characters. Comments are skipped —
    /// they are allowed to line things up.
    #[test]
    fn no_string_in_this_crate_carries_a_run_of_spaces_from_a_lost_continuation() {
        let mut checked = 0;
        let mut found = Vec::new();
        let Ok(entries) = std::fs::read_dir("src") else {
            panic!("the crate's `src` is beside this test");
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            checked += 1;
            for (number, line) in text.lines().enumerate() {
                let trimmed = line.trim_start();
                if trimmed.starts_with("//") || !trimmed.contains('"') {
                    continue;
                }
                let bytes = trimmed.as_bytes();
                let mut run = 0;
                for (at, byte) in bytes.iter().enumerate() {
                    if *byte == b' ' {
                        run += 1;
                        continue;
                    }
                    // ⚠ Built from pieces so this gate's own source does not
                    // match itself.
                    if run >= 6 && at > run && bytes[at - run - 1] != b' ' {
                        found.push(format!("{}:{}", path.display(), number + 1));
                        break;
                    }
                    run = 0;
                }
            }
        }
        assert!(
            checked > 5,
            "the gate read {checked} files, so it checks nothing"
        );
        assert!(
            found.is_empty(),
            "these lines carry a run of spaces inside a string — a lost line continuation: \
             {found:?}"
        );
    }
}
