//! ⛔⛔ **THE *HEAR IT AS* LENS IS HEARD LIVE AND NEVER PRINTED** — Phase M6,
//! TASK-418 (PRD FR-126: *"monitoring only, never bounced"*; its acceptance:
//! *"a bounce never carries a check's sound"*).
//!
//! ▶ A master that went out sounding like a phone because the producer was
//! listening through the phone lens when they pressed Export is a defect they
//! find after the file has gone. The lens is kept out of every render by SHAPE,
//! as the interface sounds are (`the_interface_sounds_stay_live.rs`): it is
//! built in exactly one place — the live stream's render body in
//! `Engine::start`, after the graph — and no offline renderer has one to run.
//! This holds that shape across the whole workspace: a second lens built
//! anywhere else (a master that wanted "what the producer hears") is red here
//! rather than audible in somebody's release.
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

/// The lens's constructor, spelt so this file does not match itself.
const BUILT: &str = concat!("Lens", "::new(");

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
fn the_lens_is_built_in_exactly_one_place_the_live_stream() {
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

    let sites: Vec<String> = files
        .iter()
        .filter(|path| production(path).contains(BUILT))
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
        "⛔ the monitor's lens is built in {sites:?} — one place only, the live stream"
    );
    assert!(sites[0]
        .replace('\\', "/")
        .ends_with("wavelyne-audio/src/engine.rs"));

    let engine = production(&root.join("crates/wavelyne-audio/src/engine.rs"));
    let start = function(&engine, "pub fn start(");
    assert!(
        start.contains(BUILT),
        "⛔ built in engine.rs, but not in `Engine::start`"
    );
    assert!(
        start.contains("lens.process_interleaved(output"),
        "⛔ built and never heard: a switch with nothing behind it"
    );

    // ⚠ And `render_block`, which the offline paths mirror and the tests
    // drive, never runs it: the lens is the live body's, after it.
    let render = function(&engine, "pub fn render_block(");
    assert!(render.len() > 2_000, "the scan lost `render_block`");
    assert!(!render.contains("hear_as") && !render.contains("lens"));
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
        for word in ["hear_as", "HearAs", "lens::", "Lens"] {
            assert!(
                !text.contains(word),
                "⛔ {file} mentions `{word}`: a render must never carry the monitor's lens"
            );
        }
    }
}
