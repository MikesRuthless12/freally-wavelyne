//! ⛔⛔ **THE FINAL CHECK'S AND THE CARDS' SEAMS, HELD AT THE SOURCE** — 425.2's
//! follow-ups (HR8, CR8, G-R7, G-R11), 2026-11-04.
//!
//! # Why this is a source-level gate
//!
//! ▶ Each rule here is about WHERE or WHEN the seam does something, which no
//! unit test of `wavelyne_app` can see: a document written on the window's
//! thread returns the same answer as one written off it, a state written whole
//! from a copy read minutes earlier is the same file as one changed in place —
//! until the producer unticks a destination during the render — and a mix
//! committed after a check in another lock is the same mix, until an edit lands
//! between them. The behaviour of each piece is gated in `wavelyne_app`
//! (`finalcheck::state`, `suggest`); this checks that the seam really calls it.
//!
//! - **HR8 — a command that reaches the disk is `async`.** A sync command runs
//!   on the thread that draws the window (R4-2's rule for the soundbook,
//!   `nothing_slow_holds_the_session.rs`).
//! - **CR8 — `finalcheck.json` is written only as one read-change-write step**
//!   (`FinalCheckState::update`, through `store::update_document`'s lock),
//!   never as a whole state read when a command started.
//! - **G-R7 — *Mix it for me* commits only onto the project it planned from**:
//!   where the project stood is taken in the same lock as the copy, and the
//!   check and the commit are one step.
//! - **G-R11 — a suggestion checks its card before any plugin starts, and
//!   starts only the plugins its renders read.**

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

/// The files whose commands this gate reads.
const FILES: [&str; 2] = ["finalcheck.rs", "suggest.rs"];

/// `src/<file>`'s production half, its comments stripped — a comment must
/// never be able to answer a gate (`common::without_comments`).
fn production(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(file);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("src/{file} could not be read: {error}"));
    common::without_comments(common::production_half(&text))
}

/// The name declared by a column-0 `fn` line, if `line` is one.
fn declared(line: &str) -> Option<&str> {
    if line.starts_with(char::is_whitespace) {
        return None;
    }
    let at = line.find("fn ")?;
    let modifiers_only = line[..at]
        .split_whitespace()
        .all(|word| matches!(word, "pub" | "async" | "const") || word.starts_with("pub("));
    if !modifiers_only {
        return None;
    }
    let rest = &line[at + 3..];
    let end = rest.find(['(', '<'])?;
    Some(rest[..end].trim())
}

/// One column-0 function of a file.
struct Function {
    /// Its name.
    name: String,
    /// Whether a `#[tauri::command…]` attribute stands over it.
    command: bool,
    /// Whether it runs off the window's thread: `#[tauri::command(async)]` or an
    /// `async fn`.
    off_the_window: bool,
    /// From its declaration to its closing brace at column 0.
    body: String,
}

/// Every column-0 function in `source`.
fn functions(source: &str) -> Vec<Function> {
    let mut found = Vec::new();
    let mut attribute: Option<bool> = None;
    let mut offset = 0;
    for line in source.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let trimmed = line.trim();
        if line.starts_with("#[tauri::command") {
            attribute = Some(trimmed.contains("(async)"));
            continue;
        }
        if let Some(name) = declared(line) {
            let rest = &source[start..];
            let end = rest.find("\n}\n").map_or(rest.len(), |end| end + 2);
            found.push(Function {
                name: name.to_owned(),
                command: attribute.is_some(),
                off_the_window: attribute == Some(true) || line.contains("async fn "),
                body: rest[..end].to_owned(),
            });
            attribute = None;
        } else if !trimmed.starts_with("#[") && !trimmed.is_empty() {
            // ⚠ Anything but another attribute between the command attribute and
            // its `fn` means the attribute was not this function's.
            attribute = None;
        }
    }
    found
}

/// The body of the column-0 function `name` in `source`.
fn body(source: &str, name: &str) -> String {
    functions(source)
        .into_iter()
        .find(|function| function.name == name)
        .map(|function| function.body)
        .unwrap_or_else(|| panic!("`{name}` is gone — this gate is measuring nothing"))
}

/// ⛔ What reaches the disk (or the operating system's dialogs, which wait on
/// the window's own thread): the data folder's documents, the filesystem, a
/// file measured or written, a picker.
const DISK: [&str; 9] = [
    "store::",
    "std::fs::",
    "write_atomic(",
    "pick_file(",
    "pick_folder(",
    "pick_save_as(",
    "measure_file(",
    "FinalCheckState::update(",
    "File::",
];

