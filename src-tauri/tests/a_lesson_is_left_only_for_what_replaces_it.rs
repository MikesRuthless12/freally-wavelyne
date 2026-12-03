//! ⛔⛔ **A LESSON IS LEFT FOR WHAT REPLACES ITS PROJECT — FIRST, AND ONLY
//! THEN** — Phase M5 (TASK-401), held at the source by 425.2's review
//! (2026-11-04).
//!
//! ▶ A lesson parks the producer's project in memory and fills the window with
//! its scratch one; `score::leave_lesson` puts the producer's back. Every door
//! that replaces the project, shares it or quits must call it **before** it
//! acts — or a New, an Open or a room's snapshot lands over the parked project
//! unseen, a room is handed the lesson's scratch, and the journal flushed at
//! the quit is the lesson's. No test held that list: these doors are Tauri
//! commands, which no unit test can call, so this reads them.
//!
//! ⛔ **And a door that ends up replacing nothing must leave the lesson where it
//! was.** `project_open` left it before its picker, so *File ▸ Open…* cancelled
//! in a lesson swapped the producer's project back under a page that still
//! showed the lesson — its arrangement, its band, its *Back to my project* —
//! while the session held the producer's song: the next press of play played
//! it under the lesson's notes. Nothing told the page, because nothing was
//! opened (`commitSeam` reads no project back on a cancelled dialog).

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

/// `src/main.rs`'s production half, its comments stripped — a comment must
/// never be able to answer a gate (`common::without_comments`).
fn production() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("src/main.rs could not be read: {error}"));
    common::without_comments(common::production_half(&text))
}

/// Where `needle` first stands in `body`, or a failure naming the door.
fn at(body: &str, door: &str, needle: &str) -> usize {
    body.find(needle).unwrap_or_else(|| {
        panic!("⚠ `{door}` no longer calls `{needle}` — this gate is measuring nothing")
    })
}

/// `door`'s body inside its braces, its comments stripped. ⚠ Past the
/// signature: `common::body` starts at the `fn`, and a door's own name —
/// `project_open_read_only(`, `room_adopt_snapshot(` — would answer for the
/// call it is named after.
fn inside(source: &str, door: &str) -> String {
    let body = common::body(source, door);
    let open = at(&body, door, "{");
    body[open..].to_owned()
}

/// ⛔⛔ **EVERY DOOR THAT REPLACES THE PROJECT OR SHARES IT LEAVES THE LESSON
/// FIRST** — each door, and the call that replaces or shares the project in
/// it, which the lesson's leaving must come before.
#[test]
fn every_door_that_replaces_the_project_leaves_the_lesson_first() {
    let source = production();
    let mut wrong = Vec::new();
    for (door, acts) in [
        ("project_new", "start_over("),
        ("project_open", "session.open("),
        ("project_open_read_only", "open_read_only("),
        ("room_snapshot", "snapshot()"),
        ("room_adopt_snapshot", "adopt_snapshot("),
        ("sync_sharing", "set_sharing("),
        // ⛔ 425.2 (AR11): a recovery is the PRODUCER's — the parked session's
        // journal offered it, and during a lesson the window holds the scratch,
        // which has none: *Accept* did nothing at all, and said nothing.
        ("project_recovery_accept", "accept_recovery("),
        ("project_recovery_discard", "discard_recovery("),
    ] {
        let body = inside(&source, door);
        let acted = at(&body, door, acts);
        match body.find("leave_lesson(") {
            Some(left) if left < acted => {}
            Some(_) => wrong.push(format!("`{door}` leaves the lesson after `{acts}`")),
            None => wrong.push(format!("`{door}` never leaves the lesson")),
        }
    }
    // ⚠ And the quit: the producer's project back before its journal is
    // flushed, so the next launch offers the producer's work, not a lesson's.
    let flush = at(&source, "the exit", "FlushReason::Closing");
    // ⚠ In the same closure under the lock: no other `with_session(` between.
    match source[..flush].rfind("leave_lesson(") {
        Some(left) if !source[left..flush].contains("with_session(") => {}
        _ => wrong.push("the exit flushes the journal without leaving the lesson first".to_owned()),
    }
    assert!(wrong.is_empty(), "⛔ {}", wrong.join("; "));
}

/// `src/score.rs`'s production half, its comments stripped.
fn the_bridges_command() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/score.rs");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("src/score.rs could not be read: {error}"));
    common::without_comments(common::production_half(&text))
}

/// The text from the `{` at `open` to its matching `}`.
fn block(source: &str, open: usize) -> &str {
    let mut depth = 0_usize;
    for (at, character) in source[open..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return &source[open..=open + at];
                }
            }
            _ => {}
        }
    }
    &source[open..]
}

/// ⛔⛔ **ENTERING A LESSON CAPTURES THE PLUGINS' STATE FIRST** (425.2, AR9).
/// ▶ A lesson parks the producer's project and its hosted plugins are let go
/// (`sync_hosted_devices(.., true)`: a project replaced, so nothing is asked of
/// them) — and the parked project held their state as of the last save: every
/// tweak made in a plugin's own editor since was gone when the lesson ended
/// and they were loaded again. ⛔ The pull every door that takes plugins away
/// makes, made before the bridge is handed the entry.
#[test]
fn entering_a_lesson_captures_every_plugins_state_first() {
    let source = the_bridges_command();
    let body = inside(&source, "score");
    let order = [
        "enters_a_lesson(",
        "capture_plugin_states(",
        "BRIDGE.handle(",
    ]
    .map(|needle| body.find(needle));
    assert!(
        matches!(order, [Some(asked), Some(captured), Some(handed)] if asked < captured && captured < handed),
        "⛔ `score` hands a lesson's entry to the bridge without first capturing every hosted \
         plugin's state into the producer's project (asked, captured, handed over: {order:?})"
    );
}

