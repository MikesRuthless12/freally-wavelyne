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
//! 2. ⛔ **`load_device` calls `chain::set_latency`.** That is the write-back,
//!    and it is what makes the compensation real rather than arithmetic.
//! 3. ⛔ **Every command that can put a plugin into a chain calls
//!    `load_device`.** Adding one, reloading one and opening one's window are
//!    all moments a plugin's reported latency can change.
//!
//! ⚠ **A gate that selects nothing must never look like a pass** (HANDOFF trap
//! 15), so each assertion below proves it found something first.

use std::fs;

// ⚠ An integration test binary links the whole crate's dependency list — see
// the note in `wavelyne-audio`'s `audio_thread.rs`.
use wavelyne_app as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_ledger as _;
// ⚠ TASK-109A named these in `src-tauri/Cargo.toml`; an integration test is its
// own crate and inherits the list, so each has to be acknowledged here.
use wavelyne_project as _;
use serde as _;
use serde_json as _;
use tauri as _;
use tauri_plugin_dialog as _;
use tauri_plugin_single_instance as _;
use ts_rs as _;
#[cfg(windows)]
use webview2_com as _;
#[cfg(windows)]
use windows_core as _;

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

/// The body of one function, from its signature to the next `\n}` at column 0.
fn body(source: &str, name: &str) -> String {
    let at = source
        .find(&format!("fn {name}("))
        .unwrap_or_else(|| panic!("`{name}` is not in main.rs — did it get renamed?"));
    let rest = &source[at..];
    let end = rest.find("\n}\n").unwrap_or(rest.len());
    rest[..end].to_owned()
}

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
        load.contains("chain::set_latency"),
        "⛔ `load_device` does not call `chain::set_latency`. The plugin's reported delay never \
         reaches the project, so `Mixer::to_graph` compensates for nothing — and `pdc.rs`, the \
         `Delay` node and the null test all stay green while it does."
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

#[test]
fn every_command_that_can_load_a_plugin_goes_through_the_one_door() {
    // ⛔ Each of these is a moment a plugin's reported latency can change: it
    // has just been added, it has just come back from a crash, or its window
    // has just been opened on a plugin that was never loaded.
    const MUST_LOAD: &[&str] = &["device_add", "device_reload", "device_open_editor"];
    let source = source();
    for name in MUST_LOAD {
        assert!(
            body(&source, name).contains("load_device("),
            "⛔ `{name}` can put a plugin into a chain, or bring one back, and it does not go \
             through `load_device`. Every such moment is one where the reported latency can \
             change, and a command that skips the door is a device whose delay the graph does \
             not know about."
        );
    }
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
