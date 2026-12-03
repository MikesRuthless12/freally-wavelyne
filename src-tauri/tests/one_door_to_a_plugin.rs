//! ⛔ **A plugin is loaded through ONE function, and it reports its latency
//! back into the project.**
//!
//! # The bug this exists to prevent, which was real
//!
//! ⛔ **Plugin-delay compensation did not happen at all**, and every part of it
//! was green. `pdc.rs` did the arithmetic, `NodeKind::Delay` applied it,
//! `Mixer::to_graph` levelled every summing point, and
//! `tests/plugin_delay_cancels.rs` rendered the real plan and cancelled to
//! exactly zero — while in the shipped application **no `Delay` node was ever
//! built**, because `Channel::device_latency` was always `0`.
//!
//! ⚠ **The chain was one function long.** `device_from` writes
//! `latency_samples: 0` into a new device, because a plugin does not report its
//! latency until it is loaded. `chain::set_latency` is what writes the real
//! figure back — and it **had no callers**. A producer could put a linear-phase
//! EQ on a vocal and hear it a hundred milliseconds late against the drums,
//! with a green suite and a null test that proved compensation worked.
//!
//! ⚠ **This is the fourth time that shape has been found in this product**, and
//! the third phase running. Phase Gate 5's note is the same sentence: *"tests
//! below the seam build their own plans and attach their own banks, because
//! that is what a test of the graph does. Nothing that assembles the real thing
//! had a test."*
//!
//! # The rule, stated so a machine can check it
//!
//! 1. ⛔ **`Sandbox::spawn` appears exactly once in `main.rs`**, inside
//!    `load_device`. A second call site is a second place that would have to
//!    remember to report the latency, and one of them will not.
//! 2. ⛔ **`load_device` keeps the reported latency
//!    (`Session::keep_device_latency`).** That is the write-back, and it is
//!    what makes the compensation real rather than arithmetic. ⚠ It was
//!    `chain::set_latency` committed as an operation until H1 (review item 5):
//!    a broadcast, producer-owned whole-track commit on every load.
//! 3. ⛔ **Every command that can put a plugin into a chain calls
//!    `load_device`.** Adding one, reloading one and opening one's window are
//!    all moments a plugin's reported latency can change.
//!
//! ⚠ **A gate that selects nothing must never look like a pass** (HANDOFF trap
//! 15), so each assertion below proves it found something first.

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

/// `main.rs`, as a string.
///
/// ⚠ `match` rather than `expect`: `allow-expect-in-tests` covers `#[test]`
/// functions and `#[cfg(test)]` modules, and an integration test's free helper
/// is neither — the same note `wavelyne-audio`'s `audio_thread.rs` carries. The
/// message is better anyway, because it names the io error.
fn source() -> String {
    match fs::read_to_string("src/main.rs") {
        Ok(text) => text,
        Err(error) => panic!("main.rs is beside this test: {error}"),
    }
}

// ⛔ `body` and `declaration_at` live in `common` — one implementation, two
// gates. ⚠ The copy that used to be here found the first `fn NAME(` *anywhere*
// and kept its comments, so a mention in prose was code and an indented method
// was a free function. See that module's header for both.
use common::{body, declaration_at};

#[test]
fn a_sandbox_is_spawned_in_exactly_one_place() {
    let source = source();
    let calls = source.matches("Sandbox::spawn(").count();
    assert_eq!(
        calls, 1,
        "⛔ `Sandbox::spawn` is called {calls} times in main.rs. It must be called ONCE, from \
         `load_device`, because that is the function that writes the plugin's reported latency \
         back into the project. A second call site is a second place that has to remember, and \
         one of them will not — which is how plugin-delay compensation came to be arithmetic \
         nothing ran."
    );
    assert!(
        body(&source, "load_device").contains("Sandbox::spawn("),
        "⛔ the one `Sandbox::spawn` is not in `load_device`. Whatever holds it now has to do \
         the latency write-back as well, and then there are two of those."
    );
}

