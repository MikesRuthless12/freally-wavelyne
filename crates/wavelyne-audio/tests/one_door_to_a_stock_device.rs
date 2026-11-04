//! ⛔ **A stock device is constructed through ONE function, and that function
//! reports its latency in the same breath.**
//!
//! # The bug this exists to prevent, which was real one phase ago
//!
//! `src-tauri/tests/one_door_to_a_plugin.rs` records it at length: plugin-delay
//! compensation had **never once happened** in the shipped application, because
//! `chain::set_latency` — the write-back — had no callers. Every piece was
//! green. The fix that generalises is a *door*: a single place that loads a
//! device and answers its latency together, so the two cannot come apart.
//!
//! ⚠ **Phase 7 adds seventy-five more devices, so it adds a second door**, and
//! this is the gate on it. [`wavelyne_dsp::registry::build`] is the only way to
//! make one, and inside this crate `GraphBuilder::add_stock_device` is the only
//! caller — and it returns `(NodeId, u32)`, the node **and** the latency, so a
//! caller cannot take the device without being handed the number.
//!
//! # The rule, stated so a machine can check it
//!
//! 1. ⛔ **`registry::build` appears exactly once in this crate's `src`**, in
//!    `graph.rs`, inside `GraphBuilder::rack_device`.
//! 2. ⛔ **`add_stock_device` returns the latency**, not just the node.
//!
//! ⚠ **Rule 1 caught its second door the day Phase 7 added one.**
//! `add_instrument` needed a built device too, and wrote its own `build` call
//! — which was a second place that would have to remember the latency. The two
//! now share `rack_device` and there is one door with two node shapes.
//! 3. ⛔ **`Mixer::to_graph` adds what it returned to `channel_latency`.** That
//!    is the write-back, and it is what makes the compensation real rather than
//!    arithmetic.
//!
//! ⚠ **A gate that selects nothing must never look like a pass** (HANDOFF trap
//! 15), so every assertion below proves it found something first.

use std::fs;
use std::path::Path;

// ⚠ An integration test binary links the whole crate's dependency list — see
// the note in `audio_thread.rs`.
use cpal as _;
use crossbeam_channel as _;
use flacenc as _;
use midir as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_studio as _;
use rusty_mp3 as _;
use rusty_vorbis as _;
use serde as _;
use thiserror as _;
use ts_rs as _;
#[cfg(target_os = "windows")]
use windows as _;

/// One of this crate's source files, as a string.
///
/// ⚠ `match` rather than `expect`: `allow-expect-in-tests` covers `#[test]`
/// functions and `#[cfg(test)]` modules, and an integration test's free helper
/// is neither.
fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(name);
    match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => panic!("cannot read {}: {error}", path.display()),
    }
}

/// ⛔ **A file's PRODUCTION half** — everything before `#[cfg(test)]`.
///
/// ⚠ **A unit test may build a device and production code may not**, which is
/// the distinction this gate is actually about. Scanning the whole file made it
/// fail on `rack.rs`'s own tests, which are the only thing in the crate that
/// SHOULD construct one directly — so the rule got sharper rather than the
/// tests getting an exemption.
fn production_half(text: &str) -> &str {
    text.find("#[cfg(test)]").map_or(text, |at| &text[..at])
}

/// Every `.rs` file under this crate's `src`, as `(name, text)`.
fn every_source() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    let mut stack = vec![root];
    while let Some(directory) = stack.pop() {
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) => panic!("cannot list {}: {error}", directory.display()),
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|kind| kind == "rs") {
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if let Ok(text) = fs::read_to_string(&path) {
                    found.push((name, text));
                }
            }
        }
    }
    assert!(!found.is_empty(), "the gate found no source at all");
    found
}

