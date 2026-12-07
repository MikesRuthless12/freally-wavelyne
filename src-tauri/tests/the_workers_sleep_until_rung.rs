//! ⛔⛔ **A WORKER THAT SLEEPS IS WOKEN BY EVERYTHING THAT GIVES IT WORK** —
//! TASK-679D (the owner, 2026-11-14: *"fast and nimble, not slow and hogging
//! the ram and cpu usage across the board e2e"*).
//!
//! ▶ The playback worker slept twenty milliseconds whatever it found, and took
//! the project's lock fifty times a second with the transport stopped; the
//! masking radar's and the loudness meter's threads woke ten times a second
//! with their panels closed. Now each sleeps until rung
//! (`wavelyne_app::pacing`), and a sleeping worker is only as good as the
//! rings that reach it: a transport request that forgot to ring would leave
//! the streams a quarter of a second behind a Play. These read the source,
//! because no test below the seam can see a command that forgot.
//!
//! ⛔ And L1/L6: **a minimised or hidden window's page is told it is not seen**
//! (`webview::Sight`), on every window event that can change it and after
//! every hide and show this crate makes.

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

fn source(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(file);
    match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!("src/{file} could not be read: {error}"),
    }
}

/// Every `.rs` file of the crate's own source.
fn every_file() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        panic!("src/ could not be listed");
    };
    let mut files: Vec<(String, String)> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".rs"))
        .map(|name| {
            let text = source(&name);
            (name, text)
        })
        .collect();
    files.sort();
    files
}

/// How a column-0 function of this crate may begin.
const STARTS: [&str; 3] = ["\nfn ", "\npub(crate) fn ", "\nconst fn "];

/// The body of a column-0 function, from its name to the next column-0 one.
fn body(source: &str, name: &str) -> String {
    let Some(at) = STARTS
        .iter()
        .filter_map(|start| source.find(&format!("{start}{name}")))
        .min()
    else {
        panic!("`{name}` is not in main.rs");
    };
    let rest = &source[at + 1..];
    let end = STARTS
        .iter()
        .filter_map(|start| rest[1..].find(start))
        .min()
        .map_or(rest.len(), |end| end + 1);
    rest[..end].to_owned()
}

/// ⛔⛔ **Every transport request goes through the one door that rings.**
#[test]
fn every_transport_request_rings_the_playback_worker() {
    let requests = [
        "controls.play()",
        "controls.stop()",
        "controls.record()",
        "controls.locate(",
    ];
    let mut outside = Vec::new();
    for (name, text) in every_file() {
        for (number, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            if requests.iter().any(|request| code.contains(request)) {
                outside.push(format!("src/{name}:{}: {}", number + 1, line.trim()));
            }
        }
    }
    assert!(
        outside.is_empty(),
        "a transport request that does not go through `ask_transport` leaves a sleeping \
         playback worker behind the playhead:\n{}",
        outside.join("\n")
    );
    let door = body(&source("main.rs"), "ask_transport");
    assert!(
        door.contains("wake_playback()"),
        "`ask_transport` does not ring"
    );
}

/// ⛔ **What the engine plays changes in one place, and that place rings.**
#[test]
fn a_change_to_what_plays_rings_the_playback_worker() {
    let main = source("main.rs");
    assert!(
        body(&main, "reproject_with").contains("wake_playback()"),
        "`reproject_with` — every edit's one path to the engine — does not ring"
    );
    let worker = body(&main, "start_playback");
    assert!(
        worker.contains("PLAYBACK_WAKE.sleep("),
        "the playback worker no longer sleeps on its bell"
    );
}

/// ⛔ **The analysis threads are rung when their panels switch them on.**
#[test]
fn the_analysis_threads_are_rung_when_switched_on() {
    let main = source("main.rs");
    for (switch, bell, thread) in [
        ("masking_enable", "MASKING_WAKE.wake()", "start_masking"),
        ("loudness_enable", "LOUDNESS_WAKE.wake()", "start_loudness"),
    ] {
        assert!(
            body(&main, switch).contains(bell),
            "`{switch}` does not ring its thread"
        );
        assert!(
            body(&main, thread).contains("tick_while_on("),
            "`{thread}` no longer parks while it is off"
        );
    }
}

/// ⛔⛔ L1/L6: **a minimised, restored, hidden or shown window tells its page.**
#[test]
fn every_change_of_sight_reaches_the_page() {
    let main = source("main.rs");
    let events = main
        .find(".on_window_event(")
        .map(|at| &main[at..])
        .unwrap_or_default();
    let handler = &events[..events.find(".build(").unwrap_or(events.len())];
    assert!(
        handler.contains("if moves_sight(event)") && handler.contains("follow_sight("),
        "the window events do not tell the page it is minimised or restored"
    );
    assert!(
        handler.contains("SIGHT.forget("),
        "a destroyed window's page is not forgotten"
    );
    let moves = body(&main, "moves_sight");
    for event in ["Resized", "Focused"] {
        assert!(
            moves.contains(event),
            "`moves_sight` does not follow `{event}`"
        );
    }
    // ⚠ Every hide and show this crate makes of a panel window.
    for command in ["panel_attach", "panel_detach"] {
        assert!(
            body(&main, command).contains("follow_sight("),
            "`{command}` hides or shows a window without telling its page"
        );
    }
    let hides = handler.matches("window.hide()").count();
    let told = handler.matches("follow_sight(").count();
    assert!(
        told > hides,
        "a panel's ✕ hides its window without telling its page"
    );
    // ⛔ And the guard's other half: a device let go lets a hidden page rest.
    assert!(
        body(&main, "media_consent_set").contains("follow_sight("),
        "a microphone let go never lets a minimised page rest"
    );
}
