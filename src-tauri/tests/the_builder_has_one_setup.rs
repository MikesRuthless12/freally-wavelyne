//! ⛔⛔ **The application builder has exactly ONE `.setup(..)`, and it starts the
//! workers** — RC review of 2026-09-25.
//!
//! # What went wrong
//!
//! Tauri's `Builder::setup` is `self.setup = Box::new(setup); self`. A second
//! call does not add a closure, it **replaces** the first. From 2026-08-27 the
//! builder chain in `main.rs` called it twice: once to start the playback
//! worker, the Masking Radar's thread and the loudness thread, and once — later
//! in the chain — for the window, the camera and microphone permission handler,
//! the argv open and the splash. ⚠ The later one won. In the shipped
//! application nothing fed arrangement audio, MIDI clips or automation to the
//! engine, and the radar and the loudness table never analysed anything.
//!
//! ⛔ **Every test passed.** The unit tests call `start_playback`'s pieces
//! directly; nothing ran the builder. Found by reading, while wiring hardware
//! MIDI input.
//!
//! # Why this is a source-level gate
//!
//! The builder only runs inside a real Tauri application, which a test crate
//! cannot start; a running application is what the CDP drive is for. What a
//! test *can* do is refuse a second `.setup(` in the chain and require the one
//! that exists to start every worker.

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

/// The workers the one setup closure must start. ⚠ Each is a thread the
/// product silently does without if this list and the closure disagree.
const STARTED_IN_SETUP: [&str; 3] = ["start_playback(", "start_masking(", "start_loudness("];

fn main_rs() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs");
    match std::fs::read_to_string(&path) {
        Ok(text) => common::without_comments(common::production_half(&text)),
        Err(error) => panic!("src/main.rs could not be read: {error}"),
    }
}

#[test]
fn the_builder_calls_setup_exactly_once() {
    let source = main_rs();
    let calls = source.matches(".setup(").count();
    assert_eq!(
        calls, 1,
        "⛔⛔ main.rs calls `.setup(` {calls} times. Tauri's `Builder::setup` REPLACES the \
         previous closure, so every setup but the last is silently discarded — merge them \
         into one."
    );
}

#[test]
fn the_one_setup_starts_every_worker() {
    let source = main_rs();
    let Some(at) = source.find(".setup(") else {
        panic!("⛔ the builder has no `.setup(` at all — nothing starts the workers");
    };
    // ⚠ The closure runs to the builder's next method call at the same
    // indentation; everything a worker needs is started at its top.
    let closure = &source[at..];
    let end = closure.find("\n        .").unwrap_or(closure.len());
    let closure = &closure[..end];
    for worker in STARTED_IN_SETUP {
        assert!(
            closure.contains(worker),
            "⛔⛔ the setup closure does not call `{worker}..)` — that thread never starts in the \
             shipped application"
        );
    }
}

/// ⛔⛔ **THE ONE SETUP TELLS THE RENDITIONS WHAT THE PROJECT STILL NEEDS** —
/// 425.2 (ER10b).
///
/// ▶ The rendition worker asks, before it starts each one, whether a clip still
/// needs it (`Renditions::needed_by`), and skips one edited past — a move dragged
/// again, undone, a room peer's stream of moves, another project opened. Nothing
/// in the shipped application answered it, so every rendition playback ever met
/// was made, in turn, each up to half an hour of audio, ahead of the one the clip
/// plays now. ⚠ The answer is the session's: what Play plays (pattern mode's copy
/// as well as the song), under the session's lock and then `listening` — the
/// playback planner's order — and a session that cannot answer keeps the job.
#[test]
fn the_one_setup_tells_the_renditions_what_is_still_needed() {
    let source = main_rs();
    let Some(at) = source.find(".setup(") else {
        panic!("⛔ the builder has no `.setup(` at all");
    };
    let closure = &source[at..];
    let end = closure.find("\n        .").unwrap_or(closure.len());
    let closure = &closure[..end];
    let Some(wired) = closure.find("rendition::shared().needed_by(") else {
        panic!(
            "⛔⛔ the setup closure never calls `rendition::shared().needed_by(..)` — the worker \
             makes every rendition it was ever asked for, needed or not"
        );
    };
    let probe = &closure[wired..];
    let probe = &probe[..probe.find("});").map_or(probe.len(), |close| close + 3)];
    for (needed, why) in [
        ("with_session(", "the answer is the session's"),
        (
            "listening.lock()",
            "pattern mode plays a copy of the project",
        ),
        ("needs(heard,", "what Play plays now"),
        (
            "needs(session.project(),",
            "the song itself (an export, the editor)",
        ),
        (
            ".unwrap_or(true)",
            "a session that cannot answer keeps the job",
        ),
    ] {
        assert!(
            probe.contains(needed),
            "⛔ the renditions' probe does not have `{needed}` — {why}:\n{probe}"
        );
    }
    let session = probe.find("with_session(").unwrap_or(usize::MAX);
    let listening = probe.find("listening.lock()").unwrap_or(0);
    assert!(
        session < listening,
        "⛔ the probe takes `listening` before the session — the planner takes the session first"
    );
}
