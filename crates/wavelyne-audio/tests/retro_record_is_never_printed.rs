//! ⛔⛔ **A BOUNCE NEVER FEEDS RETRO RECORD** — TASK-482 (PRD FR-145: *"silent
//! during offline bounces"*; its acceptance: *"a bounce while capturing carries
//! nothing of it"*; the plan's FR-029).
//!
//! ▶ Retro Record keeps what the INPUT heard. A bounce renders the song offline,
//! many times faster than real time, with no device — and if it went through the
//! tap, an export made while capturing would fill the buffer with the song
//! instead of the producer's playing (and push out the minutes they wanted).
//! ⛔ So the tap is fed by SHAPE from exactly one place: `engine::render_block`,
//! the live callback's body, which no offline renderer calls. This holds that
//! shape across the workspace: a second feeder anywhere is red here, and
//! `crates/wavelyne-app/tests/a_bounce_never_feeds_retro_record.rs` holds the
//! behaviour (a bounce with capture on moves nothing in the ring and is
//! bit-identical to one with it off).
//!
//! ⚠ Production code only: the half of each `src/` file before its first
//! `#[cfg(test)]`, and nothing under `tests/`.

use std::path::{Path, PathBuf};

// ⚠ An integration test binary links the whole crate's dependency list.
use cpal as _;
use crossbeam_channel as _;
use flacenc as _;
use midir as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_studio as _;
#[cfg(target_os = "windows")]
use windows as _;

/// The tap's audio-thread call, spelt so this file does not match itself.
const FED: &str = concat!("retro", ".block(");

/// The workspace's root, from this crate.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// Every `.rs` under `dir`, skipping build output and test directories.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if !matches!(
                name.as_ref(),
                "target" | "tests" | "benches" | "node_modules" | "gen"
            ) {
                sources(&path, out);
            }
        } else if name.ends_with(".rs") {
            out.push(path);
        }
    }
}

/// A file's production half: everything before its first `#[cfg(test)]`.
fn production(path: &Path) -> String {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    match text.find("#[cfg(test)]") {
        Some(at) => text[..at].to_owned(),
        None => text,
    }
}

/// ⚠ Whitespace folded, so a reformat cannot hide a call from the scan.
fn folded(text: &str) -> String {
    text.split_whitespace().collect::<String>()
}

/// The text of the function that starts at `head`, up to the next item at the
/// same indentation.
fn function<'a>(text: &'a str, head: &str) -> &'a str {
    let start = text.find(head).unwrap_or_else(|| panic!("no `{head}`"));
    let rest = &text[start..];
    let indent = &text[text[..start].rfind('\n').map_or(0, |at| at + 1)..start];
    let next = [
        format!("\n{indent}pub fn "),
        format!("\n{indent}fn "),
        "\n}".to_owned(),
    ]
    .iter()
    .filter_map(|marker| rest[1..].find(marker.as_str()).map(|at| at + 1))
    .min()
    .unwrap_or(rest.len());
    &rest[..next]
}

#[test]
fn the_tap_is_fed_in_exactly_one_place_the_live_callback() {
    let root = root();
    let mut files = Vec::new();
    for dir in ["crates", "src-tauri/src"] {
        sources(&root.join(dir), &mut files);
    }
    assert!(
        files.len() > 100,
        "the scan found only {} files",
        files.len()
    );
    let wanted = folded(FED);
    let sites: Vec<String> = files
        .iter()
        .filter(|path| folded(&production(path)).contains(&wanted))
        .map(|path| {
            path.strip_prefix(&root)
                .unwrap_or(path)
                .display()
                .to_string()
        })
        .collect();
    assert_eq!(
        sites.len(),
        1,
        "⛔ Retro Record's tap is fed from {sites:?} — one place only, the live callback"
    );
    assert!(sites[0]
        .replace('\\', "/")
        .ends_with("wavelyne-audio/src/engine.rs"));

    let engine = production(&root.join("crates/wavelyne-audio/src/engine.rs"));
    let render = function(&engine, "pub fn render_block(");
    assert!(render.len() > 2_000, "the scan lost `render_block`");
    assert!(
        folded(render).contains(&wanted),
        "⛔ fed in engine.rs, but not from `render_block`"
    );
    // ⚠ And it is handed the DEVICE's input, never the output.
    assert!(folded(render).contains(&folded(
        ".block(input, input_channels, frames, &timeline, state_before, transport"
    )));
}

#[test]
fn no_offline_renderer_mentions_it() {
    let root = root();
    for file in [
        "crates/wavelyne-audio/src/export.rs",
        "crates/wavelyne-audio/src/freeze.rs",
        "crates/wavelyne-app/src/bounce.rs",
        "crates/wavelyne-app/src/exporting.rs",
        "crates/wavelyne-app/src/companion.rs",
        "crates/wavelyne-app/src/timelapse.rs",
        "crates/wavelyne-app/src/finalcheck/masters.rs",
        "crates/wavelyne-app/src/finalcheck/staircase.rs",
        "crates/wavelyne-app/src/finalcheck/specgate.rs",
    ] {
        let text = production(&root.join(file));
        assert!(
            text.len() > 1_000,
            "{file} is missing or empty: the scan found nothing to check"
        );
        // ⚠ Not `render_block`: these mirror it in their comments, and calling
        // it is what the scan above already holds to one place.
        for word in ["retro", "Retro"] {
            assert!(
                !text.contains(word),
                "⛔ {file} mentions `{word}`: an offline render must never reach Retro Record"
            );
        }
    }
}