/// ⛔ Every function in `source` that reaches the disk, **through a helper of
/// the same file too** (`remembered()` reads `finalcheck.json`; a command that
/// calls it reads the disk): the markers, then every function calling one that
/// does, until nothing more is found.
fn reaching_the_disk(source: &str) -> Vec<String> {
    let bodies: Vec<(String, String)> = functions(source)
        .into_iter()
        .map(|function| (function.name, function.body))
        .collect();
    let mut markers: Vec<String> = DISK.iter().map(|marker| (*marker).to_owned()).collect();
    let mut reaching: Vec<String> = Vec::new();
    loop {
        let more: Vec<String> = bodies
            .iter()
            .filter(|(name, _)| !reaching.contains(name))
            .filter(|(name, body)| {
                // ⚠ The body without its own declaration line, so a function is
                // never found by its own name.
                let inside = body.split_once('\n').map_or("", |(_, rest)| rest);
                markers
                    .iter()
                    .any(|marker| marker != &format!("{name}(") && inside.contains(marker.as_str()))
            })
            .map(|(name, _)| name.clone())
            .collect();
        if more.is_empty() {
            return reaching;
        }
        for name in more {
            markers.push(format!("{name}("));
            reaching.push(name);
        }
    }
}

/// ⛔⛔ **HR8 — EVERY COMMAND THAT REACHES THE DISK RUNS OFF THE WINDOW'S
/// THREAD.** ▶ `finalcheck_open`, `finalcheck_targets` (was `finalcheck_destinations`),
/// `finalcheck_spec_targets_save` and `finalcheck_spec_targets_reset` were
/// synchronous: each read or wrote a document in the data folder (and
/// `finalcheck_open` the Spec Gate's edited table) on the thread that draws the
/// window. ⚠ Found by its calls, so a command added tomorrow is held to it.
#[test]
fn every_command_that_reaches_the_disk_is_off_the_window_thread() {
    let mut commands = 0;
    let mut on_the_window = Vec::new();
    for file in FILES {
        let source = production(file);
        let reaching = reaching_the_disk(&source);
        for function in functions(&source) {
            if !function.command {
                continue;
            }
            commands += 1;
            if !function.off_the_window && reaching.contains(&function.name) {
                on_the_window.push(format!("{file}: {}", function.name));
            }
        }
    }
    // ⚠ A gate that selects nothing must never look like a pass.
    assert!(
        commands >= 14,
        "only {commands} commands were found in {FILES:?} — the parser is reading nothing"
    );
    assert!(
        on_the_window.is_empty(),
        "⛔ these reach the disk on the window's thread — `#[tauri::command(async)]`: {}",
        on_the_window.join(", ")
    );
}

/// ⛔ **HR8, by name** — the four the review found, so a parser that stopped
/// finding them could not pass the gate above in silence.
#[test]
fn the_four_the_review_named_are_async() {
    let source = production("finalcheck.rs");
    let found = functions(&source);
    for name in [
        "finalcheck_open",
        "finalcheck_targets",
        "finalcheck_spec_targets_save",
        "finalcheck_spec_targets_reset",
    ] {
        let Some(function) = found.iter().find(|function| function.name == name) else {
            panic!("`{name}` is gone from finalcheck.rs — this gate is measuring nothing");
        };
        assert!(function.command, "`{name}` is no longer a command");
        assert!(
            function.off_the_window,
            "⛔ `{name}` runs on the window's thread"
        );
    }
    let reaching = reaching_the_disk(&source);
    assert!(
        reaching
            .iter()
            .any(|name| name == "finalcheck_spec_targets_reset"),
        "⛔ the disk markers no longer find the reset's file removal — the gate above \
         would pass a sync command that reaches the disk"
    );
}

