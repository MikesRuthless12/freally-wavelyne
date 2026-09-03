//! ⛔⛔ **THE APPLICATION BUILDS ITS RENDER PLANS WITH THE PLUGINS IN THEM.**
//!
//! # The bug this exists to prevent, which was real for two whole phases
//!
//! ⛔ **A hosted VST 3 or CLAP never processed one block of audio in this
//! product.** It scanned, loaded, activated, reported its latency, wrote that
//! latency back into the project (`one_door_to_a_plugin.rs` is the gate on that)
//! and opened its own editor. Every step was green. And the signal went straight
//! past it, because nothing in the engine could hold a device the engine had not
//! built — see `crates/ronin-audio/tests/a_hosted_plugin_is_audible.rs`, which
//! is the same claim from below the seam.
//!
//! ⚠ **That test is not enough on its own**, and the reason is the whole point
//! of this file. It builds its own mixer and supplies its own plugins, which is
//! what a test of the engine does. **Nothing that assembles the real thing had a
//! test** — the exact sentence Phase Gate 5 wrote about a different mechanism,
//! and the eighth time this product has found the shape.
//!
//! ▶ So: `Mixer::to_graph` renders a hosted plugin as a missing-plugin
//! placeholder, which is correct for a bounce or a test and **silently wrong**
//! for the application. `Mixer::to_graph_hosting` is the one that hosts. A
//! binary that called the first would compile, pass every other gate, and ship
//! the original defect back.
//!
//! # The rule, stated so a machine can check it
//!
//! 1. ⛔ **No `to_graph(` call in `src/`.** Every plan the application builds is
//!    built hosting.
//! 2. ⛔ **`load_device` installs the loaded plugin's voice** where the graph
//!    can find it. Loading without installing is a plugin that is running and
//!    inaudible — the original defect exactly.
//! 3. ⛔ **`release_sandbox` removes it.** A voice left in the map after the
//!    pipe is closed is one the next plan would render as permanent silence
//!    while reporting no fault.
//! 4. ⛔ **A take of notes is CLEARED on Record and DRAINED on Stop** —
//!    TASK-089. A capture nothing drains is the same defect one stage later.
//! 5. ⛔ **The device thread has its own handle.** It republishes after a
//!    reopen, out of sight of the UI, and a plan it built without the plugins
//!    would drop every one of them out of the mix the first time an interface
//!    was unplugged and put back.
//!
//! ⚠ **A gate that selects nothing must never look like a pass** (HANDOFF trap
//! 15), so each assertion below proves it found something first.

use std::fs;

// ⚠ An integration test binary links the whole crate's dependency list — see
// the note in `ronin-audio`'s `audio_thread.rs`.
use ronin_app as _;
use ronin_audio as _;
use ronin_dsp as _;
use ronin_explorer as _;
use ronin_host as _;
use ronin_project as _;
use serde_json as _;
use tauri as _;
use tauri_plugin_dialog as _;
use tauri_plugin_single_instance as _;

/// One of this binary's source files, as a string.
///
/// ⚠ `match` rather than `expect`: `allow-expect-in-tests` covers `#[test]`
/// functions and `#[cfg(test)]` modules, and an integration test's free helper
/// is neither.
fn source(name: &str) -> String {
    match fs::read_to_string(format!("src/{name}")) {
        Ok(text) => text,
        Err(error) => panic!("src/{name} is beside this test: {error}"),
    }
}