#[test]
fn a_stock_device_is_constructed_in_exactly_one_place() {
    // ⛔ Rule 1. A second construction site is a second place that would have
    // to remember to report the latency, and one of them will not.
    let mut sites = Vec::new();
    for (name, text) in every_source() {
        for (number, line) in production_half(&text).lines().enumerate() {
            // ⚠ The doc comments in this crate name the function on purpose,
            // so the gate looks for the CALL and not the mention.
            let trimmed = line.trim_start();
            if trimmed.starts_with("//") || trimmed.starts_with("///") {
                continue;
            }
            if line.contains("registry::build(") {
                sites.push(format!("{name}:{}", number + 1));
            }
        }
    }
    assert_eq!(
        sites.len(),
        1,
        "`registry::build` is called in {} places: {sites:?}",
        sites.len()
    );
    assert!(
        sites[0].starts_with("graph.rs:"),
        "the one door moved to {}",
        sites[0]
    );
    // ⚠ And it is inside the private helper both public ones call, rather than
    // inside either of them.
    let graph = source("graph.rs");
    assert!(
        graph.contains("fn rack_device("),
        "the door has been inlined back into its callers"
    );
}

#[test]
fn the_door_hands_back_the_latency_with_the_node() {
    // ⛔ Rule 2. A door that answered only the node would let a caller take the
    // device and forget the number, which is precisely Phase Gate 6's defect.
    let graph = source("graph.rs");
    let signature = graph
        .lines()
        .position(|line| line.contains("pub fn add_stock_device("))
        .map(|at| {
            graph
                .lines()
                .skip(at)
                // ⚠ 12, since TASK-378 gave the door the device's own data
                // (`state`) — the return type was the twelfth line then; 13
                // since TASK-416 gave it the track's key (`sidechain`), and it
                // is the thirteenth now.
                .take(13)
                .collect::<Vec<_>>()
                .join("\n")
        });
    let signature = match signature {
        Some(text) => text,
        None => panic!("`add_stock_device` is gone, so this gate checks nothing"),
    };
    assert!(
        signature.contains("Option<(NodeId, u32)>"),
        "the door no longer returns the latency:\n{signature}"
    );
}

#[test]
fn what_the_door_reported_reaches_the_compensation() {
    // ⛔ Rule 3, and it is the write-back. `mixer.rs` must add the latency the
    // devices reported into the number every other track is levelled against.
    let mixer = source("mixer.rs");
    assert!(
        mixer.contains("add_stock_device("),
        "`to_graph` no longer builds any devices, so this gate checks nothing"
    );
    assert!(
        mixer.contains("stock_latency = stock_latency.saturating_add(latency)"),
        "the latency the door reported is not being accumulated"
    );
    assert!(
        mixer.contains(".saturating_add(stock_latency)"),
        "the accumulated latency never reaches `channel_latency`"
    );
}

/// ⛔ **A file's production half with its PROSE removed.**
///
/// ⚠ **Doc comments describe the rule and must not break it.** The registry gate
/// below counts how often the crate reaches for `wavelyne_dsp::registry`, and it
/// once failed because a new type's doc comment said the words "by
/// `wavelyne_dsp::registry` id" — which is the rule being explained, not the rule
/// being broken. ⛔ The counting got sharper rather than the prose getting
/// vaguer: a gate that makes people write worse comments to stay green is a gate
/// that will be worked around.
fn code_only(text: &str) -> String {
    text.lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !trimmed.starts_with("//")
        })
        .collect::<Vec<_>>()
        .join(
            "
",
        )
}

#[test]
fn nothing_else_in_the_crate_reaches_into_the_registry() {
    // ⚠ A softer companion to the first: `find` is harmless and `build` is the
    // one that makes a thing with state. This asserts the crate does not grow a
    // habit of asking the registry questions from all over.
    //
    // ⛔ **Code, not comments** — see `code_only`.
    let mut mentions = 0;
    for (_, text) in every_source() {
        mentions += code_only(production_half(&text))
            .matches("wavelyne_dsp::registry")
            .count();
    }
    assert!(mentions > 0, "the gate found no mention at all");
    assert!(
        mentions <= 1,
        "the registry is reached from {mentions} places in this crate"
    );
}