#[test]
fn loading_a_plugin_writes_its_latency_back_into_the_project() {
    // ⛔ **The write-back IS the compensation.** Without it
    // `Channel::device_latency` stays zero, `Mixer::to_graph` emits no `Delay`
    // node, and a producer hears a latent plugin late while every test passes.
    let source = source();
    let load = body(&source, "load_device");
    assert!(
        load.contains("keep_device_latency("),
        "⛔ `load_device` never keeps the plugin's reported latency (`keep_device_latency`). The \
         plugin's reported delay never reaches the project, so `Mixer::to_graph` compensates \
         for nothing — and `pdc.rs`, the `Delay` node and the null test all stay green while it \
         does."
    );
    assert!(
        load.contains("latency_samples()"),
        "⛔ `load_device` never asks the sandbox what its latency is. ⚠ It must ask AFTER \
         activating: a plugin in linear-phase mode reports a different number from the same \
         plugin inactive."
    );
    assert!(
        load.contains("activate("),
        "⛔ `load_device` does not activate the plugin before reading its latency. An inactive \
         plugin is entitled to report a different figure, and the one that matters is the one \
         it reports while it is running."
    );
}

/// Does `name`, or the one helper it delegates to, call `load_device`?
///
/// ⛔⛔ **ONE HOP, AND NO MORE — AND THAT LIMIT IS THE POINT.**
///
/// ▶ This gate read the command's own body and nothing else until
/// 2026-09-11, when it went red over a rule that was never broken.
/// `device_add` had become an `async` one-liner —
/// `spawn_blocking(move || device_add_now(...))` — because an `async fn` with
/// no `.await` in it is a synchronous function wearing a hat, and it froze
/// every other command for nine seconds. The door moved into `device_add_now`
/// with the work. The *rule* held; the gate was reading the wrapper.
///
/// ⚠ **So it follows exactly one call**, and a chain two deep still fails.
/// An unbounded search would let `load_device` be reached through any amount of
/// indirection, which is the same as not checking — and the thing worth
/// refusing is a command that quietly grew a path to a plugin, not a command
/// that was split in two for a measured reason.
///
/// ⛔ **Comments are not code, on either side of the hop.** `body` strips them —
/// `// see load_device(` in a command used to satisfy this outright.
fn reaches_the_door(source: &str, name: &str) -> bool {
    let direct = body(source, name);
    if direct.contains("load_device(") {
        return true;
    }
    // ⚠ Every `something(` in the body that names another function in this
    // file. The wrapper is allowed to be a wrapper; what it wraps is not
    // allowed to skip the door.
    for line in direct.lines() {
        for (at, _) in line.match_indices('(') {
            let called: String = line[..at]
                .chars()
                .rev()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            if called.is_empty() || called == name {
                continue;
            }
            // ⛔ **A column-0 declaration, not "those characters appear
            // somewhere".** `source.contains("fn {called}(")` matched an
            // indented method inside an `impl` and a mention in a doc comment,
            // and `body` then returned the enclosing block — so a command
            // calling anything named after such a method could inherit a `true`
            // from code it has nothing to do with.
            if declaration_at(source, &called).is_none() {
                continue;
            }
            if body(source, &called).contains("load_device(") {
                return true;
            }
        }
    }
    false
}

#[test]
fn every_command_that_can_load_a_plugin_goes_through_the_one_door() {
    // ⛔ Each of these is a moment a plugin's reported latency can change: it
    // has just been added, it has just come back from a crash, or its window
    // has just been opened on a plugin that was never loaded.
    const MUST_LOAD: &[&str] = &["device_add", "device_reload", "device_open_editor"];
    let source = source();
    for name in MUST_LOAD {
        assert!(
            reaches_the_door(&source, name),
            "⛔ `{name}` can put a plugin into a chain, or bring one back, and neither it nor \
             the one function it delegates to goes through `load_device`. Every such moment is \
             one where the reported latency can change, and a command that skips the door is a \
             device whose delay the graph does not know about."
        );
    }
}

