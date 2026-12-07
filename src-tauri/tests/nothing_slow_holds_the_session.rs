//! ⛔⛔ **NOTHING SLOW UNDER THE SESSION'S LOCK, NOTHING SLOW ON THE WINDOW'S
//! THREAD, AND ONE DOOR INTO THE PREVIEW VOICE** — SP4 and TASK-382's
//! auditions, held at the source (M3's closeout, R4-2 and R4-3).
//!
//! # Why this is a source-level gate
//!
//! ▶ Both rules are about WHERE work runs, which no unit test can see: a
//! recipe made inside `with_session` returns the same line as one made after
//! it — it only holds every other command for the second and a half a
//! `Wavelyne Modelled Synth` takes to build. And an audition that loads into the voice by its
//! own road returns the same answer as one that goes through the landing — it
//! only lets an older render load over a newer press now and then.
//!
//! - **`with_session` holds the project.** A closure handed to it clones out
//!   what it needs; a device is built, a recipe made, a file scanned or decoded
//!   only after the lock is given back (`device_panel`, `device_recipe`).
//! - **A sync command runs on the thread that draws the window.** The
//!   soundbook's commands read and write a document on disk, and `sound_save`
//!   makes a recipe — each is `async`.
//! - ⛔ **Every audition lands through `land_preview`**, which takes the
//!   landing's lock, checks the audition is still the newest and loads, as one
//!   step (`wavelyne_app::auditions`). A render goes through
//!   `AUDITIONS.render`, which gives way to a newer audition before the
//!   renderer is taken.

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

/// `src/main.rs` as written — its production half (`common::production_half`,
/// which stops at the test module and not at a mention of it).
fn written() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!("src/main.rs could not be read: {error}"),
    };
    common::production_half(&text).to_owned()
}

/// ⛔ The production half with its comments stripped — a comment must never
/// be able to answer a gate (`common::without_comments`).
fn production() -> String {
    common::without_comments(&written())
}

/// The text from `(` at `open` to its matching `)`.
fn balanced(source: &str, open: usize) -> &str {
    let mut depth = 0_usize;
    for (at, character) in source[open..].char_indices() {
        match character {
            '(' => depth += 1,
            ')' => {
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

/// A column-0 function's body, comments stripped (`common::body`).
fn function(source: &str, name: &str) -> String {
    common::body(source, name)
}

/// The attributes and doc above the column-0 `fn name(`, to its signature.
fn heading<'a>(source: &'a str, name: &str) -> &'a str {
    let Some(at) = common::declaration_at(source, name) else {
        panic!("`{name}` is gone from main.rs — this gate is measuring nothing");
    };
    let start = source[..at].rfind("\n\n").unwrap_or(0);
    let signature = source[at..]
        .find('(')
        .map_or(source.len(), |open| at + open + 1);
    &source[start..signature]
}

/// ⛔ The slow things a closure under `with_session` may not do. ⚠ The last
/// four (R4-1's second round): a sampler's files are decoded by `warm` — the
/// worker's, or an offline render's own (`mixer::hear_every_file`, inside
/// `bounce::render_hosted`) — and an export or a drag renders whole songs.
/// ⚠ And a clip converted to audio (F2-13): it warms its instrument's files
/// and renders the clip. ⚠ And a clip's rendition (TASK-412, TASK-413): it
/// reads a whole take and runs the pitch move and the stretch over it.
/// ⚠ And a chop's points (TASK-437S, R9-1): `playlist::chop_points` opens and
/// decodes every chosen clip's file for its transients, or reads its regions —
/// a selection of long takes held every command, and the playback worker, for
/// as long as the disk and the decoder took.
const SLOW: [&str; 14] = [
    "make_rendition(",
    "rendition::shared(",
    "recipe::of(",
    "panel::device_panel(",
    "samples::prepare(",
    "sample_from_path(",
    "registry::build",
    "soundbook::",
    "warm(",
    "hear_every_file(",
    "export_hosted(",
    "dragout::audio(",
    "clipconvert::render(",
    "chop_points(",
];

/// The files the lock gate reads — every `.rs` under `src/`, by its path from
/// there, each its production half without comments. ⚠ `main.rs` must be among
/// them, or this reads nothing.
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
    assert!(
        read.iter().any(|(name, _)| name == "main.rs"),
        "⚠ src/main.rs was not found — the lock gate is reading nothing"
    );
    read
}

/// ⛔⛔ **EVERY FILE THAT TAKES THE SESSION'S LOCK IS READ, NOT ONLY
/// `main.rs`** (425.2's review, 2026-11-04). ▶ Phase M6 put commands that take
/// the lock in `src/finalcheck.rs` and `src/suggest.rs`, and M4's bridge takes it
/// in `src/score.rs` for every request the score page sends; this gate read
/// `main.rs` alone, so slow work under the lock in any of them passed in
/// silence. ⚠ A file is found by its call, so a new module is read the day it
/// takes the lock.
#[test]
fn the_lock_gate_reads_every_file_that_takes_the_lock() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let read: Vec<String> = scanned().into_iter().map(|(name, _)| name).collect();
    let mut unread = Vec::new();
    let mut folders = vec![root.clone()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder)
            .expect("src/ is beside this test")
            .flatten()
        {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            if !path.extension().is_some_and(|ext| ext == "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("a source file reads");
            let name = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if common::without_comments(common::production_half(&text)).contains("with_session(")
                && !read.contains(&name)
            {
                unread.push(name);
            }
        }
    }
    unread.sort();
    assert!(
        unread.is_empty(),
        "⛔ these take the session's lock and the lock gate never reads them: {}",
        unread.join(", ")
    );
}

