//! ⛔⛔ **THE APPLICATION BUILDS ITS RENDER PLANS WITH THE PLUGINS IN THEM.**
//!
//! # The bug this exists to prevent, which was real for two whole phases
//!
//! ⛔ **A hosted VST 3 or CLAP never processed one block of audio in this
//! product.** It scanned, loaded, activated, reported its latency, wrote that
//! latency back into the project (`one_door_to_a_plugin.rs` is the gate on that)
//! and opened its own editor. Every step was green. And the signal went straight
//! past it, because nothing in the engine could hold a device the engine had not
//! built — see `crates/wavelyne-audio/tests/a_hosted_plugin_is_audible.rs`, which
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
//! 1. ⛔ **No plan is built without naming whose plugins.** `to_graph` requires
//!    a `&mut dyn Voices`; a caller with none writes `&mut NoVoices` where a
//!    reviewer can see it. ⚠ This rule used to be "no `to_graph(` in
//!    `src/main.rs`", and it missed `wavelyne_app::bounce` entirely.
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

/// ⛔⛔ **RULE 1 — THE SIGNATURE ENFORCES THIS NOW, NOT A GREP.**
///
/// ▶ **This test used to count substrings in `main.rs`, and it MISSED ONE.**
/// `Mixer::to_graph` had a second, defaulting form that rendered every hosted
/// plugin as a missing-plugin placeholder, and `wavelyne_app::bounce::render`
/// called it — so every export and every stem a producer bounced came out
/// **without the plugins they mixed with**. That is the defect TASK-088D exists
/// to fix, alive in the export path, and the gate could not see it: it read one
/// file of one crate and counted `.to_graph_hosting(`. ⚠ Found by `/simplify`.
///
/// ⛔ **`to_graph` now REQUIRES a `&mut dyn Voices`.** A caller that owns no
/// plugins writes `&mut NoVoices` and says so **at the call site**, where a
/// reviewer reads it — which is the whole difference between a default and a
/// decision.
#[test]
fn a_plan_cannot_be_built_without_saying_whose_plugins() {
    let mixer = match fs::read_to_string("../crates/wavelyne-audio/src/mixer.rs") {
        Ok(text) => text,
        Err(error) => panic!("wavelyne-audio's mixer is where it was: {error}"),
    };

    // ⚠ **Proves it found something first.**
    assert!(
        mixer.contains("pub fn to_graph("),
        "`to_graph` is gone or renamed, so this gate checks nothing"
    );

    // ⛔ The claim: one door, and it takes the supplier.
    assert!(
        mixer.contains("voices: &mut dyn Voices,"),
        "`to_graph` no longer requires a voice supplier — a caller can default it again, and \
         the last time that was possible every bounce silently exported without the \
         producer's plugins"
    );
    assert_eq!(
        mixer.matches("pub fn to_graph").count(),
        1,
        "there is more than one way to build a render plan again"
    );
}

/// ⛔⛔ **AND NO CRATE BUILDS A PLAN WITHOUT NAMING ITS VOICES.**
///
/// ⚠ **Every crate, not just this binary.** The defect above lived in
/// `wavelyne-app`, which the old gate never opened.
#[test]
fn every_plan_built_anywhere_names_its_voices() {
    let mut checked = 0;
    let mut bare = Vec::new();
    let mut stack = vec![
        std::path::PathBuf::from("../crates"),
        std::path::PathBuf::from("src"),
    ];

    while let Some(at) = stack.pop() {
        let Ok(entries) = fs::read_dir(&at) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(|extension| extension.to_str()) != Some("rs") {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let lines: Vec<&str> = text.lines().collect();
            for (number, line) in lines.iter().enumerate() {
                // ⚠ **Comments do not build plans.** This gate reported
                // `bounce.rs` a second time for the comment explaining the very
                // defect it had just been fixed for.
                if !line.contains(".to_graph(") || line.trim_start().starts_with("//") {
                    continue;
                }
                checked += 1;
                // ⚠ **The whole call, not the one line.** rustfmt wraps a long
                // call across six lines, and a gate that read only the first
                // would report every wrapped call as bare.
                let joined = lines[number..lines.len().min(number + 6)].join("");
                let Some(at) = joined.find(".to_graph(") else {
                    continue;
                };
                // ⛔ **The rule is "a supplier is passed", not "a variable is
                // called voices".** The first draft of this gate looked for the
                // word and reported ten false positives that all pass
                // `&mut studio` — a `Voices` impl with an honest name.
                let call = &joined[at + ".to_graph(".len()..];
                let end = call.find(')').unwrap_or(call.len());
                // ⛔ **A second argument is the rule.** Not "the word voices" —
                // that reported ten call sites passing `&mut studio`; and not
                // "`&mut `" either, which reported a helper forwarding a
                // `&mut dyn Voices` it already holds.
                if !call[..end].contains(',') {
                    bare.push(format!("{}:{}", path.display(), number + 1));
                }
            }
        }
    }

    assert!(
        checked > 0,
        "no plan build was found anywhere, so this gate checks nothing"
    );
    assert!(
        bare.is_empty(),
        "these build a render plan without naming a voice supplier: {bare:?}"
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
    let shuts = release.find("shutdown()").unwrap_or_else(|| {
        panic!("`release_sandbox` no longer shuts down, so this checks nothing")
    });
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
/// convenient thing had been done — `wavelyne-audio` depending on `wavelyne-host` —
/// then `the_app_cannot_load_a_plugin.rs`'s argument about what the shipped
/// binary can reach would quietly stop being true.
#[test]
fn the_engine_did_not_gain_a_dependency_on_the_host() {
    let manifest = match fs::read_to_string("../crates/wavelyne-audio/Cargo.toml") {
        Ok(text) => text,
        Err(error) => panic!("wavelyne-audio's manifest is where it was: {error}"),
    };
    assert!(
        manifest.contains("wavelyne-dsp"),
        "the manifest does not name the crate it certainly depends on, so this gate is not \
         reading what it thinks it is"
    );
    assert!(
        !manifest.contains("wavelyne-host"),
        "`wavelyne-audio` now depends on `wavelyne-host`, which is the shortcut `src/hosting.rs` \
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
