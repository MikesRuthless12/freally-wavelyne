//! ⛔⛔ **THE CLIP CONVERSION IS REGISTERED, AND ITS BAR ALWAYS GOES AWAY** —
//! TASK-099A.
//!
//! # Why this is a source-level gate
//!
//! ⛔ **A `#[tauri::command]` that is not in `invoke_handler` does not exist.**
//! It compiles, it has tests, `cargo clippy` is silent about it, and the page's
//! `invoke` rejects at runtime with a message no test reads. That is the same
//! shape as the events that needed a capability nobody had granted — correct
//! code, wired to nothing, green everywhere.
//!
//! ⛔ **And a progress bar that is not cleared on every path out is worse than
//! no bar.** A conversion refused half way through leaves the arrangement
//! showing 40 % for the rest of the session, and there is no second gesture that
//! would clear it. The clearing therefore lives in the command wrapper, outside
//! the `?`-carrying body — and this asserts it stays there.
//!
//! ⚠ **It cannot be tested any other way from here.** The writers are inside
//! Tauri commands over managed state; `wavelyne-app` cannot reach them. What a test
//! *can* do is read `main.rs` and assert the two facts that make the difference.

// ⛔ `webkit2gtk` is a dependency of this crate on Linux only, and
// `unused_crate_dependencies` is `-D warnings` — so EVERY test binary must
// name it or the Linux build fails. ⚠ The cfg must match the one in
// `Cargo.toml`, or this line will not resolve on Windows or macOS.
#[cfg(all(unix, not(target_os = "macos")))]
use webkit2gtk as _;

// ⚠ Linked on every platform (TASK-367).
use freally_drag as _;
use freally_window_picture as _;

use std::fs;

// ⛔ Every dependency this test crate links, acknowledged in one place — see
// `tests/common/mod.rs`. ⚠ `unused_crate_dependencies` is a per-crate lint, so a
// `use` inside this module satisfies it for the whole binary.
#[allow(unused_imports, dead_code)]
mod common;

/// The two commands TASK-099A adds, and the inner function each one wraps.
const COMMANDS: [(&str, &str); 2] = [
    ("clip_to_midi", "clip_to_midi_inner"),
    ("clip_to_audio", "clip_to_audio_inner"),
];

fn main_rs() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs");
    match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!("src/main.rs could not be read: {error}"),
    }
}

/// One function's body, from its signature to the next top-level `fn`.
fn body_of<'a>(source: &'a str, signature: &str) -> &'a str {
    let Some(at) = source.find(signature) else {
        panic!("{signature} is not in main.rs any more");
    };
    let rest = &source[at + signature.len()..];
    match rest.find("\nfn ") {
        Some(end) => &rest[..end],
        None => rest,
    }
}

#[test]
fn both_commands_are_registered_with_the_handler() {
    let source = main_rs();
    // ⚠ **The handler list, not the whole file.** A command named only in its
    // own definition is exactly the case this gate exists to catch.
    //
    // ⛔ **The MACRO CALL, not the phrase.** `main.rs` names `generate_handler!`
    // in its own header note twenty lines in, and matching that found a "list"
    // ending at the first `])` inside a doc comment — a gate that reported both
    // commands missing while they were registered. Found by watching this one
    // fail the first time it ran.
    let Some(at) = source.find("tauri::generate_handler![") else {
        panic!("the invoke handler is not in main.rs any more");
    };
    let Some(end) = source[at..].find("])") else {
        panic!("the invoke handler list is not closed");
    };
    let list = &source[at..at + end];

    for (command, _) in COMMANDS {
        assert!(
            list.contains(command),
            "{command} is a command the page cannot call: it is not in generate_handler!"
        );
    }
}

#[test]
fn the_progress_bar_is_cleared_on_every_path_out() {
    let source = main_rs();
    for (command, inner) in COMMANDS {
        let body = body_of(&source, &format!("fn {command}("));
        assert!(
            body.contains(inner),
            "{command} no longer calls {inner}, so its refusals leave the bar running"
        );
        assert!(
            body.contains("publish_converted(&app)"),
            "{command} does not clear its progress bar"
        );
        // ⛔ **And the clearing is not behind a `?`.** A wrapper that used the
        // question mark before clearing would leave the bar up on exactly the
        // paths it matters for.
        let Some(clear) = body.find("publish_converted(&app)") else {
            panic!("{command} does not clear its progress bar");
        };
        assert!(
            !body[..clear].contains("?;"),
            "{command} can return before it clears the bar"
        );
    }
}

#[test]
fn neither_command_takes_a_destination_it_cannot_refuse() {
    let source = main_rs();
    for (command, _) in COMMANDS {
        let body = body_of(&source, &format!("fn {command}_inner("));
        // ⛔ **The destination goes through `beside`**, which refuses a track
        // that is not there or is the wrong kind. A page-supplied id used
        // directly would put a pattern on an audio lane.
        assert!(
            body.contains("beside(onto)"),
            "{command} does not settle its destination through `beside`"
        );
        // ⛔ **And no path arrives from the page.** The file behind a clip is
        // looked up in the session — see `no_command_opens_a_path_from_the_page`,
        // whose rule this is.
        assert!(
            !body.contains("path: String"),
            "{command} takes a path from the webview"
        );
    }
}