/// ⛔ **A file's PRODUCTION half** — everything before `#[cfg(test)]`.
fn production_half(text: &str) -> &str {
    text.find("#[cfg(test)]").map_or(text, |at| &text[..at])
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

/// ⛔⛔ **RULE 1 — EVERY PLAN THIS BINARY BUILDS IS BUILT HOSTING.**
#[test]
fn the_application_never_builds_a_plan_without_its_plugins() {
    let main = production_half(&source("main.rs")).to_owned();

    // ⚠ **Proves it found something first.** A rename that made every call
    // vanish would otherwise read as a pass.
    let hosting = main.matches(".to_graph_hosting(").count();
    assert!(
        hosting >= 4,
        "only {hosting} plan builds host their plugins — there were four, so one has been \
         lost or renamed"
    );

    // ⛔ The claim. `to_graph_hosting(` contains `to_graph`, so the bare form is
    // counted by subtracting.
    let bare = main.matches(".to_graph(").count();
    assert_eq!(
        bare, 0,
        "the application builds {bare} plan(s) with `to_graph`, which renders every hosted \
         plugin as a missing-plugin placeholder — the producer would see their plugin's window \
         open and hear the track without it"
    );
}

/// ⛔⛔ **RULE 2 — LOADING A PLUGIN PUTS ITS VOICE WHERE THE GRAPH LOOKS.**
#[test]
fn loading_a_plugin_hands_its_voice_to_the_engine() {
    let main = source("main.rs");
    let load = body(&main, "load_device");

    assert!(
        load.contains("Sandbox::spawn("),
        "`load_device` no longer loads anything, so this gate checks nothing"
    );
    assert!(
        load.contains("take_voice()"),
        "`load_device` never takes the plugin's audio half — the plugin would load, activate, \
         report its latency, open its editor, and never process a block"
    );
    assert!(
        load.contains(".install(voice)"),
        "the voice is taken and never installed, so the graph has nothing to find"
    );
    assert!(
        load.contains("plugins.voices"),
        "the voice is not installed into the map `HostedVoices` reads"
    );
}

/// ⛔ **RULE 3 — RELEASING ONE TAKES IT BACK OUT, AND FIRST.**
#[test]
fn releasing_a_plugin_removes_its_voice_before_it_closes_the_pipe() {
    let main = source("main.rs");
    let release = body(&main, "release_sandbox");

    let removes = release
        .find("voices.remove(")
        .unwrap_or_else(|| panic!("`release_sandbox` never removes the voice:\n{release}"));
    let shuts = release
        .find("shutdown()")
        .unwrap_or_else(|| panic!("`release_sandbox` no longer shuts down, so this checks nothing"));
    assert!(
        removes < shuts,
        "the voice is removed after the pipe is closed — between the two, a plan built by any \
         other thread would put a dead plugin in the graph, where it renders silence for ever \
         and reports no fault"
    );
}

/// ⛔⛔ **RULE 4 — THE DEVICE THREAD HAS ITS OWN HANDLE.**
///
/// ▶ **This is the one that would have been missed.** The device thread rebuilds
/// and republishes the plan on its own after an interface is unplugged and put
/// back, and it cannot borrow Tauri state to do it. A handle it did not have is
/// a mix that silently loses every hosted plugin at the exact moment a producer
/// is already annoyed about their interface.
#[test]
fn the_device_thread_can_rebuild_a_plan_with_the_plugins_in_it() {
    let main = production_half(&source("main.rs")).to_owned();

    assert!(
        main.contains("let voices_for_thread = Arc::clone(&voices);"),
        "the audio-device thread has no handle on the loaded plugins"
    );
    let uses = main.matches("voices: &voices_for_thread,").count();
    assert!(
        uses >= 2,
        "only {uses} of the device thread's plan builds use its handle — it builds two, on open \
         and on the rebuild after the device comes back"
    );
}

/// ⛔ **The engine still cannot open a shared library.**
///
/// ⚠ **The reason `hosting.rs` exists at all**, restated as a check. If the
/// convenient thing had been done — `ronin-audio` depending on `ronin-host` —
/// then `the_app_cannot_load_a_plugin.rs`'s argument about what the shipped
/// binary can reach would quietly stop being true.
#[test]
fn the_engine_did_not_gain_a_dependency_on_the_host() {
    let manifest = match fs::read_to_string("../crates/ronin-audio/Cargo.toml") {
        Ok(text) => text,
        Err(error) => panic!("ronin-audio's manifest is where it was: {error}"),
    };
    assert!(
        manifest.contains("ronin-dsp"),
        "the manifest does not name the crate it certainly depends on, so this gate is not \
         reading what it thinks it is"
    );
    assert!(
        !manifest.contains("ronin-host"),
        "`ronin-audio` now depends on `ronin-host`, which is the shortcut `src/hosting.rs` \
         exists to avoid"
    );
}


// ─────────────────────────────────────────────────────────────────────────────
// ⛔⛔ TASK-089 — the notes reach the arrangement
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔⛔ **A TAKE OF NOTES IS CLEARED ON RECORD AND DRAINED ON STOP.**
///
/// ▶ **A capture nothing drains is the same defect one stage later**, and this
/// pipeline has now had it at four different stages. `NoteCapture` could be
/// correct, lock-free, gated and full of a producer's performance, and if
/// `stop_take` never called `drain` the take would simply not exist.
#[test]
fn a_take_of_notes_is_cleared_on_record_and_drained_on_stop() {
    let main = source("main.rs");

    let start = body(&main, "start_take");
    assert!(
        start.contains("note_capture.clear()"),
        "`start_take` does not clear the note capture, so a producer who rolled the transport \
         before pressing Record gets notes in their take that belong to no take"
    );

    let stop = body(&main, "stop_take");
    assert!(
        stop.contains("notes_for_take.drain()"),
        "`stop_take` never drains the note capture — the performance is in the ring and \
         nowhere else"
    );
    assert!(
        stop.contains("notecapture::take_gesture("),
        "the drained notes never become a gesture, so nothing reaches the arrangement"
    );
    assert!(
        stop.contains("commit_and_reproject"),
        "the take's gesture is never committed"
    );
}

/// ⛔ **THE CAPTURE GOES THROUGH THE ONE DOOR.**
///
/// ⚠ **`publish_plan` exists because the recipe was written twice once already
/// and the copy was missing three of its five steps.** A plan that reached the
/// audio thread without a capture attached would record nothing, and only on
/// whichever code path forgot.
#[test]
fn every_plan_is_given_somewhere_to_keep_a_take() {
    let main = source("main.rs");
    let publish = body(&main, "publish_plan");
    assert!(
        publish.contains("plan.set_live("),
        "`publish_plan` no longer attaches the banks, so this gate is not reading what it thinks"
    );
    assert!(
        publish.contains("plan.set_capture("),
        "a published plan has nowhere to keep an armed track's notes"
    );

    // ⛔ And nowhere else attaches one: a second place is a second thing to
    // forget.
    let attaches = production_half(&main).matches("set_capture(").count();
    assert_eq!(
        attaches, 1,
        "the capture is attached in {attaches} places — `publish_plan` is the one door"
    );
}