/// ⛔⛔ **THE QUIT ENDS READ ALOUD'S VOICE** (425.2, AR10). ▶ espeak-ng speaks
/// until it is done — minutes of a lesson's text — and nothing on the way out
/// stopped it: the reading went on after Wavelyne had gone.
#[test]
fn the_quit_ends_read_alouds_voice() {
    let source = production();
    let exit = at(
        &source,
        "the exit",
        "matches!(event, tauri::RunEvent::Exit)",
    );
    let open = exit + at(&source[exit..], "the exit", "{");
    assert!(
        block(&source, open).contains("score::stop_speaking()"),
        "⛔ the exit leaves Read Aloud's voice speaking — `score::stop_speaking()` is never called"
    );
}

/// ⛔⛔ **THE QUIT KEEPS THE WORK BEFORE IT WAITS ON THE VOICE** (425.2's last
/// batch, AR10''). ▶ Stopping Read Aloud can take up to a second on Linux
/// (`spd-say`'s own cancel, then the reaper), and it ran first: a quit the
/// system cut short in that second — a log-out, a shutdown — lost the
/// session's last seconds, which reached the disk only at the flush after it.
/// ⛔ The journal flushed first; the voice stopped after.
#[test]
fn the_quit_flushes_the_journal_before_it_stops_the_voice() {
    let source = production();
    let exit = at(
        &source,
        "the exit",
        "matches!(event, tauri::RunEvent::Exit)",
    );
    let open = exit + at(&source[exit..], "the exit", "{");
    let quit = block(&source, open);
    let flushed = at(quit, "the exit", "FlushReason::Closing");
    let stopped = at(quit, "the exit", "score::stop_speaking()");
    assert!(
        flushed < stopped,
        "⛔ the exit waits on Read Aloud's voice before the journal reaches the disk"
    );
}

/// ⛔⛔ **THE MAIN WINDOW'S CLOSE MARKS THE APPLICATION CLOSING** (425.2, HR9),
/// held at the source. ▶ A panel's ✕ only hides it while the main window is
/// up and staying (`main_window_up`); a panel built after the main window's
/// close began outlived it, invisible, holding the single-instance lock. ⛔ The
/// mark is set by the MAIN window's `CloseRequested`, and the panel's close
/// asks it — a unit test of `main_window_up` alone could not see either.
#[test]
fn the_main_windows_close_marks_the_application_closing() {
    let source = production();
    let event = at(&source, "the close", "WindowEvent::CloseRequested");
    // ⚠ Past the pattern's own braces (`{ api, .. }`): the arm's block.
    let open = event + at(&source[event..], "the close", "= event {") + "= event ".len();
    let close = block(&source, open);
    let main = at(close, "the close", "window.label() == MAIN_WINDOW");
    let main_open = main + at(&close[main..], "the close", "{");
    assert!(
        block(close, main_open).contains("MAIN_CLOSING.store(true"),
        "⛔ the main window's close never marks the application closing"
    );
    assert!(
        close.contains("main_window_up("),
        "⛔ a panel's close no longer asks whether the main window is staying"
    );
    let up = inside(&source, "main_window_up");
    assert!(
        up.contains("MAIN_CLOSING.load("),
        "⛔ `main_window_up` no longer reads the closing mark"
    );
}

/// ⛔⛔ **THE FACES' DESK IS SWEPT WITH NOBODY ASKING** (425.2, F1R6), held at
/// the source. ▶ The desk lets a window's faces go only when a window polls,
/// so one that closed while the only one drawing faces kept the audio thread
/// copying into them. ⛔ A thread started with the application sweeps it every
/// `FACES_SWEEP` — a unit test of `sweep_faces` alone could not see that
/// nothing ever called it.
#[test]
fn the_faces_desk_is_swept_by_a_thread_of_its_own() {
    let source = production();
    let main = inside(&source, "main");
    let spawned = at(&main, "main", "spawn(move || loop");
    let thread = &main[spawned..];
    let slept = at(thread, "main", "sleep(FACES_SWEEP)");
    let swept = at(thread, "main", "sweep_faces(");
    assert!(
        slept < swept && !thread[..swept].contains("});"),
        "⛔ no thread started with the application sweeps the faces' desk"
    );
}

/// ⛔⛔ **A CANCELLED *OPEN* KEEPS THE LESSON** (425.2's review, 2026-11-04). ▶
/// `project_open` asked the picker after leaving the lesson, so a producer who
/// changed their mind came back to their own project under a page still
/// showing the lesson. ⚠ The lesson is left once a file is chosen, and after
/// the check that nothing changed while the dialog was up — which, during a
/// lesson, is about the lesson's scratch: the parked project cannot change.
#[test]
fn a_cancelled_open_keeps_the_lesson() {
    let source = production();
    let body = inside(&source, "project_open");
    let chooses = at(&body, "project_open", "match path");
    assert!(
        !body[..chooses].contains("leave_lesson("),
        "⛔ `project_open` leaves the lesson before it knows whether anything will be opened"
    );
    let picker = at(&body, "project_open", "None =>");
    let arm = &body[picker..];
    let picked = at(arm, "project_open", "pick_file(");
    let checked = at(arm, "project_open", "still_over(");
    let left = at(arm, "project_open", "leave_lesson(");
    assert!(
        picked < left && checked < left,
        "⛔ `project_open` leaves the lesson before its picker has chosen a file"
    );
}