/// ⛔⛔ **THE ANTI-VACUITY CONTROLS FOR THE HOP ABOVE — all three are needed.**
///
/// ⚠ `reaches_the_door` would be worthless if it answered `true` for anything,
/// and "follow a call and look again" is exactly the shape that ends up doing
/// so. ⛔ **But a control that never enters the branch proves nothing about
/// it**, and the original one did not: `build_info` calls
/// `BuildInfo::current()`, `main.rs` has no column-0 `fn current(`, so the loop
/// skipped every candidate and returned `false` before the hop was ever taken.
/// Widening the search to infinity would not have made that test fail.
#[test]
fn the_one_hop_does_not_reach_the_door_from_just_anywhere() {
    let source = source();

    // ⛔ **A command that genuinely TAKES the hop and must still answer no.**
    // `preview_device` delegates to `load_preview`, which is the nearest miss in
    // the file — a `load_…` that puts something in an audio path and is not the
    // door. If the search ever loosened to a prefix or a substring, this is what
    // goes red.
    assert!(
        !reaches_the_door(&source, "preview_device"),
        "⛔⛔ `reaches_the_door` claims `preview_device` loads a plugin. It delegates to \
         `load_preview`, not `load_device`; the search has stopped discriminating between them \
         and the gate above is green over nothing."
    );

    // ⚠ And the shallow case, kept: a command whose delegate is not in this file
    // at all.
    assert!(
        !reaches_the_door(&source, "build_info"),
        "⛔⛔ `reaches_the_door` claims `build_info` loads a plugin."
    );
}

/// ⛔⛔ **AND THE HOP IS ACTUALLY BEING TAKEN — the control the controls need.**
///
/// ▶ Everything above assumes the one-hop branch does something. If `device_add`
/// ever reached the door *directly* again, the gate would still pass and the hop
/// machinery could rot unexercised until the day it was needed and wrong. ⚠ This
/// asserts the branch is live: the door is reached, and not from the command's
/// own body.
#[test]
fn the_hop_is_the_thing_answering_for_device_add() {
    let source = source();
    assert!(
        !body(&source, "device_add").contains("load_device("),
        "⚠ `device_add` now reaches `load_device` directly. That is not wrong — but the one-hop \
         search is no longer exercised by any real command, so pick another and re-point this \
         test, or the controls beside it are guarding a branch nothing takes."
    );
    assert!(
        reaches_the_door(&source, "device_add"),
        "⛔ `device_add` neither calls `load_device` itself nor delegates to something that does."
    );
}

/// ⛔⛔ **A COMMENT CANNOT ANSWER THIS GATE.**
///
/// ▶ Driven against a synthetic `main.rs` rather than the real one, because the
/// real one does not contain the defect and a gate that can only be checked when
/// it is already broken is not checked. ⚠ `// see load_device(` in a command's
/// body satisfied `contains("load_device(")` outright.
#[test]
fn a_comment_mentioning_the_door_does_not_open_it() {
    let pretend = "fn device_add() {\n    // one day, see load_device( here\n    other();\n}\n\
                   fn other() {\n    ok();\n}\n";
    assert!(
        !reaches_the_door(pretend, "device_add"),
        "⛔⛔ a COMMENT naming `load_device(` satisfied the gate. Every assertion in this file is \
         then one comment away from passing over a command that never loads anything."
    );

    // ⚠ The other half: real code in the same shape must still be found, or this
    // control would pass over a search that had stopped working entirely.
    let real = "fn device_add() {\n    device_add_now();\n}\n\
                fn device_add_now() {\n    load_device(x);\n}\n";
    assert!(
        reaches_the_door(real, "device_add"),
        "⛔ the hop stopped finding real code — this control is now vacuous too."
    );
}

#[test]
fn a_removed_device_gives_its_process_back() {
    // ⚠ Not about latency, and it belongs here anyway: `release_sandbox` is the
    // other half of the one door. A device removed from a chain whose process
    // kept running is a plugin window still on the screen and a core still busy.
    let source = source();
    assert!(
        body(&source, "device_remove").contains("release_sandbox("),
        "⛔ `device_remove` does not release the device's sandbox."
    );
}