/// ⛔⛔ **R4-2 — NO CLOSURE UNDER THE SESSION'S LOCK BUILDS, SCANS, DECODES
/// OR READS A DOCUMENT.** ▶ `sound_save` made its recipe inside
/// `with_session` — `recipe::of` builds the instrument, 1.6 s for a
/// `Wavelyne Modelled Synth` — so every other command waited on it. ⚠ In every file that
/// takes the lock ([`scanned`]).
#[test]
fn no_closure_under_the_session_lock_does_slow_work() {
    let mut found = Vec::new();
    for (file, source) in scanned() {
        for (at, _) in source.match_indices("with_session(") {
            // ⚠ The definition itself, not a call.
            if source[..at].ends_with("fn ") {
                continue;
            }
            let open = at + "with_session".len();
            let closure = balanced(&source, open);
            for slow in SLOW {
                if closure.contains(slow) {
                    let line = source[..at].matches('\n').count() + 1;
                    found.push(format!("{file}:{line} calls `{slow}` under the lock"));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "⛔ slow work under the session's lock:\n{}",
        found.join("\n")
    );
}

/// ⛔⛔ **R4-2 — THE SOUNDBOOK'S COMMANDS ARE OFF THE WINDOW'S THREAD.** ▶ A
/// sync command runs on the thread that draws the window; each of these reads
/// or writes a document on disk, and `sound_save` builds an instrument.
#[test]
fn the_soundbook_commands_never_run_on_the_window_thread() {
    let source = production();
    let sync: Vec<&str> = [
        "sound_save",
        "sound_remove",
        "browser_star",
        "browser_library",
        "browser_home",
        "browser_place",
        "browser_forget",
    ]
    .into_iter()
    .filter(|name| {
        let head = heading(&source, name);
        !(head.contains("#[tauri::command(async)]") || head.contains(&format!("async fn {name}(")))
    })
    .collect();
    assert!(
        sync.is_empty(),
        "⛔ on the window's thread: {}",
        sync.join(", ")
    );
}

/// ⛔⛔ **R4-3 — EVERY AUDITION LANDS THROUGH ONE DOOR.** ▶ The guard was half
/// applied: three auditions loaded with no check at all, and the one that
/// checked let a newer press in between its check and its load.
#[test]
fn every_audition_lands_through_one_door() {
    let source = production();
    let loads: Vec<usize> = source
        .match_indices("load_preview(")
        .filter(|(at, _)| !source[..*at].ends_with("fn "))
        .map(|(at, _)| source[..at].matches('\n').count() + 1)
        .collect();
    assert_eq!(
        loads.len(),
        1,
        "⛔ the voice is loaded from {} places (lines {loads:?}); every audition lands \
         through `land_preview`",
        loads.len()
    );
    assert!(
        function(&source, "land_preview").contains("AUDITIONS.land("),
        "⛔ `land_preview` does not go through the landing"
    );
    // ⚠ `preview_device` reads a baked file, a moment's work, and so does not
    // wait for a render's turn; it lands through the door like every other.
    for (name, renders) in [
        ("preview_device", false),
        ("preview_file", false),
        ("preview_midi", true),
        ("preview_on_track", true),
        ("preview_sound", true),
        ("pack_play", false),
        ("drum_sound_audition", true),
    ] {
        let body = function(&source, name);
        // ⚠ A rendered audition lands through `land_rendered`, which is held
        // to `land_preview` just below.
        assert!(
            body.contains("land_preview(") || body.contains("land_rendered("),
            "⛔ `{name}` does not land through `land_preview`"
        );
        if renders {
            assert!(
                body.contains("AUDITIONS.render("),
                "⛔ `{name}` renders without giving way to a newer audition first"
            );
        }
    }
    assert!(
        function(&source, "land_rendered").contains("land_preview("),
        "⛔ a rendered audition lands without going through `land_preview`"
    );
    assert!(
        function(&source, "stop_preview").contains("AUDITIONS.land("),
        "⛔ a stop does not go through the landing, so a render can load after it"
    );
}

/// ⛔⛔ **F2P-1 — A STALE AUDITION IS AN ANSWER, NEVER A REFUSED CALL** (M3's
/// closeout, round two). ▶ R4-3 answered an audition a newer one overtook as
/// `Err` — every overtaken hover a refused IPC call, which the release
/// probe's guard and the app leg's (*"no failed bridge call"*) fail on — and
/// the sync auditions folded it into `false`, which the page reads as *"this
/// could not be played"*. ⚠ Stale is its own answer (`Sounded` / `Rendered`):
/// the call succeeds, and the page says nothing.
#[test]
fn a_stale_audition_answers_as_itself() {
    let source = production();
    let mut folded = Vec::new();
    for name in [
        "preview_device",
        "preview_file",
        "preview_midi",
        "preview_on_track",
        "preview_sound",
        "pack_play",
        "drum_sound_audition",
        "land_rendered",
    ] {
        // ⚠ The body as `common::body` takes it begins at the `fn`, so the
        // answer's type is in it.
        let body = function(&source, name).replace(char::is_whitespace, "");
        for shape in [
            "Heard::Stale=>Err(",
            "Heard::Stale=>returnErr(",
            "==Heard::Played(())",
        ] {
            if body.contains(shape) {
                folded.push(format!("`{name}` answers stale as `{shape}`"));
            }
        }
        if !["Sounded", "Rendered"]
            .iter()
            .any(|answer| body.contains(answer))
        {
            folded.push(format!("`{name}` does not answer `Sounded` or `Rendered`"));
        }
    }
    if source.contains("fn played(") {
        folded.push("`played` still turns a stale landing into a refused call".to_owned());
    }
    assert!(folded.is_empty(), "⛔ {}", folded.join("; "));
}
