//! ⛔ **THE AUDIO EDITOR READS ITS FILES WITH THE SESSION'S LOCK GIVEN BACK** — Gemini's review
//! (2026-12-01), B-9.
//!
//! ▶ `audio_editor_window` and `audio_editor_transients` opened and decoded the recording inside
//! `with_session`, holding the session's lock for as long as the disk took: the playback worker
//! (which takes it every 20 ms while the transport rolls) and every other command waited. The
//! chop (`audio_chop`, R9-1) already copied what it needed out first; these two do the same now:
//! the project's half under the lock, the file's half after it.
//!
//! ⚠ Read from the source, as `every_web_view_is_quiet` reads it: a command needs the whole
//! application to run.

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

/// The body of command `name` in `main.rs`: from its `fn` to the closing brace at a line's start.
fn body(source: &str, name: &str) -> String {
    let start = source
        .find(&format!("fn {name}("))
        .unwrap_or_else(|| panic!("main.rs has no fn {name}"));
    let end = source[start..]
        .find("\n}\n")
        .map_or(source.len(), |at| start + at);
    source[start..end].to_owned()
}

/// What runs under the lock (the `with_session` closure) and what runs after it.
fn under_and_after(body: &str) -> (String, String) {
    let at = body
        .find("with_session(")
        .unwrap_or_else(|| panic!("the command takes no session"));
    let closes = body[at..].find("})").map_or(body.len(), |end| at + end + 2);
    (body[at..closes].to_owned(), body[closes..].to_owned())
}

#[test]
fn a_waveform_window_and_a_clips_transients_are_read_after_the_lock_is_given_back() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs");
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("main.rs could not be read: {error}"));
    for (command, project_half, file_half) in [
        (
            "audio_editor_window",
            "wave_window_plan(",
            "wave_window_read(",
        ),
        (
            "audio_editor_transients",
            "transient_scan(",
            "transients_in(",
        ),
    ] {
        let (under, after) = under_and_after(&body(&source, command));
        assert!(
            under.contains(project_half),
            "⛔ {command} does not read what it needs from the project under the lock"
        );
        assert!(
            !under.contains(file_half)
                && !under.contains("::wave_window(")
                && !under.contains("::transients("),
            "⛔ {command} reads the file while it holds the session's lock"
        );
        assert!(
            after.contains(file_half),
            "⛔ {command} never reads the file"
        );
    }
}