/// ⛔⛔ **CR8 — `finalcheck.json` IS WRITTEN AS ONE READ-CHANGE-WRITE, AND EACH
/// COMMAND CHANGES ONLY WHAT IT OWNS.** ▶ `finalcheck_masters` and
/// `finalcheck_spec_check` read the whole state when they started and wrote all
/// of it back when they finished — minutes later for a set of masters — while
/// the destinations stayed live in the window: a destination unticked during
/// the render came back ticked. ⛔ Every write is
/// `state::FinalCheckState::update`, which reads the document under
/// `store::update_document`'s lock and changes one part of it.
#[test]
fn the_final_checks_state_is_written_one_step_at_a_time() {
    let source = production("finalcheck.rs");
    assert!(
        !source.contains("write_document(state::FILE"),
        "⛔ finalcheck.json is written whole, outside `store::update_document`'s lock"
    );
    assert!(
        !source.contains("fn remember("),
        "⛔ `remember` writes a whole state a command read when it started"
    );
    for name in [
        "finalcheck_targets",
        "finalcheck_masters",
        "finalcheck_staircase",
        "finalcheck_spec_check",
    ] {
        assert!(
            body(&source, name).contains("FinalCheckState::update("),
            "⛔ `{name}` does not write through `FinalCheckState::update`"
        );
    }
}

/// ⛔⛔ **G-R7 — *MIX IT FOR ME* COMMITS ONLY ONTO THE PROJECT IT PLANNED
/// FROM.** ▶ It planned on a copy taken at the press and committed whole
/// device-parameter lists and the whole master chain when the render ended: an
/// edit made meanwhile (the window stays live; a room's peer) was overwritten.
/// ⛔ Where the project stood is taken with the copy, in one lock; the check
/// and the commit are one step (`suggest::commit_unmoved`), never the plan in
/// one lock and the commit in another (`commit_planned`).
#[test]
fn mix_it_commits_only_onto_the_project_it_planned_from() {
    let source = production("finalcheck.rs");
    // ⛔ Both presses — *Mix it for me* and *Land the master* (2026-12-05 night: never one press
    // for both) — go through the one road that plans on a copy and commits only onto it.
    for press in ["finalcheck_mix_it", "finalcheck_land_master"] {
        assert!(
            body(&source, press).contains("mix_press("),
            "⛔ `{press}` does not go through `mix_press`"
        );
    }
    let body = body(&source, "mix_press");
    let copied = body
        .find("session.project().clone()")
        .expect("`mix_press` no longer copies the project — this gate is reading nothing");
    let pressed = body
        .find("Pressed::at(session)")
        .unwrap_or_else(|| panic!("⛔ `mix_press` does not take where the project stood"));
    let lock = body[..copied]
        .rfind("with_session(")
        .expect("the copy is taken under the session's lock");
    assert!(
        lock < pressed && body[lock..pressed].matches("with_session(").count() == 1,
        "⛔ where the project stood is not taken in the same lock as the copy"
    );
    assert!(
        body.contains("commit_unmoved("),
        "⛔ `mix_press` commits without checking the project is where it stood"
    );
    assert!(
        !body.contains("commit_planned("),
        "⛔ the check and the commit are two locks apart: an edit can land between them"
    );
}

/// ⛔⛔ **G-R11 — A SUGGESTION CHECKS ITS CARD BEFORE ANY PLUGIN STARTS, AND
/// STARTS ONLY WHAT ITS RENDERS READ.** ▶ `copied` started an offline sandbox
/// for every hosted plugin in the project (`offline_plan_now`, the whole
/// project's plan) for each *Suggest*, before it had checked that the device
/// was one of Wavelyne's own or still there — for renders that solo one part.
#[test]
fn a_suggestion_checks_its_card_before_any_plugin_starts() {
    let source = production("suggest.rs");
    assert!(
        !source.contains("offline_plan_now("),
        "⛔ a suggestion plans every plugin in the project"
    );
    let copied = body(&source, "copied");
    let heard = copied
        .find("heard(")
        .unwrap_or_else(|| panic!("⛔ `copied` does not ask what the renders read"));
    let planned = copied.find("offline_plan(").unwrap_or_else(|| {
        panic!("`copied` no longer plans its plugins — this gate is reading nothing")
    });
    let started = copied.find("OfflineVoices::start(").unwrap_or_else(|| {
        panic!("`copied` no longer starts its plugins — this gate is reading nothing")
    });
    assert!(
        heard < planned && heard < started,
        "⛔ the card is checked after its plugins are asked for their states or started"
    );
    assert!(
        copied.contains("wanted.contains("),
        "⛔ the plan is not held to what the renders read"
    );
    for (name, asks) in [
        ("device_suggest", "devices_heard(copy, track, Some(device))"),
        ("strip_suggest", "devices_heard(copy, track, None)"),
    ] {
        assert!(
            body(&source, name).contains(asks),
            "⛔ `{name}` does not ask `suggest::devices_heard` what its renders read"
        );
    }
}
